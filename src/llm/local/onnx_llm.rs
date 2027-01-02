//! ONNX Runtime GPU / NPU / Hybrid / CPU Local LLM inference backend (`ort`).
//!
//! Uses Klar's existing hardware Execution Provider router (`src/voice/accel.rs`):
//! - `Gpu`: CUDA / ROCm / WebGPU / DirectML / CoreML
//! - `Npu`: VitisAI (AMD XDNA) / OpenVINO (Intel NPU) / QNN / CoreML ANE
//! - `Hybrid`: Parallel Prompt Prefill on GPU/NPU (`SessionRole::Encoder`) + Low-Latency Token Decode on NPU/CPU (`SessionRole::Decoder`)
//! - `Cpu`: OneDNN / Multi-Core CPU

#[cfg(feature = "voice-onnx")]
use crate::llm::local::model::{GenerateOut, GenerateParams};
#[cfg(feature = "voice-onnx")]
use crate::llm::local::tokenizer::GgufTokenizer;
#[cfg(feature = "voice-onnx")]
use crate::llm::types::ChatMessage;
#[cfg(feature = "voice-onnx")]
use crate::voice::accel::{available_runtime_providers, build_ort_session_builder, SessionRole, SttAccelerator};
#[cfg(feature = "voice-onnx")]
use crate::voice::vad::shared_ort_env;
#[cfg(feature = "voice-onnx")]
use ort::session::Session;
#[cfg(feature = "voice-onnx")]
use ort::value::Tensor;
#[cfg(feature = "voice-onnx")]
use std::collections::HashMap;
#[cfg(feature = "voice-onnx")]
use std::fs;
#[cfg(feature = "voice-onnx")]
use std::path::Path;
#[cfg(feature = "voice-onnx")]
use std::time::Instant;

#[cfg(feature = "voice-onnx")]
pub struct OnnxLlmSession {
    prefill: Session,
    /// In `Hybrid` mode, decode runs on a dedicated low-latency session (`SessionRole::Decoder`: NPU or low-thread CPU)
    /// while `prefill` executes the full prompt in parallel on GPU/NPU (`SessionRole::Encoder`).
    decode: Option<Session>,
    tokenizer: HfBpeTokenizer,
    cfg_kv_heads: usize,
    cfg_head_dim: usize,
    pub accel: SttAccelerator,
    pub active_provider: String,
    pub is_qwen3: bool,
}

#[cfg(feature = "voice-onnx")]
impl OnnxLlmSession {
    pub fn load(dir: &Path, accel: SttAccelerator, threads: usize, strict: bool) -> Result<Self, String> {
        let model_path = dir.join("model_q4.onnx");
        if !model_path.is_file() {
            return Err(format!("ONNX LLM model missing: {}", model_path.display()));
        }
        let runtime_eps = available_runtime_providers();
        let has_gpu = runtime_eps.iter().any(|p| matches!(p.as_str(), "cuda" | "rocm" | "webgpu" | "directml" | "coreml"));
        let has_npu = runtime_eps.iter().any(|p| matches!(p.as_str(), "vitis" | "openvino" | "qnn" | "coreml"));
        if strict {
            match accel {
                SttAccelerator::Gpu if !has_gpu => {
                    return Err("No dynamic GPU Execution Provider available in ONNX Runtime".into());
                }
                SttAccelerator::Npu if !has_npu => {
                    return Err("No NPU Execution Provider (VitisAI/OpenVINO/QNN/CoreML) available in ONNX Runtime".into());
                }
                SttAccelerator::Hybrid if !has_gpu && !has_npu => {
                    return Err("Hybrid mode requires a GPU or NPU Execution Provider alongside CPU".into());
                }
                _ => {}
            }
        }

        let cfg_path = dir.join("config.json");
        let cfg_json: Option<serde_json::Value> = fs::read_to_string(&cfg_path).ok().and_then(|s| serde_json::from_str(&s).ok());
        let cfg_kv_heads = cfg_json
            .as_ref()
            .and_then(|v| v.get("num_key_value_heads").or_else(|| v.get("num_attention_heads")).and_then(|x| x.as_u64()))
            .map(|x| x as usize)
            .filter(|&x| x > 0)
            .unwrap_or(8);
        let cfg_head_dim = cfg_json
            .as_ref()
            .and_then(|v| {
                v.get("head_dim").and_then(|x| x.as_u64()).or_else(|| {
                    let h = v.get("hidden_size").and_then(|x| x.as_u64())?;
                    let nh = v.get("num_attention_heads").and_then(|x| x.as_u64()).filter(|&x| x > 0)?;
                    Some(h / nh)
                })
            })
            .map(|x| x as usize)
            .filter(|&x| x > 0)
            .unwrap_or(128);

        let tokenizer = HfBpeTokenizer::load(&dir.join("tokenizer.json"), &cfg_path)?;
        let env = shared_ort_env()?;
        let prefill_role = SessionRole::Encoder;
        let prefill = build_ort_session_builder(env, accel, threads, prefill_role)?
            .commit_from_file(&model_path)
            .map_err(|e| format!("load ONNX LLM prefill session: {e}"))?;

        let decode = if accel == SttAccelerator::Hybrid && (has_gpu || has_npu) {
            let dec = build_ort_session_builder(env, SttAccelerator::Hybrid, threads, SessionRole::Decoder)?
                .commit_from_file(&model_path)
                .map_err(|e| format!("load ONNX LLM hybrid decode session: {e}"))?;
            Some(dec)
        } else {
            None
        };

        let hw = crate::voice::accel::detect_hardware(accel);
        let is_qwen3 = dir.to_string_lossy().to_ascii_lowercase().contains("qwen3") || tokenizer.has_think_tokens;

        Ok(Self { prefill, decode, tokenizer, cfg_kv_heads, cfg_head_dim, accel, active_provider: hw.active_provider, is_qwen3 })
    }

    pub fn generate<F>(
        &mut self,
        messages: &[ChatMessage],
        enable_thinking: bool,
        params: &GenerateParams,
        mut on_delta: F,
    ) -> Result<GenerateOut, String>
    where
        F: FnMut(&str) -> bool,
    {
        let started = Instant::now();
        let prompt = format_chatml(messages, self.is_qwen3, enable_thinking);
        let prompt_ids: Vec<i64> = self.tokenizer.encode(&prompt).into_iter().map(i64::from).collect();
        if prompt_ids.is_empty() {
            return Err("empty ONNX LLM prompt".into());
        }
        let prompt_len = prompt_ids.len();

        let input_names: Vec<String> = self.prefill.inputs().iter().map(|i| i.name().to_string()).collect();
        let output_names: Vec<String> = self.prefill.outputs().iter().map(|o| o.name().to_string()).collect();
        let has_attn_mask = input_names.iter().any(|n| n == "attention_mask");
        let has_pos_ids = input_names.iter().any(|n| n == "position_ids");

        let fallback_kv_heads = self.cfg_kv_heads;
        let fallback_head_dim = self.cfg_head_dim;
        let mut past_kv: Vec<(String, Vec<usize>, Vec<f32>)> = self
            .prefill
            .inputs()
            .iter()
            .filter(|i| i.name().starts_with("past_key_values."))
            .map(|i| {
                let mut shape = i
                    .dtype()
                    .tensor_shape()
                    .map(|s| s.iter().map(|&d| if d > 0 { d as usize } else { 0 }).collect::<Vec<usize>>())
                    .unwrap_or_else(|| vec![1, fallback_kv_heads, 0, fallback_head_dim]);
                if !shape.is_empty() && shape[0] == 0 {
                    shape[0] = 1;
                }
                if shape.len() >= 2 && shape[1] == 0 {
                    shape[1] = fallback_kv_heads;
                }
                if shape.len() >= 3 {
                    shape[2] = 0;
                }
                if shape.len() >= 4 && shape[3] == 0 {
                    shape[3] = fallback_head_dim;
                }
                (i.name().to_string(), shape, Vec::new())
            })
            .collect();

        let use_kv = !past_kv.is_empty() && output_names.iter().any(|n| n.starts_with("present."));
        let mut cur_ids = prompt_ids;
        let mut total_len = 0usize;
        let mut generated: Vec<u32> = Vec::with_capacity(params.max_tokens);
        let mut utf8_pending: Vec<u8> = Vec::new();
        let mut full_text = String::new();
        let mut ttft_ms = 0u64;

        for step in 0..params.max_tokens.clamp(1, 512) {
            let seq_len = cur_ids.len();
            let pos_vec: Vec<i64> = (total_len..total_len + seq_len).map(|i| i as i64).collect();
            total_len += seq_len;

            let mut inputs: Vec<(String, ort::value::DynValue)> = Vec::with_capacity(past_kv.len() + 4);
            let ids_t = Tensor::from_array(([1usize, seq_len], cur_ids.clone())).map_err(|e| format!("onnx llm ids: {e}"))?;
            inputs.push(("input_ids".to_string(), ids_t.into_dyn()));
            if has_attn_mask {
                let am_t =
                    Tensor::from_array(([1usize, total_len], vec![1i64; total_len])).map_err(|e| format!("onnx llm attn_mask: {e}"))?;
                inputs.push(("attention_mask".to_string(), am_t.into_dyn()));
            }
            if has_pos_ids {
                let pos_t = Tensor::from_array(([1usize, seq_len], pos_vec)).map_err(|e| format!("onnx llm pos_ids: {e}"))?;
                inputs.push(("position_ids".to_string(), pos_t.into_dyn()));
            }
            for (name, shape, data) in &past_kv {
                let kv_t = Tensor::from_array((shape.as_slice(), data.clone())).map_err(|e| format!("onnx llm past {name}: {e}"))?;
                inputs.push((name.clone(), kv_t.into_dyn()));
            }

            // Hybrid mode: step 0 (full prompt prefill) uses GPU/NPU session; step >= 1 uses Decode session!
            let sess = if step > 0 { self.decode.as_mut().unwrap_or(&mut self.prefill) } else { &mut self.prefill };
            let out = sess.run(inputs).map_err(|e| format!("onnx llm run step {step}: {e}"))?;

            let (l_shape, logits) = out[0].try_extract_tensor::<f32>().map_err(|e| format!("onnx llm logits: {e}"))?;
            let vocab = *l_shape.last().unwrap_or(&0) as usize;
            if vocab == 0 || logits.len() < vocab {
                break;
            }
            let last_logits = &logits[logits.len() - vocab..];
            let next_id = pick_next_token(last_logits, &generated, params.repeat_penalty);
            if step == 0 {
                ttft_ms = started.elapsed().as_millis() as u64;
            }
            if self.tokenizer.is_stop(next_id) {
                break;
            }
            generated.push(next_id);
            utf8_pending.extend_from_slice(&self.tokenizer.decode_token_bytes(next_id));
            if let Some(chunk) = drain_utf8(&mut utf8_pending) {
                if !chunk.is_empty() {
                    full_text.push_str(&chunk);
                    if !on_delta(&chunk) {
                        break;
                    }
                }
            }

            if use_kv {
                for (out_idx, out_name) in output_names.iter().enumerate().skip(1) {
                    if let Some(rest) = out_name.strip_prefix("present.") {
                        let target = format!("past_key_values.{rest}");
                        if let Some(slot) = past_kv.iter_mut().find(|(n, _, _)| n == &target) {
                            let (s, d) =
                                out[out_idx].try_extract_tensor::<f32>().map_err(|e| format!("onnx llm extract KV '{out_name}': {e}"))?;
                            slot.1 = s.iter().map(|&x| x as usize).collect();
                            slot.2 = d.to_vec();
                        }
                    }
                }
                cur_ids = vec![i64::from(next_id)];
            } else {
                cur_ids.push(i64::from(next_id));
                total_len = 0;
            }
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
        let tok_per_s = if generated.len() > 1 {
            ((generated.len() - 1) as f32) * 1000.0 / (decode_ms as f32)
        } else {
            (generated.len() as f32) * 1000.0 / (total_ms.max(1) as f32)
        };

        Ok(GenerateOut {
            text: full_text,
            prompt_tokens: prompt_len,
            cached_prefix_tokens: 0,
            completion_tokens: generated.len(),
            ttft_ms,
            total_ms,
            tok_per_s,
        })
    }
}

#[cfg(feature = "voice-onnx")]
fn format_chatml(messages: &[ChatMessage], is_qwen3: bool, enable_thinking: bool) -> String {
    let mut out = String::with_capacity(512);
    for msg in messages {
        out.push_str("<|im_start|>");
        out.push_str(&msg.role);
        out.push('\n');
        out.push_str(&msg.content);
        out.push_str("<|im_end|>\n");
    }
    out.push_str("<|im_start|>assistant\n");
    if is_qwen3 && !enable_thinking {
        out.push_str("<think>\n\n</think>\n\n");
    }
    out
}

#[cfg(feature = "voice-onnx")]
fn pick_next_token(logits: &[f32], recent: &[u32], repeat_penalty: f32) -> u32 {
    let window = &recent[recent.len().saturating_sub(48)..];
    let mut best_i = 0usize;
    let mut best_v = f32::NEG_INFINITY;
    for (i, &raw) in logits.iter().enumerate() {
        let mut v = raw;
        if repeat_penalty > 1.001 && window.contains(&(i as u32)) {
            v = if v > 0.0 { v / repeat_penalty } else { v * repeat_penalty };
        }
        if v > best_v {
            best_v = v;
            best_i = i;
        }
    }
    best_i as u32
}

#[cfg(feature = "voice-onnx")]
fn drain_utf8(pending: &mut Vec<u8>) -> Option<String> {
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
            let valid = err.valid_up_to();
            if valid > 0 {
                let out = String::from_utf8_lossy(&pending[..valid]).into_owned();
                pending.drain(..valid);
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

/// Loads HuggingFace `tokenizer.json` into our byte-level BPE `GgufTokenizer`-compatible engine.
#[cfg(feature = "voice-onnx")]
struct HfBpeTokenizer {
    inner: GgufTokenizer,
    has_think_tokens: bool,
}

#[cfg(feature = "voice-onnx")]
impl HfBpeTokenizer {
    fn load(tok_path: &Path, cfg_path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(tok_path).map_err(|e| format!("read {}: {e}", tok_path.display()))?;
        let val: serde_json::Value = serde_json::from_str(&raw).map_err(|e| format!("parse tokenizer.json: {e}"))?;

        let mut id_to_tok: HashMap<usize, String> = HashMap::new();
        let mut max_id = 0usize;
        if let Some(obj) = val.pointer("/model/vocab").and_then(|v| v.as_object()) {
            for (k, v) in obj {
                if let Some(id) = v.as_u64() {
                    let idx = id as usize;
                    max_id = max_id.max(idx);
                    id_to_tok.insert(idx, k.clone());
                }
            }
        }
        let mut special_ids = Vec::new();
        if let Some(added) = val.get("added_tokens").and_then(|v| v.as_array()) {
            for item in added {
                if let (Some(id), Some(content)) = (item.get("id").and_then(|v| v.as_u64()), item.get("content").and_then(|v| v.as_str())) {
                    let idx = id as usize;
                    max_id = max_id.max(idx);
                    id_to_tok.insert(idx, content.to_string());
                    if item.get("special").and_then(|v| v.as_bool()).unwrap_or(false) {
                        special_ids.push(idx);
                    }
                }
            }
        }

        let mut vocab = vec![String::new(); max_id + 1];
        for (id, tok) in id_to_tok {
            vocab[id] = tok;
        }
        let mut token_types = vec![1i32; vocab.len()];
        for idx in special_ids {
            if let Some(slot) = token_types.get_mut(idx) {
                *slot = 3;
            }
        }

        let mut merges = Vec::new();
        if let Some(arr) = val.pointer("/model/merges").and_then(|v| v.as_array()) {
            merges.reserve(arr.len());
            for item in arr {
                if let Some(s) = item.as_str() {
                    merges.push(s.to_string());
                } else if let Some(pair) = item.as_array() {
                    if let (Some(a), Some(b)) = (pair.first().and_then(|v| v.as_str()), pair.get(1).and_then(|v| v.as_str())) {
                        merges.push(format!("{a} {b}"));
                    }
                }
            }
        }

        let mut eos_id: Option<usize> = None;
        if let Ok(cfg_raw) = fs::read_to_string(cfg_path) {
            if let Ok(cfg_val) = serde_json::from_str::<serde_json::Value>(&cfg_raw) {
                eos_id = cfg_val
                    .get("eos_token_id")
                    .and_then(|v| v.as_u64().or_else(|| v.as_array().and_then(|a| a.first()).and_then(|x| x.as_u64())))
                    .map(|v| v as usize);
            }
        }

        let inner = GgufTokenizer::from_parts(vocab, token_types, merges, eos_id, false);
        let has_think_tokens = inner.has_think_tokens;
        Ok(Self { inner, has_think_tokens })
    }

    fn encode(&self, text: &str) -> Vec<u32> {
        self.inner.encode(text)
    }

    fn decode_token_bytes(&self, id: u32) -> Vec<u8> {
        self.inner.decode_token_bytes(id)
    }

    fn is_stop(&self, id: u32) -> bool {
        self.inner.is_stop(id)
    }
}
