"""Diagnostic mode uses generated pixels only, never customer images."""
from pathlib import Path
import tempfile


def run(analyze, model_root):
    import cv2
    import numpy as np
    with tempfile.TemporaryDirectory(prefix="arthai-synthetic-") as directory:
        image = np.full((240, 900, 3), 255, np.uint8)
        cv2.putText(image, "ATLAS PROJECT 2048", (35, 135), cv2.FONT_HERSHEY_SIMPLEX, 1.5, (0, 0, 0), 3)
        ok, encoded = cv2.imencode(".png", image)
        assert ok
        path = Path(directory) / "synthetic.png"
        path.write_bytes(encoded.tobytes())
        result = analyze({"version": 1, "imagePath": str(path), "modelRoot": model_root})
        text = " ".join(line["text"] for line in result["lines"]).upper()
        assert "ATLAS" in text and "2048" in text
        print("PASS: synthetic-only diagnostic")
