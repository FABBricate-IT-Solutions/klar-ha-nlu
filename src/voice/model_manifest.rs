//! Static manifest of downloadable Klar Voice ONNX and Native Rust LLM models.

#[derive(Debug, Clone, Copy)]
pub struct BundleFile {
    pub local_name: &'static str,
    pub url: &'static str,
    pub approx_bytes: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct ModelSpec {
    pub key: &'static str,
    pub filename: &'static str,
    pub title: &'static str,
    pub role: &'static str,   // "vad" | "speaker" | "isolator" | "stt" | "tts"
    pub family: &'static str, // "vad" | "speaker" | "isolator" | "whisper" | "parakeet_tdt" | "cohere_asr" | "kokoro"
    pub languages: &'static str,
    pub recommended: bool,
    pub license: &'static str,
    pub project_url: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub approx_mb: f32,
    pub bundle_files: &'static [BundleFile],
}

const WHISPER_BASE_FILES: &[BundleFile] = &[
    BundleFile {
        local_name: "encoder_model.onnx",
        url: "https://huggingface.co/onnx-community/whisper-base/resolve/main/onnx/encoder_model_int8.onnx",
        approx_bytes: 23_173_000,
    },
    BundleFile {
        local_name: "encoder_model_fp16.onnx",
        url: "https://huggingface.co/onnx-community/whisper-base/resolve/main/onnx/encoder_model_fp16.onnx",
        approx_bytes: 41_500_000,
    },
    BundleFile {
        local_name: "decoder_model.onnx",
        url: "https://huggingface.co/onnx-community/whisper-base/resolve/main/onnx/decoder_model_int8.onnx",
        approx_bytes: 53_267_000,
    },
    BundleFile {
        local_name: "tokenizer.json",
        url: "https://huggingface.co/onnx-community/whisper-base/resolve/main/tokenizer.json",
        approx_bytes: 2_500_000,
    },
    BundleFile {
        local_name: "config.json",
        url: "https://huggingface.co/onnx-community/whisper-base/resolve/main/config.json",
        approx_bytes: 4_000,
    },
];

const WHISPER_SMALL_FILES: &[BundleFile] = &[
    BundleFile {
        local_name: "encoder_model.onnx",
        url: "https://huggingface.co/onnx-community/whisper-small/resolve/main/onnx/encoder_model_int8.onnx",
        approx_bytes: 92_274_000,
    },
    BundleFile {
        local_name: "encoder_model_fp16.onnx",
        url: "https://huggingface.co/onnx-community/whisper-small/resolve/main/onnx/encoder_model_fp16.onnx",
        approx_bytes: 176_800_000,
    },
    BundleFile {
        local_name: "decoder_model.onnx",
        url: "https://huggingface.co/onnx-community/whisper-small/resolve/main/onnx/decoder_model_int8.onnx",
        approx_bytes: 156_028_000,
    },
    BundleFile {
        local_name: "tokenizer.json",
        url: "https://huggingface.co/onnx-community/whisper-small/resolve/main/tokenizer.json",
        approx_bytes: 2_500_000,
    },
    BundleFile {
        local_name: "config.json",
        url: "https://huggingface.co/onnx-community/whisper-small/resolve/main/config.json",
        approx_bytes: 4_000,
    },
];

const PARAKEET_TDT_V3_FILES: &[BundleFile] = &[
    BundleFile {
        local_name: "nemo128.onnx",
        url: "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v3-onnx/resolve/main/nemo128.onnx",
        approx_bytes: 140_000,
    },
    BundleFile {
        local_name: "encoder-model.int8.onnx",
        url: "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v3-onnx/resolve/main/encoder-model.int8.onnx",
        approx_bytes: 636_380_000,
    },
    BundleFile {
        local_name: "decoder_joint-model.int8.onnx",
        url: "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v3-onnx/resolve/main/decoder_joint-model.int8.onnx",
        approx_bytes: 23_590_000,
    },
    BundleFile {
        local_name: "vocab.txt",
        url: "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v3-onnx/resolve/main/vocab.txt",
        approx_bytes: 100_000,
    },
    BundleFile {
        local_name: "config.json",
        url: "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v3-onnx/resolve/main/config.json",
        approx_bytes: 1_000,
    },
];

const WHISPER_LARGE_TURBO_FILES: &[BundleFile] = &[
    BundleFile {
        local_name: "encoder_model.onnx",
        url: "https://huggingface.co/onnx-community/whisper-large-v3-turbo/resolve/main/onnx/encoder_model_int8.onnx",
        approx_bytes: 644_874_000,
    },
    BundleFile {
        local_name: "decoder_model.onnx",
        url: "https://huggingface.co/onnx-community/whisper-large-v3-turbo/resolve/main/onnx/decoder_model_int8.onnx",
        approx_bytes: 439_668_000,
    },
    BundleFile {
        local_name: "tokenizer.json",
        url: "https://huggingface.co/onnx-community/whisper-large-v3-turbo/resolve/main/tokenizer.json",
        approx_bytes: 2_500_000,
    },
    BundleFile {
        local_name: "config.json",
        url: "https://huggingface.co/onnx-community/whisper-large-v3-turbo/resolve/main/config.json",
        approx_bytes: 4_000,
    },
];

const COHERE_TRANSCRIBE_FILES: &[BundleFile] = &[
    BundleFile {
        local_name: "encoder_model_q4.onnx",
        url: "https://huggingface.co/onnx-community/cohere-transcribe-03-2026-ONNX/resolve/main/onnx/encoder_model_q4.onnx",
        approx_bytes: 1_360_000,
    },
    BundleFile {
        local_name: "encoder_model_q4.onnx_data",
        url: "https://huggingface.co/onnx-community/cohere-transcribe-03-2026-ONNX/resolve/main/onnx/encoder_model_q4.onnx_data",
        approx_bytes: 2_016_000_000,
    },
    BundleFile {
        local_name: "decoder_model_merged_q4.onnx",
        url: "https://huggingface.co/onnx-community/cohere-transcribe-03-2026-ONNX/resolve/main/onnx/decoder_model_merged_q4.onnx",
        approx_bytes: 210_000,
    },
    BundleFile {
        local_name: "decoder_model_merged_q4.onnx_data",
        url: "https://huggingface.co/onnx-community/cohere-transcribe-03-2026-ONNX/resolve/main/onnx/decoder_model_merged_q4.onnx_data",
        approx_bytes: 108_840_000,
    },
    BundleFile {
        local_name: "tokenizer.json",
        url: "https://huggingface.co/onnx-community/cohere-transcribe-03-2026-ONNX/resolve/main/tokenizer.json",
        approx_bytes: 1_150_000,
    },
    BundleFile {
        local_name: "config.json",
        url: "https://huggingface.co/onnx-community/cohere-transcribe-03-2026-ONNX/resolve/main/config.json",
        approx_bytes: 6_000,
    },
];

const KOKORO_GERMAN_MARTIN_FILES: &[BundleFile] = &[
    BundleFile {
        local_name: "kokoro-martin.onnx",
        url: "https://huggingface.co/Godelaune/Kokoro-82M-ONNX-German-Martin/resolve/main/kokoro-martin.onnx",
        approx_bytes: 325_512_630,
    },
    BundleFile {
        local_name: "voices-martin.npz",
        url: "https://huggingface.co/Godelaune/Kokoro-82M-ONNX-German-Martin/resolve/main/voices-martin.npz",
        approx_bytes: 522_506,
    },
];

const KOKORO_V1_INT8_FILES: &[BundleFile] = &[
    BundleFile {
        local_name: "kokoro-v1.0.int8.onnx",
        url: "https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0/kokoro-v1.0.int8.onnx",
        approx_bytes: 92_361_271,
    },
    BundleFile {
        local_name: "voices-v1.0.bin",
        url: "https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0/voices-v1.0.bin",
        approx_bytes: 28_214_398,
    },
];

const PIPER_DE_THORSTEN_FILES: &[BundleFile] = &[
    BundleFile {
        local_name: "de_DE-thorsten-high.onnx",
        url: "https://huggingface.co/rhasspy/piper-voices/resolve/main/de/de_DE/thorsten/high/de_DE-thorsten-high.onnx",
        approx_bytes: 113_895_201,
    },
    BundleFile {
        local_name: "de_DE-thorsten-high.onnx.json",
        url: "https://huggingface.co/rhasspy/piper-voices/resolve/main/de/de_DE/thorsten/high/de_DE-thorsten-high.onnx.json",
        approx_bytes: 5_000,
    },
];

const PIPER_EN_LESSAC_FILES: &[BundleFile] = &[
    BundleFile {
        local_name: "en_US-lessac-medium.onnx",
        url: "https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_US/lessac/medium/en_US-lessac-medium.onnx",
        approx_bytes: 63_201_294,
    },
    BundleFile {
        local_name: "en_US-lessac-medium.onnx.json",
        url: "https://huggingface.co/rhasspy/piper-voices/resolve/main/en/en_US/lessac/medium/en_US-lessac-medium.onnx.json",
        approx_bytes: 4_885,
    },
];

const QWEN3_06B_ONNX_FILES: &[BundleFile] = &[
    BundleFile {
        local_name: "model_q4.onnx",
        url: "https://huggingface.co/onnx-community/Qwen3-0.6B-ONNX/resolve/main/onnx/model_q4.onnx",
        approx_bytes: 919_096_585,
    },
    BundleFile {
        local_name: "tokenizer.json",
        url: "https://huggingface.co/onnx-community/Qwen3-0.6B-ONNX/resolve/main/tokenizer.json",
        approx_bytes: 9_117_040,
    },
    BundleFile {
        local_name: "config.json",
        url: "https://huggingface.co/onnx-community/Qwen3-0.6B-ONNX/resolve/main/config.json",
        approx_bytes: 912,
    },
];

const QWEN25_05B_ONNX_FILES: &[BundleFile] = &[
    BundleFile {
        local_name: "model_q4.onnx",
        url: "https://huggingface.co/onnx-community/Qwen2.5-0.5B-Instruct/resolve/main/onnx/model_q4.onnx",
        approx_bytes: 786_156_820,
    },
    BundleFile {
        local_name: "tokenizer.json",
        url: "https://huggingface.co/onnx-community/Qwen2.5-0.5B-Instruct/resolve/main/tokenizer.json",
        approx_bytes: 7_031_673,
    },
    BundleFile {
        local_name: "config.json",
        url: "https://huggingface.co/onnx-community/Qwen2.5-0.5B-Instruct/resolve/main/config.json",
        approx_bytes: 678,
    },
];

const SMOLLM2_360M_ONNX_FILES: &[BundleFile] = &[
    BundleFile {
        local_name: "model_q4.onnx",
        url: "https://huggingface.co/HuggingFaceTB/SmolLM2-360M-Instruct/resolve/main/onnx/model_q4.onnx",
        approx_bytes: 387_943_246,
    },
    BundleFile {
        local_name: "tokenizer.json",
        url: "https://huggingface.co/HuggingFaceTB/SmolLM2-360M-Instruct/resolve/main/tokenizer.json",
        approx_bytes: 2_100_000,
    },
    BundleFile {
        local_name: "config.json",
        url: "https://huggingface.co/HuggingFaceTB/SmolLM2-360M-Instruct/resolve/main/config.json",
        approx_bytes: 850,
    },
];

pub const MODEL_SPECS: &[ModelSpec] = &[
    ModelSpec {
        key: "silero_vad",
        filename: "silero_vad.onnx",
        title: "Silero VAD v5",
        role: "vad",
        family: "vad",
        languages: "Universal",
        recommended: true,
        license: "MIT",
        project_url: "https://github.com/snakers4/silero-vad",
        url: "https://github.com/snakers4/silero-vad/raw/v5.1.2/src/silero_vad/data/silero_vad.onnx",
        sha256: "2623a2953f6ff3d2c1e61740c6cdb7168133479b267dfef114a4a3cc5bdd788f",
        approx_mb: 2.2,
        bundle_files: &[],
    },
    ModelSpec {
        key: "accurate",
        filename: "redimnet2_b3_multi.onnx",
        title: "ReDimNet2 B3 Multilingual (Accurate)",
        role: "speaker",
        family: "speaker",
        languages: "Multilingual",
        recommended: true,
        license: "MIT",
        project_url: "https://github.com/IDRnD/ReDimNet",
        url: "",
        sha256: "55525c06fc909f8949b6e34783ab8d69a27c840ff43ff7dc525f9a2c05c7cb72",
        approx_mb: 18.5,
        bundle_files: &[],
    },
    ModelSpec {
        key: "light",
        filename: "redimnet2_b1.onnx",
        title: "ReDimNet2 B1 (Light)",
        role: "speaker",
        family: "speaker",
        languages: "Multilingual",
        recommended: false,
        license: "MIT",
        project_url: "https://github.com/IDRnD/ReDimNet",
        url: "",
        sha256: "6f437da49968616513e2432c0e6d86d8c50c524d2b51cfab8b42b2b6e6b41c44",
        approx_mb: 9.5,
        bundle_files: &[],
    },
    ModelSpec {
        key: "voxlock_enroll",
        filename: "voxlock_enroll.onnx",
        title: "VoxLock v2 Enroll",
        role: "isolator",
        family: "isolator",
        languages: "Universal",
        recommended: true,
        license: "Apache-2.0",
        project_url: "https://huggingface.co/arbazsiddiqui/voxlock",
        url: "https://huggingface.co/arbazsiddiqui/voxlock/resolve/2413b292bc2c337bfc19a9802aaf3e011e68e9c4/onnx/v2/enroll.onnx",
        sha256: "81f305c9b7a32f13d1401f53bb4c6301826a607c9e807e60912f36ef1b9fae29",
        approx_mb: 20.0,
        bundle_files: &[],
    },
    ModelSpec {
        key: "voxlock_chunk",
        filename: "voxlock_chunk_int8.onnx",
        title: "VoxLock v2 Isolator INT8",
        role: "isolator",
        family: "isolator",
        languages: "Universal",
        recommended: true,
        license: "Apache-2.0",
        project_url: "https://huggingface.co/arbazsiddiqui/voxlock",
        url: "https://huggingface.co/arbazsiddiqui/voxlock/resolve/2413b292bc2c337bfc19a9802aaf3e011e68e9c4/onnx/v2/chunk_int8.onnx",
        sha256: "c50ffdc8d723fd4f91cb08889f3d0143491f95967b705f35c444a0b4afe88172",
        approx_mb: 53.9,
        bundle_files: &[],
    },
    // --- Local ONNX STT Models (Zero External Server Required) ---
    ModelSpec {
        key: "whisper-base",
        filename: "whisper-base/",
        title: "Whisper Base INT8",
        role: "stt",
        family: "whisper",
        languages: "99 languages · Ultra-fast",
        recommended: false,
        license: "MIT",
        project_url: "https://huggingface.co/onnx-community/whisper-base",
        url: "",
        sha256: "",
        approx_mb: 75.3,
        bundle_files: WHISPER_BASE_FILES,
    },
    ModelSpec {
        key: "whisper-small",
        filename: "whisper-small/",
        title: "Whisper Small INT8",
        role: "stt",
        family: "whisper",
        languages: "99 languages · Balanced",
        recommended: true,
        license: "MIT",
        project_url: "https://huggingface.co/onnx-community/whisper-small",
        url: "",
        sha256: "",
        approx_mb: 239.2,
        bundle_files: WHISPER_SMALL_FILES,
    },
    ModelSpec {
        key: "parakeet-tdt-0.6b-v3",
        filename: "parakeet-tdt-0.6b-v3/",
        title: "NVIDIA Parakeet TDT 0.6B v3 INT8",
        role: "stt",
        family: "parakeet_tdt",
        languages: "25 EU languages (DE/EN/FR/ES/…)",
        recommended: true,
        license: "CC-BY-4.0",
        project_url: "https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3",
        url: "",
        sha256: "",
        approx_mb: 629.5,
        bundle_files: PARAKEET_TDT_V3_FILES,
    },
    ModelSpec {
        key: "whisper-large-v3-turbo",
        filename: "whisper-large-v3-turbo/",
        title: "Whisper Large v3 Turbo INT8",
        role: "stt",
        family: "whisper",
        languages: "99 languages · Studio",
        recommended: false,
        license: "MIT",
        project_url: "https://huggingface.co/onnx-community/whisper-large-v3-turbo",
        url: "",
        sha256: "",
        approx_mb: 1036.7,
        bundle_files: WHISPER_LARGE_TURBO_FILES,
    },
    ModelSpec {
        key: "cohere-transcribe-03-2026",
        filename: "cohere-transcribe-03-2026/",
        title: "Cohere Transcribe 03-2026 Q4",
        role: "stt",
        family: "cohere_asr",
        languages: "14 languages (DE/EN/FR/ES/…)",
        recommended: false,
        license: "Apache-2.0",
        project_url: "https://huggingface.co/CohereLabs/cohere-transcribe-03-2026",
        url: "",
        sha256: "",
        approx_mb: 2029.0,
        bundle_files: COHERE_TRANSCRIBE_FILES,
    },
    // --- Local ONNX TTS Models (Zero External Server Required) ---
    ModelSpec {
        key: "kokoro-german-martin",
        filename: "kokoro-german-martin/",
        title: "Kokoro 82M ONNX (German Martin)",
        role: "tts",
        family: "kokoro",
        languages: "DE / EN · Native ONNX",
        recommended: true,
        license: "Apache-2.0",
        project_url: "https://huggingface.co/Godelaune/Kokoro-82M-ONNX-German-Martin",
        url: "",
        sha256: "",
        approx_mb: 311.0,
        bundle_files: KOKORO_GERMAN_MARTIN_FILES,
    },
    ModelSpec {
        key: "kokoro-v1-int8",
        filename: "kokoro-v1-int8/",
        title: "Kokoro 82M v1.0 INT8 ONNX (54 Voices)",
        role: "tts",
        family: "kokoro",
        languages: "EN / FR / ES / IT / PT / JA / ZH · INT8",
        recommended: false,
        license: "Apache-2.0",
        project_url: "https://github.com/thewh1teagle/kokoro-onnx",
        url: "",
        sha256: "",
        approx_mb: 115.0,
        bundle_files: KOKORO_V1_INT8_FILES,
    },
    ModelSpec {
        key: "piper-de-thorsten",
        filename: "piper-de-thorsten/",
        title: "Piper VITS ONNX (DE Thorsten High)",
        role: "tts",
        family: "piper",
        languages: "DE · Ultra-fast CPU ONNX",
        recommended: true,
        license: "CC0-1.0",
        project_url: "https://huggingface.co/rhasspy/piper-voices",
        url: "",
        sha256: "",
        approx_mb: 108.6,
        bundle_files: PIPER_DE_THORSTEN_FILES,
    },
    ModelSpec {
        key: "piper-en-lessac",
        filename: "piper-en-lessac/",
        title: "Piper VITS ONNX (EN Lessac Medium)",
        role: "tts",
        family: "piper",
        languages: "EN · Ultra-fast CPU ONNX",
        recommended: false,
        license: "MIT",
        project_url: "https://huggingface.co/rhasspy/piper-voices",
        url: "",
        sha256: "",
        approx_mb: 60.3,
        bundle_files: PIPER_EN_LESSAC_FILES,
    },
    // --- Native Pure-Rust Local LLM Models (GGUF Q4_K_M · Zero External Server) ---
    ModelSpec {
        key: "qwen3-0.6b-q4",
        filename: "Qwen3-0.6B-Q4_K_M.gguf",
        title: "Qwen3 0.6B Instruct Q4_K_M (Rust Native)",
        role: "llm",
        family: "gguf",
        languages: "DE / EN / 67+ · Ultra-Fast Refinement",
        recommended: true,
        license: "Apache-2.0",
        project_url: "https://huggingface.co/unsloth/Qwen3-0.6B-GGUF",
        url: "https://huggingface.co/unsloth/Qwen3-0.6B-GGUF/resolve/main/Qwen3-0.6B-Q4_K_M.gguf",
        sha256: "",
        approx_mb: 378.3,
        bundle_files: &[],
    },
    ModelSpec {
        key: "qwen2.5-0.5b-q4",
        filename: "qwen2.5-0.5b-instruct-q4_k_m.gguf",
        title: "Qwen2.5 0.5B Instruct Q4_K_M (Rust Native)",
        role: "llm",
        family: "gguf",
        languages: "DE / EN / Multilingual · Instant Refinement",
        recommended: true,
        license: "Apache-2.0",
        project_url: "https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF",
        url: "https://huggingface.co/Qwen/Qwen2.5-0.5B-Instruct-GGUF/resolve/main/qwen2.5-0.5b-instruct-q4_k_m.gguf",
        sha256: "",
        approx_mb: 468.6,
        bundle_files: &[],
    },
    ModelSpec {
        key: "smollm2-360m-q4",
        filename: "SmolLM2-360M-Instruct-Q4_K_M.gguf",
        title: "SmolLM2 360M Instruct Q4_K_M (Ultra-Light)",
        role: "llm",
        family: "gguf",
        languages: "EN / DE · Pi 4 & Low-RAM",
        recommended: false,
        license: "Apache-2.0",
        project_url: "https://huggingface.co/bartowski/SmolLM2-360M-Instruct-GGUF",
        url: "https://huggingface.co/bartowski/SmolLM2-360M-Instruct-GGUF/resolve/main/SmolLM2-360M-Instruct-Q4_K_M.gguf",
        sha256: "",
        approx_mb: 258.1,
        bundle_files: &[],
    },
    ModelSpec {
        key: "qwen3-1.7b-q4",
        filename: "Qwen3-1.7B-Q4_K_M.gguf",
        title: "Qwen3 1.7B Instruct Q4_K_M (Quality)",
        role: "llm",
        family: "gguf",
        languages: "DE / EN / 67+ · Refinement + Chat",
        recommended: false,
        license: "Apache-2.0",
        project_url: "https://huggingface.co/unsloth/Qwen3-1.7B-GGUF",
        url: "https://huggingface.co/unsloth/Qwen3-1.7B-GGUF/resolve/main/Qwen3-1.7B-Q4_K_M.gguf",
        sha256: "",
        approx_mb: 1056.1,
        bundle_files: &[],
    },
    ModelSpec {
        key: "qwen2.5-1.5b-q4",
        filename: "qwen2.5-1.5b-instruct-q4_k_m.gguf",
        title: "Qwen2.5 1.5B Instruct Q4_K_M (Balanced)",
        role: "llm",
        family: "gguf",
        languages: "DE / EN / Multilingual · Refinement + Chat",
        recommended: false,
        license: "Apache-2.0",
        project_url: "https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF",
        url: "https://huggingface.co/Qwen/Qwen2.5-1.5B-Instruct-GGUF/resolve/main/qwen2.5-1.5b-instruct-q4_k_m.gguf",
        sha256: "",
        approx_mb: 1065.6,
        bundle_files: &[],
    },
    // --- Native ONNX GPU / NPU / Hybrid Local LLM Models (CUDA / ROCm / DirectML / CoreML / XDNA / OpenVINO) ---
    ModelSpec {
        key: "qwen3-0.6b-onnx",
        filename: "qwen3-0.6b-onnx/",
        title: "Qwen3 0.6B ONNX Q4 (GPU · NPU · Hybrid)",
        role: "llm",
        family: "onnx_llm",
        languages: "DE / EN / 67+ · GPU / NPU / Hybrid",
        recommended: true,
        license: "Apache-2.0",
        project_url: "https://huggingface.co/onnx-community/Qwen3-0.6B-ONNX",
        url: "",
        sha256: "",
        approx_mb: 885.0,
        bundle_files: QWEN3_06B_ONNX_FILES,
    },
    ModelSpec {
        key: "qwen2.5-0.5b-onnx",
        filename: "qwen2.5-0.5b-onnx/",
        title: "Qwen2.5 0.5B ONNX Q4 (GPU · NPU · Hybrid)",
        role: "llm",
        family: "onnx_llm",
        languages: "DE / EN / Multilingual · GPU / NPU / Hybrid",
        recommended: false,
        license: "Apache-2.0",
        project_url: "https://huggingface.co/onnx-community/Qwen2.5-0.5B-Instruct",
        url: "",
        sha256: "",
        approx_mb: 756.0,
        bundle_files: QWEN25_05B_ONNX_FILES,
    },
    ModelSpec {
        key: "smollm2-360m-onnx",
        filename: "smollm2-360m-onnx/",
        title: "SmolLM2 360M ONNX Q4 (Ultra-Light GPU · NPU)",
        role: "llm",
        family: "onnx_llm",
        languages: "EN / DE · Ultra-Light GPU / NPU / Hybrid",
        recommended: false,
        license: "Apache-2.0",
        project_url: "https://huggingface.co/HuggingFaceTB/SmolLM2-360M-Instruct",
        url: "",
        sha256: "",
        approx_mb: 372.0,
        bundle_files: SMOLLM2_360M_ONNX_FILES,
    },
];

pub fn find_spec(key_or_filename: &str) -> Option<&'static ModelSpec> {
    MODEL_SPECS.iter().find(|m| m.key == key_or_filename || m.filename == key_or_filename)
}
