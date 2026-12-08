"""Build original DMG tile bytes, room cells and script from the Lantern Room source."""
import argparse
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def assets(spec):
    tiles = bytearray()
    for tile in spec["tiles"]:
        if len(tile) != 8 or any(len(row) != 8 or set(row) - set("0123") for row in tile):
            raise ValueError("expected an 8 by 8 four-shade tile")
        for row in tile:
            for bit in (0, 1):
                tiles.append(sum(((int(pixel) >> bit) & 1) << (7-i) for i, pixel in enumerate(row)))
    if len(spec["map"]) != 18 or any(len(row) != 20 for row in spec["map"]):
        raise ValueError("room must fill the visible background")
    cells = bytes(spec["legend"][ch] for row in spec["map"] for ch in row)
    # Both cartridge movement loops rely on a solid perimeter.
    if any(cells[y*20+x] not in spec["solid"] for y in range(18) for x in range(20)
           if x in (0, 19) or y in (0, 17)):
        raise ValueError("room perimeter must be solid")
    if set(spec["solid"]) != {1, 7} or any(tile >= len(spec["tiles"]) for tile in cells):
        raise ValueError("unknown tile or solid terrain type")
    for x, y in (spec["player"], spec["lantern"]):
        if not (0 < x < 19 and 0 < y < 17) or cells[y * 20 + x] in spec["solid"]:
            raise ValueError("player and lantern must start on open interior cells")
    if spec["player"] == spec["lantern"]:
        raise ValueError("player and lantern must occupy distinct cells")
    return {"tiles": bytes(tiles), "cells": cells, "script": bytes.fromhex(spec["script"])}


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    spec = json.loads((ROOT / "demo/room.json").read_text())
    args.output.mkdir(parents=True, exist_ok=True)
    header = []
    for name, data in assets(spec).items():
        (args.output / (name + ".bin")).write_bytes(data)
        header.append("const unsigned char room_" + name + "[] = {" + ",".join(map(str, data)) + "};")
    constants = []
    for key in ("player", "lantern"):
        for axis, value in zip(("x", "y"), spec[key]):
            constants.append(f"const {key.upper()}_{axis.upper()}: u8 = {value};")
            header.append(f"#define {key.upper()}_{axis.upper()} {value}")
    (args.output / "positions.rs").write_text("\n".join(constants) + "\n")
    (args.output / "room_assets.h").write_text("\n".join(header) + "\n")
