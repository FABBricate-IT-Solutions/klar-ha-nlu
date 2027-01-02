//! Pure-Rust (`#![forbid(unsafe_code)]`) Google Gemma 4 E2B / E4B GGUF transformer engine.
//!
//! Faithfully implements the `gemma4` architecture from `llama.cpp/src/models/gemma4.cpp`:
//! - Interleaved sliding-window (SWA) and full-attention layers with distinct head dims
//! - Proportional RoPE (`rope_freqs`) on full-attention layers + standard RoPE on SWA layers
//! - Shared KV-cache layers (`n_layer_kv_from_start`) for fast memory-efficient E2B/E4B decoding
//! - Per-head Q-norm, K-norm, unweighted V-norm, unit attention scale (`1.0`), post-attn & post-FFN RMSNorm
//! - Double-wide per-layer GeGLU FFN (`gelu_tanh`), Per-Layer Embeddings (PLE), layer output scalars
//! - Final logit soft-capping (`cap * tanh(logit / cap)`) and System-Prompt Prefix KV-Cache Reuse

use super::gguf::GgufFile;
use super::model::{
    apply_rope, axpy_f32_8, dot_f32_8, drain_valid_utf8, load_f32_vec, load_f32_vec_checked, rmsnorm, rmsnorm_inplace, sample_next_token,
    tensor_ref_checked, GenerateOut, GenerateParams, TensorRef,
};
use super::pool::MatvecPool;
use super::quant::dequantize_row;
use super::tokenizer::GgufTokenizer;
use std::sync::Arc;
use std::time::Instant;

const MAX_CONTEXT_CAP: usize = 2048;

struct Gemma4Layer {
    is_swa: bool,
    has_kv: bool,
    kv_source: usize,
    head_dim: usize,
    n_kv_heads: usize,
    ff_dim: usize,
    attn_norm: Vec<f32>,
    wq: TensorRef,
    wk: Option<TensorRef>,
    wv: Option<TensorRef>,
    wo: TensorRef,
    q_norm: Vec<f32>,
    k_norm: Option<Vec<f32>>,
    attn_post_norm: Vec<f32>,
    ffn_norm: Vec<f32>,
    w_gate: TensorRef,
    w_up: TensorRef,
    w_down: TensorRef,
    ffn_post_norm: Vec<f32>,
    ple_gate: Option<TensorRef>,
    ple_proj: Option<TensorRef>,
    ple_post_norm: Option<Vec<f32>>,
    out_scale: Option<f32>,
}

struct PleGlobals {
    dim: usize,
    token_embd: TensorRef,
    model_proj: TensorRef,
    proj_norm_scaled: Vec<f32>,
}

pub struct Gemma4Model {
    pub tokenizer: GgufTokenizer,
    embd_dim: usize,
    vocab_size: usize,
    n_layers: usize,
    n_heads: usize,
    max_seq: usize,
    sliding_window: usize,
    rms_eps: f32,
    final_softcap: f32,
    head_dim_swa: usize,
    head_dim_full: usize,
    data: Arc<Vec<u8>>,
    token_embd: TensorRef,
    output_norm: Vec<f32>,
    output_weight: TensorRef,
    ple: Option<PleGlobals>,
    layers: Vec<Gemma4Layer>,
    rope_swa_cos: Vec<f32>,
    rope_swa_sin: Vec<f32>,
    rope_full_cos: Vec<f32>,
    rope_full_sin: Vec<f32>,
    pool: MatvecPool,
}

/// Lean per-person / per-slot KV cache for Gemma 4 (shared scratch lives once on `Gemma4Scratch`).
pub struct Gemma4KvSession {
    k_cache: Vec<Vec<f32>>, // only populated for layers with `has_kv == true`
    v_cache: Vec<Vec<f32>>,
    cap: usize,
    cached_tokens: Vec<u32>,
}

/// Shared working-memory scratchpad reused across all Gemma 4 person KV slots.
pub struct Gemma4Scratch {
    x: Vec<f32>,
    xb: Vec<f32>,
    xb2: Vec<f32>,
    q: Vec<f32>,
    k: Vec<f32>,
    v: Vec<f32>,
    att: Vec<f32>,
    hb: Vec<f32>,
    hb2: Vec<f32>,
    ple_tok: Vec<f32>,
    ple_all: Vec<f32>,
    ple_tmp: Vec<f32>,
    logits: Vec<f32>,
}

impl Gemma4KvSession {
    pub fn cached_len(&self) -> usize {
        self.cached_tokens.len()
    }

    pub fn clear(&mut self) {
        self.cached_tokens.clear();
    }
}

impl Gemma4Model {
    pub fn from_gguf(gguf: GgufFile, threads: usize) -> Result<Self, String> {
        let tokenizer = GgufTokenizer::from_gguf(&gguf)?;
        let meta_u = |suffix: &str| gguf.meta_usize(&format!("gemma4.{suffix}"));
        let meta_f = |suffix: &str| gguf.meta_f32(&format!("gemma4.{suffix}"));

        let embd_dim = meta_u("embedding_length").ok_or("GGUF missing gemma4.embedding_length")?;
        let n_layers = meta_u("block_count").ok_or("GGUF missing gemma4.block_count")?;
        let n_heads = meta_u("attention.head_count").ok_or("GGUF missing gemma4.attention.head_count")?;
        let kv_heads_per_layer =
            gguf.meta_usize_per_layer("gemma4.attention.head_count_kv", n_layers).unwrap_or_else(|| vec![n_heads; n_layers]);
        let ff_per_layer =
            gguf.meta_usize_per_layer("gemma4.feed_forward_length", n_layers).ok_or("GGUF missing gemma4.feed_forward_length")?;
        let head_dim_full = meta_u("attention.key_length").unwrap_or(embd_dim / n_heads.max(1));
        let head_dim_swa = meta_u("attention.key_length_swa").unwrap_or(head_dim_full);
        let sliding_window = meta_u("attention.sliding_window").unwrap_or(512);
        let swa_pattern: Vec<bool> = gguf
            .meta_bool_array("gemma4.attention.sliding_window_pattern")
            .filter(|a| a.len() == n_layers)
            .map(|a| a.to_vec())
            .unwrap_or_else(|| (0..n_layers).map(|i| (i + 1) % 5 != 0).collect());
        let shared_kv = meta_u("attention.shared_kv_layers").unwrap_or(0).min(n_layers.saturating_sub(2));
        let n_layer_kv_from_start = n_layers.saturating_sub(shared_kv);
        let max_seq = meta_u("context_length").unwrap_or(MAX_CONTEXT_CAP).clamp(1, MAX_CONTEXT_CAP);
        let rms_eps = meta_f("attention.layer_norm_rms_epsilon").unwrap_or(1e-6);
        let rope_base_full = meta_f("rope.freq_base").unwrap_or(1_000_000.0);
        let rope_base_swa = meta_f("rope.freq_base_swa").unwrap_or(10_000.0);
        let final_softcap = meta_f("final_logit_softcapping").unwrap_or(0.0);
        let ple_dim = meta_u("embedding_length_per_layer_input").unwrap_or(0);
        if embd_dim == 0
            || n_layers == 0
            || n_heads == 0
            || head_dim_full < 2
            || !head_dim_full.is_multiple_of(2)
            || head_dim_swa < 2
            || !head_dim_swa.is_multiple_of(2)
        {
            return Err("invalid Gemma 4 GGUF geometry metadata".into());
        }

        let token_embd = tensor_ref_checked(&gguf, "token_embd.weight", Some(embd_dim), None)?;
        let vocab_size = token_embd.n_rows;
        if vocab_size == 0 {
            return Err("Gemma 4 token_embd.weight has 0 rows".into());
        }
        let output_norm = load_f32_vec_checked(&gguf, "output_norm.weight", embd_dim)?;
        let output_weight = tensor_ref_checked(&gguf, "output.weight", Some(embd_dim), Some(vocab_size)).unwrap_or(token_embd);

        let ple = if ple_dim > 0 {
            let mut norm = load_f32_vec_checked(&gguf, "per_layer_proj_norm.weight", ple_dim)?;
            let inv_sqrt2 = 1.0 / std::f32::consts::SQRT_2;
            for v in &mut norm {
                *v *= inv_sqrt2;
            }
            Some(PleGlobals {
                dim: ple_dim,
                token_embd: tensor_ref_checked(&gguf, "per_layer_token_embd.weight", Some(ple_dim * n_layers), None)?,
                model_proj: tensor_ref_checked(&gguf, "per_layer_model_proj.weight", Some(embd_dim), Some(ple_dim * n_layers))?,
                proj_norm_scaled: norm,
            })
        } else {
            None
        };

        let mut full_rope_freqs: Option<Vec<f32>> = None;
        let mut layers = Vec::with_capacity(n_layers);
        for l in 0..n_layers {
            let is_swa = swa_pattern[l];
            let has_kv = l < n_layer_kv_from_start;
            let n_kv = kv_heads_per_layer[l];
            let ff = ff_per_layer[l];
            let head_dim = if is_swa { head_dim_swa } else { head_dim_full };
            if n_kv == 0 || !n_heads.is_multiple_of(n_kv) || ff == 0 {
                return Err(format!("invalid Gemma 4 layer {l} geometry (n_kv={n_kv}, ff={ff})"));
            }
            let kv_source = if has_kv {
                l
            } else {
                // Shared layers reuse the last own-KV layer with matching attention geometry.
                (0..n_layer_kv_from_start)
                    .rev()
                    .find(|&src| swa_pattern[src] == is_swa && kv_heads_per_layer[src] == n_kv)
                    .ok_or_else(|| format!("Gemma 4 shared KV layer {l} has no compatible donor layer"))?
            };
            let q_dim = n_heads * head_dim;
            let kv_dim = n_kv * head_dim;
            if !is_swa && full_rope_freqs.is_none() {
                full_rope_freqs =
                    load_f32_vec(&gguf, &format!("blk.{l}.rope_freqs.weight")).or_else(|_| load_f32_vec(&gguf, "rope_freqs.weight")).ok();
            }
            let out_scale = load_f32_vec(&gguf, &format!("blk.{l}.layer_output_scale.weight")).ok().and_then(|v| v.first().copied());
            let (ple_gate, ple_proj, ple_post_norm) = if ple_dim > 0 {
                (
                    Some(tensor_ref_checked(&gguf, &format!("blk.{l}.inp_gate.weight"), Some(embd_dim), Some(ple_dim))?),
                    Some(tensor_ref_checked(&gguf, &format!("blk.{l}.proj.weight"), Some(ple_dim), Some(embd_dim))?),
                    Some(load_f32_vec_checked(&gguf, &format!("blk.{l}.post_norm.weight"), embd_dim)?),
                )
            } else {
                (None, None, None)
            };

            layers.push(Gemma4Layer {
                is_swa,
                has_kv,
                kv_source,
                head_dim,
                n_kv_heads: n_kv,
                ff_dim: ff,
                attn_norm: load_f32_vec_checked(&gguf, &format!("blk.{l}.attn_norm.weight"), embd_dim)?,
                wq: tensor_ref_checked(&gguf, &format!("blk.{l}.attn_q.weight"), Some(embd_dim), Some(q_dim))?,
                wk: if has_kv {
                    Some(tensor_ref_checked(&gguf, &format!("blk.{l}.attn_k.weight"), Some(embd_dim), Some(kv_dim))?)
                } else {
                    None
                },
                wv: if has_kv {
                    tensor_ref_checked(&gguf, &format!("blk.{l}.attn_v.weight"), Some(embd_dim), Some(kv_dim)).ok()
                } else {
                    None
                },
                wo: tensor_ref_checked(&gguf, &format!("blk.{l}.attn_output.weight"), Some(q_dim), Some(embd_dim))?,
                q_norm: load_f32_vec_checked(&gguf, &format!("blk.{l}.attn_q_norm.weight"), head_dim)?,
                k_norm: if has_kv { Some(load_f32_vec_checked(&gguf, &format!("blk.{l}.attn_k_norm.weight"), head_dim)?) } else { None },
                attn_post_norm: load_f32_vec_checked(&gguf, &format!("blk.{l}.post_attention_norm.weight"), embd_dim)?,
                ffn_norm: load_f32_vec_checked(&gguf, &format!("blk.{l}.ffn_norm.weight"), embd_dim)?,
                w_gate: tensor_ref_checked(&gguf, &format!("blk.{l}.ffn_gate.weight"), Some(embd_dim), Some(ff))?,
                w_up: tensor_ref_checked(&gguf, &format!("blk.{l}.ffn_up.weight"), Some(embd_dim), Some(ff))?,
                w_down: tensor_ref_checked(&gguf, &format!("blk.{l}.ffn_down.weight"), Some(ff), Some(embd_dim))?,
                ffn_post_norm: load_f32_vec_checked(&gguf, &format!("blk.{l}.post_ffw_norm.weight"), embd_dim)?,
                ple_gate,
                ple_proj,
                ple_post_norm,
                out_scale,
            });
        }

        let (rope_swa_cos, rope_swa_sin) = build_rope_tables_with_factors(max_seq, head_dim_swa, rope_base_swa, None);
        let (rope_full_cos, rope_full_sin) =
            build_rope_tables_with_factors(max_seq, head_dim_full, rope_base_full, full_rope_freqs.as_deref());

        let max_ff = ff_per_layer.iter().copied().max().unwrap_or(embd_dim);
        let max_q = n_heads * head_dim_full.max(head_dim_swa);
        let max_kv = kv_heads_per_layer.iter().copied().max().unwrap_or(n_heads) * head_dim_full.max(head_dim_swa);
        let max_ple = ple_dim * n_layers;
        let max_out = vocab_size.max(max_ff * 2).max(max_q + 2 * max_kv).max(max_ple).max(embd_dim);
        let pool = MatvecPool::new(threads.max(1), max_out);

        Ok(Self {
            tokenizer,
            embd_dim,
            vocab_size,
            n_layers,
            n_heads,
            max_seq,
            sliding_window,
            rms_eps,
            final_softcap,
            head_dim_swa,
            head_dim_full,
            data: Arc::new(gguf.bytes),
            token_embd,
            output_norm,
            output_weight,
            ple,
            layers,
            rope_swa_cos,
            rope_swa_sin,
            rope_full_cos,
            rope_full_sin,
            pool,
        })
    }

    pub fn new_session(&self) -> Gemma4KvSession {
        let initial_cap = 256.min(self.max_seq);
        let k_cache =
            self.layers.iter().map(|l| if l.has_kv { vec![0.0f32; initial_cap * l.n_kv_heads * l.head_dim] } else { Vec::new() }).collect();
        let v_cache =
            self.layers.iter().map(|l| if l.has_kv { vec![0.0f32; initial_cap * l.n_kv_heads * l.head_dim] } else { Vec::new() }).collect();
        Gemma4KvSession { k_cache, v_cache, cap: initial_cap, cached_tokens: Vec::new() }
    }

    pub fn new_scratch(&self) -> Gemma4Scratch {
        let max_hd = self.head_dim_full.max(self.head_dim_swa);
        let max_q = self.n_heads * max_hd;
        let max_kv = self.layers.iter().map(|l| l.n_kv_heads * l.head_dim).max().unwrap_or(max_hd);
        let max_ff = self.layers.iter().map(|l| l.ff_dim).max().unwrap_or(self.embd_dim);
        let ple_dim = self.ple.as_ref().map(|p| p.dim).unwrap_or(0);
        let ple_total = ple_dim * self.n_layers;
        Gemma4Scratch {
            x: vec![0.0f32; self.embd_dim],
            xb: vec![0.0f32; self.embd_dim.max(max_q)],
            xb2: vec![0.0f32; self.embd_dim.max(max_q)],
            q: vec![0.0f32; max_q],
            k: vec![0.0f32; max_kv],
            v: vec![0.0f32; max_kv],
            att: vec![0.0f32; self.max_seq],
            hb: vec![0.0f32; max_ff],
            hb2: vec![0.0f32; max_ff],
            ple_tok: vec![0.0f32; ple_total],
            ple_all: vec![0.0f32; ple_total],
            ple_tmp: vec![0.0f32; ple_dim],
            logits: vec![0.0f32; self.vocab_size],
        }
    }

    #[inline]
    fn matvec(&self, t: TensorRef, x: &[f32], out: &mut [f32]) {
        let (xq, xf) = self.pool.prepare_input(t.ty, x);
        self.pool.matvec_prepared(&self.data, t.ty, t.offset, t.row_bytes, &xq, &xf, out);
    }

    fn forward_token(&self, kv: &mut Gemma4KvSession, s: &mut Gemma4Scratch, token_id: u32, pos: usize, need_logits: bool) {
        if pos >= kv.cap {
            let next_cap = (kv.cap * 2).min(self.max_seq).max(pos + 1);
            for (l, layer) in self.layers.iter().enumerate() {
                if layer.has_kv {
                    let kv_dim = layer.n_kv_heads * layer.head_dim;
                    kv.k_cache[l].resize(next_cap * kv_dim, 0.0);
                    kv.v_cache[l].resize(next_cap * kv_dim, 0.0);
                }
            }
            kv.cap = next_cap;
        }

        // 1. Token embedding scaled by sqrt(embd_dim)
        let tid = (token_id as usize).min(self.vocab_size.saturating_sub(1));
        let emb_start = self.token_embd.offset + tid * self.token_embd.row_bytes;
        dequantize_row(self.token_embd.ty, &self.data[emb_start..emb_start + self.token_embd.row_bytes], &mut s.x);
        let emb_scale = (self.embd_dim as f32).sqrt();
        for v in &mut s.x {
            *v *= emb_scale;
        }

        // 2. Per-Layer Embeddings (PLE) for E2B / E4B
        if let Some(ple) = &self.ple {
            let tok_tid = tid.min(ple.token_embd.n_rows.saturating_sub(1));
            let p_start = ple.token_embd.offset + tok_tid * ple.token_embd.row_bytes;
            dequantize_row(ple.token_embd.ty, &self.data[p_start..p_start + ple.token_embd.row_bytes], &mut s.ple_tok);
            let tok_scale = (ple.dim as f32).sqrt() / std::f32::consts::SQRT_2;
            self.matvec(ple.model_proj, &s.x, &mut s.ple_all);
            let proj_eps = self.rms_eps * (self.embd_dim as f32);
            for l in 0..self.n_layers {
                let lo = l * ple.dim;
                let hi = lo + ple.dim;
                rmsnorm_inplace(&mut s.ple_all[lo..hi], &ple.proj_norm_scaled, proj_eps);
                for i in lo..hi {
                    s.ple_all[i] += s.ple_tok[i] * tok_scale;
                }
            }
        }

        let swa_half = self.head_dim_swa / 2;
        let full_half = self.head_dim_full / 2;
        let swa_cos = &self.rope_swa_cos[pos * swa_half..(pos + 1) * swa_half];
        let swa_sin = &self.rope_swa_sin[pos * swa_half..(pos + 1) * swa_half];
        let full_cos = &self.rope_full_cos[pos * full_half..(pos + 1) * full_half];
        let full_sin = &self.rope_full_sin[pos * full_half..(pos + 1) * full_half];

        // 3. Transformer blocks
        for (l, layer) in self.layers.iter().enumerate() {
            let hd = layer.head_dim;
            let q_dim = self.n_heads * hd;
            let kv_dim = layer.n_kv_heads * hd;
            let heads_per_kv = (self.n_heads / layer.n_kv_heads.max(1)).max(1);
            let (cos_row, sin_row) = if layer.is_swa { (swa_cos, swa_sin) } else { (full_cos, full_sin) };

            rmsnorm(&s.x, &layer.attn_norm, &mut s.xb[..self.embd_dim], self.rms_eps);
            let x_in = &s.xb[..self.embd_dim];
            if layer.has_kv {
                match (layer.wk, layer.wv) {
                    (Some(wk), Some(wv)) => {
                        let (qkv_xq, qkv_xf) = self.pool.prepare_input_multi(&[layer.wq.ty, wk.ty, wv.ty], x_in);
                        self.pool.matvec_triple(
                            &self.data,
                            layer.wq.target(),
                            wk.target(),
                            wv.target(),
                            &qkv_xq,
                            &qkv_xf,
                            &mut s.q[..q_dim],
                            &mut s.k[..kv_dim],
                            &mut s.v[..kv_dim],
                        );
                    }
                    (Some(wk), None) => {
                        let (qk_xq, qk_xf) = self.pool.prepare_input_multi(&[layer.wq.ty, wk.ty], x_in);
                        self.pool.matvec_pair(
                            &self.data,
                            layer.wq.target(),
                            wk.target(),
                            &qk_xq,
                            &qk_xf,
                            &mut s.q[..q_dim],
                            &mut s.k[..kv_dim],
                        );
                        s.v[..kv_dim].copy_from_slice(&s.k[..kv_dim]);
                    }
                    _ => {
                        self.matvec(layer.wq, x_in, &mut s.q[..q_dim]);
                    }
                }
            } else {
                self.matvec(layer.wq, x_in, &mut s.q[..q_dim]);
            }

            for h in 0..self.n_heads {
                rmsnorm_inplace(&mut s.q[h * hd..(h + 1) * hd], &layer.q_norm, self.rms_eps);
            }
            apply_rope(&mut s.q[..q_dim], self.n_heads, hd, cos_row, sin_row, true);

            if layer.has_kv {
                if let Some(kn) = &layer.k_norm {
                    for h in 0..layer.n_kv_heads {
                        rmsnorm_inplace(&mut s.k[h * hd..(h + 1) * hd], kn, self.rms_eps);
                    }
                }
                for h in 0..layer.n_kv_heads {
                    rmsnorm_unit_inplace(&mut s.v[h * hd..(h + 1) * hd], self.rms_eps);
                }
                apply_rope(&mut s.k[..kv_dim], layer.n_kv_heads, hd, cos_row, sin_row, true);

                let off = pos * kv_dim;
                kv.k_cache[l][off..off + kv_dim].copy_from_slice(&s.k[..kv_dim]);
                kv.v_cache[l][off..off + kv_dim].copy_from_slice(&s.v[..kv_dim]);
            }

            // Attention (unit scale 1.0 in Gemma 4; SWA window on local layers; 8-wide SIMD dot/axpy)
            let kv_src = layer.kv_source;
            let k_layer = &kv.k_cache[kv_src];
            let v_layer = &kv.v_cache[kv_src];
            let t_start = if layer.is_swa && self.sliding_window > 0 { pos.saturating_sub(self.sliding_window - 1) } else { 0 };
            let win_len = pos + 1 - t_start;
            let att_out = &mut s.xb[..q_dim];

            for h in 0..self.n_heads {
                let q_head = &s.q[h * hd..(h + 1) * hd];
                let kvh_off = (h / heads_per_kv) * hd;
                let scores = &mut s.att[..win_len];
                let mut max_s = f32::NEG_INFINITY;
                for (wi, score_slot) in scores.iter_mut().enumerate() {
                    let t = t_start + wi;
                    let k_head = &k_layer[t * kv_dim + kvh_off..t * kv_dim + kvh_off + hd];
                    let dot = dot_f32_8(q_head, k_head);
                    *score_slot = dot;
                    if dot > max_s {
                        max_s = dot;
                    }
                }
                let mut sum_exp = 0.0f32;
                for sc in scores.iter_mut() {
                    let e = (*sc - max_s).exp();
                    *sc = e;
                    sum_exp += e;
                }
                let inv_sum = 1.0 / sum_exp.max(1e-12);
                let dst_head = &mut att_out[h * hd..(h + 1) * hd];
                dst_head.fill(0.0);
                for (wi, &w_raw) in scores.iter().enumerate() {
                    let w = w_raw * inv_sum;
                    let t = t_start + wi;
                    let v_head = &v_layer[t * kv_dim + kvh_off..t * kv_dim + kvh_off + hd];
                    axpy_f32_8(dst_head, v_head, w);
                }
            }

            // Attention output projection + post-attention RMSNorm + residual
            self.matvec(layer.wo, &s.xb[..q_dim], &mut s.xb2[..self.embd_dim]);
            rmsnorm_inplace(&mut s.xb2[..self.embd_dim], &layer.attn_post_norm, self.rms_eps);
            for i in 0..self.embd_dim {
                s.x[i] += s.xb2[i];
            }

            // GeGLU FFN (fused Gate + Up in ONE worker-pool barrier!) + post-FFN RMSNorm
            let ff = layer.ff_dim;
            rmsnorm(&s.x, &layer.ffn_norm, &mut s.xb[..self.embd_dim], self.rms_eps);
            let ffn_in = &s.xb[..self.embd_dim];
            let (ffn_xq, ffn_xf) = self.pool.prepare_input_multi(&[layer.w_gate.ty, layer.w_up.ty], ffn_in);
            self.pool.matvec_pair(
                &self.data,
                layer.w_gate.target(),
                layer.w_up.target(),
                &ffn_xq,
                &ffn_xf,
                &mut s.hb[..ff],
                &mut s.hb2[..ff],
            );
            for i in 0..ff {
                s.hb[i] = gelu_tanh(s.hb[i]) * s.hb2[i];
            }
            self.matvec(layer.w_down, &s.hb[..ff], &mut s.xb2[..self.embd_dim]);
            rmsnorm_inplace(&mut s.xb2[..self.embd_dim], &layer.ffn_post_norm, self.rms_eps);
            for i in 0..self.embd_dim {
                s.x[i] += s.xb2[i];
            }

            // Per-Layer Embedding gated residual
            if let (Some(ple), Some(p_gate), Some(p_proj), Some(p_norm)) =
                (&self.ple, layer.ple_gate, layer.ple_proj, layer.ple_post_norm.as_deref())
            {
                let pdim = ple.dim;
                self.matvec(p_gate, &s.x, &mut s.ple_tmp[..pdim]);
                let lo = l * pdim;
                for i in 0..pdim {
                    s.ple_tmp[i] = gelu_tanh(s.ple_tmp[i]) * s.ple_all[lo + i];
                }
                self.matvec(p_proj, &s.ple_tmp[..pdim], &mut s.xb2[..self.embd_dim]);
                rmsnorm_inplace(&mut s.xb2[..self.embd_dim], p_norm, self.rms_eps);
                for i in 0..self.embd_dim {
                    s.x[i] += s.xb2[i];
                }
            }

            // Optional per-layer scalar
            if let Some(scale) = layer.out_scale {
                for v in &mut s.x {
                    *v *= scale;
                }
            }
        }

        if need_logits {
            rmsnorm(&s.x, &self.output_norm, &mut s.xb[..self.embd_dim], self.rms_eps);
            self.matvec(self.output_weight, &s.xb[..self.embd_dim], &mut s.logits);
            if self.final_softcap > 0.0 {
                let cap = self.final_softcap;
                let inv_cap = 1.0 / cap;
                for v in &mut s.logits {
                    *v = cap * (*v * inv_cap).tanh();
                }
            }
        }
    }

    pub fn generate<F>(
        &self,
        session: &mut Gemma4KvSession,
        scratch: &mut Gemma4Scratch,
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
        let max_prompt = self.max_seq.saturating_sub(8).max(1);
        let tokens = if prompt_tokens.len() > max_prompt { &prompt_tokens[prompt_tokens.len() - max_prompt..] } else { prompt_tokens };

        let common =
            tokens.iter().zip(session.cached_tokens.iter()).take_while(|(a, b)| a == b).count().min(tokens.len().saturating_sub(1));

        for (pos, &tok) in tokens.iter().enumerate().skip(common) {
            self.forward_token(session, scratch, tok, pos, pos + 1 == tokens.len());
        }
        session.cached_tokens.clear();
        session.cached_tokens.extend_from_slice(tokens);

        let max_gen = params.max_tokens.min(self.max_seq.saturating_sub(tokens.len())).max(1);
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
            utf8_pending.extend_from_slice(&self.tokenizer.decode_token_bytes(next_id));
            if let Some(valid_str) = drain_valid_utf8(&mut utf8_pending) {
                if !valid_str.is_empty() {
                    full_text.push_str(&valid_str);
                    if !on_delta(&valid_str) {
                        break;
                    }
                }
            }
            let pos = tokens.len() + step;
            if pos + 1 >= self.max_seq || step + 1 >= max_gen {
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

#[inline]
fn rmsnorm_unit_inplace(x: &mut [f32], eps: f32) {
    let mut ss = 0.0f32;
    for &v in x.iter() {
        ss += v * v;
    }
    let scale = 1.0 / (ss / x.len() as f32 + eps).sqrt();
    for v in x.iter_mut() {
        *v *= scale;
    }
}

/// PyTorch `gelu_pytorch_tanh`: `0.5 * x * (1 + tanh(sqrt(2/pi) * (x + 0.044715 * x^3)))`.
#[inline]
fn gelu_tanh(x: f32) -> f32 {
    const SQRT_2_OVER_PI: f32 = 0.797_884_6;
    0.5 * x * (1.0 + (SQRT_2_OVER_PI * (x + 0.044_715 * x * x * x)).tanh())
}

fn build_rope_tables_with_factors(max_seq: usize, head_dim: usize, freq_base: f32, freq_factors: Option<&[f32]>) -> (Vec<f32>, Vec<f32>) {
    let half = head_dim / 2;
    let mut cos = vec![0.0f32; max_seq * half];
    let mut sin = vec![0.0f32; max_seq * half];
    let inv_freq: Vec<f32> = (0..half)
        .map(|i| {
            let base = 1.0 / freq_base.powf((2 * i) as f32 / head_dim as f32);
            match freq_factors.and_then(|f| f.get(i).copied()) {
                Some(ff) if ff.is_finite() && ff > 0.0 => base / ff,
                Some(_) => 0.0,
                None => base,
            }
        })
        .collect();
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::types::ChatMessage;

    fn write_u32(buf: &mut Vec<u8>, v: u32) {
        buf.extend_from_slice(&v.to_le_bytes());
    }
    fn write_u64(buf: &mut Vec<u8>, v: u64) {
        buf.extend_from_slice(&v.to_le_bytes());
    }
    fn write_f32(buf: &mut Vec<u8>, v: f32) {
        buf.extend_from_slice(&v.to_le_bytes());
    }
    fn write_str(buf: &mut Vec<u8>, s: &str) {
        write_u64(buf, s.len() as u64);
        buf.extend_from_slice(s.as_bytes());
    }

    fn build_tiny_gemma4_gguf() -> Vec<u8> {
        let vocab = [
            "<pad>",
            "<eos>",
            "<bos>",
            "<unk>",
            "<|turn>",
            "<turn|>",
            "<|think|>",
            "\n",
            "system",
            "user",
            "model",
            "\u{2581}Hi",
            "\u{2581}ok",
        ];
        let embd = 8usize;
        let ple_dim = 4usize;
        let n_layers = 4usize; // 0: SWA own, 1: full own, 2: SWA shared (->0), 3: full shared (->1)
        let n_heads = 2usize;
        let n_kv = 1usize;
        let hd_swa = 4usize;
        let hd_full = 8usize;
        let ff_lens = [8u32, 8, 16, 16]; // double-wide MLP on shared layers just like E2B!
        let swa_pat = [true, false, true, false];

        let mut tensor_specs: Vec<(String, Vec<usize>, Vec<f32>)> = Vec::new();
        let ones = |n: usize| vec![1.0f32; n];
        let small = |n: usize, seed: f32| (0..n).map(|i| ((i as f32 * 0.13 + seed).sin()) * 0.05).collect::<Vec<f32>>();

        tensor_specs.push(("token_embd.weight".into(), vec![embd, vocab.len()], small(embd * vocab.len(), 0.1)));
        tensor_specs.push(("output_norm.weight".into(), vec![embd], ones(embd)));
        tensor_specs.push((
            "per_layer_token_embd.weight".into(),
            vec![ple_dim * n_layers, vocab.len()],
            small(ple_dim * n_layers * vocab.len(), 0.2),
        ));
        tensor_specs.push(("per_layer_model_proj.weight".into(), vec![embd, ple_dim * n_layers], small(embd * ple_dim * n_layers, 0.3)));
        tensor_specs.push(("per_layer_proj_norm.weight".into(), vec![ple_dim], ones(ple_dim)));

        for l in 0..n_layers {
            let is_swa = swa_pat[l];
            let has_kv = l < 2;
            let hd = if is_swa { hd_swa } else { hd_full };
            let ff = ff_lens[l] as usize;
            let s = (l + 1) as f32;
            tensor_specs.push((format!("blk.{l}.attn_norm.weight"), vec![embd], ones(embd)));
            tensor_specs.push((format!("blk.{l}.attn_q.weight"), vec![embd, n_heads * hd], small(embd * n_heads * hd, s)));
            if has_kv {
                tensor_specs.push((format!("blk.{l}.attn_k.weight"), vec![embd, n_kv * hd], small(embd * n_kv * hd, s + 0.1)));
                tensor_specs.push((format!("blk.{l}.attn_v.weight"), vec![embd, n_kv * hd], small(embd * n_kv * hd, s + 0.2)));
                tensor_specs.push((format!("blk.{l}.attn_k_norm.weight"), vec![hd], ones(hd)));
            }
            if !is_swa {
                let freqs: Vec<f32> = (0..hd / 2).map(|i| if i < hd / 8 { 1.0 } else { 1e30 }).collect();
                tensor_specs.push((format!("blk.{l}.rope_freqs.weight"), vec![hd / 2], freqs));
            }
            tensor_specs.push((format!("blk.{l}.attn_q_norm.weight"), vec![hd], ones(hd)));
            tensor_specs.push((format!("blk.{l}.attn_output.weight"), vec![n_heads * hd, embd], small(n_heads * hd * embd, s + 0.3)));
            tensor_specs.push((format!("blk.{l}.post_attention_norm.weight"), vec![embd], ones(embd)));
            tensor_specs.push((format!("blk.{l}.ffn_norm.weight"), vec![embd], ones(embd)));
            tensor_specs.push((format!("blk.{l}.ffn_gate.weight"), vec![embd, ff], small(embd * ff, s + 0.4)));
            tensor_specs.push((format!("blk.{l}.ffn_up.weight"), vec![embd, ff], small(embd * ff, s + 0.5)));
            tensor_specs.push((format!("blk.{l}.ffn_down.weight"), vec![ff, embd], small(ff * embd, s + 0.6)));
            tensor_specs.push((format!("blk.{l}.post_ffw_norm.weight"), vec![embd], ones(embd)));
            tensor_specs.push((format!("blk.{l}.inp_gate.weight"), vec![embd, ple_dim], small(embd * ple_dim, s + 0.7)));
            tensor_specs.push((format!("blk.{l}.proj.weight"), vec![ple_dim, embd], small(ple_dim * embd, s + 0.8)));
            tensor_specs.push((format!("blk.{l}.post_norm.weight"), vec![embd], ones(embd)));
            tensor_specs.push((format!("blk.{l}.layer_output_scale.weight"), vec![1], vec![0.95]));
        }

        let mut buf = Vec::new();
        buf.extend_from_slice(b"GGUF");
        write_u32(&mut buf, 3);
        write_u64(&mut buf, tensor_specs.len() as u64);
        write_u64(&mut buf, 20); // kv_count

        let kv_str = |b: &mut Vec<u8>, k: &str, v: &str| {
            write_str(b, k);
            write_u32(b, 8);
            write_str(b, v);
        };
        let kv_u32 = |b: &mut Vec<u8>, k: &str, v: u32| {
            write_str(b, k);
            write_u32(b, 4);
            write_u32(b, v);
        };
        let kv_f32 = |b: &mut Vec<u8>, k: &str, v: f32| {
            write_str(b, k);
            write_u32(b, 6);
            write_f32(b, v);
        };

        kv_str(&mut buf, "general.architecture", "gemma4");
        kv_u32(&mut buf, "gemma4.embedding_length", embd as u32);
        kv_u32(&mut buf, "gemma4.block_count", n_layers as u32);
        kv_u32(&mut buf, "gemma4.attention.head_count", n_heads as u32);
        kv_u32(&mut buf, "gemma4.attention.head_count_kv", n_kv as u32);
        kv_u32(&mut buf, "gemma4.attention.key_length", hd_full as u32);
        kv_u32(&mut buf, "gemma4.attention.key_length_swa", hd_swa as u32);
        kv_u32(&mut buf, "gemma4.attention.sliding_window", 4);
        kv_u32(&mut buf, "gemma4.attention.shared_kv_layers", 2);
        kv_u32(&mut buf, "gemma4.embedding_length_per_layer_input", ple_dim as u32);
        kv_u32(&mut buf, "gemma4.context_length", 64);
        kv_f32(&mut buf, "gemma4.attention.layer_norm_rms_epsilon", 1e-6);
        kv_f32(&mut buf, "gemma4.rope.freq_base", 1_000_000.0);
        kv_f32(&mut buf, "gemma4.rope.freq_base_swa", 10_000.0);
        kv_f32(&mut buf, "gemma4.final_logit_softcapping", 30.0);
        kv_str(&mut buf, "tokenizer.ggml.model", "gemma4");
        kv_u32(&mut buf, "tokenizer.ggml.bos_token_id", 2);
        kv_u32(&mut buf, "tokenizer.ggml.eos_token_id", 5);

        write_str(&mut buf, "gemma4.attention.sliding_window_pattern");
        write_u32(&mut buf, 9);
        write_u32(&mut buf, 7);
        write_u64(&mut buf, swa_pat.len() as u64);
        for &b in &swa_pat {
            buf.push(u8::from(b));
        }

        write_str(&mut buf, "gemma4.feed_forward_length");
        write_u32(&mut buf, 9);
        write_u32(&mut buf, 4);
        write_u64(&mut buf, ff_lens.len() as u64);
        for &f in &ff_lens {
            write_u32(&mut buf, f);
        }

        // Wait: add tokenizer.ggml.tokens as KV #21 (update kv_count!)
        // Patch kv_count at offset 16..24 to 21
        let kv_total = 21u64;
        buf[16..24].copy_from_slice(&kv_total.to_le_bytes());
        write_str(&mut buf, "tokenizer.ggml.tokens");
        write_u32(&mut buf, 9);
        write_u32(&mut buf, 8);
        write_u64(&mut buf, vocab.len() as u64);
        for tok in vocab {
            write_str(&mut buf, tok);
        }

        let mut offset = 0usize;
        for (name, dims, vals) in &tensor_specs {
            write_str(&mut buf, name);
            write_u32(&mut buf, dims.len() as u32);
            for &d in dims {
                write_u64(&mut buf, d as u64);
            }
            write_u32(&mut buf, 0); // F32
            write_u64(&mut buf, offset as u64);
            offset += vals.len() * 4;
        }
        while !buf.len().is_multiple_of(32) {
            buf.push(0);
        }
        for (_, _, vals) in &tensor_specs {
            for &v in vals {
                write_f32(&mut buf, v);
            }
        }
        buf
    }

    #[test]
    fn gemma4_synthetic_e2b_architecture_runs_with_kv_sharing_ple_and_prefix_cache() {
        let bytes = build_tiny_gemma4_gguf();
        let gguf = GgufFile::from_bytes(bytes).expect("parse synthetic gemma4 gguf");
        let model = Gemma4Model::from_gguf(gguf, 2).expect("load Gemma4Model");
        assert!(model.tokenizer.is_gemma4);
        assert!(model.tokenizer.spm_bpe);

        let prompt = model.tokenizer.format_chatml(&[ChatMessage::new("system", "ok"), ChatMessage::new("user", "Hi")], false);
        assert!(prompt.starts_with("<bos><|turn>system\n"));
        assert!(prompt.ends_with("<|turn>model\n"));
        assert!(!prompt.contains("<|think|>"));

        let ids = model.tokenizer.encode(&prompt);
        assert!(ids.len() >= 5);
        let mut sess = model.new_session();
        let mut scratch = model.new_scratch();
        let params = GenerateParams { max_tokens: 4, temperature: 0.0, top_k: 4, top_p: 0.9, repeat_penalty: 1.0 };
        let out1 = model.generate(&mut sess, &mut scratch, &ids, &params, |_| true).expect("first gemma4 run");
        assert_eq!(out1.cached_prefix_tokens, 0);
        // Second call with same prompt reuses KV prefix cache across own + shared KV layers!
        let out2 = model.generate(&mut sess, &mut scratch, &ids, &params, |_| true).expect("second gemma4 run");
        assert!(out2.cached_prefix_tokens > 0);
    }
}
