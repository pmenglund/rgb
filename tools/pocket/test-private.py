"""Use a disposable homebrew case only. Never read a user's private manifest."""
from hashlib import sha256
import json
import runpy
from unittest.mock import Mock
from pathlib import Path
import subprocess
import tempfile

from comparison import require


def shared():
    paths = [Path("compatibility/rgb-pocket"), Path("target/rgb-pocket/evidence")]
    return {p: sha256(p.read_bytes()).digest() for root in paths for p in root.rglob("*")
            if p.is_file() and (root == paths[0] or p.name in ("manifest.json", "dashboard.json", "DASHBOARD.md"))}


before = shared()
with tempfile.TemporaryDirectory() as folder:
    work = Path(folder)
    require(not work.resolve().is_relative_to(Path.cwd()), "test needs external temporary storage")
    cart = work / "synthetic.gb"
    # Wait for VBlank, set all shades to black and loop. No logo or external bytes.
    rom = bytearray(32768)
    rom[0x100:0x103] = bytes.fromhex("c35001")
    rom[0x150:0x163] = bytes.fromhex("f044fe9038faafe0403effe0473e91e04018fe")
    rom[0x14d] = 0xe7
    cart.write_bytes(rom)
    case = dict(authorized=True, system="DMG", rom=cart.name, sha256=sha256(rom).hexdigest(),
                pyboy_boot_ticks=70, inputs=[0, 1, 0], checkpoints=[1, 2, 3])
    manifest = work / "local.json"

    def check(args, expected, success=False):
        proc = subprocess.run(["sh", "tools/pocket/verify-private.sh", *args], capture_output=True, text=True)
        msg = proc.stdout + proc.stderr
        require((proc.returncode == 0) == success and expected in msg, "unexpected private verdict")
        require(all(x not in msg for x in (str(work), cart.name, case["sha256"])), "private data in output")

    def run(expected, success=False, **updates):
        manifest.write_text(json.dumps(dict(version=1, cases=[{**case, **updates}])))
        check([manifest], expected, success)

    play = runpy.run_path("tools/pocket/compare-private.py")["play"]
    playback = Mock(side_effect=AssertionError("ran an unverified game"))
    play.__globals__["playback"] = playback
    require("digest mismatch" in play(None, work, {**case, "sha256": "0"*64}), "digest check")
    playback.assert_not_called()
    run("digest mismatch before play", sha256="0"*64)
    run("pass (3 checkpoints)", True)
    run("first differing checkpoint 1", pyboy_boot_ticks=60)
    run("blocked", system="CGB")
    # Clear all 64 CGB background palette bytes, including any boot tiles.
    color = bytearray(rom)
    color[0x143], color[0x14d] = 0xc0, 0x27
    code = bytes.fromhex("f044fe9038faafe0403e80e0680640afe0690520fb3e91e04018fe")
    color[0x150:0x150+len(code)] = code
    cart.write_bytes(color)
    run("pass (3 checkpoints)", True, system="CGB", sha256=sha256(color).hexdigest())
    cart.write_bytes(rom)
    run("pending", rom="absent.gb")
    run("blocked", authorized=False)
    link = work / "alias.gb"
    link.symlink_to(Path("Cargo.toml").resolve())
    run("blocked (invalid", rom=link.name)
    check(["Cargo.toml"], "valid external manifest")
    require(set(work.iterdir()) == {cart, manifest, link} and cart.read_bytes() == rom, "unexpected private write")
require(shared() == before, "private run changed shared evidence")
print("Verified private comparison, divergence, authorization, digest rejection and separation.")
