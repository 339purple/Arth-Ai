# Third-party distribution gate

## GPU runtime increment (2026-10-03)

Exact b11146 runtime archives and SHA-256 values are pinned in
`scripts/prepare-gpu-runtimes.ps1`. Windows CUDA 12.4, its companion cudart archive,
and Vulkan were hash-verified before extraction. The llama.cpp MIT notice is
retained at `resources/licenses/llama.cpp-b11146.txt`; the release archives'
LLVM/OpenMP notices are retained alongside their DLLs.

CUDA is proprietary NVIDIA redistributable software, not MIT. The Windows
companion archive supplies only `cudart64_12.dll`, `cublas64_12.dll`, and
`cublasLt64_12.dll`. CUDA 12.4's EULA identifies versioned variants of these
runtime/math libraries as redistributable, subject to its distribution conditions.
The complete upstream EULA is retained in
`resources/licenses/NVIDIA-CUDA-12.4-EULA.html`. The app is not shipping an NVIDIA
driver, compiler or SDK installer. A full product EULA/SBOM/transitive-notice audit
and release signing remain distribution gates; this is an engineering inventory,
not legal clearance for public distribution.

Sources: https://github.com/ggml-org/llama.cpp/releases/tag/b11146 and
https://docs.nvidia.com/cuda/archive/12.4.1/eula/index.html.

Verified on 2026-10-01 against upstream project license files:

| Component | Planned use | Upstream license | Distribution action |
|---|---|---|---|
| llama.cpp `b11146` / v0.5.0 line | bundled inference server | MIT | ship its MIT notice with the binary |
| Tauri 2 | desktop runtime/build | MIT or Apache-2.0 | preserve chosen license notices |
| React | renderer | MIT | preserve notice in third-party notices |
| rusqlite | SQLite binding | MIT | preserve notice; bundled SQLite is public domain |
| SQLite | embedded database | Public domain | note provenance |

This is an engineering record, not legal advice. The release job must generate a complete SBOM/notices bundle from the actual lockfiles and re-check licenses for the exact commits/artifacts being shipped.

No GGUF model is distributed inside the installer. Before adding another model to the download catalog, record the exact repository/revision, weights license, tokenizer license, acceptable-use restrictions, commercial-use allowance, attribution text, and redistribution allowance. A base model's license cannot be inferred from llama.cpp's license.

## Phase 2 download catalog

The catalog downloads on explicit user action and does not redistribute model files inside the installer. URLs are pinned to immutable revisions and completed files are checked against these upstream SHA-256 values:

| Model | Repository revision | File SHA-256 | License |
|---|---|---|---|
| Qwen3 1.7B Q4_K_M | `ggml-org/Qwen3-1.7B-GGUF@daeb8e2d…` | `d2387ca2…d9bc7b5` | Apache-2.0 |
| Qwen3 4B Q4_K_M | `Qwen/Qwen3-4B-GGUF@bc640142…` | `7485fe6f…534fdf5` | Apache-2.0 |
| Qwen3 8B Q4_K_M | `Qwen/Qwen3-8B-GGUF@6a569868…` | `d98cdcbd…c5745785` | Apache-2.0 |
| Qwen3 14B Q4_K_M | `Qwen/Qwen3-14B-GGUF@c75e7b2d…` | `500a8806…b6b81f0` | Apache-2.0 |

Their model cards, notices, and limitations remain linked in the application metadata. Re-run the release review before changing any revision or adding a model.

Future PaddleOCR, OpenCV, Qwen vision, Florence-2 and browser automation artifacts are release-blocked until the same per-version review is recorded.

## Memory and UI increment (2026-10-02)

- sqlite-vec 0.1.9 is statically linked under its MIT option; notice retained in
  `src-tauri/resources/THIRD_PARTY_NOTICES.txt`. Source: https://github.com/asg017/sqlite-vec/tree/v0.1.9
- BGE-small-en-v1.5 Q8_0 is downloaded only by explicit action. Conversion:
  `ChristianAzinn/bge-small-en-v1.5-gguf@7ff89debbd66b77c92ca3346c812cecf229b7e88`.
  Exact size 36,806,944 bytes, SHA-256
  `ec38e8da142596baa913124ae50550de284b6916bf59577ef2f0cb9660c2f514`.
  Both conversion metadata and base model card identify MIT. The base card's
  License section explicitly permits commercial use and links FlagEmbedding's
  MIT notice, retained with the app. Tokenizer is included in the same GGUF;
  no separate tokenizer package or additional use restrictions were identified.
  Sources: https://huggingface.co/BAAI/bge-small-en-v1.5 and
  https://huggingface.co/ChristianAzinn/bge-small-en-v1.5-gguf
- Button and Dialog adapt the shadcn/ui Radix component composition under MIT;
  notice retained. Radix UI and class-variance-authority are MIT dependencies.
  Source: https://github.com/shadcn-ui/ui/blob/main/LICENSE.md

This records selected component notices, not a complete release SBOM. Exact
transitive-runtime attribution remains a release gate.

## OCR build under verification (2026-10-02)

Contributor environment pins PaddleOCR 3.7.0, PaddlePaddle 3.3.1, PaddleX 3.7.2
and PaddleX's required OpenCV-contrib 4.10.0.84. These projects use Apache-2.0;
wheel-bundled third-party libraries require a separate notice audit. Do not ship
the wheel set until that audit and platform-specific locking are complete.

PP-OCRv5 mobile detection and recognition are sourced from the official
PaddlePaddle Hugging Face repositories, both labeled Apache-2.0. `sidecars/vision/models.json`
records immutable revisions and SHA-256 of every inference artifact, including
the recognition configuration/character dictionary.

Sources:
- https://github.com/PaddlePaddle/PaddleOCR/blob/v3.7.0/LICENSE
- https://github.com/opencv/opencv/blob/4.10.0/LICENSE
- https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_det
- https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_rec

PyInstaller 6.22.3's GPL exception allows commercial application bundling without
relicensing application code; dependency licenses still apply. Source:
https://pyinstaller.org/en/stable/license.html

`sidecars/vision/build_inventory.py` now preserves available distribution notices
and records exact contributor-environment versions. It deliberately labels all
entries unreviewed and the bundle not release-approved. The first inventory
found no automatically recognizable notice files for bce-python-sdk 0.9.79 or
pypdfium2 5.13.0; these and wheel-bundled native libraries require manual review.
The inventory is a conservative build-environment record, not proof of runtime
dependency completeness or license compatibility.

## Phase 5 native document parsers (2026-10-03)

Pinned direct dependencies: lopdf 0.45.0, zip 4.6.1, quick-xml 0.42.0.
Their downloaded crate license files were inspected: all three are MIT.
Exact notices are retained in `src-tauri/resources/licenses/` and included by
the existing Tauri resource glob. No third-party PDF/DOCX test documents are
redistributed: tests construct synthetic fixtures. Cargo.lock records exact
resolved versions/checksums. Newly resolved transitive dependencies, together
with the rest of the native dependency graph, still require a full release SBOM
and attribution audit before distribution.

Primary library documentation: https://docs.rs/lopdf/0.45.0/lopdf/,
https://docs.rs/zip/4.6.1/zip/, https://docs.rs/quick-xml/0.42.0/quick_xml/.
