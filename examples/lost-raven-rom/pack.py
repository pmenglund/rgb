"""Assemble the Rust program, original graphics and text into one CGB cartridge."""
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import sys

import art

# Five-pixel capitals. Each byte describes one row, most significant dot first.
FONT = dict(zip("ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 .!?-/", """
0e11111f111111 1e11111e11111e 0f10101010100f 1e11111111111e 1f10101e10101f
1f10101e101010 0f10101311110e 1111111f111111 0e04040404040e 0702020212120c
11121418141211 1010101010101f 111b1515111111 11191513111111 0e11111111110e
1e11111e101010 0e11111115120d 1e11111e141211 0f10100e01011e 1f040404040404
1111111111110e 11111111110a04 1111111515150a 11110a040a1111 11110a04040404
1f01020408101f 0e11131519110e 040c040404040e 0e11010204081f 1e01010e01011e
02060a121f0202 1f10101e01011e 0e10101e11110e 1f010204080808 0e11110e11110e
0e11110f01010e 00000000000000 00000000000606 04040404040004 0e110102040004
0000001f000000 01010204081010
""".split(), strict=True))

REALMS = ["MIDGARD", "JOTUNHEIM", "ASGARD"]
GOALS = ["LIGHT THE BEACON", "FIND THE FEATHER", "CROSS BIFROST"]
# These cards occupy views 48..59. The final slot ends at the 512 KiB boundary.
CARDS = [
    (0, "title", {}),
    (0, "plain", {1: " ODIN SPEAKS ", 4: " HUGINN CAME HOME ",
                  6: " BUT MUNINN IS LOST ", 9: " LIGHT THE BEACON ",
                  11: " FIND MY RAVEN ", 15: " A  SET SAIL "}),
    (0, "ending", {1: " THE BEACON BURNS ", 3: " SILVER FEATHERS! ", 15: " A  JOTUNHEIM "}),
    (1, "ending", {1: " A SILVER FEATHER ", 3: " THE ICE GIVES WAY ", 15: " A  ASGARD "}),
    (2, "ending", {1: " MUNINN ANSWERS ", 3: " TWO RAVENS RETURN ", 15: " A  THE END "}),
    (1, "plain", {3: " GAME OVER ", 7: " ONE CONTINUE ", 10: " A  TRY AGAIN ", 12: " B  RETURN HOME "}),
    (1, "plain", {3: " GAME OVER ", 8: " NO CONTINUES ", 14: " A  RETURN HOME "}),
    (0, "title", {2: " THE CALL FADES ", 4: " TRY ANOTHER DAWN ", 15: " A  TITLE "}),
    (2, "plain", {1: " THE LOST RAVEN ", 4: " AN RGB ORIGINAL ", 6: " ART AND MUSIC ", 7: " FOR GAME BOY COLOR ", 10: " RUNES FOUND ", 15: " A  TITLE "}),
] + [(r, "plain", {1: " PAUSED ", 3: REALMS[r], 5: GOALS[r],
                    8: " A TWICE  LIFT ", 9: " HOLD A   GLIDE ", 10: " B        CAST ",
                    11: " UP       FINISH ", 15: " START  RESUME "}) for r in range(3)]


def pattern(rows):
    return bytes(b for row in rows for b in (row, row))


def letter(tiles, tilemap, attrs, palettes, lines):
    palettes[56:64] = struct.pack("<4H", 0x2044, 0x3d03, 0x29ff, 0x6fdf)
    for i, key in enumerate(FONT, 208):
        tiles[i*16:i*16+16] = pattern([x << 2 for x in bytes.fromhex(FONT[key])] + [0])
    for row, text in lines.items():
        if len(text) > 20:
            raise ValueError(text)
        start = row*32 + (20-len(text))//2
        for off, glyph in enumerate(text):
            tilemap[start+off] = 208 + "".join(FONT).index(glyph)
            attrs[start+off] = 7


def title(tiles, tilemap, attrs):
    # Title letters and the button prompt use disjoint slots in the atlas.
    for i, key in enumerate(" THE LOST RAVEN "):
        rows = [0] + [v << 2 for v in bytes.fromhex(FONT[key]) for _ in range(2)] + [0]
        for j in range(2):
            tile = 208 + 2*i + j
            rows8 = rows[j*8:j*8+8]
            tiles[tile*16:tile*16+16] = bytes(
                c for k, row in enumerate(rows8)
                for c in (row if j == 0 or k < 3 else 0, row))
            pos = 32*(2+j) + 2+i
            tilemap[pos], attrs[pos] = tile, 7
    for i, key in enumerate(" PRESS START "):
        tile = 240+i
        tiles[tile*16:tile*16+16] = pattern([x << 2 for x in bytes.fromhex(FONT[key])] + [0])
        tilemap[15*32+3+i], attrs[15*32+3+i] = tile, 7


def views(export):
    for scene, line in enumerate(subprocess.check_output([export], text=True).splitlines()):
        name, *data = line.split()
        ledges = list(zip(*[iter(map(int, data))]*3, strict=True))
        if len(ledges) != 6 or any(x+w > 32 or not 5 <= y <= 16 or w < 1 for x,y,w in ledges):
            raise ValueError(f"invalid room {scene}")
        r, n = divmod(scene, 16)
        hints = {}
        if n == 0:
            hints = {2: REALMS[r], 16: [" A JUMP  HOLD GLIDE ", " RIDE THE GUST ", " CHAIN YOUR JUMPS "][r]}
        elif r == 0 and n == 1:
            hints = {16: " A TWICE  RAVEN " }
        elif r == 0 and n == 2:
            hints = {16: " B  RUNE MAGIC " }
        elif n == 8:
            hints = {2: " CHECKPOINT "}
        elif n == 15:
            hints = {2: " UP AT THE SUMMIT "}
        yield r, n, ledges, name, hints
    for r, name, text in CARDS:
        yield r, 0, [], name, text


def pack_views(rom, export):
    entries = list(views(export))
    if len(entries) != 60:
        raise ValueError("expected 48 playable views and 12 cards")
    for view, (r, n, ledges, name, lines) in enumerate(entries):
        tiles, tilemap, attrs, palettes = map(bytearray, art.scene(r, n, ledges, name))
        if list(map(len, (tiles,tilemap,attrs,palettes))) != [4096,576,576,64] or max(tilemap) >= 208:
            raise ValueError(f"invalid background {view}")
        letter(tiles, tilemap, attrs, palettes, lines)
        if 50 <= view <= 52:
            letter(tiles, tilemap, attrs, palettes, {15: lines[15].center(20)})
        if view == 48:
            title(tiles, tilemap, attrs)
        base = 32768 + view*8192
        for offset, data in [(0,tiles),(4096,tilemap),(5120,attrs),(6144,palettes)]:
            rom[base+offset:base+offset+len(data)] = data
        if view == 48:
            obj, colors = art.sprites()
            if len(colors)!=64 or len(obj)!=4096 or any(obj[1120:]):
                raise ValueError("object tile allocation exceeded")
            rom[base+0x1840:base+0x1880] = colors
            rom[base+0x1900:base+0x1d60] = obj[:1120]


def pack(output, llvm):
    raw = Path("target/lost-raven.gbc").read_bytes()
    if len(raw) != 32768 or raw[0x143] != 192 or raw[0x147:0x14a] != bytes([25,0,0]):
        raise ValueError("expected a flat CGB-only MBC5 program")
    sizes = subprocess.check_output([llvm/"llvm-size", "-A", "target/lost-raven.elf"], text=True)
    sections = {s[0]: [int(s[2]), int(s[1])] for line in sizes.splitlines()
                if len(s := line.split()) == 3 and s[1].isdigit() and s[2].isdigit()}
    if any(sum(sections[s]) > 0x4000 for s in (".text", ".text.rrt0")):
        raise ValueError("program overflows the fixed ROM window")
    if any(sum(sections[s]) > 0xc100 for s in (".data", ".bss")):
        raise ValueError("WRAM overlaps the OAM shadow")
    rom = bytearray(raw + b"\xff" * (524288-len(raw)))
    pack_views(rom, output/"export")
    rom[0x148] = 4
    rom[0x14d] = -(sum(rom[0x134:0x14d])+25) & 255
    rom[0x14e:0x150] = ((sum(rom[:0x14e])+sum(rom[0x150:])) & 65535).to_bytes(2, "big")
    sha = hashlib.sha256(rom).hexdigest()
    manifest = dict(rom_sha256=sha, bytes=len(rom), scenes=60, sections=sections,
                    bank_size=16384, views_per_bank=2, first_view_bank=2)
    (output/"layout.json").write_text(json.dumps(manifest, indent=2, sort_keys=True)+"\n")
    (output/"lost-raven.gbc").write_bytes(rom)
    print(f"{sha}  {output/'lost-raven.gbc'}")


if __name__ == "__main__":
    pack(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
