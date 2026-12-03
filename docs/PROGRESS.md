# Implementation and verification record

The user specification and AGENTS.md govern this project. A dependency entry or
module boundary alone is not a working feature. No production release is ready.

## Phase 3 memory

Implemented: SQLite migrations, sqlite-vec cosine retrieval, versioned 384-dimension
BGE embeddings, conservative opt-in fact extraction, global privacy settings,
per-conversation backend opt-out, temporary-chat exclusion, fact CRUD, explicit
support-model installation, Settings UI, index invalidation after edits, retrieval
context budgeting, and serialized model operations. One shared llama.cpp process
switches between chat and embedding roles instead of retaining both models.

Unit coverage: vector ranking, invalid vectors, stale-edit protection, CRUD,
deduplication, restart persistence, temporary chat privacy, migrations, extraction,
context budgeting, compatibility and hashes. Browser tests cover preview storage
and memory controls; they do not assert real inference.

The Windows native test startup failure was caused by a missing Common Controls v6
manifest on library test executables. The shared manifest now covers those targets.
14 Rust unit tests, 4 frontend tests, and 3 Python worker-protocol tests passed
on Windows on 2026-10-02. Rust Clippy with warnings denied and the frontend
production build also passed. Python was used as a contributor test tool only;
the application adapter calls a bundled worker, never the customer's Python.
The live embedding test is explicit/ignored by default and requires verified fixtures.

The real llama.cpp b11146 + checksum-verified BGE Q8 smoke test passed on Windows
on 2026-10-02: extraction and embedding in one conversation, then semantic retrieval
of the project name in another. Runtime archive SHA-256:
`14cf1303ca9ac3abd94816850532f9f9a69ac66fbaca3776fc6f9061c2fac1d1`.

Remaining acceptance gaps: full chat generation with
a downloaded chat model, model switching end-to-end, robust streaming UI races,
retention controls, and non-English extraction/evaluation. A per-conversation
memory opt-out checkbox is now available above the chat composer.
Do not call Phase 3 production-complete while these checks remain.

## Requested stack alignment

- Tauri 2, React, TypeScript, Tailwind, Rust and SQLite are in use.
- llama.cpp process integration exists; runtime preparation is checksum-pinned.
- sqlite-vec is statically linked, not an external service.
- shadcn/ui Radix/CVA composition is used for Button and Settings Dialog, adapted
  to the existing theme. components.json and aliases support additional components.
- assistant-ui remains unevaluated; do not claim it is integrated.
- OpenCV, PaddleOCR and a separate compatible vision-language model are required
  for Phase 4. No custom text-only substitute counts as implementing them.
- Document RAG, restricted web research, licensing and release updater/diagnostics
  remain pending. The updater plugin alone is not a configured update service.

## Phase 4 started

Added a tested per-question vision router and fixed-function OpenCV/PaddleOCR
worker, with a native adapter for a bundled executable. It checks image signatures,
input/output sizes, model presence and runtime timeout. Missing components are
reported explicitly instead of returning fictional image analysis.

Image attachment storage and chat controls are now implemented. Originals are
copied with generated identifiers, checked by size/signature, scoped to their
conversation, and checksum-checked before OCR. Removal only deletes app copies.
Conversation deletion cleans up attachments while holding the database lock to
prevent concurrent imports from leaving orphaned data.

Current checks: frontend build; 17 Rust unit tests; 7 frontend tests; 6 Python
protocol/inventory tests. A packaging script verifies pinned OCR artifact hashes and must
pass a real synthetic-image smoke test before installing its bundle. The native
adapter never falls back to the customer's Python installation.

This is not a completed vision feature: clean-machine/platform runtime acceptance,
full transitive license/SBOM review, separate vision-language engine and targeted
follow-up integration are still required. On 2026-10-02 the source worker passed
real OpenCV/PaddleOCR recognition of synthetic text through its JSON protocol,
including a Unicode image filename. Paddle 3.3.1's Windows oneDNN executor failed
on the pinned models' PIR attributes; disabling oneDNN uses Paddle's standard CPU
kernels and passes. The corrected PyInstaller Windows executable also passed the
same test with Python environment settings removed, a system-only PATH, and an
unrelated working directory. The packaging script installed the tested runtime
and checksum-verified models into app resources. Windows path length and missing
OCR-extra distribution metadata issues were fixed in the reproducible recipe.
The ignored-by-default native-adapter integration test was explicitly run and
passed (16.89 seconds): Rust launched the installed worker, sent the bounded JSON
request, validated the result, and recovered ATLAS/2048 from the synthetic image.
This is real inference evidence, not a browser-preview result. The bundle retains dependency
versions/notices, model provenance, and matching source hashes; this is an
unreviewed inventory, not distribution approval. Windows/Python 3.13 version
constraints are recorded separately; wheel hashes remain a release gate.
See sidecars/vision/README.md.

## Phase 4 visual follow-ups (2026-10-03)

Implemented the separate Qwen3-VL 2B engine and matching projector as explicit
support-model catalog downloads, with pinned revisions/sizes/SHA-256. Neither
component can become the selected chat model. The shared llama.cpp engine tracks
projector identity, uses offline mode, and switches roles under the work gate.
The model pair was downloaded as development fixtures after the user's explicit
approval; both hashes passed. This did not silently install them in the user's
application model database.

Images can now be selected for chat. Each question reopens and checksum-checks
the original, routes to OCR/VLM/both, and supplies bounded, escaped observations
to the chosen text model. OpenCV-only preprocessing resizes to at most 1024 pixels
before VLM inference; it does not load OCR for visual-only queries. Message history
persists the image ID and filename; selection for future messages is explicit.

Verified: rebuilt frozen worker passes both real OCR and preprocessing smoke tests;
native OCR pipeline checks re-analysis/ownership/tampering; the real Qwen follow-up
test identified a red square, then a blue circle from the same synthetic original
(65.54 seconds on this Windows machine). This is limited functional evidence,
not a general vision accuracy or cross-platform performance claim. The extended
test then passed in 178.40 seconds, switching the same verified GGUF to text-only
mode (no projector/image input) and producing the correct answer from visual
evidence. This does not establish compatibility with other text-model families.
Prior runtime remains recoverable
in `.toolchain/ocr-previous-v1`.

Remaining: diverse-image and small-detail evaluation, cross-family chat compatibility,
clean-machine/offline OS sandbox acceptance, installer/platform coverage, and the
license/notice audit. See VISION.md for exact model provenance and test commands.

## Phase 5: functional document RAG complete (2026-10-03)

Implemented the complete supported-format workflow: native PDF (lopdf 0.45.0),
DOCX (zip 4.6.1 + quick-xml 0.42.0), UTF-8 TXT/Markdown/CSV/code imports;
configurable overlapping chunks; persistent local BGE embeddings; sqlite-vec
cosine retrieval; conversation inclusion controls; pause/resume indexing;
extracted-source viewing and deletion; bounded evidence injection into the chosen
chat model; historical citation snapshots and clickable source excerpts.
Migration 5 owns indexes independently of the selected generation model.
Native file drops use the same validated import path. Large downloads remain
explicit user actions, and document indexing does not require personal memory.

Source text and vectors stay in local SQLite. Originals are unchanged. Duplicate
imports, cross-conversation access, incomplete indexes and malformed/oversize
input are rejected. Message evidence survives removal from future retrieval;
the removal confirmation explains this. Conversation deletion cascades all its
document data and historical evidence. Only actual retrieved evidence becomes
trusted citation controls; model-authored source metadata is not trusted.

Verified: 29 Rust unit tests and 17 frontend tests pass, frontend production
build passes, Clippy passes with warnings denied, and the Windows GNU native
executable builds. The opt-in native PDF RAG test was explicitly run and passed
in 8.76 seconds using the already verified local BGE and Qwen3-VL 2B Q8 fixtures
(Qwen in text-only mode, without a projector). It imported a two-page PDF,
tested cancellation/resumable indexing, retrieved the page-2 backup code, and
generated: “The backup launch code in atlas.pdf is ORCHID-72. [D1]”.
This is real llama.cpp inference, not a browser simulation. The initial attempt
used an incorrect test resource-root path; correcting it to `src-tauri` resolved
that fixture-configuration failure. Native service tests verify restart persistence,
source isolation, ranking, exclusion, source retention and deletion cascades.

The local browser preview was visually inspected for document controls and
composer visibility. Browser tests cover explicit downloads, errors, chunk
settings, pause controls, safe extracted text, native-drop dispatch and citation
expansion. They do not verify native drag/drop, file-picker UX or installer behavior.
Blocked document submissions restore the draft and reload persisted history,
avoiding an unsaved optimistic message; a composer regression test covers retry.
The earlier 7 Python and four opt-in memory/vision integration checks remain
previously passed records; they were not all rerun during Phase 5.

Scope limits: text-searchable PDFs only (1–500 pages, no encrypted or textless
pages), DOCX body paragraph/table text, 20 MiB originals/1 MiB extracted text,
6,000 chunks and 20 documents per conversation. Scan-only PDFs need searchable
text or the existing image OCR workflow. DOCX layout/headers/notes/embedded images
are not reproduced; PPTX/XLSX were specified as later formats. Direct parser MIT
notices are retained. See DOCUMENTS.md for exact semantics and test setup.

## Phase 6: Restricted Web Research (2026-10-03)

Implemented native DuckDuckGo HTML search scraping (no third-party API keys or accounts),
lightweight HTML readable-text extraction with script/style/nav/header/footer stripping,
strict URL validation, and network isolation bounds:
- Strictly GET requests only; POST, PUT, DELETE, and PATCH are rejected.
- Permitted schemes: http and https only. FTP, file://, javascript:, and local schemes rejected.
- Host-level SSRF protection: loopback (`localhost`, 127.x.x.x, `[::1]`), private ranges
  (10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16), link-local, and `.local`/`.internal` domains
  are verified and rejected before any socket is opened.
- Page text extraction bounded to 64 KiB per page; search results capped to 14 items;
  per-query fetched pages bounded to 1–8 pages (user configurable, default 4).
- Context budgeting: retrieved sources are formatted with numbered citations `[W1]`, `[W2]`
  and bounded within prompt budget before sending to local model.
- Real-time progress events (`web://progress`) emit step-by-step progress ("Searching...",
  "Found X results", "Reading Y...", "Done").
- Web research toggle button integrated in Composer; global toggle and test box in Settings > Web.
- All conversation data, user queries, and AI generation remain strictly local on the device.

Verified: 8 Rust unit tests cover SSRF rejection (IPv4, IPv6, localhost), URL parsing,
HTML title/text extraction, entity decoding, block removal, query validation, and prompt budgeting.
Frontend WebPanel test verifies settings persistence and page limit bounds.

## Phase 7: Entitlement Architecture & Offline Licensing (2026-10-03)

Implemented dual-layer entitlement verification (Rust backend enforcement + TypeScript UI query):
- `Plan` enum: Starter (default local workspace), Pro (unlocked features), Dev (unlocked).
- `Feature` gates: `MultipleModels`, `AdvancedSettings`, `WebResearch`, `ExpandedCatalog`, `ProModelCatalog`.
- Rust `EntitlementService` validates operations before execution (not JavaScript-only checks).
- Cryptographic signed offline license architecture:
  - Canonical JSON payload with license ID, plan, issued date, expiry date, explicit feature list.
  - Ed25519 signature verified locally; private signing keys are never embedded in client binaries.
  - Expiry and license ID format validation.
- Settings > Licensing & Pro panel: displays active plan, feature checklist, and offline license activation.

Verified: 5 Rust unit tests cover plan feature inclusions, license format validation,
expiry rejection, and license ID hygiene. Frontend LicensePanel test verifies plan rendering and input controls.

## Phase 8: Diagnostics, Hardware Benchmark & Platform Polish (2026-10-03)

Implemented structured diagnostics, hardware performance estimation, and settings persistence:
- Local hardware benchmark (`hardware::benchmark`): measures real CPU/memory bandwidth over a 32 MiB
  buffer across multiple iterations and computes realistic tokens/second estimates for 1.7B, 4B, 8B,
  and 14B models to inform AI tier recommendation ("Fast", "Balanced", "Maximum Quality").
- Privacy-preserving diagnostic report (`hardware::diagnostics`): exports system specifications, storage
  breakdown (models bytes, attachments bytes, database bytes), and database row counts. Strictly zero
  user chat text, prompts, document contents, memories, or image bytes are included.
- Settings persistence in SQLite: theme (dark, light, system), temperature (0.0–2.0), max_tokens
  (1–8192), context_size (512–131072), system_prompt.
- Dynamic offline mode detection: UI monitors network state and provides clear offline indicator badge
  while preserving full local chat, memory, vision, documents, and RAG without errors.
- Tauri updater plugin configured in app lifecycle.

Verified: 49 Rust unit tests pass (0 failed, 5 ignored live-model smoke tests).
All 20 frontend Vitest unit tests pass across 10 test suites.
Frontend production build (`tsc --noEmit` + `vite build`) compiles cleanly (458 kB JS, 22.8 kB CSS).
Rust Clippy passes with all warnings denied (`-D warnings`).

## Windows startup/model-selector hotfix 0.1.1 (2026-10-03)

Reproduced the installed 0.1.0 app hanging when opening model selection. Windows
recorded AppHangB1, and the reproduction process stopped responding. The root
cause was Phase 8's `Database::settings`: it held the database mutex and called
`active_model_id`, which attempted to acquire the same non-reentrant mutex.
Startup settings retrieval could therefore deadlock the native window thread.
Build and unit-test success in the Phase 8 record above had not established
native startup acceptance.

Fixed the recursive lock by reading the active model through the existing
connection. Added a time-bounded regression test covering default settings,
saved settings, and subsequent conversation database operations. Hardware and
catalog commands now share a background, single-flight hardware probe with a
12-second timeout; a failed probe is cached until restart, avoiding repeated
stuck workers. Hardware readings are a session snapshot. Benchmark and diagnostic
work also run off the window thread. Settings show loading/failure feedback,
model selection/import callbacks surface errors, and a React error boundary
offers reload recovery instead of an unhandled blank render.

Verified: 52 Rust unit tests passed, with 5 live-model tests ignored in that run;
23 frontend tests passed across 12 files; the production frontend build passed;
Clippy passed with warnings denied. The 3 focused frontend regression tests also
passed after suppressing only the expected synthetic render-error event in the
error-boundary test. The optimized Windows GNU executable was built as 0.1.1.
Using the computer-use skill, the actual 0.1.1 native executable was inspected:
model selection opened, its catalog finished loading, hardware details and
database-backed General settings loaded, Escape dismissed settings, and the
selector reopened successfully. Windows reported the process responding.
This was not a browser preview. No model download, user-data reset, or preference
change was performed for these UI checks. Native chat generation through that
window and an installed 0.1.1 upgrade are not yet verified by these checks.
The native verification process subsequently exited normally (exit code 0).
The opt-in native PDF RAG integration test was separately rerun and passed in
9.65 seconds using the existing local BGE and Qwen3-VL fixtures: it generated
"The backup launch code in atlas.pdf is ORCHID-72. [D1]". This verifies the
backend embedding/retrieval/inference path, not installed-app chat interaction.

The local build uses `tauri.local-build.conf.json` to disable signed updater
artifacts only for the local installer command. Authentic updater keys/endpoints
and release signing remain release gates; the hotfix does not claim those are
configured. The 0.1.0 installer is retained separately, not overwritten.
Reproduce the local unsigned package with the configured Windows GNU toolchain:
`npm run tauri -- build --bundles nsis --config src-tauri/tauri.local-build.conf.json --ci -- --offline`.
That command completed successfully, producing
`src-tauri/target/release/bundle/nsis/Arthai_0.1.1_x64-setup.exe` (195.97 MiB).
The installer was not run over the user's existing installation during this fix;
close Arthai and run this 0.1.1 setup to replace the installed 0.1.0 executable.

## GPU runtime/performance increment 0.1.2 (2026-10-03)

Implemented runtime-based backend discovery and startup fallback, replacing GPU
vendor-name guesses in catalog capability checks. Windows x64 now bundles
checksum-verified llama.cpp b11146 CUDA 12.4 (+ cudart/cuBLAS) and Vulkan runtimes
in isolated folders, alongside CPU. Compatible NVIDIA devices can use CUDA;
compatible AMD/Intel/NVIDIA devices can use Vulkan. Required GPU drivers remain
an OS prerequisite; customers do not install CUDA toolkits or Ollama. Device
probes have an 8-second timeout per runtime and are cached for the session.
Model startup tries available GPU backends then CPU. Automatic memory fitting
permits partial layer offload; it does not force a model entirely into VRAM.

Hardware settings now show actual startup layer-offload counts, or explicitly
unconfirmed/not-loaded status, separately from available runtime devices. Only
bounded numeric startup evidence is retained; raw server output is discarded.
The old “GPU detected therefore accelerated” UI claim is removed. Memory and
document embeddings use a separate warm CPU server so they no longer replace
the loaded chat model. This uses extra RAM for the small embedding model.

The preparation script additionally pins native Metal packages for macOS
arm64/x64 and Vulkan+CPU packages for Linux x64. Metal's actual b11146 device IDs
(`MTL0`, not `Metal0`) were verified against upstream source. These target
packages are preparation support, NOT built/tested Mac or Linux app releases.
See GPU_RUNTIME.md for limitations and the third-party record for exact runtime
and proprietary NVIDIA redistributable attribution.

Verified on the Windows RTX 4060 Laptop GPU with the existing local Qwen3-VL 2B
Q8 GGUF in text mode, 2048 context, identical prompt/seed, two 128-token native
completion runs per backend:

| Backend | Decode tokens/sec, runs 1 / 2 | Startup layer offload | Cold load |
|---|---|---|---|
| CPU | 18.04 / 18.81 | 0 / 29 | 1.96 s |
| Vulkan (NVIDIA) | 112.72 / 114.37 | 29 / 29 | 2.52 s |
| CUDA | 105.96 / 113.48 | 29 / 29 | 1.98 s |

This is roughly 6x faster decoding for this fixture, not a universal speed
guarantee, first-token latency claim or controlled Ollama comparison. The test
also verified that real BGE embedding work preserved the chat process ID and
that a deliberately missing preferred GPU runtime fell back to usable CPU.
An initial test caught missing offload reporting: b11146 routes model-load
messages at trace verbosity. Explicit startup trace capture fixed that, and the
full benchmark then passed in 30.19 seconds. No raw traces are persisted.

Regression checks: 55 Rust unit tests pass (6 opt-in tests ignored in the normal
run), 25 frontend tests pass across 13 files, frontend production build and
Clippy with denied warnings pass. The native PDF RAG test was separately rerun
using CPU BGE plus automatic GPU chat and passed in 9.11 seconds with the correct
ORCHID-72 answer and [D1] citation. This verifies real backend inference, not a
browser preview. The existing real Qwen visual-follow-up regression also passed
in 53.32 seconds with automatic backend selection, the pinned model/projector,
and the synthetic red-square/blue-circle fixture, including switching back to
text-only generation. NVIDIA CUDA and Vulkan are tested; AMD, Intel, Metal, Linux,
low-VRAM partial offload and physical driver-failure cases remain device-level
acceptance gates, not implied by unit tests or device detection.

The computer-use skill was used to inspect the actual optimized 0.1.2 native
window: existing history/models loaded, model selection/catalog opened without
a freeze, and Hardware showed `Not loaded` separately from available
`CUDA, Vulkan, CPU`. The verification window was then closed; the user's installed
app remained running. No user model download, model switch, chat submission,
preference change or data reset was performed during this UI check. Active GPU
layer reporting is verified by the native integration test and frontend tests,
not by submitting a chat through the installed UI in this run.

The unsigned Windows NSIS build completed successfully:
`src-tauri/target/release/bundle/nsis/Arthai_0.1.2_x64-setup.exe` (896.46 MiB).
The installer manifest includes the CPU, CUDA/cuBLAS/cudart, and Vulkan binaries
in their isolated resource directories. The size increase is runtime libraries,
not bundled model weights. It has not been installed over the user's running app;
close the old app and install 0.1.2 to receive the change. Existing 0.1.0/0.1.1
installers and user data were retained. Mac/Linux installers and public-release
signing/attribution acceptance remain outstanding.

## 2026-10-30 UI increment (0.1.3)

Implemented a collapsible thinking panel for assistant messages. The native
llama.cpp SSE handler separates `reasoning_content` (or `reasoning`) deltas and
Qwen-style `<think>` blocks from answer text, streams each to the UI, and saves
reasoning in a SQLite message column through migration 6. The panel appears only
when a model actually emits reasoning. Existing answers do not acquire invented
thinking text. The bundled llama-server `--help` confirms reasoning output
support; a real new-model reasoning session has not yet been acceptance tested.

Fixed theme application: the CSS root no longer overrides the light palette,
Settings applies a saved choice immediately, and System follows OS theme changes.
Frontend production build and 27 frontend tests pass. Native `cargo test --lib`
passes 58 tests with 6 opt-in integration tests ignored; the new parser and
SQLite reload tests are included. This verifies code and local unit behavior,
not a newly installed app or Mac/Linux release.

The unsigned test build disables updater artifact creation because the configured
updater public key is a placeholder and no private signing key exists. This
does not enable production updates; signing and a real update endpoint remain
release gates.
The 0.1.3 Windows NSIS command then exited successfully and produced
`src-tauri/target/release/bundle/nsis/Arthai_0.1.3_x64-setup.exe`
(551,882,272 bytes, SHA-256
`7A0FF48FE11691E6C83A91A35A6944F32AFA8D993E57E00A429764792451C776`).
The generated NSIS script lists the CPU server, CUDA and Vulkan libraries, and
third-party notices. The installer is unsigned and has not been installed over
the user's running app. Native UI theme switching and a real reasoning-model
session remain user/device acceptance checks.

## Release gates

Package and verify native inference, support models and required runtimes on all
three platforms; retain exact third-party notices; configure authentic updater
keys/endpoints; run actual installer/offline acceptance tests. No large model
download is initiated silently on customer devices.
