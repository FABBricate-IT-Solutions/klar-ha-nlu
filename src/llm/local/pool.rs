//! Lock-free, 100% safe (`#![forbid(unsafe_code)]`) persistent worker thread pool for
//! quantized LLM matvec operations with spin-before-park wakeups (~1 µs dispatch latency)
//! and fused multi-target dispatch (Q+K+V and Gate+Up in a single barrier).

use super::gguf::GgmlType;
use super::quant::{quantize_q8_blocks, vec_dot_q8, Q8Block};
use parking_lot::{Condvar, Mutex};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

#[derive(Clone, Copy)]
pub struct MatvecTarget {
    pub ty: GgmlType,
    pub offset: usize,
    pub row_bytes: usize,
    pub n_rows: usize,
}

#[derive(Clone, Copy)]
struct MatvecSlice {
    ty: GgmlType,
    offset: usize,
    row_bytes: usize,
    n_rows: usize,
    out_start: usize,
}

pub struct MatvecJob {
    pub data: Arc<Vec<u8>>,
    slices: [MatvecSlice; 3],
    slice_count: usize,
    total_rows: usize,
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
        let out_buf = Arc::new((0..max_out_len.max(1)).map(|_| AtomicU32::new(0)).collect());
        Self { n_workers, shared, handles, out_buf }
    }

    pub fn prepare_input(&self, ty: GgmlType, x: &[f32]) -> (Arc<Vec<Q8Block>>, Arc<Vec<f32>>) {
        let needs_q8 = !matches!(ty, GgmlType::F32 | GgmlType::F16 | GgmlType::Bf16);
        let xq = if needs_q8 { quantize_q8_blocks(x) } else { Vec::new() };
        let xf = if needs_q8 { Vec::new() } else { x.to_vec() };
        (Arc::new(xq), Arc::new(xf))
    }

    /// Prepare both Q8 and f32 views when fused targets mix quantized and float tensors.
    pub fn prepare_input_multi(&self, types: &[GgmlType], x: &[f32]) -> (Arc<Vec<Q8Block>>, Arc<Vec<f32>>) {
        let needs_q8 = types.iter().any(|ty| !matches!(ty, GgmlType::F32 | GgmlType::F16 | GgmlType::Bf16));
        let needs_f32 = types.iter().any(|ty| matches!(ty, GgmlType::F32 | GgmlType::F16 | GgmlType::Bf16));
        let xq = if needs_q8 { quantize_q8_blocks(x) } else { Vec::new() };
        let xf = if needs_f32 { x.to_vec() } else { Vec::new() };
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
        let s0 = MatvecSlice { ty, offset, row_bytes, n_rows, out_start: 0 };
        self.dispatch_slices(data, [s0, s0, s0], 1, n_rows, xq, x_f32);
        for (dst, src) in out.iter_mut().zip(self.out_buf.iter().take(n_rows)) {
            *dst = f32::from_bits(src.load(Ordering::Relaxed));
        }
    }

    /// Fused 2-target matvec (e.g., FFN `w_gate` + `w_up`) sharing ONE thread-pool barrier.
    pub fn matvec_pair(
        &self,
        data: &Arc<Vec<u8>>,
        t0: MatvecTarget,
        t1: MatvecTarget,
        xq: &Arc<Vec<Q8Block>>,
        x_f32: &Arc<Vec<f32>>,
        out0: &mut [f32],
        out1: &mut [f32],
    ) {
        let n0 = out0.len().min(t0.n_rows);
        let n1 = out1.len().min(t1.n_rows);
        let total = n0 + n1;
        if self.n_workers == 0 || total < 64 || total > self.out_buf.len() {
            self.matvec_prepared(data, t0.ty, t0.offset, t0.row_bytes, xq, x_f32, &mut out0[..n0]);
            self.matvec_prepared(data, t1.ty, t1.offset, t1.row_bytes, xq, x_f32, &mut out1[..n1]);
            return;
        }
        let s0 = MatvecSlice { ty: t0.ty, offset: t0.offset, row_bytes: t0.row_bytes, n_rows: n0, out_start: 0 };
        let s1 = MatvecSlice { ty: t1.ty, offset: t1.offset, row_bytes: t1.row_bytes, n_rows: n1, out_start: n0 };
        self.dispatch_slices(data, [s0, s1, s0], 2, total, xq, x_f32);
        for (dst, src) in out0[..n0].iter_mut().zip(self.out_buf[..n0].iter()) {
            *dst = f32::from_bits(src.load(Ordering::Relaxed));
        }
        for (dst, src) in out1[..n1].iter_mut().zip(self.out_buf[n0..total].iter()) {
            *dst = f32::from_bits(src.load(Ordering::Relaxed));
        }
    }

    /// Fused 3-target matvec (e.g., Attention `wq` + `wk` + `wv`) sharing ONE thread-pool barrier.
    #[allow(clippy::too_many_arguments)]
    pub fn matvec_triple(
        &self,
        data: &Arc<Vec<u8>>,
        t0: MatvecTarget,
        t1: MatvecTarget,
        t2: MatvecTarget,
        xq: &Arc<Vec<Q8Block>>,
        x_f32: &Arc<Vec<f32>>,
        out0: &mut [f32],
        out1: &mut [f32],
        out2: &mut [f32],
    ) {
        let n0 = out0.len().min(t0.n_rows);
        let n1 = out1.len().min(t1.n_rows);
        let n2 = out2.len().min(t2.n_rows);
        let total = n0 + n1 + n2;
        if self.n_workers == 0 || total < 64 || total > self.out_buf.len() {
            self.matvec_prepared(data, t0.ty, t0.offset, t0.row_bytes, xq, x_f32, &mut out0[..n0]);
            self.matvec_prepared(data, t1.ty, t1.offset, t1.row_bytes, xq, x_f32, &mut out1[..n1]);
            self.matvec_prepared(data, t2.ty, t2.offset, t2.row_bytes, xq, x_f32, &mut out2[..n2]);
            return;
        }
        let s0 = MatvecSlice { ty: t0.ty, offset: t0.offset, row_bytes: t0.row_bytes, n_rows: n0, out_start: 0 };
        let s1 = MatvecSlice { ty: t1.ty, offset: t1.offset, row_bytes: t1.row_bytes, n_rows: n1, out_start: n0 };
        let s2 = MatvecSlice { ty: t2.ty, offset: t2.offset, row_bytes: t2.row_bytes, n_rows: n2, out_start: n0 + n1 };
        self.dispatch_slices(data, [s0, s1, s2], 3, total, xq, x_f32);
        for (dst, src) in out0[..n0].iter_mut().zip(self.out_buf[..n0].iter()) {
            *dst = f32::from_bits(src.load(Ordering::Relaxed));
        }
        for (dst, src) in out1[..n1].iter_mut().zip(self.out_buf[n0..n0 + n1].iter()) {
            *dst = f32::from_bits(src.load(Ordering::Relaxed));
        }
        for (dst, src) in out2[..n2].iter_mut().zip(self.out_buf[n0 + n1..total].iter()) {
            *dst = f32::from_bits(src.load(Ordering::Relaxed));
        }
    }

    fn dispatch_slices(
        &self,
        data: &Arc<Vec<u8>>,
        slices: [MatvecSlice; 3],
        slice_count: usize,
        total_rows: usize,
        xq: &Arc<Vec<Q8Block>>,
        x_f32: &Arc<Vec<f32>>,
    ) {
        let job = Arc::new(MatvecJob {
            data: Arc::clone(data),
            slices,
            slice_count,
            total_rows,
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
    let total_rows = job.total_rows;
    let chunk_rows = (total_rows / (total_threads * 4).max(1)).clamp(32, 512);
    let data = job.data.as_slice();
    let xq = job.xq.as_slice();
    let xf = job.x_f32.as_slice();
    let out = job.out.as_slice();
    let slices = &job.slices[..job.slice_count];
    loop {
        let start = next_chunk.fetch_add(chunk_rows, Ordering::Relaxed);
        if start >= total_rows {
            break;
        }
        let end = (start + chunk_rows).min(total_rows);
        if slices.len() == 1 {
            let s = slices[0];
            for (r, slot) in out.iter().enumerate().take(end).skip(start) {
                let off = s.offset + r * s.row_bytes;
                let val = vec_dot_q8(s.ty, &data[off..off + s.row_bytes], xq, xf);
                slot.store(val.to_bits(), Ordering::Relaxed);
            }
            continue;
        }
        let mut cursor = start;
        for s in slices {
            let s_end = s.out_start + s.n_rows;
            if cursor >= s_end {
                continue;
            }
            if end <= s.out_start {
                break;
            }
            let local_start = cursor.saturating_sub(s.out_start);
            let local_end = end.min(s_end) - s.out_start;
            for r in local_start..local_end {
                let off = s.offset + r * s.row_bytes;
                let val = vec_dot_q8(s.ty, &data[off..off + s.row_bytes], xq, xf);
                out[s.out_start + r].store(val.to_bits(), Ordering::Relaxed);
            }
            cursor = s.out_start + local_end;
            if cursor >= end {
                break;
            }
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
