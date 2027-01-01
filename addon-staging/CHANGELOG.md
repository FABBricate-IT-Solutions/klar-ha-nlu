# Changelog

All notable changes to this project are documented here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
Versions follow Home Assistant calendar versioning (`YYYY.M.PATCH`)
and [Conventional Commits](https://www.conventionalcommits.org/).

## [2027.1.1](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2027.1.0...2027.1.1) - 2027-01-01



### Bug Fixes

- **voice,lookup,llm,ha:** fix Cohere ONNX Q4 crash & KV cache, German genitive Wikidata lookup, Jarvis prefix leak, DE STT benchmark & real profile personalities (#722)([f9d8cbd](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f9d8cbd9c82cdc8a31c7878602a2b30cf0a298d9))


### Documentation

- **branding:** rebrand product to Klar, update bilingual README/docs & add comprehensive ACKNOWLEDGMENTS.md (#726)([00f451c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/00f451ce2404febfef716717dddef14909f0bfb8))


### Features

- **voice,tts,ha:** add Turbo Preset (0.14s EOS), speculative live streaming STT (~25ms), zero-FFmpeg streaming TTS & truthful latency waterfall (#724)([bcafc0d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/bcafc0d91a9f4d0d26ee953e7535e88b312b01ac))

- **voice,tts,i18n:** fix STT denoise self-cancellation & pre-speech cropping, add Piper/PicoTTS/Supertonic/PocketTTS/QwenTTS & 67-language L10n (#723)([82f5f7e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/82f5f7e3773cbd858f548c58c6a2f96f8ac23eed))

- **voice,llm,ha:** Gemma-4 lookup fix, Silero SHA-256 & TTS catalog, HA MCP server, parallel latency waterfall, RBAC group policies, person LED blink, My Profile & dual-zone threshold UI (#721)([79b9fb6](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/79b9fb65f67818fcf7b3f2d96c6008f32dd26f5b))

- **voice,ha:** TTS Voice Studio (cloning/design/saved/standard), SSE noise fix, language-aware STT benchmark & boost, HA TTS & decision endpoint (#720)([960a412](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/960a4126431aa280909481b6df0ce21d269bd64a))

- **voice,i18n:** whine notch filter, full-command STT boost, automatic STT trainer, unified Rust TTS (Kokoro/NeuTTS-Mini/MingTTS/QwenTTS), GPU/NPU/CPU auto-benchmark & 67-language L10n (#719)([d057010](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d05701033141450afbe952e1499bc2dbebc2f2c2))


### Styling

- **ui:** unify orange active highlight on all checkboxes, switches & toggle cards across entire UI (#725)([39cde83](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/39cde83338dd027f7f0596fc02ade0d70197a026))

## [2027.1.0](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.22...2027.1.0) - 2027-01-01



### Features

- **voice,web:** automatic wake-chime stripping, zero-clip AGC, per-satellite tuning & Voice Guard reject feedback (#715)([d662f5e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d662f5edf46d3a1f375ccd7dca2e5ae8ee833181))

## [2026.12.22](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.21...2026.12.22) - 2026-12-31



### Bug Fixes

- **web:** expand Rules policy cards to full height without nested scroll (#709)([cfb03b9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/cfb03b935642ba88c445c3616c11c3db92101509))


### Features

- **web:** add direct Save button to Settings sticky unsaved-changes bar (#711)([9baff0b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9baff0b5b183ebb6e673750e1cac1320afa9fcc6))

- **rbac,ui:** RBAC policy system & Access & Roles Settings Studio (#706)([20927c9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/20927c951034874155990b8284aadfbb63c21313))

## [2026.12.21](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.20...2026.12.21) - 2026-12-31



### Bug Fixes

- **quiet:** prevent assist_satellite.announce circular deadlock during active pipeline (#683) (#707)([26ec846](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/26ec84691a3a1b8ffbab2216222d40878a01a9d5))

- **speech:** climate setpoint on GetState, room label on GetTemperature, and explicit temperature units (#704)([bdd0650](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/bdd0650731bdb68e1a0a155d6d2a0c79ddf70848))


### Features

- **speech,ui:** No-Code Reply Format Studio on conversations (format_reply rules + live placeholders) (#705)([9822b9d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9822b9d39611fadfd7b489c81aca3a1f88546307))

## [2026.12.20](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.19...2026.12.20) - 2026-12-31



### Bug Fixes

- **release,ha:** keep staging CalVer synced with main after releases and match prerelease base version([0335fee](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/0335feebcfb88358eaf69cfc35ef53ff3664ce48))


### Features

- **sync,engine,web:** add incremental state patches (PATCH /api/v2/home/states) and configurable Home-Graph sync interval([1a406fa](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/1a406fa53bdf37ee22d589dd6536d093b526cd75))


### Performance

- **sync,home:** zero-clone O(k) live state store, gzip snapshots, exposed-only tracking, and non-starving throttle([c4007be](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c4007beaad6d8f2f681255f2d58b0fd3bdb4daa2))


### Styling

- **ha:** log caught exceptions in HomeGraphSync state patch loop (ruff S112)([bc510ce](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/bc510cef499334cac17a68b1557eb92087ab022a))

## [2026.12.19](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.18...2026.12.19) - 2026-12-31



### Features

- **voice,web:** add Home Assistant STT entity upstream mode (ha_stt) (#697)([92c86a1](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/92c86a14177d5242deb1d88f13d05de114223c9e))

## [2026.12.18](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.17...2026.12.18) - 2026-12-31



### Bug Fixes

- **web:** prevent duplicate top safe-area gap in Lotse dock and Wizard inside HA iframe (#695)([2b17bfb](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2b17bfb8da681c6872e7c765adc2da906ee45728))

- **web:** theme Home Assistant hass-subpage toolbar to Klar neutral gray (#693)([1a9da8b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/1a9da8b7404b89098171878606b5be2a85a0f158))

- **web:** expand HA hass-subpage iframe past bottom safe-area gap and fix VoicePeople mobile clipping (#692)([52a0b4c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/52a0b4cfb29caeb53c878f16806fa73697de5ac0))

- **web,ha:** fix mobile iframe viewport height, Voice model card overflow, and responsive layouts (#691)([8524781](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8524781f190c582a2816dd4582c0ab0a5bd4dcee))


### Miscellaneous

- bring main into the promotion([2685ccf](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2685ccf9bd5063ee94a2aef324b291f1d0925aee))

## [2026.12.17](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.16...2026.12.17) - 2026-12-30



### Bug Fixes

- **engine,ha:** eliminate NLP hangs, semaphore slot leaks, pipe deadlocks, and stale child lockups (Closes #683) (#687)([524c77f](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/524c77f4078b2723e7937229f8097bbd1e1e6b6e))


### Features

- **voice,nlu,web:** TTS metric via satellite idle, 500ms EOS speed fix, live audio SSE, compound NLU & chat_data_external fixes (#685)([f5e33a2](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f5e33a2d0a4ced37ff4e0fc05149fdc7b4cde7ab))


### Miscellaneous

- bring main into the promotion([f057c5e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f057c5ec07ee59d0ff57a24bd6a2183e965af47d))

## [2026.12.16](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.15...2026.12.16) - 2026-12-30



### Bug Fixes

- **ha,web:** eliminate HomeGraphSync event-loop stalls (#662) and upgrade minimatch to 11.0.31 (Dependabot #26) (#681)([94971f8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/94971f888e342db6d4ee282a04c5daaf215f11f3))

- **web:** replace wrapping mobile tabs with single-row scrollable tab rail (#679)([1dd6379](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/1dd6379e8f9d7b244f822416ebc60a92f8654074))

- **web:** fix mobile confidence donut overflow and room bar axis layout (#678)([3f932e4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/3f932e41040ce90e30f714b1437a8e6d8b6fccba))

- **voice,web:** harden Klar Voice security, performance, concurrency, and Studio UI for main release (#677)([0639874](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/06398748b2d539b4a81e8922ec0995bcf777eea4))

- **parse,ha,web:** satellite volume commands after chat, non-silent tool fallback, and unified UI tabs (#675)([511cc9b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/511cc9bb219643aab3a3b18c25dde6fa07575b02))

- **web:** guard browser mic enrollment on HTTP LAN and fix tab styling (#673)([f83e37a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f83e37a3c548b2c7b6bfd4696bf7fea44f24f379))

- **voice:** add VoxLock consonant retention guard, clean-room gating, and tighten wake-chime detection (#672)([58a3a67](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/58a3a67409ac4d12a7e9ade490471b0f21a779a3))

- **voice:** tune far-field AGC, pre-embed normalization, and trim padding (#671)([45cb458](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/45cb458beeaec734d447c758f78169f385c52d15))

- **voice:** add 90 Hz 4th-order high-pass before AGC/VoxLock and speech-retention guard (#670)([4cdeadc](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4cdeadc9ccb9b947dc941ce9afe914045c68f21a))

- **voice:** suppress leading wakeword chimes & pre-speech blips in VoiceMatch (#667)([9cb3038](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9cb30389e4f604a2e115d16361c555ef8c2cfdbb))

- **voice-ui:** fix timestamps/selects and elevate Klar Voice Studio UI (#665)([8e9a668](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8e9a668c6e2433aa13894e257ca3bbeaabb1e826))

- **docker:** patch ubuntu:26.04 base image CVEs and remove unused /usr/bin/pebble (#664)([4f7b960](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4f7b960cff57f34e371532548c9d8545ea76c0cc))


### Features

- **web:** elevate Klar Dashboard to Command Center, fix dismissed open count, and clean up topbar (#680)([d6d32ee](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d6d32ee21e7b6eb8feea0b179cc6d301b8026548))

- **voice,nlu:** make recognized Klar Voice speaker known to NLU and LLM (#669)([3d2ee42](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/3d2ee42bc85953d49e410e2d4faa1ec44fa3d9dc))

- **retention:** configurable GC and bulk/range delete for Voice sessions and Klar conversations (#668)([520e8fb](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/520e8fbeb65d0c74677fcb334779fb0e2a14b836))

- **voice:** live ONNX model download progress, speed/ETA, queue & upload bars (#666)([2bf934f](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2bf934f92951bba38ee195e9b3f3f8eed1707f53))

- **voice:** integrate Klar Voice (Wyoming STT, Speaker Recognition, VoxLock & Studio UI) (#663)([1288192](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/12881922925d529133e314aeda84c3606fff5f2e))


### Miscellaneous

- bring main into the promotion([2778187](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/277818743a51a52a12c4a5f094050259d73eedf9))


### Performance

- **voice,ha:** stream chat_tools to TTS, drop double LLM call, and remove blocking I/O from STT/turn hot paths (#676)([6807407](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/680740715993bf2a1988fc947a98e7943bd85651))


### Styling

- **web:** polish operator UI surfaces, cascade, and gitignore (#674)([3679112](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/36791128cb4b72dc17ae465aadcc76e09fb94706))

## [2026.12.15](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.14...2026.12.15) - 2026-12-29



### Bug Fixes

- **ha:** make klar.lookup and klar.news tool prompt mandatory across languages (#659)([f9a2e25](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f9a2e2550dd190c0ca19a180274d6656faa5deb5))


### Miscellaneous

- bring main into the promotion([9b506cf](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9b506cf7fbce4794cd8f62b8427eee5c47d85576))

## [2026.12.14](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.13...2026.12.14) - 2026-12-29



### Bug Fixes

- **llm:** use voice-only prompt for Assist chat instead of NLU refine rules (#656)([91811c4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/91811c48b39321157e006b2cb6c034d6292175d6))

- **web:** fix mobile header overlap, clipped dashboard cards, and journal layout (#655)([a45fc58](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a45fc58779452b4f5a0decee0b94d5838807a7ea))


### Miscellaneous

- bring main into the promotion([f8f0160](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f8f01607a995893a947516a01fa81e2fd6be13e1))

## [2026.12.13](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.12...2026.12.13) - 2026-12-29



### Bug Fixes

- **lang:** keep hi/pa/ta/th pause verbs distinct from stop([921c7d9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/921c7d9bbbc5b024d6cd305f5b673d651d99c2c8))


### Features

- **benchmark:** pure-Rust 67-language 100% NLU benchmark replacing full_home (#651)([b5524d9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b5524d9e20421d205b02f75be1a8afd854528a1a))


### Miscellaneous

- bring main into the promotion([d2740b2](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d2740b2c357884647bac36b03b2e2eea4c875384))


### Refactor

- **nlu,ha:** move reminder delegation regex into engine delegate_default flag (#652)([85e8247](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/85e8247f68f8238b6153970c882cf4d7a7bf838e))

## [2026.12.12](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.11...2026.12.12) - 2026-12-29



### Miscellaneous

- bring main into the promotion([eddcf45](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/eddcf45cf6c8f8499eda34bcbfab8393134d9dd5))


### Performance

- **nlu:** optimize parse hot path for 3x faster utterance processing (#647)([b251aa7](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b251aa7887680de474872967d1470536b56fb003))

## [2026.12.11](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.10...2026.12.11) - 2026-12-29



### Features

- **nlu:** chat first, then lookup and news tools (#643)([ad5181a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ad5181a9a0c5c8d29373904959a22806a57a9ab4))


### Miscellaneous

- bring main into the promotion([0ecade0](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/0ecade0dd39ef63935605a3f39d2120f801c103c))


### Performance

- **tests:** consolidate 79 integration tests into tests/integration([7eb2a5f](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/7eb2a5fa8f59e110058235be0497635dd3317a2b))

## [2026.12.10](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.9...2026.12.10) - 2026-12-29



### Bug Fixes

- **lang,nlu,lookup:** P0 67-language chat/OOD determinism and multilingual Wikidata lookup (#635)([526a624](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/526a6241018d0d623c511d5895fb80a200eaf52a))

- **lotse:** JSON-safe tool clipping and direct smalltalk/joke replies (#633)([130b707](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/130b707b9e7f8aa8e0796c6dc555fa2f44db2aac))

- **lotse:** live states, timezone journal, compound search, health card & stream polish (#631)([d97acf5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d97acf5668617141ffbb521118f8c16154ce4b84))

- **lotse:** fix multi-turn house search, loose TRAINER_TOOL parsing, and live page context (#630)([99d4706](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/99d4706d0762766f3efade73c4e773f7bec5f82a))


### Documentation

- **api:** document /api/v2/onboarding/interview route([9ec6db9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9ec6db981ea15b204457998ec723f542d3ddc242))

- **api:** document /api/v2/llm/probe route([de9d760](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/de9d760417d1bdb36217d4057e94fe79f2618a4d))


### Features

- **lotse:** support all 67 languages for approval UI and typed consent replies (#638)([414dd22](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/414dd220ab8c7522587369dfcfe1e53d1a7cf043))

- **lotse:** clear approval UI and natural typed consent replies (#636)([55586f9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/55586f94e0da1f682a6d2b9923173b48fda2c130))

- **web:** expose opt-in web_lookup and news_briefing switches in Engine settings (#634)([db9b4eb](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/db9b4ebcca8d7fafdcf252e1809f2b2c4e2bc74b))

- **lotse:** action-first tool execution, no duplicate replies, full No-Code & Policy mastery (#629)([8b374ac](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8b374ac1a881f9555a3b71a8531b9ae7797f5bc3))

- **ui:** consolidate policies workbench into unified signal-rail studio([5a8b023](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/5a8b023c19caea7fee2b4393f6484bc8737a71ea))

- **onboarding:** dual-engine Lotse conversational onboarding studio([632ba5e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/632ba5e5b636267ae56eb1acdacd4623a39be111))

- **web:** add NLU-First & Fast No-Thinking Voice-LLM Studio in Settings([feea889](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/feea889c93c8d9ade34681cb1fd5171c7f645a37))

- **llm:** add No-Thinking stream guard, Ollama think:false, reasoning trap detection & live voice probe([903a692](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/903a692449193a4e1e89d3098a128395306a0e43))

- **web:** add Visual Signal-Rail Studio & No-Code Pattern Builder([a05d12c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a05d12c9c29d532dea9afbac6d11f1e2d7f73839))

- **nlu:** add language-agnostic No-Code concept/slot pattern engine([30c8296](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/30c8296efaf0482904051ffdf04a36e9afbd6db8))

- **ui,telemetry:** next-gen command hero, correlation suite, and Cmd+K live palette([539350b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/539350bfd7063a67589c52362ef1ea5bf302b53d))


### Testing

- **e2e:** update policies panel scroll assertion for 2-column workbench([17f2a00](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/17f2a00ca86cd3c25cfc57ca50fcefeb0d46df2b))

## [2026.12.9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.8...2026.12.9) - 2026-12-28



### Features

- overhaul Lotse (backend + frontend) and operator UI (#621)([1fda509](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/1fda5098c74eb451b8d250e68a2d7728f408f6f1))


### Miscellaneous

- promote staging into main([cdc2591](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/cdc25912791ce71094902b349a59810f90a0d8c4))

## [2026.12.8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.7...2026.12.8) - 2026-12-28



### Features

- **web:** redesign chosen Assist packs picker with search, pills, and tile grid([98c1880](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/98c1880f65aecc24a290f15dffca648ceb075eba))


### Miscellaneous

- promote staging into main([3033710](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/30337106294627679f718b522105b27c0ed2a3e9))


### Refactor

- **news:** move news briefing fetch and story picking into the Rust engine (#618)([f3effcd](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f3effcdde7d23684f406555ac1961e9aa38ddbe5))

- **lookup:** move Wikipedia/Wikidata lookup into the Rust engine (#617)([faff615](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/faff6156d7a4270780ab121a8b0b60939865f731))

## [2026.12.7](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.6...2026.12.7) - 2026-12-28



### Bug Fixes

- **lang:** unlock really unlocks, and on, off and cancel work in every language([e0cc4f3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e0cc4f30ae44c42a562f1b1827aa7a07a86f379d))


### Miscellaneous

- promote staging into main([984d1df](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/984d1df36e003579e19a8f992a8ff30d92428c66))

## [2026.12.6](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.5...2026.12.6) - 2026-12-28



### Bug Fixes

- **ui:** restore the meaning of leftover English and broken settings texts([6775eb8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/6775eb81c79075f668af4df0345b2270729d0aff))

- **lang:** understand Vietnamese red without treating degrees as a color([ac4a22b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ac4a22bf67347de412d40295c726a6324fba4c6f))

- **speech:** name the player when asked whether it is muted([462d093](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/462d0936539d29df15d5e063841366f75d264186))

- **lang:** understand and speak colors in every language([44c3a8a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/44c3a8a4caddb6071d4be43cd8ddc5fefe342c03))

- **lang:** Greek and Lithuanian sensor lists fit windows and doors([f4497c6](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f4497c66651f487ff2077ab8add4f1ec5e7dbcf5))

- **lang:** the word for light stands before the room where the language puts it there([a4a58ea](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a4a58ea4105d5e6c0370ad3a25c48bbf8089e664))

- **lang:** say that someone is there instead of "busy", and lower-case sensor names inside a sentence([2fc73cf](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2fc73cf0c1029b69bc2f3b1525ff389b95caec89))

- **ui:** use Home Assistant's own name for its Configure button([73314ec](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/73314ecfd5c7d555d21f4e021205f89341c40ace))

- **ui:** quote the integration option exactly as it is shown([331b415](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/331b415c066e6b01fa7121e0369006a1e84e3760))

- **lang:** replies say what happened, and door lists no longer talk about windows([19e866d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/19e866d28efa30bdf7a8b75f99c5822ba6a77c17))

- **lang:** a state question no longer answers "I turned it on"([4bca344](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4bca34423d8218c13d8f024e7009ed36b0b170b2))

- **lang:** list replies without an item and Slavic device lists read cleanly([52dce1e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/52dce1e895b43c10a7eab728dfbe12d46350c776))


### Miscellaneous

- promote staging into main([169754c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/169754c773b2159eb9274f8a767f99f385bb978b))

- **lang:** regenerate packs([784c4be](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/784c4bee97ee390b174821b8052f59ce46c4df1a))

## [2026.12.5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.4...2026.12.5) - 2026-12-28



### Bug Fixes

- **addon:** start again when /data belongs to root([915ea33](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/915ea33e40e94562f0033406d78f26dc5c94e0b8))

- **lang:** understand Irish timers and sentences with "ar"([741f3b6](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/741f3b63bf192817903958855c48ee4af139e893))

- **nlu:** cancel timers in every language([21a9608](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/21a96082d2ce42cb09faf53a89e79f6de86073ed))

- **speech:** answer date, thanks and explain questions in the user's language([9524444](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/952444421aaf56253aeea29620ca374a9023a002))

- **speech:** correct what Klar says in 65 languages([2ad6a79](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2ad6a79b314d4b9d1718e9f191fbd5596ce38e00))

- **i18n:** translate the settings, wizard and integration texts that were still English([a5576b2](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a5576b23a84e4f2128c925e5f0e04d9a7ac3714b))

- **speech:** name the device in media and stop replies of the parse answer([9da622c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9da622cdab61bec7c822a777ab9b4bb1972f5f42))


### Miscellaneous

- promote staging into main([f9bbf87](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f9bbf87802919114b479415d7c468fa17c892387))

- bring main into the promotion([ea1a54f](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ea1a54f6643462ffffaa7816bf47c854e18f0a85))

- promote staging into main([95beba7](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/95beba7b5fb8dac317671870f2539ad13bcdd28a))


### Refactor

- **calendar:** let the engine say when an event starts([748f8f6](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/748f8f66e12c44b5f7f61703add63bfcf5cf0c2f))

- **lang:** keep the words of each language in one JSON file([9f7cd31](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9f7cd3159051bc21f4401973cbcd541463450d8d))


### Testing

- **addon:** the image must be able to write the add-on's data([26ae44f](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/26ae44f6d3c178ceb02b0202f068c5ba2109526a))

## [2026.12.4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.3...2026.12.4) - 2026-12-28



### Bug Fixes

- **addon:** start again when /data belongs to root([8490138](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8490138b655f2786b41f82e32016df2609879683))


### Testing

- **addon:** the image must be able to write the add-on's data([54bdf92](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/54bdf925d6281aef781baab7ecdc4265eb25ee68))

## [2026.12.3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.2...2026.12.3) - 2026-12-28



### Bug Fixes

- **parse:** a named thermostat wins over the preferred one([6e05668](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/6e05668a805c2f731234fa62ddf9a832c4432522))

- **speech:** satisfy clippy 1.100 in the calendar clock([d2f106a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d2f106a88b7162b625591fb08f496617302621b6))

- **speech:** speak weather conditions and weekdays in every language([02a770b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/02a770b18ffccd69002e30699bc71a8b5f980663))


### Features

- **speech:** let the engine say when a calendar event starts([fa021f4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/fa021f47b981fe0f00aae74a677557b9278bdcb2))


### Miscellaneous

- bring main into the promotion([03648a6](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/03648a6fcb634c0779fc1c7eb3b7108687b06c4d))

- promote staging into main([910062b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/910062b0dbb788d4aa01c522fc9d9034ad1523d5))


### Refactor

- **i18n:** make the shipped UI text files the source([03ac5d4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/03ac5d462bc14d6ccc32b31fcf7a55e0cc014c16))

## [2026.12.2](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.1...2026.12.2) - 2026-12-28



### Bug Fixes

- **speech:** stop speaking English sentences in 51 languages([f061b31](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f061b31ba59b9d055f98652ac6be9c5a2961b6c8))

- **speech:** say the room status in the words of each language([e799c89](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e799c89f9dfc051a9264f3eec30b6316d7e85951))

- **release:** do not count the landed release as a change([a6867d6](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a6867d6a3935a8b257da23d53db61eb56b9ac660))


### Documentation

- say what the gate profile measures([a82e008](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a82e008ac31b00fafa06910d1958e15cc756c00c))


### Features

- **llm:** add a system prompt that replaces the packed voice in Assist answers([217a74a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/217a74a38da60c5c61ff60c3c83fb39c1393b214))


### Miscellaneous

- promote staging into main([c079d96](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c079d96104f65f889e77784ce763a24318e2b6ca))

- merge main([353c680](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/353c6802d6fa68424ba1c6b4b43e929ddb83227c))

- merge staging([79b9fca](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/79b9fcae7cfe5dac8ac4f7c7488697f9da4c065a))

- merge the staging dependency updates([48a2b21](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/48a2b2109d922aadf83c7e270d90da5cdb4338c4))

- merge main 2026.12.1 and its dependency updates([4f4faf2](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4f4faf275fd5ad66ab827e47e325e582e59b5fbc))


### Performance

- build for speed, use mimalloc and guard parse time([687d03c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/687d03c812f95f58cb4a0653a4f3b8e4663dba9f))

- **parse:** split sentence and room names less often([ed2920d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ed2920daee40460a81d5b32038c4b0f3436d573f))

- **parse:** share folded names between sentences([4e541a5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4e541a508826b0f9b7035e8445b6cdcc42b052cd))

- **parse:** read names, scenes and targets once per sentence([8a2ad2a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8a2ad2a00ed6245b094678d0644cd551c3f1cd02))

- **parse:** fold and compare words without spare allocations([f418915](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f41891579467f1b6d801a74ae8dd3d34d4a7e1c2))


### Refactor

- remove the Python room and calendar speech nothing calls([b47dbd2](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b47dbd20e15285692a3c4660ebec02012dd27ebb))

## [2026.12.1](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.12.0...2026.12.1) - 2026-12-28



### Bug Fixes

- **release:** commit every file the version bump changes([a01397e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a01397e2b8ad75275fa99aecd22e825d933d762a))

- **ci:** build a tag from the release app only once([7ad07ed](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/7ad07ed2571dca7066a853318bc75ddb97568194))

- **release:** bring the staging add-on to 2026.12.0([abab555](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/abab555adc5fea084abde8bfae8462fedd1a45fe))

- **ci:** start the frozen-area commit rule at its baseline([800ad67](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/800ad67711c47d0846f4168e63412f2d55105620))

- a pack's own weather phrase is not a place name([2998143](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/29981432183138cdfb6818476eda65f26a68d1b4))

- named timers, lights and locks keep their kind; correct the 95 degree oracle([591e74f](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/591e74fff8c0606a8540f75d97a1da29081b858c))

- keep overlay phrases when a lexicon save omits custom([b140327](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b140327c70b5c2359cb2dd53a6f2f6b38a194992))

- name the bound room in climate temperature speech([678c80c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/678c80cd46a6c8f62451b897b6e887de3a530732))

- speak climate set targets from the Celsius slot([afdf353](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/afdf353a2cd4382b63ee0348b765b9dd2924952b))

- keep calendar times, French room questions, and Fahrenheit readings([cec02cd](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/cec02cdba62a2fcf514655b83296700ab05cee29))

- fan area HassLightSet out per bulb and cover it with tests([ed5e67f](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ed5e67f7d48b3f7d00094c53d1a9581041d86a88))

- regenerate Danish and Swedish color pack entries([1ecc5cd](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/1ecc5cd3cde4b26fb8310ca10df66439b3289c82))

- keep locale color words that share an English spelling([f2e2491](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f2e2491bb8f9310e24b976514b53ae2c16b70bf8))

- cast the loaded reminder helper so the type checker accepts the call([b73a3ca](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b73a3ca14838bb8cdcf3c99949994cfde2ad7a07))

- give the reminder speech test an explicit signature([51da1a0](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/51da1a0cc3f7a2a64a068facfbc09dc735dfcc68))

- drop the unused Any import in the artist tests([b88cdca](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b88cdcaeb2aa081e683488f5fb1fea5d6e8218a9))

- type the extracted artist helpers so the checker can call them([cabe33d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/cabe33dd66576ecbdc7abbc265149fb9c75eb11a))

- bind the Music Assistant retry error so ruff accepts the handler([9f47b0b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9f47b0b972bf785152ff138fc01aa872baada281))

- keep artist matching out of the Python regex boundary([a95d63c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a95d63c3a0b476d4dd8ef7a53a722fd562951597))

- look up Music Assistant artists only when a different name will play([c7b9609](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c7b9609dcb23adebbfebe25e16afbc1b213d081b))

- fold pack light nouns the same way as device names([21b31df](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/21b31df166184869ba16bf7879b706e7452f2b85))

- close the companion mic and answer the room that was asked([194910e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/194910e62ce71a3b9ac88e530c81472292ad2800))

- **speech:** skip personality cue on non-executed replies([af741c3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/af741c319ee4c68badde26bd2dc5e03acf150f35))

- **io:** let a settings patch open the outbound opt-in flags([2e1693e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2e1693e7809736f09a124cef37b0f89d1eceba12))

- **i18n:** tell every journal hint that the heard sentence stays([d55d624](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d55d624578f1420ddb65582e6169702bf6690bb0))

- **io:** keep the turn timestamp when patching the spoken answer([9d52753](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9d52753e1c3467310224e1b1fc985a00ff815d55))

- **io:** keep the heard sentence in the conversation journal([5560d1d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/5560d1df18392300238005b5e22100a2e42951a0))

- **lang:** add natural verbs and particles the gold sentences need([f0a3bd3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f0a3bd3a34b9d93fce4b027ba627711e2ddc2dfa))

- annotate empty experimental frozenset for mypy([ba0d1b5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ba0d1b5b7cda871d21ac0585ba7db9d7223e553b))

- draft-then-publish GH releases for immutable asset uploads([633dfb7](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/633dfb73d1e57a1ccd07c60c51850fc20649fe65))

- harden R-09 p95 against staging CI runner jitter([f867cd0](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f867cd0810dc7e303b80cb222f24c94bc76b5e2e))

- copy packs/ into root Dockerfile for assist_embed include_str([b4e7cbe](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b4e7cbeb458d71655e3dc9e035acae5d777fa5b6))

- allow HA UI proxy saves despite Origin mismatch (#473)([22354f4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/22354f49801f8d8a420060630e469f77734cc8b3))

- live journal, rule preview, and change history for operators (6.7) (#471)([a95dc5d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a95dc5dd0a0a5de2fbb8b0b8f2a370630dd89898))

- auto-claim App write token and add Doctor page (6.6) (#470)([8d82fd7](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8d82fd7e093c362b660de3d8bbe72e2971454398))

- restore prior brightness, position, temp and volume on undo (6.5) (#469)([85c0ec9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/85c0ec9d1986af63fb559c95cde61ffefc176ef4))

- expose trigger word and clause reasons in the decision trace (6.4) (#468)([f1e1b76](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f1e1b760e4e6001fcee0cd1e605e51aac7412e1d))

- dry-run per-home regressions before trainer writes and after engine updates (6.3) (#467)([d30f950](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d30f950466223374083fa391ecdad35eb80e1140))

- export marked-wrong turns as nlu_expect cases (6.2) (#466)([8753d45](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8753d45676e97e8cfa769c871064f2a95051cd32))

- pass Klar rejections through HA then the LLM (6.1) (#465)([270ff11](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/270ff11faa806a189915def827ca78baa3b08756))

- harden image and drop MSRV exact pins (5.4) (#463)([8deca26](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8deca26e491857aaa4aa3cd859af18898d7a3929))

- audit repository protection against checked-in rules (5.3) (#462)([b2b2ac0](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b2b2ac043ae87b9f4d8f875930335e516cf79f9c))

- harden release cadence and changelog ranges (5.2) (#461)([8322859](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8322859dabce75b5d547c9b90065b2f733ac811f))

- gate add-on version behind scanned images (5.1) (#460)([c0e3442](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c0e344246bc2d831938c2604d12fed2db7181353))

- pack-owned speech frames (4.5, L-20/L-24) (#459)([ac2d2b3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ac2d2b3796451fd163bba194ccc992fdcbdd84cd))

- pack lint for script, speech, and household defects (4.4) (#458)([15bb385](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/15bb385fe7237b49270b4b492e9706b61375ef00))

- language tiers, gold sets, and reply language (4.3) (#457)([d6e3ca5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d6e3ca53a577869c7827b09d48896b3be197b584))

- seed open-word index surfaces to keep R-09 under budget([68de760](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/68de760ab3792f6b399a4cc98637be4c37f0c5a1))

- rustfmt/clippy, TR AC climate, and resolve walk gate([4781f19](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4781f193ce199ebc789d444df2f73242338660fe))

- keep digit climate set-points and cap number-typo probes([bfee72a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/bfee72a88206790e545c13ca39151e4e599502df))

- expand per-locale number grammar and timer articles([dbbd97e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/dbbd97e23c92ec3047b7b898aee5ada325c7dadb))

- unify NFKC normalizer across scripts and packs([0a4c81c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/0a4c81c243dce715c730675af5f435e3b3d2268e))

- make access-log test ignore ANSI formatting([00fb7ae](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/00fb7aeb04d3ff748a434b5a3e9d39f05c4f2d1d))

- add structured request logs and ops counters([2b66b27](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2b66b276e6615e4b476324b9e50b42fce7b211ef))

- enable demo home for Playwright Lab smoke([4d35989](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4d3598908a877cdbec02b293934acaff96b13da1))

- harden journal, snapshot, and data-dir persistence([49db6c1](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/49db6c1ec01af7ad72494976acde588fca44b538))

- loosen debug R-08 budget like R-09([5fb740d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/5fb740d09523066b387d378339f84feae0ea8a7e))

- expose health and restart a crashed engine([435a25a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/435a25a507d78f9fd9f13552031210e64917ae55))

- bound LLM SSE streams and surface endpoint source([19467bd](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/19467bd05fe698eab656e5a1124c227aafeedfbf))

- speak Wyoming framing, ping, and write timeouts([1c5bbcf](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/1c5bbcf9b2176bd510794f9c514c1b821fe6a41d))

- bound catalogs, dates, speech body, and news fetch (3.5)([2d21a2c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2d21a2cdc41742b5ebf6202c6856120dd50a3fcc))

- keep PT quarto bedroom alias past number-typo gate([006873f](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/006873f4169df48e35c2ee67ece7c924d09d3b9f))

- restore fixture aliases and Assist rows under 3.4 caps([c166f43](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c166f437b84cbbbec18e6b7d91c102b42a47d5be))

- bound parse budget and scale home resolve (3.4 / R-07..R-10 / Q-12)([a554fb4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a554fb4c5c2b7e3974e24a1969065c95a3674e25))

- register trainerYoloConfirm in the Lotse chrome generators([c221514](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c221514acb7d07b07a6c048ea5a2f4839dc364e5))

- harden trainer consent, sessions, and tool budgets (3.3)([9cccc92](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9cccc922878abb7fbcacab79458ba9f0435e63eb))

- ship latin-only IBM Plex for the CSS budget([ef8171b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ef8171b5c8ba555816bf7558c5b485eeab1968db))

- keep default installs private (3.2)([73511ed](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/73511ed237c5b4e1594cb71051c9f80ac2da9f52))

- gate HTTP capabilities before the body (3.1)([ae0c9db](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ae0c9dbbbd6b711253862b55f4c54cd46c57e5f7))

- keep media pause when vacuum shares a room alias([3fde729](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/3fde72998ca6c0e578f66b6d28742fcc8b852aab))

- cover halfway, vacuum dock, button press, clear rejects([5d2bc31](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/5d2bc31cd48049839c62fb4ce6a58e8de478ab6f))

- speak domain verbs and fill step/position replies([3dc86c5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/3dc86c5cf38ee654f0ea05b9365b185bbe9cd8df))

- ask when calendar day slot is not an engine weekday key([97e4138](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/97e413876f8dee99a57241c00debb8d867da0fcb))

- answer date, weekday and clock in the engine([a16e810](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a16e810cc52af6b029a6f8e500bfa345bb793278))

- answer date, weekday and clock in the engine (#442)([1475d4d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/1475d4d66d68a349670a9aaae5988037040bfe95))

- prefer named climate and lock over sensor table([a56fd94](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a56fd94e235652b79ab7e44263654a35121e32a9))

- answer sensor questions from device_class, not covers([9cbd2df](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9cbd2df1660e1a15785845c13c9606d5efa83925))

- **parser:** prefer calendar over list add and tighten OOD gates([7fc9034](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/7fc9034a989b2d8de6afa1290c6ceaded088dac4))

- **parser:** restore dual lights, named status, and follow-up polarity([52466d8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/52466d843b40474c0d9e29c074779864f0508855))

- **parser:** carry clauses, lists, and satellite follow-ups([2ce44a1](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2ce44a15497891fe05d612d6afa6cd28784f5a31))

- **parser:** restore relative volume default and clock-step mood([9ff9732](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9ff97322bc5109626376a0a1936a01ecaa7d217c))

- **parser:** typed quantity lexer for signs, durations, and relative temps([7d123de](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/7d123deb29b54eadf393be048931373175fdb755))

- **parser:** do not wipe named fans or switches for a free light word([3c3f3a0](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/3c3f3a0fe1ef5ec61baf0f841ee5350159b5d737))

- **parser:** keep fan/washer when free light echoes the name([e8cfd84](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e8cfd8442ceaf6715c1b52bcfef3ee28a4e479ba))

- **parser:** keep named light fixtures without dropping cover pairs([a24f42f](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a24f42f35789b815d4268d304c2f627cf8b1301f))

- **parser:** keep named fixtures, timers, and group labels under linking([cb06784](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/cb06784b5fa26beef452a2e0227f3c4811bf16ea))

- **parser:** keep group labels across packs and serialize overlay suites([3109799](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/31097992a373202b958ed60b6b541809a1c0c2ab))

- **parser:** promote room-scoped fixture links and relax overlay budget([2f35f57](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2f35f57b2dd188bfec2adf685bb9975ba0d80dc7))

- **parser:** satisfy clippy and speed compound expand([eb0795c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/eb0795cb8171c32bc6416b2ce087bd5597910eab))

- generate UI wire types from Rust and drop gaps overlay([d280708](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d28070898e2c545d6bd1ee61908b3c76f55d932c))

- sync new chrome keys into every operator locale pack([581c9d7](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/581c9d7f128997699a1051f4acd3cc2533732a87))

- split UI locale packs and tidy operator chrome([6f0eaf4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/6f0eaf4684c94fba82a914904bfd5865ffd3a42f))

- **parser:** harden entity linking for multi-room light commands([99a3abc](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/99a3abc1f218aef273225bbf112a80942b5ed718))

- **parser:** prefer longest entity name spans when linking([41e9377](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/41e93772e6630abe2c2cd227ac0d452a1a26d06f))

- **fr:** real household phrases for clock, weather, undo, explain, teach([bebae45](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/bebae45a4eb081f249188695214fe5b8aa5fc9f6))

- **fr:** accented, gender-neutral French speech and fr failure strings([4e6a54e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4e6a54edafd1e91135f389e7fdae6d2f90918573))

- sync emptyWhenRule into every operator locale pack([ee5874b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ee5874bfef26b2636ff172efa4b3eaa939d7c399))

- finish 2.16 wizard titles, contrast, and CI fixes([bbaf939](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/bbaf9390ad8e71b234d2ca6b1b59b84b3a54965e))

- correct operator UI behaviour across home and rules([0f3afc3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/0f3afc38f6d4baf643a94faa605f837c2b2856e5))

- lighten LLM model-list chrome under budget([3ea25ce](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/3ea25cecbcb20c9ef14642f3517f483cf29711c5))

- surface engine errors in the operator UI([ee762cf](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ee762cf693e690cd5ab6483707cb5200997c9d54))

- wire LLM Load models, Retry, and API key chrome([ab1a9db](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ab1a9db2df750d491af3acafce83fdb8bcada974))

- harden integration unload, proxy, and config hygiene (#428)([933c5ee](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/933c5ee56b91a7034568aac6102f2571f97cbb4e))

- add Load models, API key required, and Retry chrome([1a34b4f](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/1a34b4fa8f68ae59ec9cb3d2faefa0807b6f196a))

- derive settings draft without a sync effect([dc1bc12](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/dc1bc12061a7d7868c51d45cf40dc46b94ef1ffa))

- register data-layer chrome keys in the operator catalog([a690241](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a6902414586fa79dbbf08c365d46c8f8bc2478d0))

- keep UI drafts separate from saved state([c85380c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c85380c06c46d8af7efc965d00e6d9d049bf93f2))

- regional packs inherit from their parent pack([c44e1c9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c44e1c991c547abbdc798b97c93b18e17eafc95c))

- harden Assist LLM tools, history, and stream retries (#427)([7fdf41a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/7fdf41ab17006bb6c56b62d1e0562451c0044ec6))

- stub aiohttp before settings-cache unit tests([ceb65ce](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ceb65cefa5c62bd31d8e8623c5d35562282b71b8))

- mock settings PATCH in the HA test engine([4e1a234](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4e1a234c39afded5a8cc9ba513c21bee209f3c3c))

- patch settings and tolerate newer engine fields([23320c8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/23320c86d1dc8478334c647fdd8065de39e6d3e7))

- register language-tier chrome keys in the UI generator([aa1d28d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/aa1d28df7653d0c5d68c9af2317e40f445b3cbf6))

- add English fallbacks for language-tier chrome keys([7f50f98](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/7f50f98c88b248f1a76db97dd206c98a18af6669))

- show experimental language switch and default pack in the operator UI([6170f68](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/6170f684954ca5597a765b4c11b548099d11bdc6))

- speak timed calendar events with local day labels([5b10913](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/5b10913ea8eff4bb35245e24433ec094fcb619c9))

- hide experimental Assist locales until unlocked([fcf4fe7](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/fcf4fe783d0bfa0d79c0915e9281fa21569252b2))

- tag units helper with H-05 for CI re-run([0eda4a6](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/0eda4a6a15a365b14032d7b318cc2d5c9e1bc48f))

- keep units ha_real import at module top([3529187](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/3529187e5de24f2f9d1deb0c02e1f7b50b906d98))

- map named devices to real Home Assistant services([71a1843](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/71a1843583c7645ffcdad2ca0af922179f14a969))

- take temperature units from Home Assistant([61af941](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/61af94104e845fa08e17fceecae3c0878627733a))

- align derived dataset expectations with the safety gates([7adc82c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/7adc82cdab3706baddf9fd1744e2a1d1cf26f6d1))

- reject instead of guessing a target([38effc6](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/38effc60f2c73ac133a22b80d4460f135a70de83))

- take exceptions out of the plan and judge risk by the devices reached([01edcab](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/01edcabf25760eb77f6d9801643a5897cc82cf9f))

- fall back to the configured default pack in speech and trainer routes([be6d63e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/be6d63e280be49890be16ba9ed6f8c7f4e2bcc52))

- bind the default pack when no language is configured([1c17202](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/1c17202b9fc7f36fa1971bdff7000af5a43af5e4))

- **parse:** thermostats are not lights, and heating beside lights keeps its own device([4e2e49a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4e2e49a6a04a272d6bac7b3ca1a7475231679e4f))

- generators write what is checked in, CI diffs the whole tree([0461bad](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/0461bad027722bf0efecb25e6f87e18a5ec9f0d9))

- Hungarian particle verbs take their direction from the particle([babf597](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/babf5978cc2c718d91768aa472b70db7a290ca03))

- drop teach and undo phrases built from command verbs([9e3b1b5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9e3b1b5c9aff17bb36a1650f9d02f728af71031e))

- read a clock number as an hour only when a clock can show it([d48d86b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d48d86be4667037cb0cbc86ef0f5fdbbf6c2d7af))

- only positive present-tense commands change a device([6735f6b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/6735f6b253a8f70bf9d4df5ebc0f7a14c72c33d6))

- ask for the model list only when the operator opens it, and only through the engine([02c8524](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/02c8524410032c9fc3a4c994b3035b3de244e6c1))

- save only what the UI loaded, and leave the wizard without writing its draft([9cacfea](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9cacfea4fc31145bce6b0eb7933e1818a92c7881))

- keep the user's phrases when a language save names no phrase list([d4d8c4c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d4d8c4c35cc2b0841538f08d6d869b5e9acdb151))

- bind both ports first, stop on SIGTERM and SIGINT, and bound HTTP connections([77ab19a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/77ab19a8204a73a5b38ed2f7defda2897acbd941))

- reject a spoken number that cannot be added up([188c7b5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/188c7b556dec8b8d78139d50fa8d49e05d46d28a))

- treat an open question as a state machine([6dc9c00](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/6dc9c00f8c330404489133409fc8647da1bce955))

- send the stored LLM key only to the stored base_url([459b4e7](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/459b4e73befab837751b3af8bd6b3618ea07bbe7))

- check a settings backup like the write routes and restore both files or neither([0874af9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/0874af9a756c184a9e82dcf1adee595772b5465d))

- move, delete and create calendar events without losing data([a9f93e3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a9f93e3b0ef02726ca59274f5c7cf4e63459d6bc))

- give klar_nlu.json one owner that never overwrites an unreadable file([b0941d3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b0941d3ec9ae56e5f0e6247595ff0e403e3eafb4))

- keep rule and routine scripts running when they are not exposed to Assist([0e57279](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/0e572799d0b2f3273130b9a86177b8fb1114a6b1))

- bind the engine session to Home Assistant's conversation([e2d44e4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e2d44e4028aa5b2fec77e064c0e8a77228fc2b7e))

- send every plan through the safety decision([63c3b05](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/63c3b055a11f378abd7f901030bd7b227b79e3cc))

- clear the staging url advisory and refresh the web packages([626766d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/626766d1a424e3581584e05d78e640f4019e870d))

- keep current temperature and window questions off the wrong device([e0737f6](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e0737f6339d9ebb2448e3c7e26d9bee9b02cb0a3))

- keep the satellite follow-up label in the operator chrome source([0f90869](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/0f90869187b450e87665eb28b96d4f54c13755c0))

- name the satellite follow-up toggle in every operator language([9ce2955](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9ce29559adbfd71275fbd1e9e44e6ef3eceb0c8a))

- close the satellite microphone after a finished reply([0ffd446](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/0ffd44629efc4e1f98eff53ffbf1e58f9eb7f6c7))

- leave mixed reminder times for the default agent([df0f3da](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/df0f3dab261f1f6bbf5ccd48c0c15de134fc17f9))

- keep the media parser under the line limit([2a08f4e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2a08f4ee53efd6eb1844843217c4f704ae0ea67c))

- speak the local clock, set reminders, and play on Music Assistant([c340b8d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c340b8d854e1c906819a67cc64eb255936ff56b2))

- **speech:** skip personality cue on non-executed replies([6a32636](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/6a326361706d7f220b763570c17de90c171c0931))

- upgrade quinn-udp past the truncated datagram spin([ba0042a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ba0042a9c949173b570d74ae3750339b9d60dd94))

- run a French script whose name contains a media noun([3eca2b5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/3eca2b5df6c582608fd75689ee58ad9fca5be327))

- prefer the heard floor when Küche matches two floors([ab88863](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ab88863fb792e0dc6aa9c8b41ae057e64b443bef))

- upgrade quinn-udp past the truncated datagram spin([79763e5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/79763e5e1128341d21f0aa370ec3db2b0a627bf4))

- speak a sourced fact once([6bfa4d1](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/6bfa4d1c26507ef3383a21f04ddc1bde6196fc67))

- answer country size and office holders from Wikidata([9f2e0b2](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9f2e0b270c65bc0741244ac6de30dc1899448da1))

- read the news story that was actually named([e1a33e4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e1a33e432ff26ac30f48a5199be121bb713ce7e4))

- keep a news briefing playing on the satellite([31ac0c4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/31ac0c46895efa65d9e65f30b26a969a42de759c))

- answer factual questions from a current source([c4b2a6c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c4b2a6c8ba964ed206ed1eb47622389e9e7682fe))

- read the named news story instead of asking what to read([c85f739](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c85f739a6bfb6a748517d27cf16a1e5b0278ca57))

- close room suggestions that already match([b85dae6](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b85dae67edf77bc2520ca66262a350274dce84bb))

- keep a news follow-up when the reply names a topic([baea473](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/baea47396975cd9266777a068a0798e1022e8a7b))

- keep the German pack and draft router under 500 lines([1005aa1](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/1005aa1373b44da0f2cb8909b8665ac1b43d3a43))

- translate news feed settings in every Assist locale([d03c0de](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d03c0de5859ae333bd502935b4667b7095c71736))

- ask which floor when one room name matches several([8637d1a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8637d1a76e0e8528acf1ce88ad329024cda3a839))

- follow Home Assistant 2026.11 entity names([a94e042](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a94e04280bdb8e0770a6f833b5637fd75b9a6cd8))

- **speech:** plural room phrase for many lights; capitalise device-led replies([0aa02df](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/0aa02df104a0ff610a85924be40aae1c79e79c22))

- device named after its room no longer switches the whole room([edaa47b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/edaa47bb3094c26803d97d3a5bca516fc1aff4bf))

- room name inside another room's name no longer matches both rooms([61f8a15](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/61f8a1578cace749105c8902b5b5e0ba82d8e4f8))

- everyday commands, vacuum off/stop, all-lights; add regression tests([15b8a16](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/15b8a168c715c03fe9f0654dec6bb32891c82e8f))

- **split:** split restated verbs into separate clauses, with or without 'and'([be91b6a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/be91b6a3d9f6ae2de4bbbf917152fd5187cfa762))

- run Actions jobs on Ubuntu 26.04([eec33ca](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/eec33caeb2e2619ad9d123fd7be755876c9b48b7))

- pin Actions runners to Ubuntu 24.04([9b62251](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9b62251d87eeefb1c687ce4fdb4b4e914bf8cd70))

- keep forecast units and answer window questions from sensors([96f0a02](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/96f0a02592a4ec88c0c03031cfeb52522829f2ce))


### Documentation

- **release:** point the version pins at 2026.12.0([cd9dc20](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/cd9dc2085a2767d5b8363742c9a5e97b4852bbd1))

- bump alpine from 3.22 to 3.25 in /docker([48f15d3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/48f15d34816fdf117a334ebf341e354d69c4cf06))

- bump alpine from 3.22 to 3.25([fcb1e68](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/fcb1e6846ea2eb4d34d69a84ac070dba2df612f8))

- sync API, versions, and release claims (5.5) (#464)([a9eb7a0](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a9eb7a0ddaf43c255362ea3e4228d4f0f263ad25))

- describe language tiers, the experimental switch and the default pack([a2933e3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a2933e3ee885fa39d8e0bde42ca232c56b149d4c))

- name the generator and lint checks in CONTRIBUTING([def1feb](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/def1feb1076a47264cba12e62a0c4ba31c877470))

- say that a language save without custom keeps the phrases([09de033](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/09de033997f4b69275bb50e12d310d38f2100025))

- bump rust from 1.98-bookworm to 1.99-bookworm([2b60695](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2b606951d7a608954a55fdaabb4ab61a604812d0))

- point Klar installs at the Home Assistant Marketplace([cc66099](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/cc66099cc7d11167fae3b8828f0a43b67e4bf11f))


### Features

- let Assist keep a chosen subset of language packs([da63381](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/da633819c3f6595382b0654eb28eda201f310282))

- promote every compiled locale to reference quality([96222ae](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/96222aea3748f601b831bf28bd20f4d543cd3bf5))

- guard focus, the ADR 0003 boundary and module ownership (6.11)([85c5ac3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/85c5ac3c6839760740872ffb29f8438498a7519b))

- gate the held-out benchmark and compare with the Assist default agent in CI (6.10)([7980665](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/79806655b1fe9091b81b4b9e9c980a68f12c0c86))

- treat generated packs as data with one-file phrase fixes (6.9)([98f85e9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/98f85e961551edef308604feeb930f54c0adc427))

- local result metrics with weekly top rejections (6.8) (#472)([38b6bc9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/38b6bc92afa5d7ec8305111a50d9845c8b7cfe1d))

- put locales that fail their minimal pairs behind an experimental switch([50411fb](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/50411fb2fab3e4af71666125ca11423a90a1ba81))

- answer date, day and time queries locally([ea98f04](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ea98f04083f996a04c94b0330a2c1d07a729e406))

- **lists:** remove items and name the item in replies; fix vacuum wording([8623d1d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8623d1d05520be7ec0289edd2ef316714b9e7e90))

- read a news briefing in every Assist language([3543ac9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/3543ac94c42c70b4812b0bad2d93d8ab961c46e3))


### Miscellaneous

- merge main into staging([8c01a98](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8c01a9828da6811fb5edf66661894523dde9cf7e))

- name dispatch.py as the Home Assistant intent runner([dba5352](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/dba535225d2c77fda70174f799cf02b9589e620c))

- bump serde_json to 1.0.157([5fb137e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/5fb137e7dbbff0b6d627a03964fc9fb4aea7877f))

- **ci:** raise the toolchain to 1.100([a3937c2](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a3937c28791647f6a5530d652589250bdc49e0a7))

- allow 8 kB gzip for the journal hint clause([38f58a2](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/38f58a226bcad51683fe0fc6c5bf820adc81130e))

- **test:** give full_home full tiers more nextest headroom([bed9e2a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/bed9e2afd1f80d563b7f73f9969cdabacffa8492))

- rustfmt policies and raise JS budget for CI([9013a4c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9013a4c817506ec9620989ff9069e30347e1b04a))

- allow 1 kB JS for data-layer chrome strings([ceb788b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ceb788b025b2fa4bc27585e0c70f2eb5e0406f97))

- apply the open Dependabot web updates on staging([b83e0a3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b83e0a3292bb2f793654b5849b4b28d75ecab21c))


### Other

- Keep parsed reminder confirmation speech([56bcafc](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/56bcafca8abd1cbda11f208888ede3a945bf06b0))

- Resolve artist before playback and stop wrong matches([e72267e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e72267e5185ab8f03d2ed0f0fe6314675511356d))

- Correct fuzzy artist names after Music Assistant failure([90856d9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/90856d9c1ea38d32aa71099456b64c026e59da4c))

- merge origin/staging into entity-linking([c005298](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c0052986a8e5f9890d6e79a79fbebfe457c44247))

- merge staging into entity-linking([ab351d7](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ab351d7bb54149167a8966447ecf293f86c63eee))

- merge staging into entity-linking (includes #428)([e4bb4bf](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e4bb4bf46b97f3984649c7b2f8166b32494d962c))

- origin/staging into web data-layer([22bd04e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/22bd04ee2b9fea47be68523679a2b96f2589016f))

- merge staging into units-as-data([a309c8a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a309c8a360271df586c2d99dd6c8c3270b9d940e))

- merge staging after typed dispatch([73f15d2](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/73f15d2c564bd2b43629538c78bd33ac014a80ce))

- Read and ask about the news in the language of the pack.([014d9d4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/014d9d4cb17038852203e46de2007639177b5bc5))

- Keep news follow-ups and topics on track in every language pack.([b40c1b9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b40c1b9fa9a5ed9b4b97dd01c9cf6d39bc34c41d))

- Keep the news parser under the 500-line gate.([59edced](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/59edced4f1c22cd25f7e6bec0ff9b9252ed05755))

- Keep news follow-ups on the story just told.([8687359](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/86873597d3c66680f50d41725a8311eb93ba9b9a))

- Pick newest staging prerelease by date([616bf02](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/616bf02f1eb5f12ad24155af92e210bd6249d6d3))

- Normalize spoken reminder numbers before Klar parsing([c411b16](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c411b16f1087ea82a2afe6a00cd1b46c03a61d58))

- name every device in multi-target replies & fix window and German clause routing([4aab490](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4aab490a73c089a2a8b25186bfb81876b8750d3a))


### Performance

- **parse:** check room and floor names only for labels that were said([47bd6df](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/47bd6df32cf0dffbcd52f7e1544ee278c33a6654))

- read the home's names only when a sentence holds an exception word([ace486d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ace486dcf6362b7810b3114a4122b36f855d969a))

- score each clause domain once([9afa915](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9afa9152ddccfcdbd73da41c577993118d8d42b5))


### Refactor

- keep the engine lint-clean under rust 1.100([379eb63](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/379eb638372598fca6f57ff9cd3bfd13f157d1c7))

- box the loaded overlay so the read result stays small([ba1150a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ba1150a9fda3d9d44fba38601e9945b0cc8c338a))

- **split:** tidy restated-verb helpers([988efbd](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/988efbd63589d2cb5bb775eadb95fa8c384ec548))


### Styling

- rustfmt request_budget R-09 helper([406ba08](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/406ba084b7836c22448271474b932815170c42b0))

- drop the leading blank line rustfmt rejects([0357107](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/03571076ced01bc6d876f6434304e0d96021cc27))


### Testing

- natural French sentences, and the engine fixes they exposed([dd78d2f](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/dd78d2fd0589e99bc94ea830daae571fa67451ea))

- treat the French hall-light gold sentence as a hard case([aaeb251](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/aaeb25139f25ad2284f9441f58561230dbafd935))

- wait for Assist pack names before choosing French([523f46c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/523f46c6b1e65aa71e99717a52fe05efef9b4198))

- keep French two-clause commands on their own targets([ad24148](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ad241489a436c9367bbad7d195d479861871da3c))

- gate gold natural sentences for every locale([fa5e7cd](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/fa5e7cdd7269ba2aea83539dd92320fc1be26c8a))

- advertise de-AT and de-CH once regional overlays are stable([726ca99](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/726ca99678a8831e6d8367138b2c0885737af32d))

- scratch directories from tempfile instead of pid-named ones in /tmp([0430db5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/0430db579c1c564e575d4af7e4dae9667a1d26ed))

- one version across crate, lock file, integration and add-on([6e2601b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/6e2601b282adef827dd236c20b5cb4f32c39f05a))

- check in a browser that typing an LLM URL contacts nobody([fd74388](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/fd74388a191ccc8885f6097cf98d56f52b731bd4))

- cover saves while the phrase list is still loading([b9e0085](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b9e0085c23287cac7aeb850199dec6710b98684e))

- build the overlay request with an explicit phrase list([6d388d7](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/6d388d7fee9d36dc9c646f31241eef3cf3036fd9))

- check in a browser that a phrase survives a lexicon change([2f579ee](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2f579eea0ab2e2877532893bb537e69c30557297))

- start the built engine to prove ports, signals, descriptors and deadlines([1633824](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/163382442ca62211fde78674efcccc23c07ae287))

- build the restore fixtures without field reassignment([66d3745](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/66d3745adde88c89f0a69fe433eb40adbe5a7d12))

- drop the source-text checks of the web UI that behaviour tests now cover([f66f7df](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f66f7dff7fa7d600373cd5d9d608ddd410f76af1))

- add a Playwright smoke test of the built UI against a real engine([bb50223](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/bb502238ce5851817637f7a4ea65ce992878b08d))

- cover the Lab, the API client, i18n helpers and save feedback by behaviour([1542307](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/15423073d314731121d4d96030c381920bf27ca2))

- cover the setup wizard and the app chrome by behaviour([e57e313](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e57e313d2b5e8a7d66e53e17b23667a782c4a89e))

- add a Vitest harness with expected-failure tests for unloaded saves([0e084f9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/0e084f90c687cc247d57adaeb647964c2bb59e6f))

- cover the overlay store's refusal, fallback and version paths([85b69fc](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/85b69fc26672cae3de1616515d10a0c90c51419d))

- report regressions and fixed baseline lines in one message([d705574](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d7055746807b11ff80be8faeaaebb5d155d15bbb))

- add a collision home and a must-not-act corpus with a baseline([2486414](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2486414528a78ce73d69bf2d6789486ef5f9c8a5))

- run the integration against a real Home Assistant in CI([3f38c8f](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/3f38c8fa09cee2eb2f0c5db14e21cc23355fe81c))

- **split:** move splitter tests to split_tests.rs to stay under the 500-line gate([18c20ce](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/18c20ce58d6f34fbcf02e07868c2181b9d53fa1a))

## [2026.12.0](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.11.3...2026.12.0) - 2026-12-27



### Other

- Merge pull request #526 from FABBricate-IT-Solutions/dependabot/npm_and_yarn/web/main/npm-patch-416a5ce2d2([e13525d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e13525ddb78f55d172ed2bf241d40f075811e029))

- Merge branch 'main' into dependabot/npm_and_yarn/web/main/npm-patch-416a5ce2d2([36bddf4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/36bddf4f15679a50c91817ac12c90304f02b1fab))

- Merge pull request #527 from FABBricate-IT-Solutions/dependabot/npm_and_yarn/web/main/npm-minor-94702c904c([73c8480](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/73c8480ff36ca3497d808e01fe3faadad54fd0bc))

- Merge branch 'main' into dependabot/npm_and_yarn/web/main/npm-minor-94702c904c([41b1578](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/41b1578ac206bfc9eb8841b14314fa829b4658a7))

- Merge branch 'main' into dependabot/npm_and_yarn/web/main/npm-minor-94702c904c([d7c0678](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d7c0678e4bdecf1641614a4568b25e1b440ef022))

- Merge branch 'main' into dependabot/npm_and_yarn/web/main/npm-minor-94702c904c([811ed0a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/811ed0a5814ee83a6fc4af354ca3c4b8a4557109))

- bump the npm-minor group across 1 directory with 3 updates([d8108b5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d8108b585d90971889be61afa977eae63b6f2bd9))

- Merge branch 'main' into dependabot/npm_and_yarn/web/main/npm-patch-416a5ce2d2([bd621e2](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/bd621e29cbe983d592f048a2fc86e0dfafdc35a9))

- Merge pull request #534 from FABBricate-IT-Solutions/dependabot/npm_and_yarn/web/npm_and_yarn-eecf901934([a08f754](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a08f754d6e87001f21e49c8c833660d7e19e93ed))

- Merge branch 'main' into dependabot/npm_and_yarn/web/main/npm-patch-416a5ce2d2([5114ef7](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/5114ef74e996d3a6be2f7b64b992321cd3a43255))

- Merge pull request #530 from FABBricate-IT-Solutions/dependabot/npm_and_yarn/web/npm_and_yarn-bbe0e13c1d([edb2568](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/edb256870572d6a4ff2d3d695f31048d5c69ae68))

- Merge branch 'main' into dependabot/npm_and_yarn/web/npm_and_yarn-bbe0e13c1d([4a57cc0](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4a57cc0fe9ff52ee5315e522d0962efae328094d))

- Merge branch 'main' into dependabot/npm_and_yarn/web/main/npm-patch-416a5ce2d2([3a6e72b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/3a6e72b56cff776d05c41d5fe93a626948f1e126))

- Merge pull request #524 from FABBricate-IT-Solutions/dependabot/cargo/main/rust-patch-ebaa388f55([c4ab5a5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c4ab5a5f3155076a8c2eedabd3e776412798d830))

- bump the rust-patch group with 4 updates([06e44d5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/06e44d55c8f814dbfb23470db315328e8e7f4b3c))

- bump the npm-patch group across 1 directory with 3 updates([c35358b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c35358b99302d8a50d70a250305ce41ac5df0e84))

- Merge pull request #504 from FABBricate-IT-Solutions/dependabot/npm_and_yarn/web/main/npm-minor-5e6a685504([9f5ceba](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9f5cebaf0dc06e985a19d230509ed0a71e6628bf))

- Merge branch 'main' into dependabot/npm_and_yarn/web/main/npm-minor-5e6a685504([1564b4a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/1564b4abc1d6ea0bd2d36bd9ad040fcaa0c6f489))

- Merge pull request #503 from FABBricate-IT-Solutions/dependabot/npm_and_yarn/web/main/npm-patch-5095baeb76([8e9eee8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8e9eee8d8dd630925cbc8e436c3d9f0adf49284a))

- Merge branch 'main' into dependabot/npm_and_yarn/web/main/npm-patch-5095baeb76([395f530](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/395f530e129408ee4e9b32190543df86ae075e85))

- Merge branch 'main' into dependabot/npm_and_yarn/web/main/npm-patch-5095baeb76([a9f05b8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a9f05b82fccb8749d527faf1556d8703367e081b))

- bump the npm-patch group across 1 directory with 2 updates([b03e8c5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b03e8c50bec39af5e71974ce8ef839a5b48eaf0a))

- Merge branch 'main' into dependabot/npm_and_yarn/web/main/npm-minor-5e6a685504([cef9fdc](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/cef9fdc359d1c5c8822e22b781f23430196eee69))

- Merge pull request #507 from FABBricate-IT-Solutions/dependabot/npm_and_yarn/web/npm_and_yarn-678b280d76([5b0b915](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/5b0b9152ab9aeba2215edede50fa346824ee7bfe))

- Merge branch 'main' into dependabot/npm_and_yarn/web/npm_and_yarn-678b280d76([fbd0429](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/fbd04292664479a6119b1e8d058b66303945b947))

- Merge branch 'main' into dependabot/npm_and_yarn/web/main/npm-minor-5e6a685504([529f6e1](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/529f6e12895bf9af50a4b58fce822c47839c90dd))

- Merge pull request #510 from FABBricate-IT-Solutions/dependabot/cargo/serde-json-1.0.157([67fc061](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/67fc061885911c475d1908541d5cd13c4b510137))

- bump serde_json to 1.0.157([4258ce5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4258ce5c8ec3650663b315d6ef6b804e9aef4c99))

- Merge pull request #488 from FABBricate-IT-Solutions/dependabot/cargo/main/rust-patch-6593285197([36fb6ba](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/36fb6baed72d79eb170475697c8f4095822cd8b1))

- bump clap from 4.6.9 to 4.6.10 in the rust-patch group([e18895e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e18895e700a452ca7285a77d81bb63812f95221a))

- bump the npm-minor group across 1 directory with 3 updates([04439b3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/04439b3cc6cac4c53c8a26fe963ae0cdd8ab8ec1))

## [2026.11.3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.11.2...2026.11.3) - 2026-11-24



### Other

- Merge pull request #374 from FABBricate-IT-Solutions/dependabot/npm_and_yarn/web/npm-minor-12ec588354([541e127](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/541e127cb5cbe7125ee522dfafc8aa4c816184ad))

- Merge remote-tracking branch 'origin/main' into dep-npm-374([025e358](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/025e3589140a2f9374f6cb8dbfd034d06e773399))

- merge main so the url 2.5.9 pin clears the security checks([ee3f395](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ee3f39531a64fb740929f52e1f307f6feb69a8b0))

- bump the npm-minor group in /web with 2 updates([7394147](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/739414718fce42faa50a54579147460f0b8666f6))

## [2026.11.2](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.11.1...2026.11.2) - 2026-11-24



### Bug Fixes

- upgrade url past the nested blob origin overflow([9a8643b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9a8643b2077aa0f3e553ad24291d15175143ae51))


### Other

- Merge pull request #372 from FABBricate-IT-Solutions/dependabot/cargo/rust-patch-3f050ccb20([06d867e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/06d867e0004db76a398dc4e00c46874c438771b8))

- bump clap from 4.6.7 to 4.6.9 in the rust-patch group([b9cc444](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b9cc444a9568aa83db9991f714f8d81e8f19a35e))

## [2026.11.1](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.11.0...2026.11.1) - 2026-11-16



### Bug Fixes

- upgrade quinn-udp past the truncated datagram spin([eb32dc5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/eb32dc5b5719b6915a0fc37491c24a582799b949))


### Other

- Merge pull request #352 from FABBricate-IT-Solutions/dependabot/npm_and_yarn/web/npm-patch-9c968aaf24([0eb51f0](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/0eb51f052b8a31ff968447288c28ad0e4645e615))

- bump the npm-patch group in /web with 4 updates([0bd7a09](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/0bd7a098d4852e2755c6f07b146b5b28f2cbd839))

- Merge pull request #355 from FABBricate-IT-Solutions/dependabot/cargo/rust-patch-dbeece9def([e567a33](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e567a3387f02ed052611a46d921b0e4da48a59f8))

- bump flate2 from 1.1.10 to 1.1.11 in the rust-patch group([7180233](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/7180233b025d13c2bc1adbcc3ee7a0e63e667b90))

## [2026.11.0](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.10.10...2026.11.0) - 2026-11-04



### Other

- Merge pull request #336 from FABBricate-IT-Solutions/dependabot/npm_and_yarn/web/npm-minor-2ad8443266([0936569](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/093656923b84086ed0fb9f64e2f94cbf5489d32a))

- bump the npm-minor group in /web with 2 updates([8c5ce58](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8c5ce58bab4121e1715cfd1a75c36cacf115f179))

## [2026.10.10](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.10.2-staging.660cc40...2026.10.10) - 2026-10-28



### Other

- Merge pull request #326 from FABBricate-IT-Solutions/release/promote-2026.10.10([844f01c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/844f01c9015df7e1243eecd4ef7e8341de5b8f60))

- merge staging into main for the next production release([d6152c1](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d6152c15748f1281913d79c5e47c7fc3fb028aec))

## [2026.10.9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.10.8...2026.10.9) - 2026-10-28



### Other

- Merge pull request #318 from FABBricate-IT-Solutions/dependabot/npm_and_yarn/web/npm-minor-9f26ffa250([c72aa00](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c72aa00204c933dafe42712f4cf2a7e11e4a6798))

- bump lucide-react in /web in the npm-minor group([67886f8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/67886f85a4d05d5dd30fd338b399ac8aa09819c4))

- Merge pull request #317 from FABBricate-IT-Solutions/dependabot/npm_and_yarn/web/npm-patch-e6386c2419([1587049](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/158704998afe86f037e98e3e9b03cd45efbfece7))

- bump vite from 8.3.4 to 8.3.5 in /web in the npm-patch group([f4a9500](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f4a9500fcee5d70f457132cec27678fb4183f9e6))

- Merge pull request #316 from FABBricate-IT-Solutions/dependabot/cargo/rust-minor-3a28fe187f([a6e0b8e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a6e0b8edd75521db9d06014de4f2b5005d7a88c5))

- bump tokio from 1.53.3 to 1.54.1 in the rust-minor group([3b756ea](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/3b756ea599b5fcec277bb8926f3fdddd527a6e4a))

## [2026.10.8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.10.2-staging.ac19120...2026.10.8) - 2026-10-25



### Bug Fixes

- keep what as an en-GB status word so short device questions still match([e500ef8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e500ef8d0c39f627f102dd0c0fdf187c7321d454))


### Other

- Merge pull request #314 from FABBricate-IT-Solutions/release/promote-2026.10.8([8303b75](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8303b757fcab305e81519017e94537764c17745a))

- merge staging into main for the next production release([f0710b8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f0710b83ce0558ef76c113caa9a99b1b5a602a91))

## [2026.10.7](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.10.6...2026.10.7) - 2026-10-23



### Other

- Merge pull request #307 from FABBricate-IT-Solutions/release/promote-2026.10.7([0892e3c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/0892e3c73bb2de548e627334cc00e4cec9e37bca))

- merge staging into main for the next production release([d944514](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d944514c22c192ebd8998c87d028af12702ca5d4))

## [2026.10.6](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.10.5...2026.10.6) - 2026-10-23



### Bug Fixes

- bump tokio to 1.53.3 for the unsound advisory([464fedd](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/464fedd24aafa17942bb8f126d018ff762064ae9))

- patch rustls advisories that block dependency CI([b1bfc76](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b1bfc761cc725181650feeae17a3781a386521ba))

- bump tokio to 1.53.3 for the unsound advisory([7e936c8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/7e936c808c58db85975a82e561f91474df5033fe))

- patch rustls advisories that block dependency CI([956bdeb](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/956bdeb39f39bbb57a6076332fdff0d10eb38559))

- bump tokio to 1.53.3 for the unsound advisory([db8e71b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/db8e71b0dee7cfab4432c8778aa756247dbbdb95))

- patch rustls advisories that block dependency CI([c098eee](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c098eee7ef24bd27e564862fe00d1a7bc4124d82))


### Other

- Merge pull request #300 from FABBricate-IT-Solutions/dependabot/npm_and_yarn/web/npm-patch-1715934af3([2720c88](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2720c8801aedd289414ecdc65cc4905754ee4a98))

- bump the npm-patch group in /web with 3 updates([09091a1](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/09091a11557fa445653a72fbbb5fbbc3e1ba4904))

- Merge pull request #299 from FABBricate-IT-Solutions/dependabot/cargo/rust-patch-2d79467faa([7f59374](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/7f59374e3898650c41ab37f4547d56473d687a7b))

- bump the rust-patch group with 2 updates([90927fb](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/90927fb4089988fadaac2fa5f5c1dfe0b752dd42))

- Merge pull request #303 from FABBricate-IT-Solutions/fix/rustls-0.23.46([02740b2](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/02740b23a6935562b6793f8154f4fbb22d5bd562))

## [2026.10.5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.10.4...2026.10.5) - 2026-10-13



### Bug Fixes

- unblock dependency CI on Rust 1.85([be69fb9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/be69fb936161c69de15840925c8b9a52fc67fb0f))

## [2026.10.4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.10.3...2026.10.4) - 2026-10-12



### Documentation

- bump rust from 1.98-bookworm to 1.99-bookworm (#286)([a43d39b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a43d39b484c1474bda11d872a85de9dcd004fe53))


### Other

- bump source-map-js from 1.2.1 to 1.2.2 in /web (#291)([0c395f1](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/0c395f1d2a6371656ffb4d3629f128d9d8436efa))

- bump lucide-react from 1.48.0 to 1.49.0 in /web in the npm-minor group (#288)([70b99dc](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/70b99dc4098b196861340369b364094d5f5261fa))

- bump vite from 8.3.1 to 8.3.2 in /web in the npm-patch group (#287)([a82789c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a82789c6ce70d6af7c2b363791e12a431bdf95e2))

## [2026.10.3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.10.2-staging.26f701f...2026.10.3) - 2026-10-04



### Other

- Merge pull request #284 from FABBricate-IT-Solutions/staging([b1c467f](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b1c467f12a1454713ac2e35874661c8a0c0ee0cd))

## [2026.10.1](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.10.0...2026.10.1) - 2026-10-04



### Other

- bump brace-expansion from 5.0.9 to 5.0.12 in /web([a2efb85](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a2efb853c3f8b3a593186b94660c6017a02e3452))

- bump brace-expansion from 5.0.9 to 5.0.12 in /web([e17711a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e17711a4310f28867166be45d1d7ca6d8ce45c52))

- bump ip-address from 10.7.0 to 10.7.3 in /web([af5de6d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/af5de6dba1f500c567e619cc40610afef2744adb))

- bump ip-address from 10.7.0 to 10.7.3 in /web([e542fc4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e542fc40897dcfde13a759baa2606f7d22e4c326))

- bump fast-uri from 3.1.7 to 3.1.8 in /web([a7e4f4c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a7e4f4c2c4e30b1f72e1e217c8a76121f1bca49b))

- bump fast-uri from 3.1.7 to 3.1.8 in /web([70d1ce9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/70d1ce90312d009bcfc6bbe8005aed77066ccdc5))

## [2026.10.0](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.9.11...2026.10.0) - 2026-10-04



### Other

- bump the npm-minor group in /web with 2 updates([2fb41d0](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2fb41d0c65af4ff5b0207dc6ef720098d535bc27))

- bump the npm-minor group in /web with 2 updates([d1ca1e0](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d1ca1e0690d82c1a7b9e29a2386e5d404f5cf424))

- bump vite from 8.3.0 to 8.3.1 in /web in the npm-patch group([cda77aa](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/cda77aa6bcaf31f2515e261af0ddf3a8267182a2))

- bump vite from 8.3.0 to 8.3.1 in /web in the npm-patch group([5f1536e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/5f1536e352ea0d5300e175e67f145762b16ebb73))

- bump thiserror from 2.0.20 to 2.0.21 in the rust-patch group([eb6b605](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/eb6b6059cedf7865a66ffb8d841e5c943cd00b33))

- bump thiserror from 2.0.20 to 2.0.21 in the rust-patch group([cbe6fbc](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/cbe6fbcc0e4805598bebbc96cb838b7d15ca790a))

- Merge pull request #265 from FABBricate-IT-Solutions/dependabot/cargo/rust-patch-722c7a5dc4([58dc96a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/58dc96af1b0dce34dd8e72df6e4b6a5d9eb338f6))

- bump clap from 4.6.6 to 4.6.7 in the rust-patch group([032ead4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/032ead46e941b6aa40952cd328a39c8e03e8ca2a))

- Merge pull request #266 from FABBricate-IT-Solutions/dependabot/npm_and_yarn/web/npm-minor-7bee64aca0([da0793f](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/da0793fd90807b05992483a549536d2b92022f28))

- bump the npm-minor group in /web with 2 updates([35b7b11](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/35b7b117224314bb79bdea9c921ba1e2687bdd6e))

## [2026.9.11](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.9.10...2026.9.11) - 2026-09-16



### Bug Fixes

- raise parse timeout and stop false mid-sentence status([c844436](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c8444365789b59585bb2bb75149dfa8320bc902a))

- raise parse timeout and stop mid-sentence status replay([1039fb1](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/1039fb190f27a53030f99279165f792049f7a9e5))


### Other

- Merge pull request #262 from FABBricate-IT-Solutions/dependabot/npm_and_yarn/web/npm-minor-d15a6bbb73([27e6479](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/27e64795529b379fb12a6e07e6701efbe9113981))

- merge main (rustls + parse fixes) into npm-minor([89fe881](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/89fe881472525ccfcd38df981392b917f43bf22c))

- Merge pull request #263 from FABBricate-IT-Solutions/fix/parse-timeout-and-false-status([e2dc377](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e2dc37722e63934bd0fe53e1d0b79beb016a545b))

- merge main into npm-minor; keep cn 0.2.6 and minor bumps([6c1139a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/6c1139aec37198bc4bcee2441795d7333ff03357))

- Merge pull request #261 from FABBricate-IT-Solutions/dependabot/npm_and_yarn/web/npm-patch-5812b47994([fdbe4c5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/fdbe4c5e8732ae78bd8d338b04a515e410d4fced))

- bump cn from 0.2.5 to 0.2.6 in /web in the npm-patch group([91aa9b9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/91aa9b9a66adbf3e845718490b44395700989b0b))

- Merge pull request #260 from FABBricate-IT-Solutions/dependabot/cargo/rust-patch-98b7f37da0([12c17a2](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/12c17a2fdb52ab0bac2e19011d409d6a19334fce))

- bump uuid from 1.26.0 to 1.26.1 in the rust-patch group([379b00e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/379b00ec665be321545e4bcbda214ad1a47f27c5))

- bump the npm-minor group in /web with 6 updates([771e840](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/771e840867c4e631455da2f6e166d6f6e44b3419))

## [2026.9.10](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.9.9...2026.9.10) - 2026-09-12



### Bug Fixes

- keep hallway and timer phrases from matching weather stems([cd8a8e8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/cd8a8e8633d4962f25fac7c654d52a1a3bf7fb18))

- drop banned bitte token from weather query stop list([6e34a59](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/6e34a59cc0f1bf6c41efdec86b0b977814f854aa))

- keep shopping lists and OOD weather phrases out of weather lex([02c2ed3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/02c2ed3bec39026546f55ec503b4f66cdccd0a11))

- leave generated weather lists to the pack generator([b70aa0a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b70aa0aa6278f67c794467f355b7c9622795f2f9))

- use Range::contains for night hours([b29933a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b29933a6a8157f6f248e40a5dfa20b3dce1081c7))

- keep handwritten de and en packs under 500 lines([6c52d5e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/6c52d5e3742a33b534d1033cdf13fccb61ceda12))


### Features

- **weather:** parse and speak forecast in every locale([2623e62](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2623e62cb762a79c322797cd728a2b6856b9f773))


### Other

- Merge pull request #258 from FABBricate-IT-Solutions/feat/weather-all-langs([8913939](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8913939292023fafdc8aa42a360e9ff6f64bb4d6))


### Testing

- load weather_forecast in the executor harness([ec9f62a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ec9f62a870d1ab196bdd1719de0948d51c72f48b))

## [2026.9.9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.9.5-staging.1e6593b...2026.9.9) - 2026-09-11



### Bug Fixes

- keep staging Lotse UI when promoting to main([a89fbc8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a89fbc824cc264bfcb8d925fa70da90ca275cbad))


### Other

- Merge pull request #255 from FABBricate-IT-Solutions/release/promote-2026.9.9([8891bd6](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8891bd68c64565b519c239d1f7b9a95168a7d6b4))

- accept staging product over main 2026.9.8([4a9db2e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4a9db2ec054d3dd0c5e44f1f349c47e3ccc11ca0))

## [2026.9.8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.9.7...2026.9.8) - 2026-09-07



### Other

- Compact Lotse on mobile so the chat keeps the screen (#239)([412108a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/412108a46b719769ab5a9942dbdc5adf7c4f5590))

## [2026.9.7](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.9.6...2026.9.7) - 2026-09-07



### Other

- bump recharts from 3.8.0 to 3.10.1 in /web in the npm-minor group (#236)([5796317](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/5796317eb494e56bf3bf64df9d74dea24d195396))

- bump @types/react-dom from 19.2.5 to 19.2.7 in /web in the npm-patch group (#234)([2843919](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2843919682870b03538952dde82adfb47dc54771))

- bump the rust-patch group with 2 updates (#233)([64c715d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/64c715de603a22a551571da7def62edf96daada1))

## [2026.9.6](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.9.5...2026.9.6) - 2026-09-06



### Bug Fixes

- add engineOffline to every Assist locale([eb9146f](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/eb9146ff13591e4fae6e7ebbe7fec8f57da95538))

- fail closed when custom phrases cannot persist([9dbecdd](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9dbecdd91824ab28c60102501021be01277cac82))


### Other

- Merge pull request #231 from FABBricate-IT-Solutions/fix/custom-phrase-live-store([8be8509](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8be850902cd34588d8fad9bdce77efef4b825ed4))

## [2026.9.5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.9.4...2026.9.5) - 2026-09-06



### Documentation

- credit Aquila MIT voice suite([ae99f65](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ae99f6515918f7c5957f5d26a405c4e9602ed0c8))


### Other

- Merge pull request #228 from FABBricate-IT-Solutions/docs/credit-aquila-suite-main([bb721c7](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/bb721c74a85972bd08bcf6e16a282df96419d2e3))

## [2026.9.4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.65-staging.8474bc4...2026.9.4) - 2026-09-06



### Bug Fixes

- keep staging Assist code when promoting to main([684a325](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/684a3254f2c9fde0635b1d677b2452dfc0cc99fc))


### Other

- Merge pull request #225 from FABBricate-IT-Solutions/release/promote-staging([136c27d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/136c27daa457fc74b465501f3b7cba70c7f69098))

- accept staging product over main 2026.9.3([84a77b9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/84a77b99b56feed645c120808896bea1ba0e2a6f))

## [2026.9.3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.9.2...2026.9.3) - 2026-09-05



### Bug Fixes

- apply Debian security updates in the runtime image([4c30cfe](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4c30cfe032286ea8f5373282d2283246d9b9c487))


### Other

- Merge pull request #195 from FABBricate-IT-Solutions/release/promote-image-security-updates([b17384b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b17384b2cace6cc055fe954eb3547b7a5b7ba40c))

## [2026.9.2](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.9.1...2026.9.2) - 2026-09-05



### Bug Fixes

- only skip household weather when a calendar noun is present([3d503d3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/3d503d3d3359564d227e564e06fc6f3fe77daebe))

- keep Assist on the Lab plan and show pipeline settings([53fc5bc](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/53fc5bcbe0e9128995ff5f2ff97505fac67fee2f))


### Other

- Merge pull request #192 from FABBricate-IT-Solutions/release/promote-assist-follows-lab([94132aa](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/94132aae94bd4439b5bc2969eecb23bcba439d04))


### Styling

- rustfmt household weather calendar guard([a5fe09a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a5fe09a913ca74f80f66b5a59a556bf385261a87))

## [2026.9.1](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.9.0...2026.9.1) - 2026-09-02



### Features

- speak named devices in floor and room status([095bac1](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/095bac1f2d7f1a7118ad832304c43f91e09c940d))


### Other

- Merge pull request #189 from FABBricate-IT-Solutions/release/promote-named-room-status([72aeadb](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/72aeadbdd84637f642e91c4461f3503ccb002cfa))


### Styling

- rustfmt the floor-status parse test([7d4df2f](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/7d4df2f915b8fa5893bd32d3531829bd25b1e201))

## [2026.9.0](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.67...2026.9.0) - 2026-09-02



### Features

- let users opt in to Assist tools on the chit-chat LLM([a87a2fa](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a87a2fae58fdac688bbe87ca07296fcabbca28f5))


### Other

- Merge pull request #186 from FABBricate-IT-Solutions/release/promote-allow-llm-tools([6c28793](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/6c28793c83f7af6dd60319cbcb3b54e0c848eb4a))

## [2026.8.67](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.66...2026.8.67) - 2026-08-31



### Bug Fixes

- store stream-published flag on speech extra_data([cf6accc](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/cf6accca3328daa067b59b7819793256ffacf804))

- publish LLM tokens into Assist chat([47108f2](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/47108f216287227caf6e95fd9f69d815c6bf6e8c))


### Features

- stream LLM deltas into Assist chat and TTS([fb8d530](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/fb8d530a0473a5c66035b50cdfc74406b6398dd5))


### Other

- Merge pull request #183 from FABBricate-IT-Solutions/release/promote-2026.9.0([3b3539b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/3b3539bff51146bd8f8ae39e3d4fe0b59a7140ad))

## [2026.8.66](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.65...2026.8.66) - 2026-08-31



### Bug Fixes

- close Assist listen after execute([41491a3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/41491a39b666fe12e660efb15e6b3bc20d874e6c))


### Other

- Merge pull request #178 from FABBricate-IT-Solutions/fix/close-conversation-after-execute([219a432](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/219a43215b708aa17a584b1cb86c4ae0235bf253))

## [2026.8.65](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.64...2026.8.65) - 2026-08-31



### Bug Fixes

- use Option::map for native ceiling fixture tokens([703250e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/703250e13b11581df8e5b765253c49aed2068549))

- close per-language parity gaps and always test all locales([4aa8988](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4aa8988a47adafcbdd53ab419529b172fe480a01))


### Other

- Merge pull request #176 from FABBricate-IT-Solutions/fix/parity-all-langs-ci([a241e2b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a241e2bdd3c14f9039b6f81d73b6771c3a94feed))

## [2026.8.64](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.63...2026.8.64) - 2026-08-31



### Bug Fixes

- speak clarify and guards in the request locale, not German([0c5988b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/0c5988bf8e3ca6a371bfe41f8ef1bb02c4cd2e75))


### Other

- Merge pull request #174 from FABBricate-IT-Solutions/fix/locale-clarify-speech([5584f4b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/5584f4b7122a237a6dbfb3f05ef3beba48859ec9))

- bump @types/react-dom in /web in the npm-patch group([d8c65ef](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d8c65efe8774e86a3303c1ae32e823780cfc768e))

- bump uuid from 1.24.1 to 1.26.0 in the rust-minor group([c744247](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c7442479d391bb0b7e1e0decb03cff7606bcb6ea))

## [2026.8.63](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.62...2026.8.63) - 2026-08-29



### Other

- Merge pull request #170 from FABBricate-IT-Solutions/fix/yarn-canned-if-permission([584f578](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/584f578837b07a38d3e38a0dd9a805b18d22ed43))

- If Gemma still offers a story or joke, speak a canned one instead of asking permission.([ea2fc4e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ea2fc4e875d8e275f9c7ee7de3f004736a27d00f))

## [2026.8.62](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.61...2026.8.62) - 2026-08-29



### Other

- Merge pull request #168 from FABBricate-IT-Solutions/fix/story-and-calendar-session([bec3e4f](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/bec3e4ff3a7ead096e51484ccd04d59bbc64e84d))

- Tell a requested story immediately and keep hyphenated calendar titles off the last kitchen player.([8265969](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/82659696bbe927d28344f0a3098c5bf6930aa080))

## [2026.8.61](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.59...2026.8.61) - 2026-08-29



### Other

- Merge pull request #165 from FABBricate-IT-Solutions/fix/live-story-joke-calendar([228964d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/228964d8b14665131f9151a478451d792801c9ec))

- Keep Guten Morgen from listing tomorrow's calendar.([b20a95b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b20a95ba86f32b7747c735fd811687eda68fde2d))

- Tell stories, list tomorrow, keep calendar titles.([6317f11](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/6317f119d731b436beb87e7bcb2eda2a7695c24f))

- Merge pull request #164 from FABBricate-IT-Solutions/chore/release-2026.8.60([00c8158](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/00c8158a73e2388c69db77e76e9953e1c43b9021))

- Merge pull request #163 from FABBricate-IT-Solutions/fix/live-heat-not-session-volume([8d68136](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8d68136317959d617711363693cc2dc8d6d94890))

- Stop heat setpoints from becoming satellite volume.([6289a86](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/6289a8678e09a029326d0e165e60eb42177d88d4))

## [2026.8.60](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.59...2026.8.60) - 2026-08-29



### Other

- Merge pull request #163 from FABBricate-IT-Solutions/fix/live-heat-not-session-volume([8d68136](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8d68136317959d617711363693cc2dc8d6d94890))

- Stop heat setpoints from becoming satellite volume.([6289a86](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/6289a8678e09a029326d0e165e60eb42177d88d4))

## [2026.8.59](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.58...2026.8.59) - 2026-08-29



### Other

- Merge pull request #161 from FABBricate-IT-Solutions/fix/live-heat-not-satellite-volume([f0c7a65](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f0c7a65cd523dec7801176e00b46376093be9591))

- Keep named-room music targeting off heat and volume parses.([d3add3a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d3add3aa3e3c658360c79b98150623ca03152b08))

## [2026.8.58](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.57...2026.8.58) - 2026-08-29



### Documentation

- add an interactive runtime architecture map([e8aae11](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e8aae119fce178222c663ae0fff1546046d92cfd))


### Other

- Merge pull request #158 from FABBricate-IT-Solutions/docs/runtime-architecture-map([147dabc](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/147dabc16a956afb8934e087b6b4e3317a3fa436))

## [2026.8.57](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.56...2026.8.57) - 2026-08-29



### Other

- Merge pull request #157 from FABBricate-IT-Solutions/fix/live-kitchen-named-room-not-satellite([e93524f](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e93524f733803c31952720b491e9c70c156c5eea))

- Prefer the named-room music player over a global MASS satellite.([660d0aa](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/660d0aa44fc1a388b62e1444a20a218ac1a01861))

## [2026.8.56](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.55...2026.8.56) - 2026-08-29



### Bug Fixes

- play kitchen Alexa and refuse non-TV living-room binds([9ac83a1](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9ac83a18dfb73836c23b49961176a4876e661717))


### Other

- Merge pull request #155 from FABBricate-IT-Solutions/fix/live-kitchen-alexa-honest-tv([f3367db](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f3367db78a12e7a4ce4303fd286e70f4e5a40e4b))


### Refactor

- move area_slots so compound.rs stays under 500 lines([6ae422b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/6ae422bd99c7497c4b464881faf8dc7cd1cfd7cc))

## [2026.8.55](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.54...2026.8.55) - 2026-08-29



### Bug Fixes

- apply heat, relative dim, Kelvin, kitchen play, and honest TV speech([34fdb07](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/34fdb0790f1d4bc98eff98e8090628674dd5fa82))


### Other

- Merge pull request #153 from FABBricate-IT-Solutions/fix/live-heat-dim-kelvin-music-tv([99f0e4f](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/99f0e4f5763bf434d59826e6e3df16216a02b642))

## [2026.8.54](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.53...2026.8.54) - 2026-08-29



### Bug Fixes

- keep bare TV on the Fernseher alias, room TV on the living player([66230d3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/66230d3eae16ac957cf19ba8361ae0c97ab3713b))

- keep clock, living-room TV, and kitchen follow-up honest on Assist([278f4cf](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/278f4cfd85a9d2fcbe235df0f0d195060bc24039))


### Other

- Merge pull request #151 from FABBricate-IT-Solutions/fix/live-clock-tv-followup([1db0ddc](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/1db0ddc5e45c6d1c19a0fd099c70f29a38eaa2ed))


### Refactor

- move prefer.rs tests out so the 500-line gate stays green([7452627](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/74526273bc44c7993a979ffdb5974472f6ecb106))


### Testing

- treat What's the weather as household, not OOD([802905d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/802905d4c52246c8f7c563be074a6b8c3125e568))

## [2026.8.53](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.52...2026.8.53) - 2026-08-29



### Bug Fixes

- restore last-light seed and stop media from stealing TV or scripts([e7493ed](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e7493edcf8eda9addda353ada0466e9b75e8bdbb))

- rustfmt the suite and keep action.rs under 500 lines([f190499](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f1904995466c378424546a86a1c7b0595ea60460))


### Features

- isolate Assist sessions and land the conversation suite([1111544](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/1111544c0f01448aca2169b4ea5bd28255e56888))


### Other

- Merge pull request #147 from FABBricate-IT-Solutions/feat/conversation-suite([162b115](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/162b115d06bcf6ad035cb4f424380c0be65199c2))

## [2026.8.52](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.51...2026.8.52) - 2026-08-28



### Bug Fixes

- satisfy rustfmt, clippy, and the isolated-fallback session test([5748f16](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/5748f16c961521b004b5ccd426ccfdd38a52c500))

- give the story LLM prior turns so egal stays on topic([c49a5fd](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c49a5fd272bf5cde73d8fe6ca5758d824ef0eca6))


### Other

- Merge pull request #145 from FABBricate-IT-Solutions/fix/llm-story-context([afd3032](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/afd3032481135cd2997fad59d6798f12b5b0efd3))

## [2026.8.51](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.50...2026.8.51) - 2026-08-28



### Bug Fixes

- keep LLM story replies in chat instead of living-room status([47893b3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/47893b3fdaa11cb87a7c0054d860094f779d2e06))


### Other

- Merge pull request #143 from FABBricate-IT-Solutions/fix/llm-chat-followup([08bf4d8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/08bf4d8ade981df90782a03f57f6088a0334f14a))

## [2026.8.50](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.49-staging.fcb456d...2026.8.50) - 2026-08-28



### Bug Fixes

- keep the last light so "schalte es wieder ein" works after a new wake ([#140](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/pull/140), [#141](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/pull/141))([484f98d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/484f98d304df69c9d4a4873a4c179c991b33d8ee))

### Other

- Merge pull request #141 from FABBricate-IT-Solutions/staging([01c20fb](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/01c20fb91756ed85cc34dfa4fc39f270ae26d1ea))

## [2026.8.49](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.48-staging.4801af1...2026.8.49) - 2026-08-28



### Other

- Merge pull request #138 from FABBricate-IT-Solutions/staging([015c512](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/015c51201d6f420c9a4e5b446dfe6e078776c906))

## [2026.8.48](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.47...2026.8.48) - 2026-08-28

### Features

- localize the operator UI for every compiled Assist language ([#135](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/pull/135))([c0cbc09](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c0cbc0963c13faaca434c7ea990075171eeca7ef))
- operator UI follows the integration language instead of a second picker
- add SearchSelect pickers for phrases, policies, and routines
- add a six-step setup wizard overlay
- use hash routes and a rail as the default operator chrome
- persist journal tokens for a privacy-safe heard line
- teach a phrase from a miss on Home and Gespräche
- rewrite Graph as a floor/room/device map plus keyboard list
- restyle Lab to Klar tokens while keeping pipeline and raw JSON
- add a Klar light theme (same Plex, terracotta, and square chrome)
- rename NLU-RAG chrome to house context on miss (engine unchanged)

### Bug Fixes

- keep Supervisor-prefixed app hostnames (`xyz-klar-nlu`) instead of rewriting them to `klar-nlu`
- restore Lab Analyze for parse traces that include tokens and unknown fields
- hide dismissed Mapping leftover cards

## [2026.8.47](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.46...2026.8.47) - 2026-08-28



### Features

- parse Assist STT native script and keep LLM replies in-pack ([#131](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/pull/131))([082296a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/082296a6042aa68ee6f1f79e1dc0100393de8861))


### Bug Fixes

- treat ac as cooling and label parity fixtures more precisely ([e4ab033](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e4ab033fce3c3d951ec2a4fc73011def761b21b7))
- close native-script parity gaps for laundry, unlock, and lists ([4896458](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4896458ce112d8d598958d063b96992e75b05151))
- keep German home-graph tokens out of generated packs ([bed41bb](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/bed41bb5238d79a9d4d8e862cd104bc2285fb27e))
- keep music nouns off the TV pool and recover island ASR ([94f57d6](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/94f57d66526a321a8d177586a38992909bb7c407))
- confine overlay, bundle, and journal files under the data dir ([84e7355](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/84e7355d38d215961546360dd31280422027bc38))


### Other

- require a green pipeline before any PR merge ([#130](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/pull/130))([4975f62](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4975f620fa2d6429ffca2be5c2298fdb1b7caf78))

## [2026.8.46](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.45...2026.8.46) - 2026-08-27



### Features

- list, create, delete, and move calendar events in 67 Assist languages. Follow-ups stay in Home Assistant, so “delete that” and “move it to Friday” work after a list without series, attendees, or reminders ([#128](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/pull/128))([2c57f4e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2c57f4e6caf2a39e51c768caea3563e2b38930b1))


### Other

- Merge pull request #128 from FABBricate-IT-Solutions/feat/calendar-delete-move([9309f0f](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9309f0f937be6817c97312e9330802678556bd9a))

## [2026.8.45](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.44...2026.8.45) - 2026-08-27



### Documentation

- bump rust from 1.97-bookworm to 1.98-bookworm (#125)([af96514](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/af9651497d102188391f16aa7246f6e5af380638))


### Other

- bump vite from 8.2.1 to 8.2.2 in /web in the npm-patch group (#127)([ce2e05d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ce2e05d1f07ab98ffdb3abd0fe78101ab9eac2e4))

## [2026.8.44](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.43...2026.8.44) - 2026-08-22



### Features

- localize the HA UI for every Assist locale([a8de462](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a8de46258c2393c2ba4f6c49e0787192e2d33e46))

- add a quiet chime switch for simple light replies([dccb80a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/dccb80a3cc14259c3c55d97e4cea6bfb84cccc19))


### Other

- Merge pull request #124 from FABBricate-IT-Solutions/feat/quiet-ack-main([f6acd98](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f6acd98703604c3b9a0ce64b25afb4f809242556))

## [2026.8.43](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.42...2026.8.43) - 2026-08-20



### Documentation

- spell out HACS vs App vs bundled engine([2125e2d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2125e2dbe6cd553b5765b03fa334f92563d52ba1))


### Other

- Merge pull request #122 from FABBricate-IT-Solutions/docs/clarify-hacs-vs-app([81d6d1c](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/81d6d1c4abd4344f2f2f98a72628b2b37b9d4972))

## [2026.8.42](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.41...2026.8.42) - 2026-08-20



### Bug Fixes

- run the bundled engine on Alpine Home Assistant Core([f91b0c6](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f91b0c6e958eacf861b5c7f7b39e2603ee5ebe01))


### Other

- Merge pull request #121 from FABBricate-IT-Solutions/fix/bundled-musl-engine([4539012](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4539012094d9e5386443f5e907dc6d53f4caebbd))

## [2026.8.41](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.40...2026.8.41) - 2026-08-20



### Bug Fixes

- pack the engine tarball member as klar([3ae4060](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/3ae406053dfec889cc31b6d78b4ffbfe1541d857))


### Other

- Merge pull request #120 from FABBricate-IT-Solutions/fix/archive-klar-binary([2ca0d44](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2ca0d448f477265ef4cf0cb9c117c93d14852992))

## [2026.8.40](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.39...2026.8.40) - 2026-08-19



### Bug Fixes

- keep compound.rs under the 500-line gate([92ce6e7](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/92ce6e7dc9122cca1336f197e77aed9f372190b2))

- speak final TTS and stream it by sentence([6201129](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/620112940e02d0c20187f722cd5c11ac9cad56d4))

- match umlaut rooms like Küche to HA slugs([fff3d05](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/fff3d053b1afbf9ddfafb2683ea18a0f4e05224d))


### Documentation

- show 67 languages and the follow-up banner([e9802c8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e9802c838e917c8539685a4c22a24b5da71ce76b))


### Miscellaneous

- stop shipping armv7 after Home Assistant dropped 32-bit([a262240](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a2622405d3c66895ec9b2ca4ccbafe1eb31e8287))


### Other

- Merge pull request #118 from FABBricate-IT-Solutions/drop/armv7([569a6b8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/569a6b83bcdd547630e9ac8634434730318c816d))

- Merge pull request #117 from FABBricate-IT-Solutions/fix/tts-stream-umlaut([428a2ef](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/428a2ef773bcdbbe9f8860fa8cc10d8e91817155))

## [2026.8.39](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.38...2026.8.39) - 2026-08-19



### Other

- Merge pull request #116 from FABBricate-IT-Solutions/release/promote-personality([a5c0a13](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a5c0a13ec1076449ec8df6c2532b9b7f4a18ba57))

- Merge remote-tracking branch 'origin/main' into release/promote-personality([21125cc](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/21125cc97e6e4926ae17e44f4915cc82705401e2))

## [2026.8.38](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.37...2026.8.38) - 2026-08-19



### Other

- Merge pull request #114 from FABBricate-IT-Solutions/release/promote-nlu-rag([97f6031](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/97f603162ac57d1cfa04b4753ccef581e5bbb2f8))

- Merge remote-tracking branch 'origin/main' into release/promote-nlu-rag([616020b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/616020b3cc1ad42d7046c237100b01ae1d1f7f36))

## [2026.8.37](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.36...2026.8.37) - 2026-08-19



### Other

- Merge pull request #112 from FABBricate-IT-Solutions/release/promote-wiedergabe([3c65d9b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/3c65d9bcf0feef059b5d2ca5d1a111dd4e1f905c))

- Merge remote-tracking branch 'origin/main' into release/promote-wiedergabe([35b1aff](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/35b1affb4d92f6d080f5f8594494d57451cfe6e6))

## [2026.8.36](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.35...2026.8.36) - 2026-08-19



### Other

- Merge pull request #110 from FABBricate-IT-Solutions/release/promote-staging([4cbc4fa](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4cbc4facb509107250789472d0e96010abd566f1))

- Merge remote-tracking branch 'origin/main' into release/promote-staging([4bf2dec](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4bf2dec4a89ff348bf228a1a9bf4652a49d5140d))

## [2026.8.35](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.34...2026.8.35) - 2026-08-18



### Bug Fixes

- options flow 400 on Configure (#108)([1e75383](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/1e753831d7c7d0e7a3409ffa9c2463affb794026))

## [2026.8.34](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.33...2026.8.34) - 2026-08-18



### Documentation

- bump rust from 1.85-bookworm to 1.97-bookworm (#104)([4d5bf80](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4d5bf804d2bc7685d84fcc815cb7fa6837237cc5))


### Other

- bump uuid from 1.24.0 to 1.24.1 in the rust-patch group (#105)([828d1cb](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/828d1cb462e21644b63ab3779cc88a3fe41399c1))

## [2026.8.33](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.32...2026.8.33) - 2026-08-18



### Other

- Merge pull request #103 from FABBricate-IT-Solutions/release/promote-staging([4e5b3c6](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4e5b3c682ee7f2dd3ca39a15ef0146dc6bfd58ce))

- main 2026.8.32 into staging for the stable cut([d572987](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d57298791c7c8fc72ca9af38d24b5355af106ab0))

## [2026.8.32](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.31...2026.8.32) - 2026-08-18



### Features

- add a Stable/Staging switch on main([bb4f8f1](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/bb4f8f13117b79d1477bc288cc85fadcd5fd9c19))


### Other

- Merge pull request #97 from FABBricate-IT-Solutions/feat/simple-channel-switch-main([b106172](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b1061725570f205f4df3ff1b32baeff5faf5b089))

## [2026.8.31](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.30...2026.8.31) - 2026-08-17



### Features

- phrase rules, journal tab, fuzzy compounds (#91)([c226a9d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c226a9dccb21e29bddc1429a2b40e89f462f8641))

## [2026.8.30](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.29...2026.8.30) - 2026-08-17



### Features

- policies, journal, NLU-RAG, and quieter UI (#88)([c651441](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c65144115799bc02ca34b26c0240581e35b87c04))


### Miscellaneous

- nextest, faster PR checks, auto-release on main (#90)([5b9c1fa](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/5b9c1fac3bdcb89787be5803e5540ec6e4ec26fc))

- bump docker/setup-buildx-action from 3 to 4 (#87)([fa42574](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/fa42574b82ac8871a32bb6c7e3cac2c4f68a23da))

- bump actions/setup-node from 6 to 7 (#86)([77aa0bd](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/77aa0bd91526c96524737acdfa38bfdd5f57a460))

- bump docker/login-action from 3 to 4 (#85)([2256dd3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2256dd3c79e41f4faf443c6025bbf3b072183563))

## [2026.8.29](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.28...2026.8.29) - 2026-08-17



### Bug Fixes

- speak room climate from HA state when area get fails([142a7c8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/142a7c8e1ae360c946623e6bffe627249ac31180))


### Other

- Merge pull request #83 from FABBricate-IT-Solutions/fix/area-climate-fallback([d28d7b3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d28d7b3092f7da85f1234168c76f542f464482b9))


### Testing

- mock entity_registry when loading dispatch([6342647](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/6342647c26681b8e24628c03a40ab285e7d120a2))

## [2026.8.28](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.27...2026.8.28) - 2026-08-16



### Bug Fixes

- let HA sync homes and answer temperature queries([ce107ae](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ce107ae4a898325562fb419a89e657d6593a9b29))


### Other

- Merge pull request #81 from FABBricate-IT-Solutions/fix/live-query-sync([faf7cee](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/faf7ceeae83f57432d52d650eab64f5e4085b18d))

## [2026.8.27](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.26...2026.8.27) - 2026-08-16



### Bug Fixes

- accept V2 parse trace tokens from the engine([51126f4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/51126f4ad85c6c2f5a15ca67b385a489ebb73ee1))


### Other

- Merge pull request #79 from FABBricate-IT-Solutions/fix/accept-trace-tokens([0457662](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/045766211c711907793908d788794cf4a58924e9))

## [2026.8.26](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.25...2026.8.26) - 2026-08-16



### Bug Fixes

- match rustfmt 1.97 line wrapping([b616d1d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b616d1da3bd990f7949e818d0eacdab3a8ced9d0))

- satisfy clippy 1.97 some_filter([bfd8b3a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/bfd8b3ad81743290d3e8ae9e709e2245ba43678a))


### Features

- [**breaking**] replace the parse contract with V2 ParseOutcome([5f45302](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/5f45302e4ae0d864d04d5c4fff36c6e1b04e2cc9))


### Other

- Merge pull request #77 from FABBricate-IT-Solutions/feat/v2-nlu-platform([24bcb17](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/24bcb17ed76c326971db80b9002c1a63eae47759))

## [2026.8.25](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.24...2026.8.25) - 2026-08-16

### Bug Fixes

- harden Music Assistant targeting ([f995ccb](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f995ccbcb7642f4e1e2b64b3d47bcf456ba33b83))

### Other

- Merge pull request #75 from FABBricate-IT-Solutions/fix/music-assistant-hardening ([4ff1deb](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4ff1debc270605413e798a630acc6c9eb41c7ec3))

## [2026.8.24](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.23...2026.8.24) - 2026-08-16

### Features

- harden voice matching for ASR errors ([e99b683](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e99b6830008468f6392db9a9e18844f94ac99e9b))

### Other

- Merge pull request #73 from FABBricate-IT-Solutions/feat/asr-fuzzy-matching ([f428df7](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f428df71421e0ed4b8164abd3116a76018fa8be2))

## [2026.8.23](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.22...2026.8.23) - 2026-08-16



### Bug Fixes

- satisfy clippy for media parsing([f38048d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f38048d75331b4e52b539214bbec0024985dcb47))

- format Music Assistant voice control changes([240e577](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/240e577aba55a4418ced07d3527e8ed0866552f7))


### Features

- add Music Assistant voice control([70a943b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/70a943b0670fbea0475012c7c0ae834f6ea54df5))


### Other

- Merge pull request #71 from FABBricate-IT-Solutions/feat/music-assistant-voice-control([9ef246e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/9ef246e6b4a65720561850442915bf7b2e104494))

## [2026.8.22](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.21...2026.8.22) - 2026-08-16

### Bug Fixes

- keep graph nodes inside a scrollable room-based layout
- allow authenticated Home Assistant ingress to save UI settings
- count live Klar NLU traffic even when support-bundle recording is off

## [2026.8.21](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.20...2026.8.21) - 2026-08-16

### Bug Fixes

- include the built React UI in release container images

## [2026.8.20](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.19...2026.8.20) - 2026-08-16

### Features

- add a React operator UI with dashboard, assignment graph, calibration inbox, and Home Assistant sidebar ingress
- record optional support bundles and export Assist traffic as a dataset
- improve German status parsing for dative and plural light forms

### Testing

- add Assist replay datasets for live apartment voice queries

## [2026.8.19](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.18...2026.8.19) - 2026-08-15



### Other

- Merge pull request #66 from FABBricate-IT-Solutions/refactor/rust-structure-docs([bc89637](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/bc89637f56649d8b93f0e4cdb9c100dc2026913d))

- Merge branch 'main' into refactor/rust-structure-docs([13137cb](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/13137cbed9640ee7fe9d345dbc9c45f61b9c1694))

## [2026.8.18](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.17...2026.8.18) - 2026-08-15



### Bug Fixes

- let personality refine sound natural instead of stamping a cue([c37156e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/c37156e95706d672921fba0d655b95f22389af91))

## [2026.8.17](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.16...2026.8.17) - 2026-08-15



### Bug Fixes

- include LICENSE and third-party notices in release artifacts([eaf0d32](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/eaf0d3203a2e7e4932e230052690445e739e721e))

## [2026.8.16](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.15...2026.8.16) - 2026-08-15



### Bug Fixes

- unify room light targeting and harden the parse path([ff33d9b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ff33d9bedad485888dd9570a382a479aa715d47f))

## [2026.8.15](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.14...2026.8.15) - 2026-08-15



### Bug Fixes

- harden API auth and infer action from the resolved target([79dfa13](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/79dfa1331edefd147965cc092edce671f82cf2b5))


### Other

- Merge pull request #58 from FABBricate-IT-Solutions/fix/auth-action-target-overlay([09eead6](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/09eead67210fb3082e0de27d6fdfd3aa4c84c0e6))


### Testing

- cover schalte das Wohnzimmerlicht an([fd455ea](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/fd455ea5acb3a5af2b59a6a73f91fdf263b0ea6d))

## [2026.8.14](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.13...2026.8.14) - 2026-08-15



### Bug Fixes

- speak HA display names and keep compound light status([517bb37](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/517bb3784f528610f52ee9a9a1b06d68b19e1f16))


### Other

- Merge pull request #56 from FABBricate-IT-Solutions/fix/addon-entity-display-names([f4d0080](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f4d0080392145a4d3a18220174266e26dc73dd0b))

## [2026.8.13](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.12...2026.8.13) - 2026-08-15



### Features

- refine NLU replies in each personality voice([1380e2e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/1380e2e6306dddcda5306fdcdd3b5d6d19c7f5c6))


### Other

- Merge pull request #54 from FABBricate-IT-Solutions/fix/climate-speech-refine-voice([f98ee19](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f98ee19596636635e5dca16775f9320edf02ce1c))


### Styling

- rustfmt climate speech tests([8dec09b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8dec09b6ffcb29540bdbca78237be4f6a30d7663))

## [2026.8.12](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.11...2026.8.12) - 2026-08-15



### Bug Fixes

- detect formal news follow-up prompts([af6dcde](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/af6dcde6e9fd3e94c92ebbe5aa51b25d1c6439ca))


### Other

- Merge pull request #52 from FABBricate-IT-Solutions/fix/news-nudge-formal([f38c279](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f38c279d17936ca0fe4bb834f7db297b4bbfa360))

## [2026.8.11](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.10...2026.8.11) - 2026-08-15



### Features

- refine NLU replies through the fallback LLM([5ec1b89](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/5ec1b89c5665426234b0c25d6ebf28ec5e8737f3))


### Other

- Merge pull request #50 from FABBricate-IT-Solutions/feat/llm-speech-refine([22f1232](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/22f12325e470862f13b20acc2299e9083683d99b))

## [2026.8.10](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.9...2026.8.10) - 2026-08-15



### Features

- route news questions through a briefing then the LLM([dec7875](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/dec78757648e80a6f1830e2786cc7603c7818576))


### Other

- Merge pull request #48 from FABBricate-IT-Solutions/feat/news-briefing([284689b](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/284689b3d2f9686c6a897112c89c30a535457973))

## [2026.8.9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.8...2026.8.9) - 2026-08-15



### Bug Fixes

- elide needless lifetime on fallback_climate([b934148](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b9341485a9aa8e483bcffbe11e6aee6ff0f766d1))


### Miscellaneous

- include ENGINE_VERSION in the release land commit([6c7bc7d](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/6c7bc7dd1578baa9b58bc54bdd70d66543e3fec8))


### Other

- Merge pull request #47 from FABBricate-IT-Solutions/refactor/packs-and-home-policy([0ca5ff0](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/0ca5ff0ac60c7542813d6784642e2113100a8e0a))


### Refactor

- extract language packs and home policy from the parse pipeline([483d93e](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/483d93e9379da6e1ff5c33afefe1b1c1c7d3838b))

## [2026.8.8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.7...2026.8.8) - 2026-08-15

### Bug Fixes

- Pick the only matching Heizung or Klimaanlage when the sentence has no room and no alias

## [2026.8.7](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.6...2026.8.7) - 2026-08-15

### Features

- Route casual and special speech to the LLM fallback even when that agent advertises Assist tools
- Distinguish Heizung and Klimaanlage by name, alias, and HA tags

### Bug Fixes

- Treat genitive room status (*Status der Küche*) as the area, not the kitchen lamp
- Set *Klimaanlage auf 20° / 20 Grad* on the AC instead of the bedroom heater

## [2026.8.6](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.5...2026.8.6) - 2026-08-15

### Bug Fixes

- Start the GHCR add-on image through `klar-entry.sh` so HTTP and Wyoming bind `0.0.0.0` even when Supervisor passes extra args
- Allow parse and GET from the Supervisor network without a token so Assist reaches the add-on out of the box

## [2026.8.5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.4...2026.8.5) - 2026-08-15

### Bug Fixes

- Skip Adaptive Lighting switches when expanding Licht, so room follow-ups do not flip adapt or sleep modes
- Take GitHub release notes from CHANGELOG.md instead of `git-cliff --latest` after a `chore(release):` squash

## [2026.8.4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/2026.8.3...2026.8.4) - 2026-08-15

### Security

- Require loopback or token for parse and GET APIs; bind localhost by default; keep addon ports off the host
- Fail engine download without a SHA-256 digest
- Skip LLM fallback when the agent advertises Assist tools
- Filter unexposed entities in resolve, compound, roles, timers, and follow-ups

### Features

- Speak clarify and vacuum replies from friendly names
- Reload the home graph when HA registries change
- Persist custom sentences in the overlay; cap sessions at 256

### Miscellaneous

- Split lang, parse, and registry modules under 500 lines
- Raise English smoke to 99%; add Wyoming, digest, speech, and fallback tests
- Wait for rustfmt and clippy before tagging a release

## [2026.8.3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/v2026.8.2...2026.8.3) - 2026-08-15



### Features

- role tags, natural speech, and CalVer tags without v([2a90d58](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2a90d58))

## [2026.8.2](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/v2026.8.1...v2026.8.2) - 2026-08-15



### Bug Fixes

- start release checks from the prepare job([94433cf](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/94433cf14971c61a5dfe0492643242ab725792c6))

- land release commits without an Actions pull request([4de314a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/4de314a631984ce1a41c3a99c8cece92c81084ae))

## [2026.8.1](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/v2026.8.0...v2026.8.1) - 2026-08-15



### Miscellaneous

- run rustfmt in CI([77e0c95](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/77e0c95c7671af99e55f2b55ec99c943fe55d4e2))

## [2026.8.0](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/v0.1.10...v2026.8.0) - 2026-08-15



### Bug Fixes

- store Assist personality in the Home Assistant integration (#30)([27b4846](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/27b48467b7e7accef7ffa5f9d47335e33eb22771))

- keep room-scoped all-lights and run the parsed entity (#29)([ad298e4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ad298e4d8f2ac3ddf1965e4d5e3191adb8f4c0ec))


### Miscellaneous

- switch releases to Home Assistant calendar versions (#31)([e099c83](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e099c8388927f995fa4ad63337c6f4617af91b32))

## [0.1.10](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/v0.1.9...v0.1.10) - 2026-08-15



### Bug Fixes

- keep und-names in questions and prefer the outlet (#27)([d8d5585](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/d8d5585027d21fb0d2636cfe6d4129ec61309b54))

## [0.1.9](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/v0.1.8...v0.1.9) - 2026-08-15



### Bug Fixes

- pass the device name so Assist can run entity-only intents (#26)([904cd85](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/904cd856aebd043a63dabc184333b9473497fd43))

- do not match aus to the Alles-aus scene (#24)([f3a3bd6](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f3a3bd622bf668c70ee8c9a9d3205eb386a3d92b))

## [0.1.8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/v0.1.7...v0.1.8) - 2026-08-15



### Bug Fixes

- keep one target and replay pronoun follow-ups (#22)([50a2ca2](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/50a2ca285881d57f16f968917ad0d8d7472e828d))

## [0.1.7](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/v0.1.6...v0.1.7) - 2026-08-15



### Bug Fixes

- speak German states and keep the web UI personality on Assist (#20)([f322059](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f32205998c86a1d35e21d75cb1bac9084b686d18))

## [0.1.6](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/v0.1.5...v0.1.6) - 2026-08-15



### Features

- map leftover Assist devices in the web UI (#18)([bc85ce4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/bc85ce45a03bd40d942b2dc2d43c81487017e81c))

## [0.1.5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/v0.1.4...v0.1.5) - 2026-08-15



### Bug Fixes

- inherit Hue room areas so Schlafzimmerlicht hits the Kugel([2ee34c8](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/2ee34c863db6d8e310eeff259131848056cd6597))

## [0.1.4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/v0.1.3...v0.1.4) - 2026-08-15



### Bug Fixes

- resolve live Wohnung lights, names, and English phrases([8fa3318](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/8fa331880af731590b7ffae678adfc222d35a972))

## [0.1.3](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/v0.1.2...v0.1.3) - 2026-08-15



### Bug Fixes

- cancel timers and speak climate temperature (#12)([3449b33](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/3449b338232d885039cc8d26ce6382797a8979a4))

## [0.1.2](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/v0.1.1...v0.1.2) - 2026-08-15



### Bug Fixes

- start Assist timers and match the real shopping list (#10)([e3e6de2](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e3e6de2e16e0678681e1565f49169c2526765a5f))

## [0.1.1](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/compare/v0.1.0...v0.1.1) - 2026-08-15



### Bug Fixes

- German and English Assist speech and rooms (#8)([3b4da80](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/3b4da808fbf07152b60f65bd800337d08621878b))

- bilingual Assist conversation agent (#6)([04a806a](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/04a806af3359c951bc9c8b23ba5cff316471f434))


### Features

- publish Docker images and a Home Assistant add-on repository([e62a715](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e62a71537fcea8551cb6ecab60b9f4956f7cfc9e))


### Miscellaneous

- open a release PR instead of pushing version bumps to main([f38a784](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/f38a784c1cdbe0acfee2ddfcd4fc52b0bc5b8352))

- add CODEOWNERS, a PR template, and read-only CI permissions([7429d26](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/7429d2609a968ba4059f335ebb6acd1677d33440))

## [0.1.0](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/releases/tag/v0.1.0) - 2026-08-14



### Documentation

- shrink the README logo so it fits the HACS info panel([ea8e596](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/ea8e5964c74c462a7394537a8a9920092d2ba4be))

- use a markdown image for the logo so HACS can render it([82b0cd4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/82b0cd4482ffe841886b6a192e612751c462e4c3))

- load the README logo from an absolute URL so HACS can show it([221c2c4](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/221c2c4b1961909e59167731c3ca20faed5b7608))


### Features

- start the Klar engine from the Home Assistant integration([b757353](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/b757353758d1dbe221477ef2b9f3b9aba72610f5))

- add HACS install for the Home Assistant integration([26e6916](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/26e6916b5aa494c2c0e8f495b2b9cc8f3d3e5a15))


### Miscellaneous

- bump checkout, artifact, and gh-release actions([dbf9171](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/dbf9171c913256658580bd20045168a568dc5959))

- generate changelogs and releases with git-cliff([a3cb586](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/a3cb5862c1a448f1312cd41b970e97bf5d222223))


### Other

- bump tower-http from 0.6 to 0.7([3abad97](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/3abad97e4ddde88df77c2ea6b615f0bbb33ecec7))

- Update dependabot.yml([3edeb08](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/3edeb087198c5df40c29022235de65a652dc04b8))

- Publish Klar NLU with CI, security scans, and multi-arch builds.([e4801a5](https://github.com/FABBricate-IT-Solutions/klar-ha-nlu/commit/e4801a53878c5b65a8cf7f940a0f8283cc692e81))

<!-- generated by git-cliff -->
