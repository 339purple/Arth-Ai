"""Developer OCR smoke test using synthetic text; no customer images."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--models", required=True)
    parser.add_argument("--worker", required=True)
    parser.add_argument("--python")
    parser.add_argument("--fixture-copy", help="Save the synthetic PNG for the native adapter test; refuses overwrites")
    parser.add_argument("--show-worker-errors", action="store_true", help="Developer diagnostics for this generated synthetic image only")
    args = parser.parse_args()
    import cv2
    import numpy as np
    with tempfile.TemporaryDirectory(prefix="arthai-ocr-test-") as temporary:
        image_path = Path(temporary) / "test image 漢字.png"
        image = np.full((240, 900, 3), 255, np.uint8)
        cv2.putText(image, "ATLAS PROJECT 2048", (35, 135), cv2.FONT_HERSHEY_SIMPLEX, 1.5, (0, 0, 0), 3)
        ok, encoded = cv2.imencode(".png", image)
        assert ok
        image_path.write_bytes(encoded.tobytes())
        if args.fixture_copy:
            with Path(args.fixture_copy).open("xb") as fixture:
                fixture.write(encoded.tobytes())
        command = [args.worker] if not args.python else [args.python, args.worker]
        command = [str(Path(part).resolve()) for part in command]
        environment = os.environ.copy()
        for name in ("PYTHONHOME", "PYTHONPATH", "VIRTUAL_ENV"):
            environment.pop(name, None)
        if not args.python:
            environment["PATH"] = str(Path(os.environ["SystemRoot"]) / "System32") if os.name == "nt" else "/usr/bin:/bin"
        result = subprocess.run(command, input=json.dumps({"version": 1, "imagePath": str(image_path), "modelRoot": str(Path(args.models).resolve())}), capture_output=True, text=True, timeout=120, cwd=temporary, env=environment)
        if result.returncode:
            if args.show_worker_errors:
                print(result.stderr)
            raise RuntimeError("OCR worker failed; inspect its bundled dependencies and local models")
        payload = json.loads(result.stdout)
        text = " ".join(line["text"] for line in payload["lines"]).upper()
        assert "ATLAS" in text and "2048" in text, "Known synthetic text was not recovered"
        assert payload["width"] == 900 and payload["height"] == 240
        prepared = subprocess.run(command, input=json.dumps({"version": 1, "operation": "prepare", "imagePath": str(image_path)}), capture_output=True, text=True, timeout=30, cwd=temporary, env=environment)
        assert prepared.returncode == 0, "OpenCV-only preprocessing failed"
        import base64
        url = json.loads(prepared.stdout)["dataUrl"]
        assert url.startswith("data:image/jpeg;base64,") and len(url) < 2 * 1024 * 1024
        decoded = cv2.imdecode(np.frombuffer(base64.b64decode(url.split(",", 1)[1]), dtype=np.uint8), cv2.IMREAD_COLOR)
        assert decoded is not None and max(decoded.shape[:2]) <= 1024
        print("PASS: real OpenCV/PaddleOCR recovered the synthetic text")


if __name__ == "__main__":
    main()
