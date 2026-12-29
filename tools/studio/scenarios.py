"""Exercise authored starters through the installed CLI in disposable projects."""
# SPDX-License-Identifier: MIT
from audio_fixture import configure, two_cells
import hashlib
import json
import os
import re
import runpy
from pathlib import Path
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from frame_png import read_inspection

rgb = Path(sys.argv[1]).resolve(strict=True)


def check_distribution():
    """Check the two independently maintained installer input lists against Xcode."""
    tools = Path(__file__).resolve().parents[1]
    root = tools.parent
    studio = root / "apps/RGBStudio"
    project = (studio / "RGBStudio.xcodeproj/project.pbxproj").read_text()
    inputs = runpy.run_path(str(tools / "package-rgb.py"))["inputs"]
    manifests = {"native": set((tools / "native/distribution.txt").read_text().splitlines()),
                 "python": set(inputs(True))}
    required = {"examples/pressure-plate-rom/templates/objects/src/game.rs",
                "tools/rom/src/objects.rs", "tools/studio/src/library.rs",
                "examples/pressure-plate-rom/templates/camera/assets/metasprite.json",
                "crates/rgb-game/src/metasprite.rs", "tools/rom/src/metasprite.rs"}
    for path in re.findall(r'sourcecode\.swift; path = "?([^";]+\.swift)"?;', project):
        matches = [(studio / group / path).resolve(strict=True)
                   for group in ("RGBStudio", "Tests") if (studio / group / path).is_file()]
        if len(set(matches)) != 1:
            raise ValueError(f"missing or ambiguous Xcode source {path}")
        required.add(str(matches[0].relative_to(root)))
    for name, paths in manifests.items():
        if required - paths:
            raise ValueError(f"{name} distribution missing {sorted(required - paths)}")


check_distribution()


def run(game, *args):
    result = subprocess.run([rgb, *args], cwd=game, capture_output=True)
    if result.returncode:
        raise RuntimeError(result.stderr[-1200:].decode(errors="replace"))


def trace(game, steps, count):
    shots = [{"frames": 1, "screenshot": "s%d" % i} for i in range(count)]
    if game.name=="layers":
        shots[0]["expect"]={"room":0}
    if game.name=="guards":
        shots[0]["expect"]={"defeated":0}
    (game / "tests/inspect.json").write_text(json.dumps(steps + shots))
    run(game, "test", "tests/inspect.json")
    out = game / "target/tests/inspect"
    return [read_inspection((out / (s["screenshot"] + ".png")).read_bytes())["state"] for s in shots]


def layers(game):
    path = game / "assets/studio.json"
    level = json.loads(path.read_bytes())
    level.update(frames=3, ticks=9)
    path.write_text(json.dumps(level))
    before = trace(game, [], 40)
    assert all(s["animation"] == s["clock"] // 9 % 3 for s in before)
    assert {s["animation"] for s in before} == {0, 1, 2}
    (game / ".rgb-studio").mkdir()
    (game / ".rgb-studio/settings.json").write_text(json.dumps(dict(version=1, brush=[[0, 0]],
        terrainLocked=True, collisionLocked=True, actorsLocked=False)))
    assert trace(game, [], 40) == before
    run(game, "test", "tests/smoke.json")
    mask = game / "assets/collision.txt"
    original = mask.read_bytes()
    changed = bytearray(original)
    changed[9*20+3] = ord("1")
    mask.write_bytes(changed)
    assert trace(game, [{"frames": 3, "buttons": ["right"]}], 2)[-1]["x"] == 2
    mask.write_bytes(original)
    run(game, "test", "tests/smoke.json")
    # Retain a valid 72-tile slice so the compiler cannot fold an invalid
    # Screen::new call into a panic before checking the input bank.
    source = game / "src/lib.rs"
    text = source.read_text()
    start = text.index("    pub static TILES:")
    end = text.index("\n}", start)
    (game / "assets/oversize.bin").write_bytes(bytes(range(256))*70)
    decl = '    pub static TILES: [u8; 17920] = *include_bytes!("../assets/oversize.bin");'
    source.write_text((text[:start]+decl+text[end:]).replace(" }, tiles)", " }, &tiles[..1152])"))
    failed = subprocess.run([rgb, "build"], cwd=game, capture_output=True)
    assert failed.returncode and b"::art" in failed.stderr and b"exceeds 16384 byte bank limit" in failed.stderr


def guards(game):
    data = game / "assets/guards.txt"
    original = data.read_bytes()
    for rules, expected in [(b"430001110\n", [3, 4, 4, 4]), (b"400001110\n", [4]*4)]:
        data.write_bytes(rules)
        s = trace(game, [], 5)[-1]
        assert [s["speed_" + k] for k in "abcd"] == expected
        run(game, "test", "tests/smoke.json")
    data.write_bytes(original)
    run(game, "test", "tests/smoke.json")


def patrol_collision(game, route, bits):
    # Approach from below the switch, then hold on (7, 11). Keep one
    # continuous input sequence through the display-off room reload.
    steps = route[:12] + [
        {"frames": 12, "buttons": ["down"]}, {"frames": 4},
        {"frames": 28, "buttons": ["right"], "screenshot": "approach"},
        {"frames": 1, "buttons": ["right"]},
        {"frames": 25, "screenshot": "early"},
        {"frames": 37, "screenshot": "late"},
        {"frames": 26, "screenshot": "reset"},
    ]
    (game / "tests/contact.json").write_text(json.dumps(steps))
    run(game, "test", "tests/contact.json")
    out = game / "target/tests/contact"
    def point(name):
        state = read_inspection((out / (name + ".png")).read_bytes())["state"]
        return tuple(state[k] for k in ("clock", "room_lifetime", "column", "row", "hits", "sentry_x"))
    approach, early, late, reset = map(point, ("approach", "early", "late", "reset"))
    assert approach == (63, 2, 6, 11, 0, 8), approach
    if bits == 4:
        assert early[1:5] == (3, 2, 9, 1), early
    else:
        assert early == (89, 2, 7, 11, 0, 9), early
        assert late == (126, 2, 7, 11, 0, 8), late
    assert reset[1:5] == (3, 2, 9, 1), reset


def relay(game):
    world = game / "assets/studio.json"
    initial = hashlib.sha256(world.read_bytes()).hexdigest()
    rule = game / "src/game.rs"
    source = rule.read_text()
    route = json.loads((game / "tests/route.json").read_bytes())
    run(game, "test", "tests/route.json")
    for bits in (4, 5):
        assert source.count("self.clock >> 4") == 1
        rule.write_text(source.replace("self.clock >> 4", "self.clock >> %d" % bits))
        states = trace(game, route[:12], 110)
        assert len({s["room_lifetime"] for s in states}) == 1
        assert all(s["room_id"] == 1 and s["sentry_y"] == 11 and s["hits"] == 0 and
                   s["sentry_x"] == 7 + [0, 1, 2, 1][(s["clock"] >> bits) & 3] for s in states)
        transitions = [b["clock"] for a, b in zip(states, states[1:]) if a["sentry_x"] != b["sentry_x"]]
        assert len(transitions) >= 3 and all(y-x == 2**bits for x, y in zip(transitions, transitions[1:]))
        patrol_collision(game, route, bits)
        assert hashlib.sha256(world.read_bytes()).hexdigest() == initial
    rule.write_text(source)
    level = json.loads(world.read_bytes())
    level["rooms"][1]["objects"][4]["x"] = 8
    world.write_text(json.dumps(level))
    run(game, "test", "tests/route.json")


def objects(game):
    world = game / "assets/studio.json"
    original = json.loads(world.read_bytes())
    assert original["version"] == 3 and len(original["rooms"]) == 2
    run(game, "test", "--compare")
    run(game, "test", "--rules")
    run(game, "export")
    initial = (game / "target/cartridge/objects.gb").read_bytes()
    assert len(initial) == 65536
    (game / ".rgb-studio/settings.json").unlink()
    run(game, "build")
    assert initial == (game / "target/cartridge/objects.gb").read_bytes()
    if legacy := os.environ.get("TEST_RUNNER_STUDIO_LEGACY_OBJECTS"):
        legacy = Path(legacy)
        for key in ["cells.bin", "objects.bin", "tiles.bin"]:
            assert (legacy / "assets" / key).read_bytes() == (game / "assets" / key).read_bytes()
        audio = game / "assets/audio.json"
        defaults = audio.read_bytes()
        configure(game)
        # A fresh entry must request an effect, so a missing suppression on
        # restoration cannot pass merely because the room was silent.
        with_arrival = json.loads(audio.read_bytes())
        arrival = next(b for b in with_arrival["bindings"] if b["target"] == "room:1")
        arrival["sound"] = "denied"
        audio.write_text(json.dumps(with_arrival))
        run(game, "build")
        run(game, "test", "--compare")
        intake = read_inspection((game / "target/tests/smoke/intake.png").read_bytes())["state"]
        assert intake["audio_requests"] & 2
        old, = (legacy / "target/cartridge").glob("*.gb")
        subprocess.run(["cargo", "test", "--manifest-path", str(Path(__file__).with_name("Cargo.toml")),
                        "--locked", "--offline", "--release", "--lib", "route::legacy_audio_save",
                        "--", "--ignored", "--exact"], check=True, timeout=180,
                       env=dict(os.environ, RGB_OBJECTS_TEST=str(game), RGB_LEGACY_ROM=str(old)))
        audio.write_bytes(defaults)
    two_cells(game, rgb)
    game_data = json.loads(world.read_bytes())
    game_data["definitions"].append(dict(id="power", name="Power Cell", kind="pickup",
        sprite="cell", defaults=dict(need=0, give=1, text="CELL FOUND|KEEP GOING", locked="")))
    for i, room in enumerate(game_data["rooms"]):
        room["objects"].append(dict(id="cell%d" % i, definition="power", x=6, y=9,
            overrides=dict(text="BACKUP CELL") if i else {}))
    dock, intake = game_data["rooms"]
    dock["objects"][0]["overrides"] = dict(need=1, locked="LOCKED")
    world.write_text(json.dumps(game_data))
    run(game, "test", "--rules")
    steps = [dict(frames=6, expect=dict(power=0)), dict(frames=102, buttons=["right"]),
        dict(frames=5, expect=dict(column=17)), dict(frames=4, buttons=["a"]),
        dict(frames=26, expect=dict(room_id=0, dialogue=1)), dict(frames=4, buttons=["b"]),
        dict(frames=26), dict(frames=72, buttons=["left"]), dict(frames=5, expect=dict(column=6)),
        dict(frames=4, buttons=["a"]), dict(frames=26, expect=dict(dialogue=2, power=1), screenshot="cell"),
        dict(frames=4, buttons=["a"]), dict(frames=26, expect=dict(dialogue=3, power=1)),
        dict(frames=4, buttons=["b"]), dict(frames=26), dict(frames=72, buttons=["right"]),
        dict(frames=5, expect=dict(column=17)), dict(frames=4, buttons=["a"]),
        dict(frames=26, expect=dict(room_id=1, power=1, column=2)), dict(frames=24, buttons=["right"]),
        dict(frames=5, expect=dict(column=6)), dict(frames=4, buttons=["a"]),
        dict(frames=26, expect=dict(dialogue=4, power=1), screenshot="backup"),
        dict(frames=4, buttons=["b"]), dict(frames=26), dict(frames=4, buttons=["select"]), dict(frames=26)]
    (game / "tests/cells.json").write_text(json.dumps(steps))
    run(game, "build")
    run(game, "test", "tests/cells.json", "--compare")
    subprocess.run(["cargo", "test", "--manifest-path", str(Path(__file__).with_name("Cargo.toml")),
                    "--locked", "--offline", "--release", "--lib", "route::linked_cells",
                    "--", "--ignored", "--exact"], check=True, timeout=180,
                   env=dict(os.environ, RGB_OBJECTS_TEST=str(game)))
    assets = game / "assets"
    records = (assets / "objects.bin").read_bytes()
    assert records[167 + 33:167 + 33 + 10] == bytes(40 + " ABCDEFGHIJKLMNOPQRSTUVWXYZ.!?-:".index(c)
                                                   for c in "CELL FOUND")
    assert records[167 + 3 * 33:167 + 3 * 33 + 11] == bytes(40 + " ABCDEFGHIJKLMNOPQRSTUVWXYZ.!?-:".index(c)
                                                           for c in "BACKUP CELL")
    # Distinct intervals share drawing and contact. Sample both through the 8-bit clock wrap.
    game_data["definitions"][1]["defaults"]["interval"] = 8
    dock["objects"] += [dict(id="slow", definition="guard", x=7, y=11, overrides=dict(interval=32)),
                        dict(id="fast", definition="guard", x=11, y=10, overrides={})]
    world.write_text(json.dumps(game_data))
    states = trace(game, [dict(frames=235, expect=dict(room_id=0))], 45)
    assert min(s["clock"] for s in states) < 20 and max(s["clock"] for s in states) == 255
    for s in states:
        assert s["sentry_x"] == 7 + [0, 1, 2, 1][s["clock"] // 32 % 4]
        assert s["second_x"] == 11 + [0, 1, 2, 1][s["clock"] // 8 % 4]
    files = [assets / name for name in ("tiles.bin", "cells.bin", "objects.bin")]
    before = [f.read_bytes() for f in files]
    dock["objects"][1]["definition"] = "gone"
    world.write_text(json.dumps(game_data))
    assert subprocess.run([rgb, "build"], cwd=game, capture_output=True).returncode != 0
    assert before == [f.read_bytes() for f in files]

    # Keep the original smoke route. Add a second door into a two-axis map.
    dock = original["rooms"][0]
    door = dock["objects"][0]
    dock["objects"].append(dict(door, id="enter", x=4, y=9, destination=2))
    original["definitions"].append(dict(id="guide", name="Guide", kind="npc", sprite="keeper",
                                        defaults=dict(need=0, give=0, text="CORNER", locked="")))

    def area(name, w, h, objects):
        stride = max(w, 20)
        wall = "1" * stride
        rows = [wall] * max(h, 18)
        rows[1:h-1] = ["1" + "0" * (w - 2) + "1" * (stride + 1 - w)] * (h - 2)
        original["rooms"].append(dict(id=original["next_id"], name=name, spawn=[2, min(h-2, 9)],
                                      rows=rows, objects=objects))
        original["next_id"] += 1

    area("Field", 32, 32, [dict(door, id="tower", x=29, y=30, destination=3),
                           dict(id="enemy", definition="guard", x=26, y=25, overrides={}),
                           dict(id="corner", definition="guide", x=30, y=30, overrides={})])
    area("Tower", 10, 28, [dict(door, id="bridge", x=8, y=26, destination=4)])
    area("Bridge", 30, 6, [dict(door, id="leave", x=28, y=4)])
    world.write_text(json.dumps(original))
    steps = [dict(frames=8, expect=dict(room_id=0, column=2, row=9)),
             dict(frames=10, buttons=["right"]), dict(frames=6, expect=dict(column=4)),
             dict(frames=4, buttons=["a"]),
             dict(frames=38, expect=dict(room_id=2, column=2, row=9), screenshot="start"),
             dict(frames=220, buttons=["right"]),
             dict(frames=5, expect=dict(column=30, row=9), screenshot="east"),
             dict(frames=175, buttons=["down"]),
             dict(frames=6, expect=dict(column=30, row=30), screenshot="corner"),
             dict(frames=4, buttons=["select"]), dict(frames=30),
             dict(frames=4, buttons=["a"]),
             dict(frames=40, expect=dict(dialogue=1), screenshot="message"),
             dict(frames=4, buttons=["b"]),
             dict(frames=40, expect=dict(dialogue=0), screenshot="cleared"),
             dict(frames=4, buttons=["left"]), dict(frames=5, expect=dict(column=29)),
             dict(frames=4, buttons=["a"]), dict(frames=40, expect=dict(room_id=3)),
             dict(frames=64, buttons=["right"]), dict(frames=144, buttons=["down"]),
             dict(frames=6, expect=dict(column=8, row=26), screenshot="tower"),
             dict(frames=4, buttons=["a"]), dict(frames=40, expect=dict(room_id=4)),
             dict(frames=12, buttons=["down"]), dict(frames=220, buttons=["right"]),
             dict(frames=6, expect=dict(column=28, row=4), screenshot="bridge"),
             dict(frames=4, buttons=["a"]),
             dict(frames=40, expect=dict(room_id=1, column=2, row=9), screenshot="back")]
    (game / "tests/scroll.json").write_text(json.dumps(steps))
    configure(game)
    run(game, "build")
    subprocess.run(["cargo", "test", "--manifest-path", str(Path(__file__).with_name("Cargo.toml")),
                    "--locked", "--offline", "--release", "--bin", "rgb-studio", "audio::target::cartridge_clock",
                    "--", "--ignored", "--exact", "--nocapture"], check=True, timeout=180,
                   env=dict(os.environ, RGB_AUDIO_ROM=str(game / "target/cartridge/objects.gb")))
    run(game, "test", "tests/scroll.json", "--compare")
    run(game, "test", "--rules")
    subprocess.run(["cargo", "test", "--manifest-path", str(Path(__file__).with_name("Cargo.toml")),
                    "--locked", "--offline", "--release", "--lib", "route::scrolling_checkpoint",
                    "--", "--ignored", "--exact"], check=True, timeout=180,
                   env=dict(os.environ, RGB_OBJECTS_TEST=str(game)))


def relay_rules(game):
    world = game / "assets/studio.json"
    initial = world.read_bytes()
    rule = game / "src/rules.rs"
    baseline = rule.read_bytes()
    host = ["cargo", "test", "--locked", "--offline", "--manifest-path", "host/Cargo.toml"]
    subprocess.run(host, cwd=game, check=True, timeout=180)
    run(game, "test", "tests/route.json")
    # Apply the starter's reviewed example only in the freshly generated game.
    subprocess.run(["patch", "-p1", "-i", "lens.patch"], cwd=game, check=True, timeout=15)
    assert rule.read_bytes() != baseline and world.read_bytes() == initial
    subprocess.run([*host, "--features", "chime"], cwd=game, check=True, timeout=180)
    run(game, "test", "tests/route.json")
    assert world.read_bytes() == initial


with tempfile.TemporaryDirectory() as folder:
    checks = (objects,) if os.environ.get("RGB_STUDIO_AUDIO_ONLY") else (objects, guards, layers, relay, relay_rules)
    for check in checks:
        name = check.__name__.replace("_", "-")
        project = Path(folder) / name
        run(folder, "new", "--template", name, project)
        run(project, "build")
        check(project)
        print("Verified", name, flush=True)
