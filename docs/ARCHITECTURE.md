# Architecture

## Runtime shape

```text
React UI
  │ typed Tauri commands + generation events
  ▼
Rust application core
  ├── SQLite repository (application-owned state)
  ├── context builder
  ├── inference service ──► bundled llama-server ──► GGUF
  ├── model service boundary
  ├── hardware/platform boundary
  ├── memory boundary
  ├── vision boundary
  ├── document/RAG boundary
  ├── web research boundary
  ├── entitlement boundary
  └── update boundary
```

The model is a replaceable generation engine. Conversation state, future memory, files, embeddings, and retrieval belong to the application. Switching a model changes only the inference service input.

## Phase 1 decisions

- **llama.cpp as a supervised sidecar.** `llama-server` is started on loopback only, without its Web UI, and only on first generation. A model change gracefully replaces the child process. This avoids a required Ollama/Python/Docker installation and preserves an upgrade path to direct FFI.
- **OpenAI-compatible local streaming.** Rust consumes server-sent token deltas and forwards small typed Tauri events. The renderer never contacts the inference port.
- **SQLite via rusqlite.** The database is opened in WAL mode, enables foreign keys, and applies idempotent migrations. `bundled` SQLite removes an end-user database dependency.
- **Repository/service boundaries.** UI components contain presentation state; persistence, model validation, process management, and context construction live in Rust.
- **Context budget.** The Phase 1 builder sends the system prompt plus the newest complete messages within a conservative character budget. Its insertion point accepts memory and RAG results in later phases.
- **Security defaults.** GGUF registration requires a canonical regular file, `.gguf` extension, minimum size, and the `GGUF` magic header. llama.cpp binds to `127.0.0.1`; no shell command is exposed to a model.

## Delivery phases

1. **Implemented:** Tauri/React shell, local GGUF selection, lazy inference, streaming/cancel, SQLite history.
2. **Implemented:** CPU/RAM/GPU/disk detection, resumable model catalog downloads, SHA-256 verification, compatibility enforcement, Fast/Balanced/Maximum Quality recommendations. The optional performance benchmark remains part of the polish phase.
3. Application-owned memory, local embeddings, sqlite-vec, review/edit/delete controls.
4. Image persistence, OpenCV preprocessing, OCR, vision router, targeted follow-ups.
5. Document extraction, chunking, local embeddings, ranked retrieval, page-aware citations.
6. Restricted research-only web service with HTTP-first extraction and browser fallback.
7. Rust-enforced entitlements and offline signature verification.
8. Signed updater configuration, diagnostics export, packaging polish and platform optimization.

## Packaging contract

Release installers must contain the Arthai executable, WebView assets, `llama-server`, and all native libraries adjacent to that server binary. Models remain user-controlled downloads and are not silently bundled. The updater public key and endpoint in `tauri.conf.json` are deliberately invalid placeholders; release builds must inject production values and signing credentials.
