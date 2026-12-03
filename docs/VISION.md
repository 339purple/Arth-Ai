# Local vision integration

## Implemented

The selected chat model remains text-only if desired. An explicitly selected
conversation image is retrieved and checksum-checked again for every question.
The router chooses PaddleOCR, Qwen3-VL, or both. OpenCV decodes and resizes VLM
input to a maximum 1024-pixel edge and emits a bounded JPEG data URI. It does not
load PaddleOCR when only preprocessing is requested. The original is retained.

Qwen observations and OCR text are serialized as bounded, untrusted evidence for
the selected chat model. No image text is executed. These prompt boundaries are
defense in depth, not a proof against prompt injection. Excess evidence causes an
explicit context-size error. OCR truncation is marked in the evidence.

The shared llama.cpp process switches between embeddings, vision, and chat under
the application's work gate. Its identity includes the projector path. It binds
authenticated loopback only, disables proxies/redirects, enables offline mode,
and does not inherit `LLAMA_ARG_*` settings. Media travels as inline JPEG data;
no remote URL or unrestricted local-file media endpoint is enabled by this code.

Select **Use in chat** next to an attachment. The selection remains active for
follow-ups until cleared, and is scoped to its conversation. It is not restored
after application restart. Message history retains the selected image ID and
filename, including after restarting. Removing an attachment deletes its app-owned
pixels but retains the historical filename badge in existing messages; deleting
the conversation removes those messages. The UI shows the next selected image.

## Explicit model downloads

Both entries are support components, never chat-model choices. Installation is
user-triggered and uses the existing resumable SHA-256-verified downloader.
The combined download is 2,279,480,352 bytes. RAM/VRAM figures are estimates, not
benchmarked hardware-support claims.

Conversion repository: `ggml-org/Qwen3-VL-2B-Instruct-GGUF`
Pinned revision: `ea6a11058182570be6436b9a2e4ee7f7b49f908d`

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| Qwen3-VL-2B-Instruct-Q8_0.gguf | 1834427296 | b7802e29f71a9e5b5e3f83f613df898a2204342dcea71a231ea501d481813c39 |
| mmproj-Qwen3-VL-2B-Instruct-Q8_0.gguf | 445053056 | 69066c8f279ec85ff48ab4059f6ebba0d2932ca57667f2bbdac7d9805bca9e7b |

The conversion card identifies `Qwen/Qwen3-VL-2B-Instruct` as its base. Base-model
metadata at `89644892e4d85e24eaac8bacfd4f463576704203` declares Apache-2.0.
The conversion card does not declare a separate license, and the pinned base
repository did not expose a LICENSE file at its root. Distribution remains gated
on retaining the full applicable terms and resolving conversion/native-library
attribution; this is not release approval.

Sources checked on 2026-10-02:
- https://huggingface.co/ggml-org/Qwen3-VL-2B-Instruct-GGUF
- https://huggingface.co/Qwen/Qwen3-VL-2B-Instruct
- https://github.com/ggml-org/llama.cpp/blob/b11146/tools/server/README.md

## Verification

Unit/UI checks cover ownership, missing model pairs, support-model selection,
response bounds, escaped evidence, prompt budgets, and explicit image selection.
The packaged OCR/preprocessing smoke test uses synthetic pixels and a system-only
PATH. Real Qwen visual acceptance is opt-in and never downloads fixtures itself.

Create a synthetic image with `sidecars/vision/visual_fixture.py --output <new.png>`.
Set `ARTHAI_TEST_RESOURCE_ROOT` to the directory containing `resources`,
`ARTHAI_TEST_VLM_MODELS` to the verified GGUF fixture directory, and
`ARTHAI_TEST_VLM_IMAGE` to the synthetic image. Run the ignored Rust test
`real_qwen_visual_followups_reinspect_original`. It verifies both model hashes,
asks the color of a red square, then separately asks the color of a blue circle.
It then switches the same GGUF to text-only mode without the projector, passes
the first observation through the evidence envelope, and checks the streamed answer.
This avoids another test download but is not a cross-family chat compatibility test.
See PROGRESS.md for actual run results; test code alone is not acceptance evidence.
