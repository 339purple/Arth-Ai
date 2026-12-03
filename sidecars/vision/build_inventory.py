"""Conservative build-environment inventory, not an audited runtime SBOM."""
import argparse
import hashlib
from importlib import metadata
import json
from pathlib import Path
import re
import shutil


def create_inventory(destination):
    destination.mkdir(parents=True, exist_ok=False)
    packages = []
    for distribution in sorted(metadata.distributions(), key=lambda item: item.metadata["Name"].lower()):
        name = distribution.metadata["Name"]
        version = distribution.version
        safe_name = re.sub(r"[^a-zA-Z0-9._-]", "_", name + "-" + version)
        notices = []
        for index, entry in enumerate(distribution.files or []):
            if not any(word in Path(str(entry)).name.lower() for word in ("license", "licence", "copyright", "notice", "copying")):
                continue
            source = Path(distribution.locate_file(entry))
            if not source.is_file() or source.suffix.lower() in (".py", ".pyc", ".pyd", ".dll"):
                continue
            target = destination / "notices" / safe_name / f"{index}-{source.name}"
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, target)
            notices.append({"source": str(entry), "file": target.relative_to(destination).as_posix(), "sha256": hashlib.sha256(target.read_bytes()).hexdigest()})
        packages.append({"name": name, "version": version,
                         "declaredLicense": distribution.metadata.get("License-Expression") or distribution.metadata.get("License"),
                         "licenseClassifiers": [item for item in distribution.metadata.get_all("Classifier", []) if item.startswith("License ::")],
                         "notices": notices, "reviewStatus": "not-reviewed"})
    report = {"scope": "Entire contributor environment, including build-only packages; not an exact runtime SBOM",
              "releaseApproved": False, "packages": packages}
    (destination / "inventory.json").write_text(json.dumps(report, indent=2, ensure_ascii=True), encoding="utf-8")
    (destination / "environment-versions.txt").write_text("\n".join(f"{item['name']}=={item['version']}" for item in packages) + "\n", encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, required=True)
    create_inventory(parser.parse_args().output)
