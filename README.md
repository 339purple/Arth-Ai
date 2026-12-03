# Arthai Desktop

Arthai is a local-first desktop AI foundation built with Tauri 2, React, TypeScript, Rust, llama.cpp, GGUF, and SQLite. Phases 1–2 provide a polished chat client, durable conversation history, safe local model registration, automatic hardware detection, hardware-aware recommendations, verified/resumable model downloads, lazy llama.cpp startup, token streaming, and cancellation.

## Run in development

Prerequisites for contributors only: Node.js 22+, Rust stable, and the normal [Tauri 2 platform prerequisites](https://v2.tauri.app/start/prerequisites/). End users receive these capabilities in the installer and do not install developer tooling.

```text
npm install
npm run tauri dev
```

To run local inference, put a compatible `llama-server` build and its adjacent runtime libraries in `src-tauri/resources/`. The release pipeline must fetch a pinned archive with `scripts/prepare-llama-sidecar.ps1`; the script rejects a hash mismatch. Then choose a `.gguf` model in Settings.

Useful checks:

```text
npm run build
npm test
cargo test --manifest-path src-tauri/Cargo.toml
```

## Product scope

Phases 1–2 have implementation code, but full native and release acceptance remain incomplete. Phase 3 memory has real local embedding verification. Phase 4 includes bundled OCR, OpenCV preprocessing, Qwen3-VL support-model integration, and targeted visual follow-ups. Phase 5 includes PDF/DOCX/text import, persistent local BGE/sqlite-vec indexing, resumable indexing, conversation-scoped retrieval and clickable saved evidence; a real local PDF-to-cited-answer test passes. Functional checks do not constitute production acceptance. Restricted web research is next. See [Documents and support limits](docs/DOCUMENTS.md), [current verification record](docs/PROGRESS.md), [Vision](docs/VISION.md), [Architecture](docs/ARCHITECTURE.md), and [Third-party release gate](docs/THIRD_PARTY.md).

Large models are never silently downloaded. User content remains in the platform application-data directory, not the source tree.
