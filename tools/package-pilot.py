"""Assemble the local reader package with an explicit file list and stable ZIP metadata."""
import hashlib
import json
import os
import sys
import tempfile
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

root = Path.cwd()
build, media, output = map(Path, sys.argv[1:])
journal = Path("docs/journal/I01")
entries = {}


def add(name, path, owner):
    if name in entries or path.is_symlink() or not path.resolve().is_relative_to(owner.resolve()):
        raise ValueError(f"unsafe package entry {name}")
    entries[name] = path.read_bytes()


for item in (journal/"package-files.txt").read_text().splitlines():
    path = Path(item)
    if path.is_absolute() or ".." in path.parts or any(p.startswith(".git") and p!=".github" for p in path.parts):
        raise ValueError(f"invalid package path {item}")
    add(item, root/path, root)
# The implementation-stage package precedes final token reconciliation. A
# closed effort record must always include its cited source in the ZIP.
for row in json.loads((journal/"effort.json").read_text())["ids"]:
    if row["id"] == "I01" and row["measured_tokens"] is not None:
        add(str(journal/"token-usage.json"), journal/"token-usage.json", root)
# Keep the locally playable cartridge outside the evidence archive.
rom = (build/"lantern-room.gb").read_bytes()
expected = json.loads((root/"docs/journal/P01/comparison.json").read_text())["production"]["rust"]["rom_sha256"]
if hashlib.sha256(rom).hexdigest() != expected:
    raise ValueError("local cartridge differs from P01")
for path in ["frames.json","replay.png","lit-lantern.png"] + [f"frames/frame-{i:03d}.png" for i in range(66)]:
    add("media/"+path, media/path, media)
entries["START-HERE.md"] = b"# Lantern Room\n\n[Read the pilot results](docs/journal/I01/RESULTS.md) or [watch the slow-motion replay](media/replay.png).\n"
digest = lambda data: hashlib.sha256(data).hexdigest()
manifest = dict(format_version=1, runtime="DMG emulator", performance="fail", chromatic="pending",
                files={name:digest(data) for name,data in sorted(entries.items())})
entries["manifest.json"] = (json.dumps(manifest,indent=2)+"\n").encode()
output.parent.mkdir(parents=True,exist_ok=True)
with tempfile.TemporaryDirectory(dir=output.parent) as tmp:
    dest = Path(tmp)/"pilot.zip"
    with ZipFile(dest,"w") as archive:
        for name,data in sorted(entries.items()):
            info=ZipInfo(name,date_time=(1980,1,1,0,0,0))
            info.create_system=3
            info.external_attr=0o100644<<16
            archive.writestr(info,data,compress_type=ZIP_DEFLATED)
    with ZipFile(dest) as archive:
        checks=json.loads(archive.read("manifest.json"))["files"]
        if set(archive.namelist())!={"manifest.json",*checks} or any(digest(archive.read(n))!=v for n,v in checks.items()):
            raise ValueError("ZIP manifest mismatch")
    if any(n.lower().endswith((".gb",".gbc",".gba")) for n in entries):
        raise ValueError("cartridge included in evidence archive")
    local_rom = Path(tmp)/"lantern-room.gb"
    local_rom.write_bytes(rom)
    os.replace(local_rom, output.parent/local_rom.name)
    os.replace(dest,output)
receipt = dict(archive=output.name, archive_sha256=digest(output.read_bytes()),
               archived_files_including_manifest=len(entries), manifest_sha256=digest(entries["manifest.json"]),
               production_rom_sha256=expected)
(output.parent/"delivery-receipt.json").write_text(json.dumps(receipt,indent=2)+"\n")
print(output, receipt["archive_sha256"])
