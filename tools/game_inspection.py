"""Package Rust-declared fields (v1) or generated named objects (v2) with the linked ROM."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
from tempfile import NamedTemporaryFile

WIDTH = {"u8": 1, "u16le": 2, "bool": 1}


def cgb_only(header):
    """Use Pocket's DMG session profile for dual-mode cartridges."""
    if len(header) <= 0x143:
        raise ValueError("Incomplete cartridge header")
    return header[0x143] & 0xc0 == 0xc0


def screen_rgb(gb, header):
    """Use the same RGB555 expansion as tools/pocket/comparison.py."""
    rgb = gb.screen.ndarray[:, :, :3]
    return (rgb & 248) | (rgb >> 5) if cgb_only(header) else rgb


def validate(layout):
    stride = layout["slot_size"]
    base = layout["address"]
    if (layout["version"] != 1 or not 1 <= stride <= 255
            or not 0xc000 <= base <= 0xd000 - (1 + 2 * stride)):
        raise ValueError("unsupported inspection layout or work RAM address")
    names = set()
    for field in layout["fields"]:
        name, kind, offset = field["name"], field["type"], field["offset"]
        if (not name.isidentifier() or name in names or kind not in WIDTH
                or not 0 <= offset <= stride - WIDTH[kind]):
            raise ValueError("invalid inspection field")
        names.add(name)


def replace_bytes(path, data):
    with NamedTemporaryFile(dir=path.parent, delete=False) as tmp:
        pending = Path(tmp.name)
        try:
            tmp.write(data)
            tmp.flush()
            pending.replace(path)
        finally:
            pending.unlink(missing_ok=True)


def symbol(listing, name, kinds):
    matches = [parts for line in listing.splitlines() if len(parts := line.split()) == 4
               and parts[3] == name and parts[2] in kinds]
    if len(matches) != 1:
        raise ValueError(f"expected one inspection symbol {name}")
    return tuple(int(part, 16) for part in matches[0][:2])


def compiled_layout(listing, rom):
    start, length = symbol(listing, "_RGB_INSPECT_SCHEMA_V1", ("T", "R"))
    if start < 0 or length <= 0 or start + length > min(len(rom), 0x4000):
        raise ValueError("inspection field declaration must fit in fixed ROM")
    declarations = rom[start:start + length].decode("ascii").splitlines()
    if not declarations or declarations[0] != "game_update:u16":
        raise ValueError("missing inspection update counter")
    fields = []
    offset = 0
    for declaration in declarations:
        name, _, kind = declaration.partition(":")
        kind = {"u16": "u16le", "u8": "u8", "bool": "bool"}.get(kind)
        if kind is None:
            raise ValueError(f"unsupported inspection field {declaration!r}")
        fields.append(dict(name=name, type=kind, offset=offset))
        offset += WIDTH[kind]
    name = "_RGB_INSPECT_V1"
    address, size = symbol(listing, name, ("B", "D"))
    if size != 1 + 2 * offset:
        raise ValueError("inspection storage size differs from the compiled fields")
    layout = dict(version=1, symbol=name, slot_size=offset, fields=fields, address=address)
    validate(layout)
    return layout


def named_layout(listing, layout):
    if layout["version"] != 2 or layout["symbol"] != "_RGB_INSPECT_V2":
        raise ValueError("expected a named inspection layout")
    address, size = symbol(listing, layout["symbol"], ("B", "D"))
    if size != 1 + 2 * layout["slot_size"]:
        raise ValueError("inspection storage size differs from inspect-fields.json")
    # Both formats use the same two slots and fixed work RAM bounds.
    validate(dict(version=1, address=address, slot_size=layout["slot_size"], fields=[]))
    return dict(layout, address=address)


def package(rom, *, named=False):
    """Called directly after cargo-gb links the inspection build."""
    llvm = os.environ.get("RGB_LLVM_BIN")
    if not llvm:
        sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
        llvm = Path(sysroot).parent / "llvm/bin"
    listing = subprocess.check_output([Path(llvm) / "llvm-nm", "--defined-only", "--print-size",
                                       rom.with_suffix(".elf")], text=True)
    data = rom.read_bytes()
    if named:
        layout = named_layout(listing, json.loads(Path("inspect-fields.json").read_text()))
    else:
        layout = compiled_layout(listing, data)
    layout["rom_sha256"] = hashlib.sha256(data).hexdigest()
    target = rom.parent / "inspection" / rom.name
    target.parent.mkdir(exist_ok=True)
    replace_bytes(target, data)
    replace_bytes(target.with_suffix(".inspect.json"), (json.dumps(layout, indent=2) + "\n").encode())
    return target


def load_layout(path, rom_bytes):
    layout = json.loads(path.read_text())
    if layout["rom_sha256"] != hashlib.sha256(rom_bytes).hexdigest():
        raise ValueError("inspection layout belongs to another cartridge")
    validate(layout)
    return layout


def read_state(gb, layout):
    base = layout["address"]
    selector = gb.memory[base]
    if selector not in (0xa0, 0xa1):
        return None  # The game has not committed its first update.
    stride = layout["slot_size"]
    start = base + 1 + (selector & 1) * stride
    slot = bytes(gb.memory[start:start + stride])
    values = {}
    for field in layout["fields"]:
        kind, offset = field["type"], field["offset"]
        value = int.from_bytes(slot[offset:offset + WIDTH[kind]], "little")
        if kind == "bool" and value > 1:
            raise ValueError("invalid Boolean in the published game state")
        values[field["name"]] = bool(value) if kind == "bool" else value
    return {"rom_sha256": layout["rom_sha256"], "emulator_frame": gb.frame_count, "state": values}


if __name__ == "__main__":
    import sys

    print(package(Path(sys.argv[1])))
