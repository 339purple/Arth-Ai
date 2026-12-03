import tempfile
import unittest
from pathlib import Path
from worker import local_request, local_image, deny_network, bounded_text


class RequestValidationTests(unittest.TestCase):
    def test_unicode_text_respects_native_byte_limit(self):
        text = bounded_text("漢字🙂" * 2000)
        self.assertLessEqual(len(text.encode("utf-8")), 4096)
        self.assertTrue(("漢字🙂" * 2000).startswith(text))

    def test_network_fails_closed(self):
        with self.assertRaises(RuntimeError):
            deny_network(("example.com", 443))

    def test_rejects_unsupported_protocol(self):
        with self.assertRaises(ValueError):
            local_request({"version": 2})

    def test_preprocessing_input_does_not_require_ocr_models(self):
        with tempfile.TemporaryDirectory() as temporary:
            image = Path(temporary) / "image.png"
            image.write_bytes(b"\x89PNG\r\n\x1a\n" + bytes(20))
            self.assertEqual(local_image({"version": 1, "imagePath": str(image)}), image.resolve())

    def test_rejects_disguised_file_before_loading_ocr(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            image = root / "renamed.png"
            image.write_bytes(b"This is not image data")
            with self.assertRaises(ValueError):
                local_request({"version": 1, "imagePath": str(image), "modelRoot": str(root)})

    def test_requires_complete_local_models(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            image = root / "header.png"
            image.write_bytes(b"\x89PNG\r\n\x1a\n" + bytes(20))
            (root / "det").mkdir()
            (root / "det" / "inference.yml").write_text("{}")
            with self.assertRaises(ValueError):
                local_request({"version": 1, "imagePath": str(image), "modelRoot": str(root)})


if __name__ == "__main__":
    unittest.main()
