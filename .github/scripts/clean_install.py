"""Exercise the shipped command in an empty home, outside the checkout."""
# SPDX-License-Identifier: MIT
from contextlib import contextmanager
import hashlib
from http.client import HTTPConnection
import json
import os
from pathlib import Path
import platform
from select import select
import subprocess
import sys
from zipfile import ZipFile
from tempfile import TemporaryDirectory


@contextmanager
def session(rgb, game, env, *args):
    # Keep the per-session secret out of workflow logs.
    with subprocess.Popen([rgb, *args, "--no-open"], env=env, cwd=game,
                          stdout=subprocess.PIPE, text=True) as child:
        try:
            if not select([child.stdout], [], [], 300)[0]:
                raise TimeoutError("Waiting for local RGB session")
            url = child.stdout.readline().strip()
            if not url.startswith("http://127.0.0.1:"):
                raise RuntimeError("Missing local RGB session")
            host, key = url[len("http://"):].split("/#")

            def request(endpoint, data=None):
                conn = HTTPConnection(host, timeout=30)
                try:
                    conn.request("GET" if data is None else "POST", endpoint,
                                 None if data is None else json.dumps(data).encode(),
                                 {"Origin": "http://" + host, "X-RGB": key,
                                  "Content-Type": "application/json"})
                    reply = conn.getresponse()
                    body = json.loads(reply.read())
                    if reply.status != 200:
                        raise RuntimeError(f"{endpoint} failed with {reply.status}")
                    return body
                finally:
                    conn.close()
            yield request
        finally:
            child.kill()


def full_bank(game, run, rgb):
    # Exercise the last usable text page in the 24th room after reordering.
    source = game / "assets/studio.json"
    original = source.read_bytes()
    world = json.loads(original)
    rooms = world["rooms"]
    rows = ["1"*20] + ["1"+"0"*18+"1"]*16 + ["1"*20]
    rooms[:] = [dict(id=i, name=f"Deck {i}", spawn=[2, 9], rows=rows, objects=[])
                for i in range(24)]
    world["next_id"] = 24
    npc = dict(kind="npc", x=3, y=9, tile=14, need=0, give=0, target="", text="END", locked="")
    rooms[0]["objects"] = [dict(npc, kind="door", target="Deck 1", text=""),
                           dict(npc, x=5, text="A|"*126+"A")]
    rooms[1]["objects"] = [npc]
    rooms.append(rooms.pop(1))
    test = game / "tests/full.json"
    try:
        source.write_text(json.dumps(world, indent=2))
        test.write_text(json.dumps([
            dict(frames=6, expect=dict(room_id=0)),
            dict(frames=3, buttons=["right"]), dict(frames=3),
            dict(frames=3, buttons=["a"]), dict(frames=24, expect=dict(room_id=1)),
            dict(frames=3, buttons=["right"]), dict(frames=3),
            dict(frames=3, buttons=["a"]), dict(frames=24, expect=dict(dialogue=128))]))
        run(rgb, "test", "--compare", test, cwd=game)
        assert sum((game / "assets" / n).stat().st_size for n in ("cells.bin", "objects.bin")) == 14835
    finally:
        source.write_bytes(original)
        test.unlink(missing_ok=True)


def smoke(archive, root):
    home = root / "home"
    home.mkdir(mode=0o700)
    # Preserve the host compiler and linker, never reuse RGB, Cargo or pip caches.
    env = {k: os.environ[k] for k in ("PATH", "TMPDIR", "LANG", "DEVELOPER_DIR",
                                      "SDKROOT", "LD_LIBRARY_PATH") if k in os.environ}
    env.update(HOME=str(home), CARGO_HOME=str(home / ".cargo"),
               RUSTUP_HOME=os.environ.get("RUSTUP_HOME", str(Path.home() / ".rustup")),
               PIP_CONFIG_FILE=os.devnull, PIP_NO_CACHE_DIR="1", PIP_DISABLE_PIP_VERSION_CHECK="1",
               XDG_CACHE_HOME=str(home / "cache"))

    def run(*args, cwd=root, capture=False):
        return subprocess.run(args, cwd=cwd, env=env, check=True, timeout=1200,
                              stdout=subprocess.PIPE if capture else None).stdout

    run("tar", "-xzf", archive)
    source = root / "rgb"
    run("./tools/rgb", "install", cwd=source)
    rgb = home / ".local/bin/rgb"
    assert rgb.resolve().relative_to(home).parts[-2:] == ("bin", "rgb")
    source.rename(root / "moved source")
    run(rgb, "setup")
    run(rgb, "doctor")
    if sys.platform == "darwin":
        run(rgb, "setup", "--pyboy")
    env.update(CARGO_NET_OFFLINE="true", PIP_NO_INDEX="1")
    run(rgb, "setup", "--offline", "--pyboy")
    report = json.loads(run(rgb, "doctor", "--json", "--pyboy", capture=True))
    assert report["ready"] and report["checks"]["Compiler tree"]["ok"]
    assert report["checks"]["PyBoy"]["ok"]
    if sys.platform == "darwin":
        assert report["checks"]["RGB Pocket"]["ok"]

    evidence = {"system": platform.system(), "arch": platform.machine(),
                "archive": hashlib.sha256(archive.read_bytes()).hexdigest(), "roms": {}}
    for name in ("blank", "top-down", "platformer", "dungeon", "guards", "layers", "relay"):
        game = root / ("game " + name)
        run(rgb, "new", "--template", name, game)
        run(rgb, "build", cwd=game)
        rom, = (game / "target/cartridge").glob("*.gb*")
        evidence["roms"][name] = hashlib.sha256(rom.read_bytes()).hexdigest()
        if name in ("relay", "dungeon"):
            limits = {"rom": 11000, "static_wram": 64, "line": 2, "sprites": 3,
                      "longest": 1050000, "missed": 230 if name == "relay" else 50}
            (game / "budgets.json").write_text(json.dumps(limits))
        run(game / "play", "--test")
        if name in ("platformer", "dungeon"):
            sheet = "player.png" if name == "platformer" else "sprites.png"
            path = game / "assets" / sheet
            original = path.read_bytes()
            with session(rgb, game, env, "edit") as editor:
                rev = editor("/rooms")["art"][sheet]
                editor("/rooms", dict(sheet=sheet, revision=rev, tile=0, pixels="2"*64))
            assert original != path.read_bytes()
            run(rgb, "build", cwd=game)
            assert hashlib.sha256(rom.read_bytes()).hexdigest() != evidence["roms"][name]
            path.write_bytes(original)
        if name == "dungeon":
            # Reordering the UI must preserve the save layout and ROM identity.
            world = game / "assets/world.json"
            world.write_text(json.dumps(json.loads(world.read_bytes())[::-1]))
            run(rgb, "export", "vault.zip", cwd=game)
            with ZipFile(game / "vault.zip") as bundle:
                meta = json.loads(bundle.read("game.json"))
                assert meta["rom_sha256"] == evidence["roms"][name]
                assert bundle.read(meta["file"]) == rom.read_bytes()
                assert bundle.read("preview.png").startswith(b"\x89PNG")
                assert bundle.read("PLAY.md") == (game / "PLAY.md").read_bytes()
                sums = bundle.read("SHA256SUMS").decode().splitlines()
                assert len(sums) == len(bundle.namelist()) - 1
                for line in sums:
                    digest, entry = line.split("  ")
                    assert hashlib.sha256(bundle.read(entry)).hexdigest() == digest
        if name == "relay":
            assert rom.stat().st_size == 65536
            stats = json.loads(run(rgb, "stats", "--scenario", "tests/route.json",
                                   "--json", cwd=game, capture=True))
            assert stats == json.loads((game / "target/tests/route/stats.json").read_bytes())
            assert stats["frames"] == 2982 and stats["missed"] > 0 and stats["sample"]["line"] == 2
            evidence["route"] = stats
            (game / "budgets.json").write_text('{"sprites":0}')
            failed = subprocess.run([rgb, "test", "tests/smoke.json"], cwd=game, env=env,
                                    capture_output=True, timeout=180)
            assert failed.returncode and b"sprites 1 exceeds 0" in failed.stderr
            (game / "budgets.json").unlink()
            full_bank(game, run, rgb)
    # Change the visible spawn in Studio and check the rebuilt game observes it.
    with session(rgb, game, env, "edit") as edit:
        doc = edit("/world")
        assert doc["world"]["rooms"][0]["spawn"] == [2, 9]
        doc["world"]["rooms"][0]["spawn"] = [4, 9]
        edit("/world", doc)
    with session(rgb, game, env, "record", "arrival") as record:
        record("/frame", {"frames": 6})
        record("/frame", {"action": "mark"})
        record("/frame", {"frames": 11, "mask": 1})
        saved = record("/frame", {"action": "save"})
        assert saved == {"saved": True, "checkpoints": 2}
    script = game / "tests/arrival.json"
    steps = json.loads(script.read_bytes())
    assert steps[0]["expect"]["column"] == 4
    for step in steps:
        png = game / "tests/golden" / (step["expect_screenshot"] + ".png")
        assert png.read_bytes().startswith(b"\x89PNG")
    run(rgb, "test", "--compare", script, cwd=game)
    assert hashlib.sha256(rom.read_bytes()).hexdigest() == evidence["roms"]["relay"]
    # Color cartridges have 5-bit channels. Compare the two emulators on
    # a new scenario and keep the original monochrome PNG references intact.
    config = game / "rgb.toml"
    config.write_text(config.read_text().replace('target = "dmg"', 'target = "cgb"'))
    intro = game / "tests/color.json"
    intro.write_text('[{"frames":6,"expect":{"column":4},"screenshot":"intro"}]')
    run(rgb, "test", "--compare", intro, cwd=game)
    stats = json.loads(run(rgb, "stats", "--scenario", intro, "--json", cwd=game, capture=True))
    assert stats["cartridge"] == 65536 and stats["sample"]["sprites"] == 1
    run(rgb, "export", "color.zip", cwd=game)
    with ZipFile(game / "color.zip") as bundle:
        meta = json.loads(bundle.read("game.json"))
        assert meta["target"] == "cgb" and meta["file"].endswith(".gbc")
        assert bundle.read(meta["file"])[0x143] == 0xc0
        preview = game / "preview.png"
        preview.write_bytes(bundle.read("preview.png"))
        pixels = run(game / "target/rgb-tools/debug/inspect", "--pixels", preview, cwd=game, capture=True)
        assert set(pixels) == {0, 82, 173, 255}
    print(json.dumps(dict(evidence, checkpoints=2, offline=True), sort_keys=True))


if __name__ == "__main__":
    with TemporaryDirectory() as work:
        smoke(Path(sys.argv[1]).resolve(strict=True), Path(work).resolve())
