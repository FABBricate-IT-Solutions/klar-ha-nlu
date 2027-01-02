//! Unified Pure-Rust Transformer decoder for Qwen2 / Qwen2.5 / Qwen3 / Llama / SmolLM2 GGUF models
//! with zero-allocation decode loop and automatic System-Prompt Prefix KV-Cache Reuse.

use super::gguf::{GgmlType, GgufFile};
use super::pool::{MatvecPool, MatvecTarget};
use super::quant::dequantize_row;
use super::tokenizer::GgufTokenizer;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

const MAX_CONTEXT_CAP: usize = 2048;

#[derive(Debug, Clone)]
pub struct ModelConfig {
    pub arch: String,
    pub vocab_size: usize,
    pub embd_dim: usize,
    pub n_layers: usize,
    pub n_heads: usize,
    pub n_kv_heads: usize,
    pub head_dim: usize,
    pub ff_dim: usize,
    pub max_seq: usize,
    pub rms_eps: f32,
    pub rope_freq_base: f32,
    pub neox_rope: bool,
}

#[derive(Clone, Copy)]
pub(super) struct TensorRef {
    pub(super) offset: usize,
    pub(super) ty: GgmlType,
    pub(super) row_bytes: usize,
    pub(super) n_rows: usize,
}

impl TensorRef {
    #[inline]
    pub(super) fn target(self) -> MatvecTarget {
        MatvecTarget { ty: self.ty, offset: self.offset, row_bytes: self.row_bytes, n_rows: self.n_rows }
    }
}

struct LayerWeights {
    attn_norm: Vec<f32>,
    wq: TensorRef,
    wk: TensorRef,
    wv: TensorRef,
    wo: TensorRef,
    bq: Option<Vec<f32>>,
    bk: Option<Vec<f32>>,
    bv: Option<Vec<f32>>,
    q_norm: Option<Vec<f32>>,
    k_norm: Option<Vec<f32>>,
    ffn_norm: Vec<f32>,
    w_gate: TensorRef,
    w_up: TensorRef,
    w_down: TensorRef,
}

pub struct LocalTransformer {
    pub cfg: ModelConfig,
    pub tokenizer: GgufTokenizer,
    data: Arc<Vec<u8>>,
    token_embd: TensorRef,
    output_norm: Vec<f32>,
    output_weight: TensorRef,
    layers: Vec<LayerWeights>,
    rope_cos: Vec<f32>,
    rope_sin: Vec<f32>,
    pool: MatvecPool,
}

/// Lean per-person / per-slot KV cache (scratch vectors are shared once on `TransformerScratch`).
pub struct KvSession {
    k_cache: Vec<Vec<f32>>, // [n_layers][cap * kv_dim]
    v_cache: Vec<Vec<f32>>,
    cap: usize,
    cached_tokens: Vec<u32>,
}

/// Single shared working-memory scratchpad reused across all person KV slots.
pub struct TransformerScratch {
    x: Vec<f32>,
    xb: Vec<f32>,
    xb2: Vec<f32>,
    q: Vec<f32>,
    k: Vec<f32>,
    v: Vec<f32>,
    att: Vec<f32>,
    hb: Vec<f32>,
    hb2: Vec<f32>,
    logits: Vec<f32>,
}

impl KvSession {
    pub fn cached_len(&self) -> usize {
        self.cached_tokens.len()
    }

    pub fn clear(&mut self) {
        self.cached_tokens.clear();
    }
}

#[derive(Debug, Clone)]
pub struct GenerateParams {
    pub max_tokens: usize,
    pub temperature: f32,
    pub top_k: usize,
    pub top_p: f32,
    pub repeat_penalty: f32,
}

impl Default for GenerateParams {
    fn default() -> Self {
        Self { max_tokens: 160, temperature: 0.2, top_k: 40, top_p: 0.9, repeat_penalty: 1.08 }
    }
}

#[derive(Debug, Clone)]
pub struct GenerateOut {
    pub text: String,
    pub prompt_tokens: usize,
    pub cached_prefix_tokens: usize,
    pub completion_tokens: usize,
    pub ttft_ms: u64,
    pub total_ms: u64,
    pub tok_per_s: f32,
}

impl LocalTransformer {
    pub fn load(path: &Path, threads: usize) -> Result<Self, String> {
        let gguf = GgufFile::load(path)?;
        Self::from_gguf(gguf, threads)
    }

    pub fn from_gguf(gguf: GgufFile, threads: usize) -> Result<Self, String> {
        let tokenizer = GgufTokenizer::from_gguf(&gguf)?;
        let arch = gguf.meta_str("general.architecture").unwrap_or("llama").to_ascii_lowercase();
        let meta_u = |suffix: &str| gguf.meta_usize(&format!("{arch}.{suffix}"));
        let meta_f = |suffix: &str| gguf.meta_f32(&format!("{arch}.{suffix}"));

        let embd_dim = meta_u("embedding_length").ok_or_else(|| format!("GGUF missing {arch}.embedding_length"))?;
        let n_layers = meta_u("block_count").ok_or_else(|| format!("GGUF missing {arch}.block_count"))?;
        let n_heads = meta_u("attention.head_count").ok_or_else(|| format!("GGUF missing {arch}.attention.head_count"))?;
        let n_kv_heads = meta_u("attention.head_count_kv").unwrap_or(n_heads);
        let head_dim = meta_u("attention.key_length").unwrap_or(embd_dim / n_heads.max(1));
        let ff_dim = meta_u("feed_forward_length").ok_or_else(|| format!("GGUF missing {arch}.feed_forward_length"))?;
        let ctx = meta_u("context_length").unwrap_or(MAX_CONTEXT_CAP).clamp(1, MAX_CONTEXT_CAP);
        if embd_dim == 0 || n_layers == 0 || n_heads == 0 || n_kv_heads == 0 || ff_dim == 0 {
            return Err("GGUF contains zero dimension metadata".into());
        }
        if !n_heads.is_multiple_of(n_kv_heads) || head_dim < 2 || !head_dim.is_multiple_of(2) {
            return Err(format!("invalid GGUF attention geometry (heads={n_heads}, kv_heads={n_kv_heads}, head_dim={head_dim})"));
        }
        let rms_eps = meta_f("attention.layer_norm_rms_epsilon").unwrap_or(1e-6);
        let rope_freq_base = meta_f("rope.freq_base").unwrap_or(1_000_000.0);
        let neox_rope = matches!(arch.as_str(), "qwen2" | "qwen3" | "qwen2moe" | "gemma" | "gemma2" | "gemma3" | "phi3");

        let token_embd = tensor_ref_checked(&gguf, "token_embd.weight", Some(embd_dim), None)?;
        let vocab_size = token_embd.n_rows;
        if vocab_size == 0 {
            return Err("GGUF token_embd.weight has 0 rows".into());
        }
        let output_norm = load_f32_vec_checked(&gguf, "output_norm.weight", embd_dim)?;
        let output_weight = tensor_ref_checked(&gguf, "output.weight", Some(embd_dim), Some(vocab_size)).unwrap_or(token_embd);

        let q_dim = n_heads * head_dim;
        let kv_dim = n_kv_heads * head_dim;
        let mut layers = Vec::with_capacity(n_layers);
        for l in 0..n_layers {
            layers.push(LayerWeights {
                attn_norm: load_f32_vec_checked(&gguf, &format!("blk.{l}.attn_norm.weight"), embd_dim)?,
                wq: tensor_ref_checked(&gguf, &format!("blk.{l}.attn_q.weight"), Some(embd_dim), Some(q_dim))?,
                wk: tensor_ref_checked(&gguf, &format!("blk.{l}.attn_k.weight"), Some(embd_dim), Some(kv_dim))?,
                wv: tensor_ref_checked(&gguf, &format!("blk.{l}.attn_v.weight"), Some(embd_dim), Some(kv_dim))?,
                wo: tensor_ref_checked(&gguf, &format!("blk.{l}.attn_output.weight"), Some(q_dim), Some(embd_dim))?,
                bq: load_f32_vec_checked(&gguf, &format!("blk.{l}.attn_q.bias"), q_dim).ok(),
                bk: load_f32_vec_checked(&gguf, &format!("blk.{l}.attn_k.bias"), kv_dim).ok(),
                bv: load_f32_vec_checked(&gguf, &format!("blk.{l}.attn_v.bias"), kv_dim).ok(),
                q_norm: load_f32_vec_checked(&gguf, &format!("blk.{l}.attn_q_norm.weight"), head_dim).ok(),
                k_norm: load_f32_vec_checked(&gguf, &format!("blk.{l}.attn_k_norm.weight"), head_dim).ok(),
                ffn_norm: load_f32_vec_checked(&gguf, &format!("blk.{l}.ffn_norm.weight"), embd_dim)?,
                w_gate: tensor_ref_checked(&gguf, &format!("blk.{l}.ffn_gate.weight"), Some(embd_dim), Some(ff_dim))?,
                w_up: tensor_ref_checked(&gguf, &format!("blk.{l}.ffn_up.weight"), Some(embd_dim), Some(ff_dim))?,
                w_down: tensor_ref_checked(&gguf, &format!("blk.{l}.ffn_down.weight"), Some(ff_dim), Some(embd_dim))?,
            });
        }

        let cfg = ModelConfig {
            arch,
            vocab_size,
            embd_dim,
            n_layers,
            n_heads,
            n_kv_heads,
            head_dim,
            ff_dim,
            max_seq: ctx,
            rms_eps,
            rope_freq_base,
            neox_rope,
        };
        let (rope_cos, rope_sin) = build_rope_tables(cfg.max_seq, cfg.head_dim, cfg.rope_freq_base);
        let qkv_total = cfg.n_heads * cfg.head_dim + 2 * cfg.n_kv_heads * cfg.head_dim;
        let max_out = cfg.vocab_size.max(cfg.ff_dim * 2).max(qkv_total).max(cfg.embd_dim);
        let pool = MatvecPool::new(threads.max(1), max_out);
        Ok(Self { cfg, tokenizer, data: Arc::new(gguf.bytes), token_embd, output_norm, output_weight, layers, rope_cos, rope_sin, pool })
    }

    pub fn new_session(&self) -> KvSession {
        let initial_cap = 256.min(self.cfg.max_seq);
        let kv_dim = self.cfg.n_kv_heads * self.cfg.head_dim;
        KvSession {
            k_cache: (0..self.cfg.n_layers).map(|_| vec![0.0f32; initial_cap * kv_dim]).collect(),
            v_cache: (0..self.cfg.n_layers).map(|_| vec![0.0f32; initial_cap * kv_dim]).collect(),
            cap: initial_cap,
            cached_tokens: Vec::new(),
        }
    }

    pub fn new_scratch(&self) -> TransformerScratch {
        let kv_dim = self.cfg.n_kv_heads * self.cfg.head_dim;
        let q_dim = self.cfg.n_heads * self.cfg.head_dim;
        TransformerScratch {
            x: vec![0.0f32; self.cfg.embd_dim],
            xb: vec![0.0f32; self.cfg.embd_dim.max(q_dim)],
            xb2: vec![0.0f32; self.cfg.embd_dim.max(q_dim)],
            q: vec![0.0f32; q_dim],
            k: vec![0.0f32; kv_dim],
            v: vec![0.0f32; kv_dim],
            att: vec![0.0f32; self.cfg.max_seq],
            hb: vec![0.0f32; self.cfg.ff_dim],
            hb2: vec![0.0f32; self.cfg.ff_dim],
            logits: vec![0.0f32; self.cfg.vocab_size],
        }
    }

    #[inline]
    fn matvec(&self, t: TensorRef, x: &[f32], out: &mut [f32]) {
        let (xq, xf) = self.pool.prepare_input(t.ty, x);
        self.pool.matvec_prepared(&self.data, t.ty, t.offset, t.row_bytes, &xq, &xf, out);
    }

    fn forward_token(&self, session: &mut KvSession, sc: &mut TransformerScratch, token_id: u32, pos: usize, need_logits: bool) {
        let cfg = &self.cfg;
        let kv_dim = cfg.n_kv_heads * cfg.head_dim;
        let q_dim = cfg.n_heads * cfg.head_dim;
        if pos >= session.cap {
            let next_cap = (session.cap * 2).min(cfg.max_seq).max(pos + 1);
            for l in 0..cfg.n_layers {
                session.k_cache[l].resize(next_cap * kv_dim, 0.0);
                session.v_cache[l].resize(next_cap * kv_dim, 0.0);
            }
            session.cap = next_cap;
        }

        // 1. Token embedding lookup
        let tid = (token_id as usize).min(cfg.vocab_size.saturating_sub(1));
        let emb_start = self.token_embd.offset + tid * self.token_embd.row_bytes;
        dequantize_row(self.token_embd.ty, &self.data[emb_start..emb_start + self.token_embd.row_bytes], &mut sc.x);

        let half = cfg.head_dim / 2;
        let cos_row = &self.rope_cos[pos * half..(pos + 1) * half];
        let sin_row = &self.rope_sin[pos * half..(pos + 1) * half];
        let heads_per_kv = (cfg.n_heads / cfg.n_kv_heads.max(1)).max(1);
        let inv_sqrt_hd = 1.0 / (cfg.head_dim as f32).sqrt();

        // 2. Transformer blocks
        for (l, layer) in self.layers.iter().enumerate() {
            rmsnorm(&sc.x, &layer.attn_norm, &mut sc.xb[..cfg.embd_dim], cfg.rms_eps);
            let x_in = &sc.xb[..cfg.embd_dim];
            // Fused Q+K+V dispatch: ONE worker-pool barrier instead of three!
            let (qkv_xq, qkv_xf) = self.pool.prepare_input_multi(&[layer.wq.ty, layer.wk.ty, layer.wv.ty], x_in);
            self.pool.matvec_triple(
                &self.data,
                layer.wq.target(),
                layer.wk.target(),
                layer.wv.target(),
                &qkv_xq,
                &qkv_xf,
                &mut sc.q,
                &mut sc.k,
                &mut sc.v,
            );

            if let Some(bq) = &layer.bq {
                add_bias(&mut sc.q, bq);
            }
            if let Some(bk) = &layer.bk {
                add_bias(&mut sc.k, bk);
            }
            if let Some(bv) = &layer.bv {
                add_bias(&mut sc.v, bv);
            }

            // Optional Qwen3 per-head QK-RMSNorm
            if let Some(qn) = &layer.q_norm {
                for h in 0..cfg.n_heads {
                    rmsnorm_inplace(&mut sc.q[h * cfg.head_dim..(h + 1) * cfg.head_dim], qn, cfg.rms_eps);
                }
            }
            if let Some(kn) = &layer.k_norm {
                for h in 0..cfg.n_kv_heads {
                    rmsnorm_inplace(&mut sc.k[h * cfg.head_dim..(h + 1) * cfg.head_dim], kn, cfg.rms_eps);
                }
            }

            // Rotary positional embeddings
            apply_rope(&mut sc.q, cfg.n_heads, cfg.head_dim, cos_row, sin_row, cfg.neox_rope);
            apply_rope(&mut sc.k, cfg.n_kv_heads, cfg.head_dim, cos_row, sin_row, cfg.neox_rope);

            // Store into KV cache
            let cache_off = pos * kv_dim;
            session.k_cache[l][cache_off..cache_off + kv_dim].copy_from_slice(&sc.k);
            session.v_cache[l][cache_off..cache_off + kv_dim].copy_from_slice(&sc.v);

            // Grouped-Query Multi-Head Attention (8-wide chunked SIMD dot & axpy)
            let att_out = &mut sc.xb[..q_dim];
            let k_layer = &session.k_cache[l];
            let v_layer = &session.v_cache[l];
            for h in 0..cfg.n_heads {
                let q_head = &sc.q[h * cfg.head_dim..(h + 1) * cfg.head_dim];
                let kvh = h / heads_per_kv;
                let kvh_off = kvh * cfg.head_dim;
                let scores = &mut sc.att[..=pos];
                let mut max_s = f32::NEG_INFINITY;
                for (t, score_slot) in scores.iter_mut().enumerate() {
                    let k_head = &k_layer[t * kv_dim + kvh_off..t * kv_dim + kvh_off + cfg.head_dim];
                    let s = dot_f32_8(q_head, k_head) * inv_sqrt_hd;
                    *score_slot = s;
                    if s > max_s {
                        max_s = s;
                    }
                }
                let mut sum_exp = 0.0f32;
                for s in scores.iter_mut() {
                    let e = (*s - max_s).exp();
                    *s = e;
                    sum_exp += e;
                }
                let inv_sum = 1.0 / sum_exp.max(1e-12);
                let dst_head = &mut att_out[h * cfg.head_dim..(h + 1) * cfg.head_dim];
                dst_head.fill(0.0);
                for (t, &w_raw) in scores.iter().enumerate() {
                    let w = w_raw * inv_sum;
                    let v_head = &v_layer[t * kv_dim + kvh_off..t * kv_dim + kvh_off + cfg.head_dim];
                    axpy_f32_8(dst_head, v_head, w);
                }
            }

            // Attention output projection + residual
            self.matvec(layer.wo, &sc.xb[..q_dim], &mut sc.xb2[..cfg.embd_dim]);
            for i in 0..cfg.embd_dim {
                sc.x[i] += sc.xb2[i];
            }

            // SwiGLU FFN + residual (fused Gate + Up in ONE worker-pool barrier!)
            rmsnorm(&sc.x, &layer.ffn_norm, &mut sc.xb[..cfg.embd_dim], cfg.rms_eps);
            let ffn_in = &sc.xb[..cfg.embd_dim];
            let (ffn_xq, ffn_xf) = self.pool.prepare_input_multi(&[layer.w_gate.ty, layer.w_up.ty], ffn_in);
            self.pool.matvec_pair(&self.data, layer.w_gate.target(), layer.w_up.target(), &ffn_xq, &ffn_xf, &mut sc.hb, &mut sc.hb2);
            for i in 0..cfg.ff_dim {
                let g = sc.hb[i];
                let silu = g / (1.0 + (-g).exp());
                sc.hb[i] = silu * sc.hb2[i];
            }
            self.matvec(layer.w_down, &sc.hb, &mut sc.xb2[..cfg.embd_dim]);
            for i in 0..cfg.embd_dim {
                sc.x[i] += sc.xb2[i];
            }
        }

        if need_logits {
            rmsnorm(&sc.x, &self.output_norm, &mut sc.xb[..cfg.embd_dim], cfg.rms_eps);
            self.matvec(self.output_weight, &sc.xb[..cfg.embd_dim], &mut sc.logits);
        }
    }

    pub fn generate<F>(
        &self,
        session: &mut KvSession,
        scratch: &mut TransformerScratch,
        prompt_tokens: &[u32],
        params: &GenerateParams,
        mut on_delta: F,
    ) -> Result<GenerateOut, String>
    where
        F: FnMut(&str) -> bool,
    {
        if prompt_tokens.is_empty() {
            return Err("empty prompt".into());
        }
        let started = Instant::now();
        let max_prompt = self.cfg.max_seq.saturating_sub(8).max(1);
        let tokens = if prompt_tokens.len() > max_prompt { &prompt_tokens[prompt_tokens.len() - max_prompt..] } else { prompt_tokens };

        // Prefix KV-Cache Reuse: skip prefilling shared system-prompt & prior-turn tokens in this person's KV slot!
        let common =
            tokens.iter().zip(session.cached_tokens.iter()).take_while(|(a, b)| a == b).count().min(tokens.len().saturating_sub(1));

        for (pos, &tok) in tokens.iter().enumerate().skip(common) {
            let need_logits = pos + 1 == tokens.len();
            self.forward_token(session, scratch, tok, pos, need_logits);
        }
        session.cached_tokens.clear();
        session.cached_tokens.extend_from_slice(tokens);

        let max_gen = params.max_tokens.min(self.cfg.max_seq.saturating_sub(tokens.len())).max(1);
        let mut generated_ids = Vec::with_capacity(max_gen);
        let mut utf8_pending: Vec<u8> = Vec::new();
        let mut full_text = String::new();
        let mut ttft_ms = 0u64;
        let mut rng_state: u64 = 0x9E37_79B9_7F4A_7C15 ^ (tokens.len() as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);

        for step in 0..max_gen {
            let next_id = sample_next_token(&mut scratch.logits, &generated_ids, params, &mut rng_state);
            if step == 0 {
                ttft_ms = started.elapsed().as_millis() as u64;
            }
            if self.tokenizer.is_stop(next_id) {
                break;
            }
            generated_ids.push(next_id);
            let piece_bytes = self.tokenizer.decode_token_bytes(next_id);
            utf8_pending.extend_from_slice(&piece_bytes);
            if let Some(valid_str) = drain_valid_utf8(&mut utf8_pending) {
                if !valid_str.is_empty() {
                    full_text.push_str(&valid_str);
                    if !on_delta(&valid_str) {
                        break;
                    }
                }
            }
            let pos = tokens.len() + step;
            if pos + 1 >= self.cfg.max_seq || step + 1 >= max_gen {
                break;
            }
            self.forward_token(session, scratch, next_id, pos, true);
            session.cached_tokens.push(next_id);
        }

        if !utf8_pending.is_empty() {
            let tail = String::from_utf8_lossy(&utf8_pending);
            if !tail.is_empty() {
                full_text.push_str(&tail);
                let _ = on_delta(&tail);
            }
        }

        let total_ms = started.elapsed().as_millis() as u64;
        let decode_ms = total_ms.saturating_sub(ttft_ms).max(1);
        let tok_per_s = if generated_ids.len() > 1 {
            ((generated_ids.len() - 1) as f32) * 1000.0 / (decode_ms as f32)
        } else {
            (generated_ids.len() as f32) * 1000.0 / (total_ms.max(1) as f32)
        };

        Ok(GenerateOut {
            text: full_text,
            prompt_tokens: tokens.len(),
            cached_prefix_tokens: common,
            completion_tokens: generated_ids.len(),
            ttft_ms,
            total_ms,
            tok_per_s,
        })
    }
}

pub(super) fn tensor_ref_checked(
    gguf: &GgufFile,
    name: &str,
    expected_cols: Option<usize>,
    expected_rows: Option<usize>,
) -> Result<TensorRef, String> {
    let info = gguf.tensors.get(name).ok_or_else(|| format!("missing tensor '{name}'"))?;
    let cols = *info.dims.first().unwrap_or(&0);
    let n_rows =
        info.dims[1..].iter().copied().try_fold(1usize, usize::checked_mul).ok_or_else(|| format!("tensor '{name}' row overflow"))?.max(1);
    if let Some(ec) = expected_cols {
        if cols != ec {
            return Err(format!("tensor '{name}' cols mismatch: got {cols}, expected {ec}"));
        }
    }
    if let Some(er) = expected_rows {
        if n_rows != er {
            return Err(format!("tensor '{name}' rows mismatch: got {n_rows}, expected {er}"));
        }
    }
    let row_bytes = info.ggml_type.row_bytes(cols)?;
    Ok(TensorRef { offset: gguf.data_offset + info.offset, ty: info.ggml_type, row_bytes, n_rows })
}

pub(super) fn load_f32_vec(gguf: &GgufFile, name: &str) -> Result<Vec<f32>, String> {
    let (info, bytes) = gguf.tensor_bytes(name)?;
    let n: usize =
        info.dims.iter().copied().try_fold(1usize, usize::checked_mul).ok_or_else(|| format!("tensor '{name}' size overflow"))?;
    let mut out = vec![0.0f32; n];
    dequantize_row(info.ggml_type, bytes, &mut out);
    Ok(out)
}

pub(super) fn load_f32_vec_checked(gguf: &GgufFile, name: &str, expected_len: usize) -> Result<Vec<f32>, String> {
    let v = load_f32_vec(gguf, name)?;
    if v.len() != expected_len {
        return Err(format!("tensor '{name}' len mismatch: got {}, expected {expected_len}", v.len()));
    }
    Ok(v)
}

fn build_rope_tables(max_seq: usize, head_dim: usize, freq_base: f32) -> (Vec<f32>, Vec<f32>) {
    let half = head_dim / 2;
    let mut cos = vec![0.0f32; max_seq * half];
    let mut sin = vec![0.0f32; max_seq * half];
    let inv_freq: Vec<f32> = (0..half).map(|i| 1.0 / freq_base.powf((2 * i) as f32 / head_dim as f32)).collect();
    for pos in 0..max_seq {
        let base = pos * half;
        let p = pos as f32;
        for i in 0..half {
            let angle = p * inv_freq[i];
            cos[base + i] = angle.cos();
            sin[base + i] = angle.sin();
        }
    }
    (cos, sin)
}

#[inline]
pub(super) fn rmsnorm(x: &[f32], w: &[f32], out: &mut [f32], eps: f32) {
    let mut ss = 0.0f32;
    for &v in x {
        ss += v * v;
    }
    let scale = 1.0 / (ss / x.len() as f32 + eps).sqrt();
    for i in 0..x.len() {
        out[i] = x[i] * scale * w[i];
    }
}

#[inline]
pub(super) fn rmsnorm_inplace(x: &mut [f32], w: &[f32], eps: f32) {
    let mut ss = 0.0f32;
    for &v in x.iter() {
        ss += v * v;
    }
    let scale = 1.0 / (ss / x.len() as f32 + eps).sqrt();
    for i in 0..x.len() {
        x[i] = x[i] * scale * w[i];
    }
}

#[inline]
fn add_bias(dst: &mut [f32], bias: &[f32]) {
    for (d, &b) in dst.iter_mut().zip(bias.iter()) {
        *d += b;
    }
}

#[inline]
pub(super) fn apply_rope(vec: &mut [f32], n_heads: usize, head_dim: usize, cos: &[f32], sin: &[f32], neox: bool) {
    let half = head_dim / 2;
    for h in 0..n_heads {
        let head = &mut vec[h * head_dim..(h + 1) * head_dim];
        if neox {
            for i in 0..half {
                let x0 = head[i];
                let x1 = head[i + half];
                let c = cos[i];
                let s = sin[i];
                head[i] = x0 * c - x1 * s;
                head[i + half] = x0 * s + x1 * c;
            }
        } else {
            for i in 0..half {
                let x0 = head[2 * i];
                let x1 = head[2 * i + 1];
                let c = cos[i];
                let s = sin[i];
                head[2 * i] = x0 * c - x1 * s;
                head[2 * i + 1] = x0 * s + x1 * c;
            }
        }
    }
}

#[inline]
pub(super) fn dot_f32_8(a: &[f32], b: &[f32]) -> f32 {
    let mut acc = [0.0f32; 8];
    let (ac, ar) = a.as_chunks::<8>();
    let (bc, br) = b.as_chunks::<8>();
    for (x, y) in ac.iter().zip(bc.iter()) {
        for k in 0..8 {
            acc[k] += x[k] * y[k];
        }
    }
    let mut sum = (acc[0] + acc[1]) + (acc[2] + acc[3]) + (acc[4] + acc[5]) + (acc[6] + acc[7]);
    for (&x, &y) in ar.iter().zip(br.iter()) {
        sum += x * y;
    }
    sum
}

#[inline]
pub(super) fn axpy_f32_8(dst: &mut [f32], src: &[f32], w: f32) {
    let (dc, dr) = dst.as_chunks_mut::<8>();
    let (sc, sr) = src.as_chunks::<8>();
    for (d, s) in dc.iter_mut().zip(sc.iter()) {
        for k in 0..8 {
            d[k] += w * s[k];
        }
    }
    for (d, &s) in dr.iter_mut().zip(sr.iter()) {
        *d += w * s;
    }
}

pub(super) fn sample_next_token(logits: &mut [f32], recent: &[u32], params: &GenerateParams, rng: &mut u64) -> u32 {
    if params.repeat_penalty > 1.001 && !recent.is_empty() {
        let slice = &recent[recent.len().saturating_sub(64)..];
        // Stack-allocated dedup (zero heap allocations per token!).
        let mut uniq = [0u32; 64];
        let mut ulen = 0usize;
        for &tok in slice {
            if !uniq[..ulen].contains(&tok) {
                uniq[ulen] = tok;
                ulen += 1;
            }
        }
        for &tok in &uniq[..ulen] {
            if let Some(slot) = logits.get_mut(tok as usize) {
                if *slot > 0.0 {
                    *slot /= params.repeat_penalty;
                } else {
                    *slot *= params.repeat_penalty;
                }
            }
        }
    }
    if params.temperature <= 0.05 {
        let mut best_i = 0usize;
        let mut best_v = f32::NEG_INFINITY;
        for (i, &v) in logits.iter().enumerate() {
            if v > best_v {
                best_v = v;
                best_i = i;
            }
        }
        return best_i as u32;
    }

    let k = params.top_k.clamp(1, 64).min(logits.len());
    let mut top = [(0usize, f32::NEG_INFINITY); 64];
    let mut top_len = 0usize;
    let mut min_val = f32::NEG_INFINITY;
    for (i, &v) in logits.iter().enumerate() {
        if top_len < k || v > min_val {
            // Binary/linear insertion into small sorted stack array (zero heap alloc!).
            let mut pos = top_len.min(k - 1);
            if top_len < k {
                top_len += 1;
                pos = top_len - 1;
            }
            while pos > 0 && v > top[pos - 1].1 {
                top[pos] = top[pos - 1];
                pos -= 1;
            }
            top[pos] = (i, v);
            min_val = top[top_len - 1].1;
        }
    }
    let inv_t = 1.0 / params.temperature.max(0.05);
    let max_l = top[0].1;
    let mut probs = [(0usize, 0.0f32); 64];
    let mut total = 0.0f32;
    for idx in 0..top_len {
        let p = ((top[idx].1 - max_l) * inv_t).exp();
        probs[idx] = (top[idx].0, p);
        total += p;
    }
    let inv_total = 1.0 / total.max(1e-12);
    for item in &mut probs[..top_len] {
        item.1 *= inv_total;
    }

    let mut cum = 0.0f32;
    let mut cutoff = top_len;
    for (idx, &(_, p)) in probs[..top_len].iter().enumerate() {
        cum += p;
        if cum >= params.top_p {
            cutoff = idx + 1;
            break;
        }
    }
    let kept = cutoff.max(1);
    let mut renorm = 0.0f32;
    for &(_, p) in &probs[..kept] {
        renorm += p;
    }
    let inv_renorm = 1.0 / renorm.max(1e-12);

    *rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    let u = ((*rng >> 40) as f32) / ((1u64 << 24) as f32);
    let mut acc = 0.0f32;
    for &(id, p) in &probs[..kept] {
        acc += p * inv_renorm;
        if u <= acc {
            return id as u32;
        }
    }
    probs[0].0 as u32
}

pub(super) fn drain_valid_utf8(pending: &mut Vec<u8>) -> Option<String> {
    if pending.is_empty() {
        return None;
    }
    match std::str::from_utf8(pending) {
        Ok(s) => {
            let out = s.to_string();
            pending.clear();
            Some(out)
        }
        Err(err) => {
            let valid_up_to = err.valid_up_to();
            if valid_up_to > 0 {
                let out = String::from_utf8_lossy(&pending[..valid_up_to]).into_owned();
                pending.drain(..valid_up_to);
                return Some(out);
            }
            if err.error_len().is_some() {
                let out = String::from_utf8_lossy(pending).into_owned();
                pending.clear();
                return Some(out);
            }
            None
        }
    }
}
