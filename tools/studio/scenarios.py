"""Exercise authored starters through the installed CLI in disposable projects."""
# SPDX-License-Identifier: MIT
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from frame_png import read_inspection

rgb = Path(sys.argv[1]).resolve(strict=True)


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
    for check in (guards, layers, relay, relay_rules):
        name = check.__name__.replace("_", "-")
        project = Path(folder) / name
        run(folder, "new", "--template", name, project)
        run(project, "build")
        check(project)
        print("Verified", name, flush=True)
