# Automatic local inference backends

Arthai 0.1.2 uses pinned llama.cpp b11146 native backends, not an Ollama service.
The Windows x64 installer includes separate CUDA 12.4 and Vulkan directories plus
the original CPU runtime. No model weights are bundled or downloaded implicitly.

## Selection and fallback

- Windows: probe bundled CUDA, then Vulkan. NVIDIA can use CUDA; compatible AMD,
  Intel and NVIDIA devices can use Vulkan. The graphics driver must support it.
- Linux x64 preparation bundles Vulkan plus CPU. NVIDIA can use Vulkan too;
  this preparation does not yet ship a separate Linux CUDA runtime.
- macOS arm64/x64 preparation bundles the native Metal build, which also supports
  CPU execution. This must be packaged, signed and verified on the target Mac.
- Unsupported drivers/devices, missing libraries or failed model startup fall
  through to another usable backend, then CPU. Having a GPU alone is not a
  guarantee that its driver or a particular model will work.

The app executes each packaged binary's `--list-devices` with a timeout. It does
not infer support from an NVIDIA/AMD/Intel label. GPU loads use `--gpu-layers auto`
and `--fit on` to allow partial offload, retaining upstream's 1024 MiB safety
margin. The user-selected context is explicit; if it cannot be allocated, another
backend/CPU is tried. CPU mode uses `--device none --gpu-layers 0` and disables KV
and operation offload. The current selector uses the first device listed by the
chosen backend, not multi-GPU pooling; a manual device selector is not implemented.

Hardware settings distinguish usable runtime devices from active inference.
Only numeric startup `offloaded N/M layers to GPU` evidence establishes the
displayed GPU layer count. Raw server output is continuously drained and discarded,
never written to disk; parsing is bounded and stops before user requests begin.
When evidence is absent the UI says GPU offload is unconfirmed, not accelerated.
Prompt/document contents, credentials and model paths are not diagnostic records.

Memory/document embeddings use a separate CPU-only server, keeping the small BGE
model warm without evicting the chat server. This costs additional RAM while
both are loaded. Chat reuse is keyed by model, context and projector. Vision/text
mode switches can still reload the main model. A backend failure is retried on
the next model load; device discovery is cached for the app session.

## Reproduce packages and verification

Run `pwsh -File scripts/prepare-gpu-runtimes.ps1 -Target windows-x64` on Windows,
`macos-arm64`/`macos-x64` on the corresponding Mac, or `linux-x64` on Linux.
Use a clean target-specific workspace so foreign-platform resources are never
accidentally bundled. The script pins archive hashes, keeps backend dependencies
isolated, and does not install developer SDKs on customer machines. All runtime
resources are included by the existing Tauri resource glob. Model files stay in
their existing locations and remain local.

For the unsigned Windows test installer:
`npm run tauri -- build --bundles nsis --config src-tauri/tauri.local-build.conf.json --ci -- --offline`.
The local override uses faster zlib compression; production updater artifacts and
signing are intentionally still separate release gates.

The opt-in Rust test `real_gpu_cpu_benchmark_and_warm_embeddings` uses
`ARTHAI_TEST_RESOURCE_ROOT`, `ARTHAI_TEST_CHAT_MODEL`, and
`ARTHAI_TEST_EMBEDDING_MODEL`. It runs the same 128-token completion twice per
backend, reports native decode timings, checks startup layer counts, verifies
embedding work preserves the chat process, and exercises a failed-backend CPU
fallback. No speed figure here is an Ollama comparison or a guarantee for other
models/hardware; compare identical weights, quantization, context and prompts.

See PROGRESS.md for actual device verification. Mac/Linux/AMD hardware support
must not be advertised as tested based on a Windows NVIDIA benchmark.
