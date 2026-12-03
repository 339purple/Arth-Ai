"""Fixed-function offline OpenCV + PaddleOCR worker. Package with its runtime."""
import contextlib
import base64
import json
import os
from pathlib import Path
import sys
import socket

# Set before loading OpenCV/Paddle. Models are explicitly local, never downloaded.
os.environ["OPENCV_IO_MAX_IMAGE_PIXELS"] = "25000000"
os.environ["OPENCV_IO_MAX_IMAGE_WIDTH"] = "8192"
os.environ["OPENCV_IO_MAX_IMAGE_HEIGHT"] = "8192"
os.environ["PADDLE_PDX_DISABLE_MODEL_SOURCE_CHECK"] = "True"
os.environ["HF_HUB_OFFLINE"] = "1"


def deny_network(*args, **kwargs):
    raise RuntimeError("Network access is disabled in the local OCR worker")


def bounded_text(value):
    # The native protocol limits UTF-8 bytes, not Python character count.
    return value.encode("utf-8")[:4096].decode("utf-8", errors="ignore")


# Defense in depth for Python HTTP clients. The release acceptance test must
# still block networking at OS level; this is not a native-code sandbox.
socket.create_connection = deny_network
socket.socket.connect = deny_network
socket.socket.connect_ex = deny_network


def local_image(value):
    if value.get("version") != 1:
        raise ValueError("Unsupported protocol")
    image = Path(value["imagePath"]).resolve(strict=True)
    if not image.is_file() or not 12 <= image.stat().st_size <= 20 * 1024 * 1024:
        raise ValueError("Invalid image size")
    with image.open("rb") as source:
        header = source.read(12)
    if not (header.startswith(b"\x89PNG\r\n\x1a\n") or header.startswith(b"\xff\xd8\xff")):
        raise ValueError("Unsupported image type")
    return image


def local_request(value):
    image = local_image(value)
    root = Path(value["modelRoot"]).resolve(strict=True)
    for name in ("det", "rec"):
        directory = (root / name).resolve(strict=True)
        if not directory.is_relative_to(root) or not all((directory / item).is_file() for item in ("inference.yml", "inference.json", "inference.pdiparams")):
            raise ValueError("Local OCR model is missing")
    return image, root


def prepare(value):
    image_path = local_image(value)
    import cv2
    import numpy as np
    image = cv2.imdecode(np.frombuffer(image_path.read_bytes(), dtype=np.uint8), cv2.IMREAD_COLOR)
    if image is None:
        raise ValueError("Image could not be decoded")
    height, width = image.shape[:2]
    if width * height > 25_000_000 or max(width, height) > 8192:
        raise ValueError("Image dimensions exceed limits")
    scale = min(1.0, 1024 / max(width, height))
    if scale < 1:
        image = cv2.resize(image, (max(1, round(width * scale)), max(1, round(height * scale))), interpolation=cv2.INTER_AREA)
    ok, encoded = cv2.imencode(".jpg", image, [cv2.IMWRITE_JPEG_QUALITY, 85])
    if not ok or len(encoded) > 1_400_000:
        raise ValueError("Prepared image exceeds limits")
    return {"dataUrl": "data:image/jpeg;base64," + base64.b64encode(encoded).decode("ascii")}


def analyze(value):
    image_path, root = local_request(value)
    import cv2
    import numpy as np
    from paddleocr import PaddleOCR

    # Decode from bytes so Unicode filenames work consistently on Windows.
    image = cv2.imdecode(np.frombuffer(image_path.read_bytes(), dtype=np.uint8), cv2.IMREAD_COLOR)
    if image is None:
        raise ValueError("Image could not be decoded")
    height, width = image.shape[:2]
    if width * height > 25_000_000 or max(width, height) > 8192:
        raise ValueError("Image dimensions exceed limits")
    scale = min(1.0, 2400 / max(width, height))
    if scale < 1.0:
        image = cv2.resize(image, (round(width * scale), round(height * scale)), interpolation=cv2.INTER_AREA)
    engine = PaddleOCR(
        text_detection_model_name="PP-OCRv5_mobile_det",
        text_detection_model_dir=str(root / "det"),
        text_recognition_model_name="PP-OCRv5_mobile_rec",
        text_recognition_model_dir=str(root / "rec"),
        use_doc_orientation_classify=False,
        use_doc_unwarping=False,
        use_textline_orientation=False,
        device="cpu",
        # Paddle 3.3.1's Windows oneDNN executor rejects the pinned v5 models'
        # PIR DoubleAttribute arrays. Use Paddle's CPU kernels, not a substitute.
        enable_mkldnn=False,
    )
    lines = []
    for result in engine.predict(image):
        payload = result.json
        payload = json.loads(payload) if isinstance(payload, str) else payload
        payload = payload.get("res", payload)
        for text, score, polygon in zip(payload.get("rec_texts", []), payload.get("rec_scores", []), payload.get("rec_polys", [])):
            if float(score) < 0.5 or not text.strip():
                continue
            lines.append({"text": bounded_text(text), "confidence": float(score), "polygon": [[float(x) / scale, float(y) / scale] for x, y in polygon]})
            if len(lines) >= 2000:
                break
    return {"width": width, "height": height, "lines": lines[:2000]}


def main():
    # No commands, URLs, imports, or generated code are accepted over this protocol.
    raw = sys.stdin.buffer.read(16385)
    if len(raw) > 16384:
        raise ValueError("Request too large")
    with contextlib.redirect_stdout(sys.stderr):
        request = json.loads(raw)
        operation = request.get("operation", "ocr")
        if operation not in ("ocr", "prepare"):
            raise ValueError("Unsupported operation")
        result = prepare(request) if operation == "prepare" else analyze(request)
    sys.stdout.write(json.dumps(result, ensure_ascii=True, allow_nan=False))


if __name__ == "__main__":
    import multiprocessing
    multiprocessing.freeze_support()
    if len(sys.argv) == 3 and sys.argv[1] == "--self-test":
        # Tracebacks are permitted only with internally generated synthetic pixels.
        # The application never invokes this diagnostic mode or logs user images.
        from self_test import run
        run(analyze, sys.argv[2])
        sys.exit(0)
    try:
        main()
    except Exception:
        # Do not log user paths, image text, or exception dumps.
        sys.stderr.write("Local OCR failed\n")
        sys.exit(1)
