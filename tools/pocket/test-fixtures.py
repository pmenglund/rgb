"""Run the same verifier against private copies of deliberately invalid inputs."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from fixtures import prepare, read_exact


def stage_cases(root, a, b, results):
    builds = root / "builds"
    lantern = builds / "p01/rust/lantern-room.gb"
    plate = builds / "p02/pressure-plate.gb"
    for path, data in ((lantern, a), (plate, b)):
        path.parent.mkdir(parents=True)
        path.write_bytes(data)
    staged = root / "staged"
    prepare(staged, builds)
    prepare(staged, builds)
    for path, data in ((lantern, a), (plate, b)):
        if read_exact(staged / path.name, len(data)) != data:
            sys.exit(f"staging changed {path.name}")

    def refuse(case, destination):
        try:
            prepare(destination, builds)
        except ValueError as error:
            results[case] = str(error).replace(str(root), "<scratch>")
        else:
            sys.exit(f"staging unexpectedly accepted {case}")

    link = root / "link"
    link.symlink_to(staged)
    refuse("symlink_directory", link)
    refuse("non_directory", plate)
    copy = staged / plate.name
    copy.unlink()
    refuse("incomplete_directory", staged)
    copy.symlink_to(plate)
    refuse("symlink_file", staged)
    copy.unlink()
    corrupt = bytes(len(b))
    copy.write_bytes(corrupt)
    refuse("corrupt_destination", staged)
    if read_exact(copy, len(b)) != corrupt:
        sys.exit("staging overwrote an existing file")
    plate.write_bytes(b + b"!")
    refuse("oversize_build", root / "oversize")


def exercise(binary, source, evidence):
    results = {}

    def reject(case, expected):
        result = subprocess.run([binary, work], capture_output=True, text=True)
        if result.returncode != 1 or expected not in result.stderr:
            sys.exit(f"{case}: expected rejection with {expected!r}, got {result}")
        results[case] = expected

    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        manifest = json.loads((evidence.parent / "verified.json").read_text())
        roms = sorted(manifest["roms"], key=lambda rom: rom["role"])
        first, second = (work / rom["file"] for rom in roms)
        a, b = (read_exact(source / rom["file"], rom["bytes"]) for rom in roms)
        stage_cases(work, a, b, results)
        path = work / "manifest.json"
        reject("missing_manifest", "manifest.json")
        path.write_text(json.dumps(manifest))
        reject("missing_rom", first.name)
        first.write_bytes(a[:-1] + bytes([a[-1] ^ 1]))
        second.write_bytes(b)
        reject("changed_byte", "SHA-256 mismatch")
        first.write_bytes(b)
        second.write_bytes(a)
        reject("swapped_cartridges", "expected 131072 bytes")
        x, y = roms
        x["sha256"], y["sha256"] = y["sha256"], x["sha256"]
        path.write_text(json.dumps(manifest))
        reject("rewritten_digests", "mismatched production record")
        x["sha256"], y["sha256"] = y["sha256"], x["sha256"]
        first.write_bytes(a)
        second.write_bytes(b)
        manifest["roms"] = [x, x]
        path.write_text(json.dumps(manifest))
        reject("duplicate_role", "mismatched production record")
        manifest["roms"] = [x, y]
        manifest["build_revision"] = "0" * 40
        path.write_text(json.dumps(manifest))
        reject("wrong_revision", "production build revision")
    evidence.write_text(json.dumps(results, indent=2) + "\n")


if __name__ == "__main__":
    exercise(sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3]))
