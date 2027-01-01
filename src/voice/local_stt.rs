//! Pure-Rust local ONNX Speech-to-Text engine (Whisper, NVIDIA Parakeet TDT v3, Cohere Transcribe).

use crate::voice::accel::SttAccelerator;
use crate::voice::models::find_spec;
use std::path::PathBuf;

#[cfg(feature = "voice-onnx")]
use parking_lot::{Mutex, RwLock};
#[cfg(feature = "voice-onnx")]
use std::collections::HashMap;
#[cfg(feature = "voice-onnx")]
use std::sync::Arc;

#[cfg(feature = "voice-onnx")]
use crate::voice::accel::{available_runtime_providers, build_ort_session_builder, SessionRole};
#[cfg(feature = "voice-onnx")]
use crate::voice::mel::{decode_sentencepiece_ids, load_vocab_txt, nemo_log_mel_128, whisper_log_mel, HfTokenizer};
#[cfg(feature = "voice-onnx")]
use crate::voice::vad::shared_ort_env;
#[cfg(feature = "voice-onnx")]
use ort::session::Session;
#[cfg(feature = "voice-onnx")]
use ort::value::Tensor;
#[cfg(feature = "voice-onnx")]
use std::path::Path;
#[cfg(feature = "voice-onnx")]
use tracing::{info, warn};

#[cfg(feature = "voice-onnx")]
enum LoadedSttModel {
    Whisper(Box<WhisperSession>),
    ParakeetTdt(Box<ParakeetTdtSession>),
    CohereAsr(Box<CohereAsrSession>),
}

pub struct LocalSttEngine {
    models_dir: PathBuf,
    #[allow(dead_code)]
    threads: usize,
    /// Per-(model, accelerator) concurrent ONNX session cache: different models execute in parallel
    /// without evicting each other, and Mel extraction runs lock-free before acquiring the session mutex.
    #[cfg(feature = "voice-onnx")]
    cache: RwLock<HashMap<(String, SttAccelerator), Arc<Mutex<LoadedSttModel>>>>,
}

impl LocalSttEngine {
    pub fn new(models_dir: PathBuf, threads: usize) -> Self {
        Self {
            models_dir,
            threads: threads.max(1),
            #[cfg(feature = "voice-onnx")]
            cache: RwLock::new(HashMap::new()),
        }
    }

    pub fn clear_cache(&self) {
        #[cfg(feature = "voice-onnx")]
        {
            self.cache.write().clear();
        }
    }

    pub fn is_model_installed(&self, model_key: &str) -> bool {
        let Some(spec) = find_spec(model_key) else {
            return false;
        };
        if spec.role != "stt" || spec.bundle_files.is_empty() {
            return false;
        }
        let dir = self.models_dir.join(spec.key);
        spec.bundle_files.iter().all(|bf| dir.join(bf.local_name).is_file())
    }

    pub fn prewarm(&self, model_key: &str, accel: SttAccelerator) -> Result<(), String> {
        let silent = vec![0.0_f32; 8_000];
        let _ = self.transcribe_with_prompt(model_key, accel, &silent, "de", None)?;
        Ok(())
    }

    pub fn transcribe(&self, model_key: &str, accel: SttAccelerator, audio: &[f32], language: &str) -> Result<String, String> {
        self.transcribe_inner(model_key, accel, audio, language, None, true)
    }

    /// Benchmark-mode transcription with no silent CPU fallback so GPU/NPU/Hybrid issues surface honestly.
    pub fn transcribe_strict(&self, model_key: &str, accel: SttAccelerator, audio: &[f32], language: &str) -> Result<String, String> {
        self.transcribe_inner(model_key, accel, audio, language, None, false)
    }

    pub fn transcribe_with_prompt(
        &self,
        model_key: &str,
        accel: SttAccelerator,
        audio: &[f32],
        language: &str,
        prompt: Option<&str>,
    ) -> Result<String, String> {
        self.transcribe_inner(model_key, accel, audio, language, prompt, true)
    }

    fn transcribe_inner(
        &self,
        model_key: &str,
        accel: SttAccelerator,
        audio: &[f32],
        language: &str,
        prompt: Option<&str>,
        allow_cpu_fallback: bool,
    ) -> Result<String, String> {
        if audio.is_empty() {
            return Ok(String::new());
        }
        #[cfg(not(feature = "voice-onnx"))]
        {
            let _ = (model_key, accel, language, prompt, allow_cpu_fallback, &self.models_dir);
            Err("Binary compiled without voice-onnx feature".to_string())
        }
        #[cfg(feature = "voice-onnx")]
        {
            let spec = find_spec(model_key).ok_or_else(|| format!("unknown local STT model '{model_key}'"))?;
            if spec.role != "stt" {
                return Err(format!("model '{model_key}' is not an STT model"));
            }
            let dir = self.models_dir.join(spec.key);
            if !self.is_model_installed(spec.key) {
                return Err(format!(
                    "Local STT model '{}' is not downloaded yet — download it in Setup or Settings → Klar Voice",
                    spec.title
                ));
            }

            let cache_key = (spec.key.to_string(), accel);
            let existing = self.cache.read().get(&cache_key).cloned();
            let slot: Arc<Mutex<LoadedSttModel>> = match existing {
                Some(found) => found,
                None => {
                    let loaded_res = match spec.family {
                        "whisper" => {
                            let n_mels = if spec.key.contains("large-v3") { 128 } else { 80 };
                            WhisperSession::load(&dir, n_mels, accel, self.threads).map(|w| LoadedSttModel::Whisper(Box::new(w)))
                        }
                        "parakeet_tdt" => {
                            ParakeetTdtSession::load(&dir, accel, self.threads).map(|p| LoadedSttModel::ParakeetTdt(Box::new(p)))
                        }
                        "cohere_asr" => CohereAsrSession::load(&dir, accel, self.threads).map(|c| LoadedSttModel::CohereAsr(Box::new(c))),
                        other => Err(format!("unsupported local STT family '{other}'")),
                    };
                    let loaded = match loaded_res {
                        Ok(m) => m,
                        Err(e) if allow_cpu_fallback && accel != SttAccelerator::Cpu => {
                            warn!("Local STT '{}' failed to load on {:?} ({e}) — falling back to CPU", spec.title, accel);
                            return self.transcribe_inner(model_key, SttAccelerator::Cpu, audio, language, prompt, false);
                        }
                        Err(e) => return Err(e),
                    };
                    info!("Loaded local ONNX STT model '{}' (accel={})", spec.title, accel.as_str());
                    let arc = Arc::new(Mutex::new(loaded));
                    let mut map = self.cache.write();
                    if map.len() >= 3 {
                        map.clear();
                    }
                    map.insert(cache_key.clone(), Arc::clone(&arc));
                    arc
                }
            };

            // Pre-compute stateless Mel spectrograms lock-free on the calling thread before locking the ONNX session.
            let pre_whisper_mel = (spec.family == "whisper").then(|| {
                let n_mels = if spec.key.contains("large-v3") { 128 } else { 80 };
                whisper_log_mel(audio, n_mels)
            });
            let pre_cohere_mel = (spec.family == "cohere_asr").then(|| nemo_log_mel_128(audio));

            let res = {
                let mut model_guard = slot.lock();
                match &mut *model_guard {
                    LoadedSttModel::Whisper(w) => {
                        let mel = pre_whisper_mel.unwrap_or_else(|| whisper_log_mel(audio, w.n_mels));
                        w.transcribe_mel(mel, audio.len(), language, prompt)
                    }
                    LoadedSttModel::ParakeetTdt(p) => p.transcribe(audio),
                    LoadedSttModel::CohereAsr(c) => {
                        let (mel, frames) = pre_cohere_mel.unwrap_or_else(|| nemo_log_mel_128(audio));
                        c.transcribe_mel(mel, frames, language, prompt)
                    }
                }
            };

            // Automatic zero-crash fallback to CPU if a hardware GPU/NPU EP rejects an op at runtime.
            if res.is_err() && allow_cpu_fallback && accel != SttAccelerator::Cpu {
                warn!("Local STT '{}' failed on {:?} ({:?}) — falling back to CPU", spec.title, accel, res.as_ref().err());
                self.cache.write().remove(&cache_key);
                return self.transcribe_inner(model_key, SttAccelerator::Cpu, audio, language, prompt, false);
            }
            res
        }
    }
}

#[cfg(feature = "voice-onnx")]
struct WhisperSession {
    encoder: Session,
    decoder: Session,
    tokenizer: HfTokenizer,
    n_mels: usize,
}

#[cfg(feature = "voice-onnx")]
impl WhisperSession {
    fn load(dir: &Path, n_mels: usize, accel: SttAccelerator, threads: usize) -> Result<Self, String> {
        let env = shared_ort_env()?;
        let runtime_eps = available_runtime_providers();
        let has_gpu_ep = runtime_eps.iter().any(|p| matches!(p.as_str(), "migraphx" | "cuda" | "rocm" | "webgpu" | "directml" | "coreml"));
        let want_gpu_enc = has_gpu_ep && matches!(accel, SttAccelerator::Auto | SttAccelerator::Gpu | SttAccelerator::Hybrid);
        let fp16_enc = dir.join("encoder_model_fp16.onnx");
        let enc_path = if want_gpu_enc && fp16_enc.is_file() { fp16_enc } else { dir.join("encoder_model.onnx") };
        let encoder = build_ort_session_builder(env, accel, threads, SessionRole::StaticEncoder)?
            .commit_from_file(&enc_path)
            .map_err(|e| format!("whisper encoder load failed ({}): {e}", enc_path.display()))?;
        let decoder = build_ort_session_builder(env, accel, threads, SessionRole::Decoder)?
            .commit_from_file(dir.join("decoder_model.onnx"))
            .map_err(|e| format!("whisper decoder load failed: {e}"))?;
        let tokenizer = HfTokenizer::load(&dir.join("tokenizer.json"))?;
        Ok(Self { encoder, decoder, tokenizer, n_mels })
    }

    fn transcribe_mel(&mut self, mel: Vec<f32>, audio_len: usize, language: &str, prompt: Option<&str>) -> Result<String, String> {
        let mel_tensor = Tensor::from_array(([1usize, self.n_mels, 3000], mel)).map_err(|e| format!("whisper mel tensor error: {e}"))?;

        let enc_out =
            self.encoder.run(ort::inputs!["input_features" => mel_tensor]).map_err(|e| format!("whisper encoder run error: {e}"))?;
        let (enc_shape, enc_data) = enc_out[0].try_extract_tensor::<f32>().map_err(|e| format!("whisper encoder output error: {e}"))?;
        let enc_dims: Vec<usize> = enc_shape.iter().map(|&d| d as usize).collect();
        let hidden_tensor =
            Tensor::from_array((enc_dims.as_slice(), enc_data.to_vec())).map_err(|e| format!("whisper hidden tensor error: {e}"))?;

        let sot = self.tokenizer.token_id("<|startoftranscript|>").unwrap_or(50258);
        let eos = self.tokenizer.token_id("<|endoftext|>").unwrap_or(50257);
        let transcribe_tok = self.tokenizer.token_id("<|transcribe|>").unwrap_or(50359);
        let no_ts_tok = self.tokenizer.token_id("<|notimestamps|>").unwrap_or(50363);

        let lang_code = language.split(['-', '_']).next().unwrap_or("de").to_ascii_lowercase();
        let lang_tok = self.tokenizer.token_id(&format!("<|{lang_code}|>"));

        let mut tokens: Vec<i64> = Vec::with_capacity(140);
        if let Some(p) = prompt.map(str::trim).filter(|s| !s.is_empty()) {
            if let Some(sop) = self.tokenizer.token_id("<|startofprev|>") {
                let p_ids = self.tokenizer.encode(p, 110);
                if !p_ids.is_empty() {
                    tokens.push(sop);
                    tokens.extend(p_ids);
                }
            }
        }
        tokens.push(sot);
        if let Some(lt) = lang_tok {
            tokens.push(lt);
        }
        tokens.push(transcribe_tok);
        tokens.push(no_ts_tok);

        let audio_secs = audio_len.div_ceil(16_000);
        let max_new = (audio_secs * 10 + 18).clamp(24, 96);
        let mut generated: Vec<i64> = Vec::with_capacity(32);

        for _ in 0..max_new {
            let ids_tensor =
                Tensor::from_array(([1usize, tokens.len()], tokens.clone())).map_err(|e| format!("whisper ids tensor error: {e}"))?;

            let dec_out = self
                .decoder
                .run(ort::inputs![
                    "input_ids" => ids_tensor,
                    "encoder_hidden_states" => &hidden_tensor,
                ])
                .map_err(|e| format!("whisper decoder run error: {e}"))?;

            let (logits_shape, logits) =
                dec_out[0].try_extract_tensor::<f32>().map_err(|e| format!("whisper logits extract error: {e}"))?;
            let vocab = *logits_shape.last().unwrap_or(&0) as usize;
            if vocab == 0 || logits.len() < vocab {
                break;
            }
            let last_slice = &logits[logits.len() - vocab..];
            let next_id = argmax(last_slice) as i64;
            if next_id == eos {
                break;
            }
            // Guard against degenerate repetition loops on silence.
            if generated.len() >= 4 && generated[generated.len() - 3..].iter().all(|&t| t == next_id) {
                break;
            }
            tokens.push(next_id);
            generated.push(next_id);
        }

        Ok(self.tokenizer.decode(&generated))
    }
}

#[cfg(feature = "voice-onnx")]
struct ParakeetTdtSession {
    preprocessor: Session,
    encoder: Session,
    decoder_joint: Session,
    vocab: Vec<String>,
    blank_id: usize,
    durations: [usize; 5],
}

#[cfg(feature = "voice-onnx")]
impl ParakeetTdtSession {
    fn load(dir: &Path, accel: SttAccelerator, threads: usize) -> Result<Self, String> {
        let env = shared_ort_env()?;
        let preprocessor = build_ort_session_builder(env, accel, threads, SessionRole::Audio)?
            .commit_from_file(dir.join("nemo128.onnx"))
            .map_err(|e| format!("parakeet preprocessor load failed: {e}"))?;
        let encoder = build_ort_session_builder(env, accel, threads, SessionRole::Encoder)?
            .commit_from_file(dir.join("encoder-model.int8.onnx"))
            .map_err(|e| format!("parakeet encoder load failed: {e}"))?;
        let decoder_joint = build_ort_session_builder(env, accel, threads, SessionRole::Decoder)?
            .commit_from_file(dir.join("decoder_joint-model.int8.onnx"))
            .map_err(|e| format!("parakeet decoder_joint load failed: {e}"))?;
        let vocab = load_vocab_txt(&dir.join("vocab.txt"))?;
        let blank_id = vocab.iter().position(|t| t == "<blk>").unwrap_or_else(|| vocab.len().saturating_sub(1));
        Ok(Self { preprocessor, encoder, decoder_joint, vocab, blank_id, durations: [0, 1, 2, 3, 4] })
    }

    fn transcribe(&mut self, audio: &[f32]) -> Result<String, String> {
        let wave = Tensor::from_array(([1usize, audio.len()], audio.to_vec())).map_err(|e| format!("parakeet wave tensor: {e}"))?;
        let wave_len = Tensor::from_array(([1usize], vec![audio.len() as i64])).map_err(|e| format!("parakeet len tensor: {e}"))?;

        let pre_out = self
            .preprocessor
            .run(ort::inputs!["waveforms" => wave, "waveforms_lens" => wave_len])
            .map_err(|e| format!("parakeet preprocessor run: {e}"))?;
        let (feat_shape, feat_data) = pre_out[0].try_extract_tensor::<f32>().map_err(|e| format!("parakeet features extract: {e}"))?;
        let (_, feat_lens) = pre_out[1].try_extract_tensor::<i64>().map_err(|e| format!("parakeet features_lens extract: {e}"))?;
        let feat_dims: Vec<usize> = feat_shape.iter().map(|&d| d as usize).collect();

        let enc_in = Tensor::from_array((feat_dims.as_slice(), feat_data.to_vec())).map_err(|e| format!("parakeet enc_in tensor: {e}"))?;
        let enc_len = Tensor::from_array(([1usize], vec![feat_lens.first().copied().unwrap_or(0)]))
            .map_err(|e| format!("parakeet enc_len tensor: {e}"))?;

        let enc_out = self
            .encoder
            .run(ort::inputs!["audio_signal" => enc_in, "length" => enc_len])
            .map_err(|e| format!("parakeet encoder run: {e}"))?;
        let (enc_shape, enc_data) = enc_out[0].try_extract_tensor::<f32>().map_err(|e| format!("parakeet enc_out extract: {e}"))?;
        let (_, enc_lens) = enc_out[1].try_extract_tensor::<i64>().map_err(|e| format!("parakeet enc_lens extract: {e}"))?;

        // enc_shape = [1, hidden_dim (1024), T_enc]
        if enc_shape.len() != 3 {
            return Err(format!("unexpected parakeet encoder output shape: {enc_shape:?}"));
        }
        let hidden = enc_shape[1] as usize;
        let t_total = enc_shape[2] as usize;
        let t_valid = (enc_lens.first().copied().unwrap_or(t_total as i64) as usize).min(t_total);

        const DEC_LAYERS: usize = 2;
        const DEC_HIDDEN: usize = 640;
        let mut state1 = vec![0.0_f32; DEC_LAYERS * DEC_HIDDEN];
        let mut state2 = vec![0.0_f32; DEC_LAYERS * DEC_HIDDEN];
        let mut last_token = self.blank_id as i32;
        let mut emitted: Vec<usize> = Vec::new();
        let vocab_size = self.vocab.len();

        let mut t = 0usize;
        let mut symbols_on_frame = 0usize;
        while t < t_valid {
            let mut frame = vec![0.0_f32; hidden];
            for h in 0..hidden {
                frame[h] = enc_data[h * t_total + t];
            }
            let enc_frame = Tensor::from_array(([1usize, hidden, 1], frame)).map_err(|e| format!("parakeet frame tensor: {e}"))?;
            let targets = Tensor::from_array(([1usize, 1], vec![last_token])).map_err(|e| format!("parakeet targets tensor: {e}"))?;
            let target_len = Tensor::from_array(([1usize], vec![1i32])).map_err(|e| format!("parakeet target_len tensor: {e}"))?;
            let s1 = Tensor::from_array(([DEC_LAYERS, 1, DEC_HIDDEN], state1.clone())).map_err(|e| format!("parakeet s1 tensor: {e}"))?;
            let s2 = Tensor::from_array(([DEC_LAYERS, 1, DEC_HIDDEN], state2.clone())).map_err(|e| format!("parakeet s2 tensor: {e}"))?;

            let out = self
                .decoder_joint
                .run(ort::inputs![
                    "encoder_outputs" => enc_frame,
                    "targets" => targets,
                    "target_length" => target_len,
                    "input_states_1" => s1,
                    "input_states_2" => s2,
                ])
                .map_err(|e| format!("parakeet decoder_joint run: {e}"))?;

            let (_, logits) = out[0].try_extract_tensor::<f32>().map_err(|e| format!("parakeet logits extract: {e}"))?;
            if logits.len() < vocab_size {
                break;
            }
            let token_id = argmax(&logits[..vocab_size]);
            let dur_logits = &logits[vocab_size..];
            let dur_idx = if dur_logits.len() >= self.durations.len() { argmax(&dur_logits[..self.durations.len()]) } else { 1 };
            let skip = self.durations[dur_idx];

            if token_id != self.blank_id {
                emitted.push(token_id);
                last_token = token_id as i32;
                if let Ok((_, ns1)) = out[2].try_extract_tensor::<f32>() {
                    if ns1.len() == state1.len() {
                        state1.copy_from_slice(ns1);
                    }
                }
                if let Ok((_, ns2)) = out[3].try_extract_tensor::<f32>() {
                    if ns2.len() == state2.len() {
                        state2.copy_from_slice(ns2);
                    }
                }
                symbols_on_frame += 1;
            }

            if skip > 0 {
                t += skip;
                symbols_on_frame = 0;
            } else if token_id == self.blank_id || symbols_on_frame >= 10 {
                t += 1;
                symbols_on_frame = 0;
            }
        }

        Ok(decode_sentencepiece_ids(&self.vocab, &emitted))
    }
}

#[cfg(feature = "voice-onnx")]
struct CohereAsrSession {
    encoder: Session,
    decoder: Session,
    tokenizer: HfTokenizer,
}

#[cfg(feature = "voice-onnx")]
impl CohereAsrSession {
    fn load(dir: &Path, accel: SttAccelerator, threads: usize) -> Result<Self, String> {
        let env = shared_ort_env()?;
        let encoder = build_ort_session_builder(env, accel, threads, SessionRole::Encoder)?
            .commit_from_file(dir.join("encoder_model_q4.onnx"))
            .map_err(|e| format!("cohere encoder load failed: {e}"))?;
        let decoder = build_ort_session_builder(env, accel, threads, SessionRole::Decoder)?
            .commit_from_file(dir.join("decoder_model_merged_q4.onnx"))
            .map_err(|e| format!("cohere decoder load failed: {e}"))?;
        let tokenizer = HfTokenizer::load(&dir.join("tokenizer.json"))?;
        Ok(Self { encoder, decoder, tokenizer })
    }

    fn transcribe_mel(&mut self, mel: Vec<f32>, frames: usize, language: &str, bias_prompt: Option<&str>) -> Result<String, String> {
        // Transpose [128, frames] -> [1, frames, 128] if encoder expects [B, T, 128].
        let mut features = vec![0.0_f32; frames * 128];
        for t in 0..frames {
            for m in 0..128 {
                features[t * 128 + m] = mel[m * frames + t];
            }
        }
        let feat_tensor = Tensor::from_array(([1usize, frames, 128], features)).map_err(|e| format!("cohere feature tensor: {e}"))?;
        let mask_tensor =
            Tensor::from_array(([1usize, frames], vec![1i64; frames])).map_err(|e| format!("cohere attention mask tensor: {e}"))?;

        let enc_inputs: Vec<String> = self.encoder.inputs().iter().map(|i| i.name().to_string()).collect();
        let enc_out = if enc_inputs.iter().any(|n| n == "attention_mask") {
            let feat_name = enc_inputs.iter().find(|n| n.as_str() != "attention_mask").map(String::as_str).unwrap_or("input_features");
            self.encoder
                .run(ort::inputs![feat_name => feat_tensor, "attention_mask" => mask_tensor])
                .map_err(|e| format!("cohere encoder run: {e}"))?
        } else {
            let feat_name = enc_inputs.first().map(String::as_str).unwrap_or("input_features");
            self.encoder.run(ort::inputs![feat_name => feat_tensor]).map_err(|e| format!("cohere encoder run: {e}"))?
        };
        let (enc_shape, enc_data) = enc_out[0].try_extract_tensor::<f32>().map_err(|e| format!("cohere encoder output: {e}"))?;
        let enc_dims: Vec<usize> = enc_shape.iter().map(|&d| d as usize).collect();
        let enc_vec = enc_data.to_vec();

        let eos = self.tokenizer.token_id("<|endoftext|>").unwrap_or(3);
        let lang_code = language.split(['-', '_']).next().unwrap_or("de").to_ascii_lowercase();
        let mut prompt: Vec<i64> = Vec::new();
        if let Some(id) = self.tokenizer.token_id("<|startoftranscript|>") {
            prompt.push(id);
        }
        if let Some(id) = self.tokenizer.token_id("<|startofcontext|>") {
            prompt.push(id);
            if let Some(p) = bias_prompt.map(str::trim).filter(|s| !s.is_empty()) {
                prompt.extend(self.tokenizer.encode(p, 80));
            }
        }
        for tok in [&format!("<|{lang_code}|>"), "<|emo:undefined|>", "<|pnc|>", "<|noitn|>", "<|notimestamp|>", "<|nodiarize|>"] {
            if let Some(id) = self.tokenizer.token_id(tok) {
                prompt.push(id);
            }
        }
        if prompt.is_empty() {
            prompt.push(4);
        }

        // KV-cached greedy decode matching Cohere Transcribe 03-2026 Q4 merged ONNX decoder
        // (`input_ids`, `attention_mask`, `position_ids`, scalar `num_logits_to_keep`, `encoder_hidden_states`, `past_key_values.*`).
        let dec_input_names: Vec<String> = self.decoder.inputs().iter().map(|i| i.name().to_string()).collect();
        let dec_output_names: Vec<String> = self.decoder.outputs().iter().map(|o| o.name().to_string()).collect();
        let has_attn_mask = dec_input_names.iter().any(|n| n == "attention_mask");
        let has_pos_ids = dec_input_names.iter().any(|n| n == "position_ids");
        let has_num_logits = dec_input_names.iter().any(|n| n == "num_logits_to_keep");
        let has_enc_hidden = dec_input_names.iter().any(|n| n == "encoder_hidden_states");
        let has_cache_branch = dec_input_names.iter().any(|n| n == "use_cache_branch");

        let mut past_kv: Vec<(String, Vec<usize>, Vec<f32>)> = self
            .decoder
            .inputs()
            .iter()
            .filter(|i| i.name().starts_with("past_key_values."))
            .map(|i| {
                let mut shape = i
                    .dtype()
                    .tensor_shape()
                    .map(|s| s.iter().map(|&d| if d > 0 { d as usize } else { 0 }).collect::<Vec<usize>>())
                    .unwrap_or_else(|| vec![1, 8, 0, 128]);
                if !shape.is_empty() && shape[0] == 0 {
                    shape[0] = 1;
                }
                if shape.len() >= 3 {
                    shape[2] = 0;
                }
                (i.name().to_string(), shape, Vec::new())
            })
            .collect();

        let use_kv_cache = !past_kv.is_empty() && dec_output_names.iter().any(|n| n.starts_with("present."));
        let mut cur_ids = prompt;
        let mut total_len = 0usize;
        let mut generated: Vec<i64> = Vec::new();

        for step in 0..96 {
            let seq_len = cur_ids.len();
            let pos_vec: Vec<i64> = (total_len..total_len + seq_len).map(|i| i as i64).collect();
            total_len += seq_len;

            let mut inputs: Vec<(String, ort::value::DynValue)> = Vec::with_capacity(past_kv.len() + 6);
            let ids_t = Tensor::from_array(([1usize, seq_len], cur_ids.clone())).map_err(|e| format!("cohere ids tensor: {e}"))?;
            inputs.push(("input_ids".to_string(), ids_t.into_dyn()));

            if has_attn_mask {
                let am_t = Tensor::from_array(([1usize, total_len], vec![1i64; total_len]))
                    .map_err(|e| format!("cohere attention_mask tensor: {e}"))?;
                inputs.push(("attention_mask".to_string(), am_t.into_dyn()));
            }
            if has_pos_ids {
                let pos_t = Tensor::from_array(([1usize, seq_len], pos_vec)).map_err(|e| format!("cohere position_ids tensor: {e}"))?;
                inputs.push(("position_ids".to_string(), pos_t.into_dyn()));
            }
            if has_num_logits {
                let nlk_t =
                    Tensor::from_array(([] as [usize; 0], vec![1i64])).map_err(|e| format!("cohere num_logits_to_keep tensor: {e}"))?;
                inputs.push(("num_logits_to_keep".to_string(), nlk_t.into_dyn()));
            }
            if has_enc_hidden {
                let enc_t = Tensor::from_array((enc_dims.as_slice(), enc_vec.clone())).map_err(|e| format!("cohere enc tensor: {e}"))?;
                inputs.push(("encoder_hidden_states".to_string(), enc_t.into_dyn()));
            }
            if has_cache_branch {
                let flag_t = Tensor::from_array(([1usize], vec![use_kv_cache && step > 0]))
                    .map_err(|e| format!("cohere use_cache_branch tensor: {e}"))?;
                inputs.push(("use_cache_branch".to_string(), flag_t.into_dyn()));
            }
            for (name, shape, data) in &past_kv {
                let kv_t =
                    Tensor::from_array((shape.as_slice(), data.clone())).map_err(|e| format!("cohere past kv tensor {name}: {e}"))?;
                inputs.push((name.clone(), kv_t.into_dyn()));
            }

            let out = self.decoder.run(inputs).map_err(|e| format!("cohere decoder run: {e}"))?;
            let (l_shape, logits) = out[0].try_extract_tensor::<f32>().map_err(|e| format!("cohere logits extract: {e}"))?;
            let vocab = *l_shape.last().unwrap_or(&0) as usize;
            if vocab == 0 || logits.len() < vocab {
                break;
            }
            let next_id = argmax(&logits[logits.len() - vocab..]) as i64;
            if next_id == eos {
                break;
            }
            if generated.len() >= 4 && generated[generated.len() - 3..].iter().all(|&t| t == next_id) {
                break;
            }
            generated.push(next_id);

            if use_kv_cache {
                for (out_idx, out_name) in dec_output_names.iter().enumerate().skip(1) {
                    if let Some(rest) = out_name.strip_prefix("present.") {
                        let target_name = format!("past_key_values.{rest}");
                        let is_dec = rest.contains(".decoder.");
                        if is_dec || step == 0 {
                            if let Some(slot) = past_kv.iter_mut().find(|(n, _, _)| n == &target_name) {
                                if let Ok((s, d)) = out[out_idx].try_extract_tensor::<f32>() {
                                    slot.1 = s.iter().map(|&x| x as usize).collect();
                                    slot.2 = d.to_vec();
                                }
                            }
                        }
                    }
                }
                cur_ids = vec![next_id];
            } else {
                cur_ids.push(next_id);
                total_len = 0;
            }
        }

        Ok(self.tokenizer.decode(&generated))
    }
}

#[cfg(feature = "voice-onnx")]
fn argmax(slice: &[f32]) -> usize {
    let mut best_i = 0usize;
    let mut best_v = f32::NEG_INFINITY;
    for (i, &v) in slice.iter().enumerate() {
        if v > best_v {
            best_v = v;
            best_i = i;
        }
    }
    best_i
}

#[cfg(all(test, feature = "voice-onnx"))]
mod bench_tests {
    use super::*;
    use crate::voice::accel::detect_hardware;
    use crate::voice::events::VoiceEventHub;
    use crate::voice::models::ModelManager;
    use std::sync::Arc;
    use std::time::Instant;

    #[tokio::test]
    #[ignore = "downloads whisper-base ONNX (~75 MB) and benchmarks CPU/GPU/NPU/Hybrid on live host hardware"]
    async fn live_benchmark_all_accelerators_whisper_base() {
        let dir = PathBuf::from("/tmp/klar-stt-bench-models");
        let events = Arc::new(VoiceEventHub::new());
        let mm = ModelManager::new(dir.clone(), events);
        if !mm.is_model_ready("whisper-base") {
            mm.download("whisper-base").await.expect("download whisper-base");
        }
        let engine = LocalSttEngine::new(dir, 8);
        // 3 seconds of synthetic 440Hz + modulated speech-band audio @ 16kHz
        let audio: Vec<f32> = (0..48_000)
            .map(|i| {
                let t = i as f32 / 16_000.0;
                0.08 * (2.0 * std::f32::consts::PI * 220.0 * t).sin() * (2.0 * std::f32::consts::PI * 3.0 * t).cos()
            })
            .collect();

        for mode in [SttAccelerator::Cpu, SttAccelerator::Gpu, SttAccelerator::Npu, SttAccelerator::Hybrid] {
            let hw = detect_hardware(mode);
            println!(
                "=== MODE: {:?} | providers={:?} | active={} | hybrid={:?} ===",
                mode, hw.compiled_providers, hw.active_provider, hw.hybrid_plan
            );
            engine.clear_cache();
            let t_load = Instant::now();
            let r1 = engine.transcribe("whisper-base", mode, &audio, "de");
            let cold_ms = t_load.elapsed().as_millis();
            let t_warm = Instant::now();
            let r2 = engine.transcribe("whisper-base", mode, &audio, "de");
            let warm_ms = t_warm.elapsed().as_millis();
            println!("  cold={cold_ms}ms warm={warm_ms}ms r1={r1:?} r2={r2:?}");
            assert!(r1.is_ok(), "mode {mode:?} failed: {r1:?}");
            assert!(r2.is_ok(), "mode {mode:?} warm failed: {r2:?}");
        }
    }
}
