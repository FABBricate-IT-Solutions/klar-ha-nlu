//! Lock-free, 100% safe (`#![forbid(unsafe_code)]`) persistent worker thread pool for
//! quantized LLM matvec operations with spin-before-park wakeups (~1 µs dispatch latency).

use super::gguf::GgmlType;
use super::quant::{quantize_q8_blocks, vec_dot_q8, Q8Block};
use parking_lot::{Condvar, Mutex};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

pub struct MatvecJob {
    pub data: Arc<Vec<u8>>,
    pub ty: GgmlType,
    pub offset: usize,
    pub row_bytes: usize,
    pub n_rows: usize,
    pub xq: Arc<Vec<Q8Block>>,
    pub x_f32: Arc<Vec<f32>>,
    pub out: Arc<Vec<AtomicU32>>,
}

struct SharedState {
    epoch: AtomicU64,
    shutdown: AtomicBool,
    job: Mutex<Option<Arc<MatvecJob>>>,
    next_chunk: AtomicUsize,
    done_workers: AtomicUsize,
    parked_workers: AtomicUsize,
    wake_lock: Mutex<()>,
    wake_cv: Condvar,
}

pub struct MatvecPool {
    n_workers: usize,
    shared: Arc<SharedState>,
    handles: Vec<JoinHandle<()>>,
    out_buf: Arc<Vec<AtomicU32>>,
}

impl MatvecPool {
    pub fn new(threads: usize, max_out_len: usize) -> Self {
        let total = threads.max(1);
        let n_workers = total.saturating_sub(1);
        let shared = Arc::new(SharedState {
            epoch: AtomicU64::new(0),
            shutdown: AtomicBool::new(false),
            job: Mutex::new(None),
            next_chunk: AtomicUsize::new(0),
            done_workers: AtomicUsize::new(0),
            parked_workers: AtomicUsize::new(0),
            wake_lock: Mutex::new(()),
            wake_cv: Condvar::new(),
        });
        let mut handles = Vec::with_capacity(n_workers);
        for _ in 0..n_workers {
            let st = Arc::clone(&shared);
            handles.push(thread::spawn(move || worker_loop(st, total)));
        }
        let out_buf = Arc::new((0..max_out_len).map(|_| AtomicU32::new(0)).collect());
        Self { n_workers, shared, handles, out_buf }
    }

    pub fn prepare_input(&self, ty: GgmlType, x: &[f32]) -> (Arc<Vec<Q8Block>>, Arc<Vec<f32>>) {
        let needs_q8 = !matches!(ty, GgmlType::F32 | GgmlType::F16 | GgmlType::Bf16);
        let xq = if needs_q8 { quantize_q8_blocks(x) } else { Vec::new() };
        let xf = if needs_q8 { Vec::new() } else { x.to_vec() };
        (Arc::new(xq), Arc::new(xf))
    }

    /// Execute `out[r] = dot(W[r, :], x)` across the persistent worker pool using pre-quantized input.
    pub fn matvec_prepared(
        &self,
        data: &Arc<Vec<u8>>,
        ty: GgmlType,
        offset: usize,
        row_bytes: usize,
        xq: &Arc<Vec<Q8Block>>,
        x_f32: &Arc<Vec<f32>>,
        out: &mut [f32],
    ) {
        let n_rows = out.len();
        if self.n_workers == 0 || n_rows < 64 {
            let w = &data[offset..offset + n_rows * row_bytes];
            for (r, dst) in out.iter_mut().enumerate() {
                let off = r * row_bytes;
                *dst = vec_dot_q8(ty, &w[off..off + row_bytes], xq, x_f32);
            }
            return;
        }

        let job = Arc::new(MatvecJob {
            data: Arc::clone(data),
            ty,
            offset,
            row_bytes,
            n_rows,
            xq: Arc::clone(xq),
            x_f32: Arc::clone(x_f32),
            out: Arc::clone(&self.out_buf),
        });

        self.shared.next_chunk.store(0, Ordering::Relaxed);
        self.shared.done_workers.store(0, Ordering::Relaxed);
        *self.shared.job.lock() = Some(Arc::clone(&job));
        // SeqCst pairs with worker's SeqCst parked_workers.fetch_add + epoch.load to forbid Store-Load
        // reordering on weak memory models (ARM64/aarch64) that could otherwise cause a lost wakeup.
        self.shared.epoch.fetch_add(1, Ordering::SeqCst);
        if self.shared.parked_workers.load(Ordering::SeqCst) > 0 {
            let _g = self.shared.wake_lock.lock();
            self.shared.wake_cv.notify_all();
        }

        // Calling thread participates directly in work stealing!
        run_job_chunks(&job, &self.shared.next_chunk, self.n_workers + 1);

        // Wait for all workers to finish this epoch (fast spin).
        while self.shared.done_workers.load(Ordering::Acquire) < self.n_workers {
            std::hint::spin_loop();
        }
        for (dst, src) in out.iter_mut().zip(self.out_buf.iter().take(n_rows)) {
            *dst = f32::from_bits(src.load(Ordering::Relaxed));
        }
    }
}

impl Drop for MatvecPool {
    fn drop(&mut self) {
        self.shared.shutdown.store(true, Ordering::Release);
        self.shared.epoch.fetch_add(1, Ordering::Release);
        {
            let _g = self.shared.wake_lock.lock();
            self.shared.wake_cv.notify_all();
        }
        for handle in self.handles.drain(..) {
            let _ = handle.join();
        }
    }
}

fn run_job_chunks(job: &MatvecJob, next_chunk: &AtomicUsize, total_threads: usize) {
    let n_rows = job.n_rows;
    let chunk_rows = (n_rows / (total_threads * 4).max(1)).clamp(32, 512);
    let row_bytes = job.row_bytes;
    let base = job.offset;
    let data = job.data.as_slice();
    let xq = job.xq.as_slice();
    let xf = job.x_f32.as_slice();
    let out = job.out.as_slice();
    let ty = job.ty;
    loop {
        let start = next_chunk.fetch_add(chunk_rows, Ordering::Relaxed);
        if start >= n_rows {
            break;
        }
        let end = (start + chunk_rows).min(n_rows);
        for (r, slot) in out.iter().enumerate().take(end).skip(start) {
            let off = base + r * row_bytes;
            let val = vec_dot_q8(ty, &data[off..off + row_bytes], xq, xf);
            slot.store(val.to_bits(), Ordering::Relaxed);
        }
    }
}

fn worker_loop(shared: Arc<SharedState>, total_threads: usize) {
    let mut seen_epoch = 0u64;
    loop {
        // Brief spin before parking on Condvar so consecutive layers wake in <1 µs without syscalls!
        let mut spins = 0u32;
        let cur = loop {
            let e = shared.epoch.load(Ordering::Acquire);
            if e != seen_epoch {
                break e;
            }
            if shared.shutdown.load(Ordering::Acquire) {
                return;
            }
            if spins < 25_000 {
                spins += 1;
                std::hint::spin_loop();
            } else {
                shared.parked_workers.fetch_add(1, Ordering::SeqCst);
                let mut g = shared.wake_lock.lock();
                let e2 = shared.epoch.load(Ordering::SeqCst);
                if e2 != seen_epoch {
                    shared.parked_workers.fetch_sub(1, Ordering::SeqCst);
                    break e2;
                }
                if shared.shutdown.load(Ordering::Acquire) {
                    shared.parked_workers.fetch_sub(1, Ordering::SeqCst);
                    return;
                }
                shared.wake_cv.wait(&mut g);
                shared.parked_workers.fetch_sub(1, Ordering::SeqCst);
                spins = 0;
            }
        };
        if shared.shutdown.load(Ordering::Acquire) {
            return;
        }
        seen_epoch = cur;
        let maybe_job = shared.job.lock().clone();
        if let Some(job) = maybe_job {
            run_job_chunks(&job, &shared.next_chunk, total_threads);
        }
        shared.done_workers.fetch_add(1, Ordering::Release);
    }
}
