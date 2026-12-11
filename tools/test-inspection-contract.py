"""Exercise the snapshot reader and published inspection records in offline host CI."""
import hashlib
import json
from pathlib import Path
from types import SimpleNamespace

from frame_png import read_inspection
from game_inspection import compiled_layout, named_layout, read_state, validate

ROOT = Path(__file__).resolve().parent.parent
layout = json.loads((ROOT / "examples/pressure-plate-rom/inspect-fields.json").read_text())
# This archived v1 example remains a compatibility fixture for existing consumers.
# New starters carry field declarations in the cartridge itself.
schema = b"game_update:u16\nplayer_x:u8\nplayer_y:u8\ndoor_open:bool\n"
listing = f"200 {len(schema):x} T _RGB_INSPECT_SCHEMA_V1\nc000 b B _RGB_INSPECT_V1"
rom = bytes(0x200) + schema
assert compiled_layout(listing, rom) == dict(layout, address=0xc000)
for bad_listing, bad_rom in (
        (listing.splitlines()[0], rom), (listing + "\n" + listing, rom),
        (listing.replace("200 ", "4000 "), rom), (listing, rom[:-1]),
        (listing.replace("c000 b", "c000 a"), rom),
        (listing, rom.replace(b"door_open:bool", b"door_open:nope")),
        (listing, rom.replace(b"door_open", b"player_x ")),
        (listing, rom.replace(b"player_y", b"player_x"))):
    try:
        compiled_layout(bad_listing, bad_rom)
    except ValueError:
        pass
    else:
        raise AssertionError("accepted malformed compiled inspection layout")
# Named descriptors come from the generator and must match the linked v2 storage.
named = dict(version=2, symbol="_RGB_INSPECT_V2", slot_size=5, objects=[])
named_listing = "c000 b B _RGB_INSPECT_V2"
assert named_layout(named_listing, named) == dict(named, address=0xc000)
for symbols, descriptor in (
        (listing, named), (named_listing, layout), (named_listing, dict(named, slot_size=6)),
        (named_listing.replace("c000", "cfff"), named),
        (named_listing + "\n" + named_listing, named)):
    try:
        named_layout(symbols, descriptor)
    except ValueError:
        pass
    else:
        raise AssertionError("accepted mismatched named inspection storage")

base = 0xc000
layout.update(address=base, rom_sha256="test")
validate(layout)
gb = SimpleNamespace(memory=bytearray(0x10000), frame_count=7)
assert read_state(gb, layout) is None

# A half-written inactive slot must never leak into the selected update.
gb.memory[base:base + 11] = bytes([0xa1, 0, 0, 7, 0xff, 0xff, 0xff, 0xff, 6, 8, 0])
assert read_state(gb, layout)["state"] == dict(game_update=65535, player_x=6, player_y=8, door_open=False)
gb.memory[base + 4:base + 6] = bytes([9, 1])
gb.memory[base] = 0xa0
assert read_state(gb, layout)["state"] == dict(game_update=0, player_x=7, player_y=9, door_open=True)

def check_pair(path, record):
    png = (path / record["screen"]).read_bytes()
    assert read_inspection(png) == {k: record[k] for k in ("rom_sha256", "emulator_frame", "state")}
    assert hashlib.sha256(png).hexdigest() == record["screen_sha256"]

for case in ("control", "skipped-redraw"):
    path = ROOT / "docs/journal/P05" / case
    check_pair(path, json.loads((path / "observation.json").read_text()))

key = ROOT / "docs/journal/P06"
observations = json.loads((key / "observation.json").read_text())
for case in ("before", "pickup", "return"):
    check_pair(key, observations[case])
print("Inspection slot selection, counter rollover and paired evidence verified.")
