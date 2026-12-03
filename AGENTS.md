# Arthai implementation requirements

The user's specification is authoritative. Continue sequentially through phases,
verify each increment, and distinguish implemented code from verified behavior.
Do not mark a phase production-ready on the strength of placeholders or previews.

Required stack: Tauri 2, React, TypeScript, Tailwind, shadcn/ui, Rust,
llama.cpp/GGUF, SQLite and sqlite-vec, local embedding models. Use assistant-ui
where useful for chat. Vision uses OpenCV preprocessing, PaddleOCR, and Qwen3-VL
or a compatible small vision-language model; Florence-2 is optional. Web research
uses Browser Use/Crawl4AI or a documented, equivalent bundled local solution.
Do not silently replace specifically requested dependencies with homemade stubs.
Any meaningful substitution must be explained before implementation.

Keep inference, memory, documents, images, embeddings and user data local.
Bundle necessary runtimes; customers must not install Python, Node, Docker,
Ollama, llama.cpp, or CUDA tooling manually. Large model downloads require user
action. Check exact artifact licenses and retain attribution before distribution.

Phases: 1 chat/runtime/history; 2 hardware/model management; 3 memory/embeddings;
4 vision/OCR/follow-ups; 5 document RAG/citations; 6 restricted web research;
7 entitlements/offline licenses; 8 updater/diagnostics/platform polish.

Keep a truthful implementation and verification record in docs/PROGRESS.md.
Browser previews are not evidence of native inference or hardware support.
