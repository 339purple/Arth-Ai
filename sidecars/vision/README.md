# OpenCV / PaddleOCR worker — Phase 4 in progress

This is a real adapter to OpenCV and PaddleOCR, not a substitute OCR algorithm.
The fixed JSON protocol uses local PNG/JPEG input and explicitly provisioned
PP-OCRv5 mobile detection/recognition directories. It does not accept URLs,
shell commands or LLM-generated code. Limits are enforced before image decoding.

The Windows contributor bundle has passed a standalone OCR smoke test. A release must bundle this worker as
`resources/vision/arthai-vision-worker[.exe]` with a private Python runtime (or
freeze it into a standalone application), its dependencies and reviewed model
files under `resources/vision/models/{det,rec}`. Customers never install Python.
Do not enable automatic model retrieval to work around a missing bundle.

Before shipping: pin and hash all platform wheels/transitive dependencies,
verify their licenses and OCR model attribution, test with networking blocked,
test Unicode paths and OCR accuracy, and apply platform process isolation.
The Python-level offline flags and blocked socket connections are not an OS
network sandbox.

API reference: https://github.com/PaddlePaddle/PaddleOCR/blob/main/docs/version3.x/pipeline_usage/OCR.en.md

The source-worker real-image smoke test passed on Windows on 2026-10-02,
including a Unicode filename. `enable_mkldnn=False` is intentional: the pinned
Paddle 3.3.1 Windows oneDNN executor rejects PIR DoubleAttribute arrays in these
models. Standard Paddle CPU kernels pass. This is not yet clean-machine or
cross-platform acceptance.

The separate Qwen3-VL engine now has native functional verification; see
`docs/VISION.md` and `docs/PROGRESS.md`. The attachment UI stores originals per
conversation. OCR needs the worker/models, and general vision additionally needs
both explicitly installed Qwen support components. The `prepare` protocol
operation uses OpenCV without loading PaddleOCR, returning a bounded JPEG data URI.
OCR must not be presented as general visual understanding. The router reevaluates
each follow-up question; the original image must be retained for targeted analysis.

## Contributor packaging workflow

Create a private build environment and install `requirements-build.txt`. Python
is a contributor prerequisite only. Provision the files listed in `models.json`
from their immutable upstream revisions and verify SHA-256. Then run
`scripts/build-vision-worker.ps1 -PythonExecutable <venv-python> -ModelRoot <models>`.
The script builds a standalone worker, runs the real synthetic-image smoke test,
and only copies a passing bundle into app resources. It will not overwrite an
existing bundle. Platform-specific wheel locking, full notices/SBOM generation,
network-isolated acceptance and macOS/Linux packaging remain release gates.

For Windows x64 with Python 3.13, install with
`python -m pip install -r requirements-build.txt -c constraints-windows-py313.txt`.
Those constraints record the tested environment's versions, not wheel hashes;
do not apply this platform-specific record blindly on macOS/Linux.

Builds use a short temporary directory to avoid Windows path-length failures in
Paddle's nested assets. The recipe includes the metadata for PaddleX's `ocr-core`
extra; copying only importable modules is insufficient for its dependency checks.
The output retains an unreviewed contributor-environment inventory, available
license/notice files, model provenance, and build-source hashes under `attribution`.
This inventory includes build-only packages and is not an audited runtime SBOM.
Missing notices and native-library attribution must still be resolved before release.

For developer debugging, the executable accepts `--self-test <model-root>`.
That mode generates its own synthetic image and permits a diagnostic traceback;
normal app requests continue to suppress paths, extracted text, and tracebacks.

For native-adapter acceptance, save the smoke test's synthetic PNG with
`--fixture-copy <new-file.png>`, set `ARTHAI_TEST_RESOURCE_ROOT` to the directory
containing `resources/vision`, set `ARTHAI_TEST_OCR_IMAGE` to that PNG, and run
`cargo test --lib bundled_ocr_reads_synthetic_image_through_native_adapter -- --ignored`.
The frozen-worker smoke test strips Python environment settings and uses a
system-only PATH in an unrelated temporary working directory. This catches
common contributor-environment leaks but does not replace a clean-machine test.
