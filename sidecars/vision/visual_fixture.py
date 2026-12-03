"""Create an opt-in synthetic fixture for real VLM acceptance tests."""
import argparse
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("--output", type=Path, required=True)
args = parser.parse_args()
import cv2
import numpy as np

image = np.full((480, 640, 3), 255, np.uint8)
cv2.rectangle(image, (50, 120), (250, 320), (0, 0, 255), -1)
cv2.circle(image, (470, 220), 100, (255, 0, 0), -1)
ok, encoded = cv2.imencode(".png", image)
assert ok
with args.output.open("xb") as destination:
    destination.write(encoded.tobytes())
print("Created synthetic red-square / blue-circle fixture")
