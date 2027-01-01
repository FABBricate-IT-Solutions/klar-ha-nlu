# Acknowledgments

**Klar** builds on the work of remarkable open-source authors, researchers, and communities across speech recognition, speaker verification, neural speech synthesis, deterministic NLU, Home Assistant, and Rust.

Every third-party Rust crate and npm package bundled into release binaries is also cataloged automatically in [`THIRD_PARTY`](scripts/third-party-notices.py). Dataset attribution lives in [`tests/datasets/NOTICE`](tests/datasets/NOTICE).

## NLU, Benchmarks & Smart-Home Ecosystem

| Project | Authors / Maintainers | License | Role in Klar |
|---------|-----------------------|---------|--------------|
| [Sophia NLU](https://nlu.to/ha/) & [HA Voice Test Suite](https://git.cicero.sh/aquila/ha-voice-test-suite/) | Aquila Labs | MIT | Inspiration and English `family_home` voice benchmark cases ([`tests/datasets/NOTICE`](tests/datasets/NOTICE)) |
| [Home Assistant](https://www.home-assistant.io/) & [Open Home Foundation](https://www.openhomefoundation.org/) | Home Assistant Contributors & OHF | Apache-2.0 | Assist intents, sentence packs, streaming TTS entity API, AI Task, and native MCP/LLM API |
| [Wyoming Protocol](https://github.com/rhasspy/wyoming) | Rhasspy / Open Home Foundation | MIT | Open streaming voice protocol powering Klar's Intent (`10500`), STT (`10541`), and TTS (`10542`) TCP servers |
| [Music Assistant](https://music-assistant.io/) | Music Assistant Team | Apache-2.0 | Native search-and-play, playlist, and multi-room media control |
| [Spook](https://spook.boo/) | Franck Nijhof (`@frenck`) | MIT | Home Assistant Assist pipeline diagnostics and tooling inspiration |

## Voice Activity Detection, Speaker Recognition & Voice Isolation

| Model / Project | Authors / Maintainers | License | Role in Klar Voice |
|-----------------|-----------------------|---------|--------------------|
| [Silero VAD v5](https://github.com/snakers4/silero-vad) | Silero Team | MIT | Streaming ONNX voice activity detection and smart end-of-speech (`Turbo 0.14s` – `Relaxed 1.15s`) |
| [ReDimNet / ReDimNet2 (B1 & B3)](https://github.com/IDRnD/ReDimNet) | ID R&D | MIT | Multilingual speaker embeddings for household voice identification and other-voice excision |
| [VoxLock v2](https://huggingface.co/arbazsiddiqui/voxlock) | Arbaz Siddiqui | Apache-2.0 | Target-speaker neural voice isolation for competing-speaker / TV interference |

## Speech-to-Text (STT) Models & Runtimes

| Model / Project | Authors / Maintainers | License | Role in Klar Voice |
|-----------------|-----------------------|---------|--------------------|
| [Whisper (Base, Small, Large v3 Turbo ONNX)](https://huggingface.co/onnx-community/whisper-small) | OpenAI & ONNX Community | MIT | Built-in pure-Rust 99-language ONNX STT with prompt boost |
| [Parakeet TDT 0.6B v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3) | NVIDIA | CC-BY-4.0 | Ultra-fast built-in ONNX STT across 25 European languages (~42 ms CPU) |
| [Cohere Transcribe 03-2026](https://huggingface.co/CohereLabs/cohere-transcribe-03-2026) | Cohere Labs | Apache-2.0 | High-accuracy 14-language built-in ONNX Q4 STT with KV cache & prompt boost |
| [audio.cpp](https://github.com/ggml-org/whisper.cpp) / local Vulkan audio servers | Open-source GGML / Vulkan contributors | MIT / Apache-2.0 | Ultra-low-latency GPU live-streaming STT (`cohere-transcribe-nano`, `lfm3-asr`) and streaming TTS |
| [LFM Audio / LFM3-ASR](https://www.liquid.ai/) | Liquid AI | Upstream model license | Optional high-speed local HTTP/GPU speech recognition |

## Text-to-Speech (TTS) Engines, Voices & Phonemizers

| Model / Engine | Authors / Maintainers | License | Role in Klar Voice TTS |
|----------------|-----------------------|---------|------------------------|
| [Kokoro-82M ONNX](https://github.com/thewh1teagle/kokoro-onnx) & [German Martin](https://huggingface.co/Godelaune/Kokoro-82M-ONNX-German-Martin) | hexgrad, thewh1teagle & Godelaune | Apache-2.0 | Built-in pure-Rust in-process neural TTS (German Martin & 54-voice v1.0 INT8) |
| [Piper Voices](https://huggingface.co/rhasspy/piper-voices) | Rhasspy / OHF, Thorsten Müller (`de_DE-thorsten-high`), Lessac (`en_US-lessac-medium`) | CC0-1.0 / MIT | Built-in pure-Rust in-process VITS ONNX TTS (~104 ms CPU) |
| [eSpeak NG](https://github.com/espeak-ng/espeak-ng) | eSpeak NG Contributors | GPL-3.0 (external CLI) | Clause-preserving IPA phonemizer used by Kokoro & Piper ONNX |
| [SVOX PicoTTS (`pico2wave`)](https://android.googlesource.com/platform/external/svox/) | SVOX / AOSP | Apache-2.0 | Ultra-lightweight native offline speech synthesis across 6 locales |
| [NeuTTS-Mini](https://huggingface.co/neuphonic) | Neuphonic | Upstream model license | Ultra-low-TTFB (~20–55 ms) streaming neural TTS and zero-shot voice cloning |
| [MingTTS / Ming-Audio](https://huggingface.co/inclusionAI) | InclusionAI / Ant Group | MIT / Apache-2.0 | Multilingual streaming TTS and voice cloning |
| [Qwen3-TTS / QwenTTS](https://github.com/QwenLM/Qwen3-TTS) | Alibaba Qwen Team | Apache-2.0 | 9 CustomVoice speakers, prompt-guided Voice Design (`instruct`), and voice cloning |
| [Supertonic 3](https://supertone.ai/) | Supertone | Upstream model license | 31-language high-speed streaming TTS (`M1–M3`, `F1–F3`) |
| [PocketTTS 100M](https://kyutai.org/) | Kyutai | Upstream model license | Lightweight CPU streaming TTS with zero-shot voice cloning |

## Inference, Knowledge & Operator Console

| Technology | Authors / Maintainers | License | Role in Klar |
|------------|-----------------------|---------|--------------|
| [ONNX Runtime](https://onnxruntime.ai/) & [`ort`](https://github.com/pykeio/ort) | Microsoft & pyke.io | MIT / Apache-2.0 | Pure-Rust in-process ONNX inference across CPU, GPU, NPU & Hybrid execution |
| [Rust](https://www.rust-lang.org/) (`tokio`, `axum`, `reqwest`, `rustfft`, `mimalloc`, `serde`) | Rust & Crate Contributors | MIT / Apache-2.0 | Deterministic single-binary NLU & Voice engine |
| [Wikidata](https://www.wikidata.org/) & [Wikipedia](https://www.wikipedia.org/) | Wikimedia Foundation & Contributors | CC0 / CC-BY-SA | Opt-in factual grounding for spoken knowledge replies |
| [React](https://react.dev/), [Vite](https://vite.dev/), [Tailwind CSS](https://tailwindcss.com/), [Base UI](https://base-ui.com/), [shadcn/ui](https://ui.shadcn.com/), [Lucide](https://lucide.dev/), [Recharts](https://recharts.org/), [IBM Plex](https://github.com/IBM/plex) | Upstream UI Communities | MIT / OFL-1.1 | 67-language Klar Operator Console, Voice Studio, Signal-Rail & RBAC UI |
| [git-cliff](https://git-cliff.org/) | Orhun Parmaksız | MIT / Apache-2.0 | Conventional-commit changelog generation |
