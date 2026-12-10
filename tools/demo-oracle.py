"""Pair the original gameplay oracle with the reviewed Rust build identities."""
import json
from pathlib import Path


def current_oracle():
    journal = Path("docs/journal")
    original = json.loads((journal / "P01/comparison.json").read_text())
    revision = Path("reference/vm-revision").read_text().strip()
    builds = json.loads((journal / revision / "roms.json").read_text())
    original["rust"] = builds["trace"]
    original["production"]["rust"] = builds["game"]
    return original


if __name__ == "__main__":
    print(json.dumps(current_oracle()))
