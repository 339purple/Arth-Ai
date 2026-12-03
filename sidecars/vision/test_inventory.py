import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from build_inventory import create_inventory


class FakeMetadata(dict):
    def get_all(self, key, default):
        return default


class InventoryTests(unittest.TestCase):
    def test_preserves_notice_and_marks_inventory_unreviewed(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            notice = root / "LICENSE"
            notice.write_text("Example notice", encoding="utf-8")

            class Distribution:
                metadata = FakeMetadata(Name="example", License="MIT")
                version = "1.0"
                files = [Path("LICENSE")]

                def locate_file(self, entry):
                    return root / entry

            with patch("build_inventory.metadata.distributions", return_value=[Distribution()]):
                create_inventory(root / "output")
            report = json.loads((root / "output/inventory.json").read_text())
            self.assertFalse(report["releaseApproved"])
            package = report["packages"][0]
            self.assertEqual(package["reviewStatus"], "not-reviewed")
            self.assertEqual((root / "output" / package["notices"][0]["file"]).read_text(), "Example notice")
            with self.assertRaises(FileExistsError):
                create_inventory(root / "output")


if __name__ == "__main__":
    unittest.main()
