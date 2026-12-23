"""Assemble a single MBC5 image from one linked program and optional Raven artwork."""

from hashlib import sha256
import fcntl
import json
import tempfile
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys

from game_inspection import named_layout

ROOT = Path(__file__).resolve().parents[1]
EXAMPLES = ROOT / "examples"
CART = EXAMPLES / "multicart-rom"
RAVEN = EXAMPLES / "lost-raven-rom"
GAMES = {
    "lantern-room": "demo-rom",
    "lost-raven": "lost-raven-rom",
    "pressure-plate": "pressure-plate-rom",
}
SIZE = 512 * 1024


def prepare(work, games, missed_door=False):
    for name in ("rgb-target", "rgb-hal", "rgb-vm", "rgb-arcade", "rgb-inspect"):
        src = ROOT / "crates" / name
        dest = work / "crates" / name
        shutil.copytree(src / "src", dest / "src")
        # The compact VM needs no native linker script.
        (dest / "Cargo.toml").write_text(
            (src / "Cargo.toml").read_text().replace("[package]", "[package]\nbuild = false")
        )
    for name in (*GAMES.values(), CART.name):
        src = EXAMPLES / name
        dest = work / "examples" / name
        shutil.copytree(src / "src", dest / "src")
        for f in ("header.toml", "build.rs", "inspect-fields.json"):
            if (src / f).exists():
                shutil.copyfile(src / f, dest / f)
        manifest = (src / "Cargo.toml").read_text().split("[workspace]")[0]
        if name == CART.name:
            manifest = manifest.replace("default = []", "default = " + json.dumps(games))
        else:
            manifest = manifest.replace('["staticlib"]', '["rlib"]')
            manifest = manifest.replace(
                "[dependencies]\n",
                '[dependencies]\nrgb-arcade = { path = "../../crates/rgb-arcade" }\n',
            )
        (dest / "Cargo.toml").write_text(manifest)
    if missed_door:
        path = work / "examples/pressure-plate-rom/src/lib.rs"
        original = "if was_open == room.door_open { 2 } else { 3 }"
        source = path.read_text()
        if source.count(original) != 1:
            raise ValueError("expected one Pressure Plate redraw condition")
        path.write_text(source.replace(original, "if was_open == room.door_open { 2 } else { 2 }"))
    sys.path.insert(0, str(RAVEN))
    from pack import FONT
    from multicart_menu import draw

    draw(work / "examples/multicart-rom", FONT)
    plate = Path("examples/pressure-plate-rom/assets")
    shutil.copytree(ROOT / plate, work / plate)
    for file in ("tools/room-assets.py", "demo/room.json"):
        (work / file).parent.mkdir(exist_ok=True)
        shutil.copyfile(ROOT / file, work / file)
    profile = (CART / "Cargo.toml").read_text().split("[workspace]")[1]
    (work / "Cargo.toml").write_text(
        '[workspace]\nresolver = "2"\nmembers = ["crates/*", "examples/*"]\n' + profile
    )
    shutil.copyfile(CART / "Cargo.lock", work / "Cargo.lock")


# Addresses are half-open. The stack pointer is checked at instruction
# boundaries by the Pocket replay, including interrupts and DMA.
RESERVED = {
    "oam": [0xC800, 0xC8A0],
    "state": [0xC900, 0xC912],
    "crest": [0xC920, 0xC921],
    "panic": [0xC9FF, 0xCA00],
    "text": [0xCA00, 0xCA14],
    "dma": [0xFF80, 0xFF8A],
}
# MC01 reviewed the entire position-independent transfer routine with
# llvm-objdump. Pin the machine code, including register loads, loops and the
# bank-1 restore. Re-review before accepting any change in generated code.
TRANSFER = "e2146c934fbf30d9c0c1e797106123404be1b3445eba2ae7eb1159b1a1a1e04c"
# Banks 2..31 from the independently built LR01 standalone, including gaps.
ART = "83c548260f0d1dc624f3b79a532c6016096d5e4a97ce669507d1e1f2d3fd76db"
# Publish the manifest last. It identifies all files from this build.
FILES = ("rgb-multicart.elf", "rgb-multicart.gbc", "manifest.json")
DESCRIPTOR = "rgb-multicart.inspect.json"
PUBLISHED_FILES = (*FILES[:-1], DESCRIPTOR, FILES[-1])


def digest(data):
    return sha256(data).hexdigest()


def dispatch(symbols, games, data):
    # This is the pinned SM83 ABI for repr(C) Game: byte slice, then code
    # pointer. Check the actual table in the ROM, independently of build.rs.
    labels = {
        "lost-raven": b"THE LOST RAVEN",
        "pressure-plate": b"PRESSURE PLATE",
        "lantern-room": b"LANTERN ROOM",
    }
    start, length = symbols["_GAMES"]
    if length != 6 * len(games) or not 0x150 <= start <= 0x8000 - length:
        raise ValueError("invalid menu table")
    if set(games) != labels.keys() & symbols.keys():
        raise ValueError("unexpected linked games")
    for i, game in enumerate(games):
        offset, size, target = struct.unpack_from("<HHH", data, start + 6 * i)
        if (
            target != symbols[game][0]
            or sum(symbols[game]) > 0x8000
            or offset + size > 0x8000
            or data[offset : offset + size] != labels[game]
        ):
            raise ValueError(f"incorrect menu dispatch for {game}")


def layout(sections, symbols, games, data):
    start, length = sections[".text.rrt0"]
    text, size = sections[".text"]
    init = symbols["s__INITIALIZER"][0]
    if not (
        start == 0x150
        and start + length <= min(text, 0x4000)
        and text + size <= init
        and init + sections[".data"][1] <= 0x8000
        and symbols["l__INITIALIZER"][0] == sections[".data"][1]
    ):
        raise ValueError("invalid program or initializer bounds")
    dispatch(symbols, games, data)
    end = 0xC000
    for section in (".data", ".bss"):
        addr, length = sections[section]
        if not end <= addr <= addr + length <= RESERVED["oam"][0]:
            raise ValueError("static RAM overlaps scratch memory")
        end = addr + length
    for name, game in [("_ROOM_SCRIPT", "lantern-room"), ("_transfer", "lost-raven")]:
        if (name in symbols) != (game in games):
            raise ValueError(f"unexpected feature set for {name}")
        if name not in symbols:
            continue
        addr, length = symbols[name]
        if not start <= addr < addr + length <= text or addr + length > 0x4000:
            raise ValueError(f"{name} outside fixed ROM")
        actual = data[addr : addr + length]
        if name == "_ROOM_SCRIPT":
            spec = json.loads((ROOT / "demo/room.json").read_text())
            if actual != bytes.fromhex(spec["script"]):
                raise ValueError("linked Lantern script differs")
        elif digest(actual) != TRANSFER:
            raise ValueError("unreviewed Raven transfer or missing bank restore")


def inspect(elf, llvm):
    sizes = subprocess.check_output([llvm / "llvm-size", "-A", elf], text=True)
    sections = {
        s[0]: [int(s[2]), int(s[1])]
        for line in sizes.splitlines()
        if len(s := line.split()) == 3 and s[1].isdigit() and s[2].isdigit()
    }
    nm = subprocess.check_output([llvm / "llvm-nm", "-n", "-S", elf], text=True)
    names = {"_GAMES", "_transfer", "_ROOM_SCRIPT", "s__INITIALIZER", "l__INITIALIZER"}
    symbols = {
        s[3]: [int(s[0], 16), int(s[1], 16)]
        for line in nm.splitlines()
        if len(s := line.split()) == 4 and s[3] in names
    }
    for game in GAMES:
        crate = game.replace("-", "_")
        entries = [
            line.split() for line in nm.splitlines() if line.endswith(f"{len(crate)}{crate}4main")
        ]
        if entries:
            (entry,) = entries
            symbols[game] = [int(entry[0], 16), int(entry[1], 16)]
    return sections, symbols, nm


def checksums(data):
    data[0x14D] = -(sum(data[0x134:0x14D]) + 25) & 255
    total = sum(data[:0x14E]) + sum(data[0x150:])
    data[0x14E:0x150] = (total & 65535).to_bytes(2, "big")


def validate(data, games, save=False):
    bank_profile = bytes([0x1B, 4, 2] if save else [0x19, 4, 0])
    if (
        len(data) != SIZE
        or data[0x134:0x13E] != b"RGB ARCADE"
        or data[0x143] != 0xC0
        or data[0x147:0x14A] != bank_profile
    ):
        raise ValueError("incorrect cartridge header or size")
    if (25 + sum(data[0x134:0x14E])) % 256:
        raise ValueError("header checksum mismatch")
    if (sum(data) - sum(data[0x14E:0x150])) % 65536 != int.from_bytes(data[0x14E:0x150], "big"):
        raise ValueError("global checksum mismatch")
    if "lost-raven" not in games:
        if data[32768:] != b"\xff" * (SIZE - 32768):
            raise ValueError("unexpected art in a room-only build")
        return []
    if digest(data[32768:]) != ART:
        raise ValueError("Raven art or padding differs from standalone")
    return [{"offset": n, "sha256": digest(data[n : n + 8192])} for n in range(32768, SIZE, 8192)]


def checked_build(directory):
    def read(name):
        path = directory / name
        if path.is_symlink() or not path.is_file():
            raise ValueError(f"inconsistent multicart build: expected a regular file at {path}")
        return path.read_bytes()

    manifest = json.loads(read("manifest.json"))
    data = read("rgb-multicart.gbc")
    elf = read("rgb-multicart.elf")
    if digest(elf) != manifest["elf_sha256"] or digest(data) != manifest["rom_sha256"]:
        raise ValueError("inconsistent multicart build")
    inspect_enabled = manifest.get("inspect", False)
    if type(inspect_enabled) is not bool or type(manifest.get("save", False)) is not bool:
        raise ValueError("inconsistent multicart build flags")
    if inspect_enabled:
        descriptor = read(DESCRIPTOR)
        if digest(descriptor) != manifest.get("inspect_sha256"):
            raise ValueError("inconsistent multicart inspection descriptor")
        if json.loads(descriptor).get("rom_sha256") != manifest["rom_sha256"]:
            raise ValueError("inspection descriptor belongs to another cartridge")
    else:
        descriptor = directory / DESCRIPTOR
        if descriptor.exists() or descriptor.is_symlink() or "inspect_sha256" in manifest:
            raise ValueError("stale multicart inspection descriptor")
    return manifest, data


def read_build(directory):
    # Also works on the read-only artifact mount in the offline host job.
    with (directory / ".build.lock").open("rb") as lock:
        fcntl.flock(lock, fcntl.LOCK_SH)
        return checked_build(directory)


def install(source, output):
    # Serialize writers and restore all old files on a failed replacement.
    # Never replace verification directories or unrelated user files.
    output.mkdir(parents=True, exist_ok=True)
    with (output / ".build.lock").open("a") as lock, tempfile.TemporaryDirectory(dir=output) as tmp:
        fcntl.flock(lock, fcntl.LOCK_EX)
        tmp = Path(tmp)
        for name in PUBLISHED_FILES:
            if name != DESCRIPTOR or (source / name).is_file():
                shutil.copyfile(source / name, tmp / name)
            dst = output / name
            if dst.is_symlink() or (dst.exists() and not dst.is_file()):
                raise ValueError(f"unexpected output at {dst}")
            if dst.exists():
                os.link(dst, tmp / ("old-" + name))
        done = []
        try:
            for name in PUBLISHED_FILES:
                if name == DESCRIPTOR and not (tmp / name).exists():
                    if (tmp / ("old-" + name)).exists():
                        (output / name).unlink()
                    else:
                        continue
                else:
                    os.replace(tmp / name, output / name)
                done.append(name)
        except OSError:
            for name in reversed(done):
                backup = tmp / ("old-" + name)
                if backup.exists():
                    os.replace(backup, output / name)
                else:
                    (output / name).unlink()
            raise


def pack(work, games, llvm, output, inspect_enabled=False, save=False, launch=None):
    base = work / "examples/multicart-rom/target/rgb-multicart"
    elf = base.with_suffix(".elf")
    data = bytearray(base.with_suffix(".gbc").read_bytes())
    if len(data) != 32768 or data[0x143] != 192 or data[0x147:0x14A] != bytes([25, 0, 0]):
        raise ValueError("unexpected flat image")
    sections, symbols, listing = inspect(elf, llvm)
    layout(sections, symbols, games, data)
    inputs = {"flat": digest(data), "lock": digest((work / "Cargo.lock").read_bytes())}
    data.extend(b"\xff" * (SIZE - len(data)))
    if "lost-raven" in games:
        sys.path.insert(0, str(RAVEN))
        from pack import pack_views

        pack_views(data, work / "export")
        inputs["art"] = ART
    data[0x147:0x14A] = bytes([0x1B, 4, 2] if save else [0x19, 4, 0])
    checksums(data)
    views = validate(data, games, save)
    pins = json.loads((ROOT / "reference/rust-target.json").read_text())
    manifest = dict(
        games=games,
        inspect=inspect_enabled,
        save=save,
        inputs=inputs,
        views=views,
        sections=sections,
        symbols=symbols,
        tools={k: pins[k]["commit"] for k in ("rust", "llvm", "rust_gb")},
        reserved=RESERVED,
        bank_size=16384,
        bytes=len(data),
        rom_sha256=digest(data),
        elf_sha256=digest(elf.read_bytes()),
        header=dict(cgb=data[0x143], mapper=data[0x147], size=data[0x148], ram=data[0x149]),
    )
    if inspect_enabled:
        spec = work / "examples/multicart-rom/inspect-fields.json"
        descriptor = named_layout(listing, json.loads(spec.read_text()))
        start = descriptor["address"]
        size = 1 + 2 * descriptor["slot_size"]
        if not any(sections[key][0] <= start <= sum(sections[key]) - size
                   for key in (".data", ".bss")):
            raise ValueError("inspection region falls outside static work RAM")
        descriptor["rom_sha256"] = manifest["rom_sha256"]
        path = work / DESCRIPTOR
        path.write_text(json.dumps(descriptor, indent=2) + "\n")
        manifest["inspect_sha256"] = digest(path.read_bytes())
    (work / "rgb-multicart.gbc").write_bytes(data)
    (work / "manifest.json").write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    shutil.copyfile(elf, work / "rgb-multicart.elf")
    checked_build(work)
    install(work, output)
    if launch is not None:
        # This directory belongs to the requesting process. Copy from its
        # private stage so another publisher cannot substitute a newer build.
        install(work, launch)
        published, _ = read_build(launch)
        if published != manifest:
            raise ValueError("multicart launch does not match this build")
        for name in PUBLISHED_FILES:
            if (launch / name).is_file():
                (launch / name).chmod(0o400)
    print(digest(data), output / "rgb-multicart.gbc")


if __name__ == "__main__":
    games = os.environ["RGB_MULTICART_GAMES"].split(",")
    if len(set(games)) != len(games) or len(games) < 2 or not set(games) <= GAMES.keys():
        raise SystemExit("expected two or three distinct RGB game IDs")
    inspect_enabled = os.environ.get("RGB_MULTICART_INSPECT") or "0"
    save = os.environ.get("RGB_MULTICART_SAVE") or "0"
    missed_door = os.environ.get("RGB_ARCADE_TEST_MISSED_DOOR") or "0"
    if any(value not in ("0", "1") for value in (inspect_enabled, save, missed_door)) or (
        missed_door == "1" and inspect_enabled != "1"
    ):
        raise SystemExit("invalid multicart profile or inspect-only door test")
    if sys.argv[1] == "prepare":
        prepare(Path(sys.argv[2]), games, missed_door == "1")
    elif sys.argv[1] == "pack":
        launch = os.environ.get("RGB_MULTICART_LAUNCH_OUT")
        pack(Path(sys.argv[2]), games, Path(sys.argv[3]), Path(sys.argv[4]),
             inspect_enabled == "1", save == "1", Path(launch) if launch else None)
    else:
        raise SystemExit("expected prepare or pack")
