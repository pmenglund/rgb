"""Exercise the shipped command in an empty home, outside the checkout."""
# SPDX-License-Identifier: MIT
from contextlib import contextmanager
import hashlib
from http.client import HTTPConnection
import json
import os
from pathlib import Path
import platform
import runpy
import shlex
import shutil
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


def author_cli(root, home, rgb):
    # A login shell can put an older command ahead of the author's selected kit.
    repo = Path(__file__).resolve().parents[2]
    author_env = runpy.run_path(repo / "docs/journal/DSL09/authors.py")["author_env"]
    selected = root / "custom prefix/rgb"
    selected.parent.mkdir()
    selected.symlink_to(rgb)
    old = home / "bin/rgb"
    old.parent.mkdir()
    old.write_text("#!/bin/sh\necho legacy\n")
    old.chmod(0o700)
    env = dict(author_env(selected, root), HOME=str(home))
    assert env["RGB_CLI"] == str(selected)
    command = """set -eu
export PATH="$HOME/bin:$PATH"
test "$(rgb --version)" = legacy
exec "$RGB_CLI" --version
"""
    output = subprocess.check_output(["/bin/sh", "-lc", command], cwd=root, env=env, timeout=30)
    assert output.startswith(b"rgb ") and output == subprocess.check_output(
        [rgb, "--version"], cwd=root, env=env, timeout=30)


def exercise_camera(game, run, rgb, env, python):
    scripts = Path(__file__).resolve().parent
    fixture = scripts.parents[1] / "docs/journal/CAM01"

    def check(folder, script, kind):
        rom, = (folder / "target" / kind).glob("*.gb")
        return json.loads(run(python, script, rom, cwd=folder, capture=True))

    def replay(folder, frames):
        run(rgb, "test", "--compare", cwd=folder)
        stats = json.loads((folder / "target/tests/smoke/stats.json").read_bytes())
        assert stats["frames"] == frames and stats["missed"] == stats["sample"]["stretched"] == 0
        return stats

    evidence = {"timing": replay(game, 1136)}
    sample = evidence["timing"]["sample"]
    assert (sample["sprites"], sample["line"]) == (4, 2)
    oracle = scripts / "check_camera.py"
    for kind in ("cartridge", "inspection"):
        evidence[kind] = check(game, oracle, kind)
    assert evidence["cartridge"]["gray_sha256"] == evidence["inspection"]["gray_sha256"]

    # Paint the far corner of the last pose and verify both directions in game.
    with session(rgb, game, env, "edit") as edit:
        snapshot = edit("/rooms")
        actor = snapshot["metasprite"]
        assert (actor["width"], actor["height"]) == (16, 16)
        sheet = "metasprite.json"
        frame = len(actor["frames"]) - 1
        shade = "3" if actor["frames"][frame][-1] != "3" else "2"
        saved = edit("/rooms", dict(sheet=sheet, tile=frame, pixels="."*255+shade,
                                    revision=snapshot["art"][sheet]))
        actor["frames"][frame] = actor["frames"][frame][:-1] + shade
        assert saved["metasprite"] == edit("/rooms")["metasprite"] == actor
    run(rgb, "build", cwd=game)
    evidence["painted"] = check(game, oracle, "cartridge")
    assert evidence["painted"]["gray_sha256"] != evidence["cartridge"]["gray_sha256"]

    # The Mac test resizes, retimes and saves this same three-pose actor.
    # Keep the shipped 16×16 game, smoke expectations and editor checks intact.
    tall = game.parent / "game tall"
    run(rgb, "new", "--template", "camera", tall)
    shutil.copyfile(fixture.parent / "META01/tall.json", tall / "assets/metasprite.json")
    route_file = tall / "tests/smoke.json"
    route = json.loads(route_file.read_bytes())
    for step in route:
        expect = step.get("expect", {})
        if "player_x" in expect:
            expect["player_x"] += 4  # Four pixels were removed from each side.
        if expect.get("player_y") in (4, 268):
            expect["player_y"] -= 1  # The collision box sits one pixel lower.
    route_file.write_text(json.dumps(route))
    run(rgb, "build", cwd=tall)
    assert (tall / "assets/objects.bin").read_bytes() == bytes([40, 8, 16, 3, 9, 0, 5, 8, 8])
    assert (tall / "assets/tiles.bin").stat().st_size == (40 + 3*2*2) * 16
    evidence["tall"] = {"timing": replay(tall, 1136)}
    sample = evidence["tall"]["timing"]["sample"]
    assert (sample["sprites"], sample["line"]) == (2, 1)
    for kind in ("cartridge", "inspection"):
        evidence["tall"][kind] = check(tall, oracle, kind)
    assert (evidence["tall"]["cartridge"]["gray_sha256"] ==
            evidence["tall"]["inspection"]["gray_sha256"])

    # Plant a tree in the diagonal walk. Check the edited collision and picture.
    with session(rgb, game, env, "edit") as edit:
        rooms = edit("/rooms")["rooms"]
        assert [doc["name"] for doc in rooms] == ["grove", "pond", "meadow", "orchard"]
        orchard = rooms[3]
        rows = orchard["room"]["rows"]
        rows[2] = rows[2][:2] + "1" + rows[2][3:]
        edit("/rooms", orchard)
        assert edit("/rooms")["rooms"][3]["room"] == orchard["room"]
    run(rgb, "build", cwd=game)
    evidence["edited"] = check(game, oracle, "cartridge")
    assert evidence["edited"]["gray_sha256"] != evidence["painted"]["gray_sha256"]

    # Exercise the full display batch on target code, then teleport beyond
    # both 8-bit scroll registers. This project is separate from the demo.
    probe = game.parent / "game probe"
    run(rgb, "new", "--template", "camera", probe)
    shutil.copyfile(fixture / "burst.rs", probe / "src/game.rs")
    route = [dict(frames=512, expect=dict(game_update=513, camera_x=0, camera_y=0),
                  screenshot="burst")]
    (probe / "tests/smoke.json").write_text(json.dumps(route))
    run(rgb, "build", cwd=probe)
    evidence["burst"] = {"timing": replay(probe, 512)}
    for kind in ("cartridge", "inspection"):
        evidence["burst"][kind] = check(probe, fixture / "burst.py", kind)
    return evidence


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
    author_cli(root, home, rgb)
    run(rgb, "setup")
    run(rgb, "doctor")
    if sys.platform == "darwin":
        run(rgb, "setup", "--pyboy")
    env.update(CARGO_NET_OFFLINE="true", PIP_NO_INDEX="1")
    run(rgb, "setup", "--offline", "--pyboy")
    report = json.loads(run(rgb, "doctor", "--json", "--pyboy", capture=True))
    assert report["cli"]["rule_expectations"] and Path(report["cli"]["executable"]) == rgb.resolve()
    assert report["ready"] and report["checks"]["Compiler tree"]["ok"]
    assert report["checks"]["PyBoy"]["ok"]
    if sys.platform == "darwin":
        assert report["checks"]["RGB Pocket"]["ok"]

    evidence = {"system": platform.system(), "arch": platform.machine(),
                "archive": hashlib.sha256(archive.read_bytes()).hexdigest(), "roms": {}}
    for name in ("blank", "top-down", "platformer", "camera", "dungeon", "guards", "layers", "relay", "relay-rules", "objects"):
        game = root / ("game " + name)
        identity = ("--name", "beacon") if name in ("relay", "relay-rules") else ()
        run(rgb, "new", "--template", name, *identity, game)
        run(rgb, "build", cwd=game)
        rom, = (game / "target/cartridge").glob("*.gb*")
        evidence["roms"][name] = hashlib.sha256(rom.read_bytes()).hexdigest()
        if name in ("relay", "relay-rules", "dungeon"):
            limits = {"rom": 11000, "static_wram": 64, "line": 2, "sprites": 3,
                      "longest": 1050000, "missed": 50 if name == "dungeon" else 230}
            (game / "budgets.json").write_text(json.dumps(limits))
        run(game / "play", "--test")
        if name == "objects":
            report = json.loads(run(rgb, "test", "--rules", "--json", cwd=game, capture=True))
            assert report["checks"] == 1024 and report["audio"]["events"]
            run(rgb, "test", "--compare", cwd=game)
        if name == "camera":
            python = home / ".local/share/rgb/sm83/emulator/bin/python"
            evidence["camera"] = exercise_camera(game, run, rgb, env, python)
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
        if name in ("relay", "relay-rules"):
            assert rom.stat().st_size == 65536
            stats = json.loads(run(rgb, "stats", "--scenario", "tests/route.json",
                                   "--json", cwd=game, capture=True))
            assert stats == json.loads((game / "target/tests/route/stats.json").read_bytes())
            assert stats["frames"] == 2982 and stats["missed"] > 0 and stats["sample"]["line"] == 2
            evidence["route" if name == "relay" else "rules_route"] = stats
            (game / "budgets.json").write_text('{"sprites":0}')
            failed = subprocess.run([rgb, "test", "tests/smoke.json"], cwd=game, env=env,
                                    capture_output=True, timeout=180)
            assert failed.returncode and b"sprites 1 exceeds 0" in failed.stderr
            (game / "budgets.json").unlink()
            full_bank(game, run, rgb)
            # Rebuild after the full-bank fixture before comparing real games.
            run(rgb, "test", "--compare", cwd=game)
    plain = root / "game relay"
    rules = root / "game relay-rules"
    for asset in ("tiles.bin", "cells.bin", "objects.bin"):
        assert (plain/"assets"/asset).read_bytes() == (rules/"assets"/asset).read_bytes()
    pair_env = dict(env, RGB_RELAY_TEST=str(plain), RGB_RULES_TEST=str(rules))
    subprocess.run(["cargo", "test", "--release", "--offline", "--locked", "--lib",
                    "route::rule_parity", "--", "--exact", "--ignored", "--nocapture"],
                   cwd=root/"moved source/tools/studio", env=pair_env, check=True, timeout=300)
    for game in (plain, rules):
        report = json.loads(run(rgb, "test", "--rules", "--json", cwd=game, capture=True))
        assert report["version"] == 1 and report["passed"] is True
        assert report["doors"] == 18 and report["checks"] == 9216
        with rule_examples(game, run):
            pass
    # Use the same recording port on the unmodified reference starter.
    with TemporaryDirectory(dir=plain) as host:
        shutil.copytree(rules / "host", host, dirs_exist_ok=True)
        run("cargo", "test", "--offline", "--locked", "--manifest-path", Path(host) / "Cargo.toml",
            cwd=plain)
    if sys.platform == "darwin":
        verify_studio_install(rules, root, rgb, env)
    failed_edits(rules, rgb, env)
    exercise_rules(rules, run, rgb, env)
    for name in ("relay", "relay-rules"):
        exercise_studio(root / ("game " + name), run, rgb, env, evidence["roms"][name])
    print(json.dumps(dict(evidence, checkpoints=2, offline=True), sort_keys=True))


def verify_studio_install(game, root, rgb, install_env):
    # Studio deliberately starts tools with its own HOME and PATH. Keep Xcode
    # on the host, but run the real CLI with the same offline home and compiler
    # paths as the other clean-install checks, even with a nonstandard rustup.
    launcher = root / "studio-rgb"
    command = ["/usr/bin/env", "-i", *(f"{k}={v}" for k, v in install_env.items()), str(rgb)]
    launcher.write_text('#!/bin/sh\nexec ' + shlex.join(command) + ' "$@"\n')
    launcher.chmod(0o700)
    repo = Path(__file__).resolve().parents[2]
    legacy = root / "legacy"
    subprocess.run([launcher, "new", "--template", "objects", legacy], check=True, timeout=180)
    fixture = runpy.run_path(str(repo / "tools/studio/audio_fixture.py"))
    fixture["restore_legacy"](legacy, repo / "target/studio-legacy")
    subprocess.run([launcher, "build"], cwd=legacy, check=True, timeout=240)
    result = root / "studio.xcresult"
    env = dict(os.environ, CARGO_NET_OFFLINE="true", TEST_RUNNER_STUDIO_RULES_FIXTURE=str(game),
               TEST_RUNNER_STUDIO_TEST_CLI=str(launcher), TEST_RUNNER_STUDIO_LEGACY_OBJECTS=str(legacy))
    tests = subprocess.run([
        "xcodebuild", "-quiet", "-project", "apps/RGBStudio/RGBStudio.xcodeproj",
        "-scheme", "RGBStudio", "-destination", f"platform=macOS,arch={platform.machine()}",
        "-derivedDataPath", str(repo / "target/verify-studio/Xcode"),
        "-resultBundlePath", result, "CODE_SIGNING_ALLOWED=NO",
        "-only-testing:RGBStudioTests/StudioTests/testAudioDraftAndBuildInputs",
        "-only-testing:RGBStudioTests/StudioTests/testAudioAdoption",
        "-only-testing:RGBStudioTests/StudioTests/testDesignImportWithNativeGenerator",
        "-only-testing:RGBStudioTests/StudioTests/testScrollingRooms",
        "-only-testing:RGBStudioTests/StudioTests/testRuleRouteAndHandoff",
        "-only-testing:RGBStudioTests/StudioTests/testRuleChecksAndNavigation", "test",
    ], cwd=repo, env=env, timeout=600)
    if tests.returncode and result.is_dir():
        subprocess.run(["xcrun", "xcresulttool", "get", "test-results", "summary",
                        "--path", result], timeout=60)
    tests.check_returncode()
    report = json.loads(subprocess.check_output(
        ["xcrun", "xcresulttool", "get", "test-results", "summary", "--path", result],
        timeout=60))
    assert report["passedTests"] == 6 and report["skippedTests"] == 0, report
    subprocess.run([sys.executable, "-B", "tools/studio/scenarios.py", launcher],
                   cwd=repo, check=True, timeout=900, env=dict(env, RGB_STUDIO_AUDIO_ONLY="1"))


def failed_edits(game, rgb, env):
    cartridge, = (game / "target/cartridge").glob("*.gb")
    playable = cartridge.read_bytes()
    world = game / "assets/studio.json"
    original = world.read_bytes()

    def reject(*diagnostics):
        result = subprocess.run([rgb, "build"], cwd=game, env=env, text=True,
                                capture_output=True, timeout=120)
        assert result.returncode and all(msg in result.stderr for msg in diagnostics), result.stderr
        assert cartridge.read_bytes() == playable and world.read_bytes() == original

    rules = game / "src/rules.rs"
    before = rules.read_bytes()
    try:
        rules.write_bytes(before + b"\nfn broken() { let _ = enter(Page(1)); }\n")
        reject("src/rules.rs", "mismatched types", "Destination")
    finally:
        rules.write_bytes(before)

    # Retain a valid tile slice so the linker sees the whole oversized bank.
    lib = game / "src/lib.rs"
    text = lib.read_text()
    start = text.index("    pub static TILES:")
    end = text.index("\n}", start)
    extra = game / "assets/oversize.bin"
    assert not extra.exists()
    try:
        extra.write_bytes(bytes(range(256)) * 70)
        decl = '    pub static TILES: [u8; 17920] = *include_bytes!("../assets/oversize.bin");'
        lib.write_text((text[:start] + decl + text[end:]).replace(" }, tiles)", " }, &tiles[..1152])"))
        reject("::art", "exceeds 16384 byte bank limit")
    finally:
        lib.write_text(text)
        extra.unlink(missing_ok=True)
    subprocess.run([rgb, "build"], cwd=game, env=env, check=True, timeout=120)
    assert cartridge.read_bytes() == playable and world.read_bytes() == original


@contextmanager
def rule_examples(game, run, feature=None):
    # Test exactly what the game teaches, including the two optional lessons.
    guide = (game / "README.md").read_text().split("## Check the intended behavior\n", 1)[1]
    suite = json.loads(guide.split("```json\n", 1)[1].split("```", 1)[0])
    if feature == "chime":
        suite["cases"][1]["expect"]["period"] = 1900
    if feature == "dock":
        suite["cases"][0]["expect"].update(require_on=[1], require_off=[4])
    path = game / "tests/rules/expectations.json"
    path.parent.mkdir()
    try:
        path.write_text(json.dumps(suite))
        report = json.loads(run("./play", "--test", "--rules", "--json", cwd=game, capture=True))
        assert report["version"] == 2 and report["passed"] is True and report["checks"] == 9216
        assert report["expectations"] == 3 and report["observations"] == 514
        yield
    finally:
        path.unlink(missing_ok=True)
        path.parent.rmdir()


def exercise_rules(game, run, rgb, env):
    def check(*args):
        run("cargo", "test", "--offline", "--locked", "--manifest-path", "host/Cargo.toml",
            *args, cwd=game)

    check()
    world = game/"assets/studio.json"
    original = world.read_bytes()
    rules = game/"src/rules.rs"
    before = rules.read_bytes()
    for lesson, feature in (("lens.patch", "chime"), ("host/dock.patch", "dock")):
        run("patch", "-p1", "-i", lesson, cwd=game)
        check("--features", feature)
        with rule_examples(game, run, feature):
            # Nested expectation files must never be taken for replay scripts.
            run(rgb, "test", "--compare", cwd=game)
        assert world.read_bytes() == original
        run("patch", "-R", "-p1", "-i", lesson, cwd=game)
        assert rules.read_bytes() == before

    # Editing the existing tutorial can change its requirement and text
    # without touching the Rust rule. Reopen in a fresh editor session.
    with session(rgb, game, env, "edit") as edit:
        doc = edit("/world")
        keeper = doc["world"]["rooms"][0]["objects"][0]
        keeper.update(need=0, text="WELCOME")
        edit("/world", doc)
    with session(rgb, game, env, "edit") as edit:
        assert edit("/world")["world"] == doc["world"]
    assert rules.read_bytes() == before
    with session(rgb, game, env, "debug") as debug:
        for frames, mask in ((6, 0), (11, 4), (5, 0), (4, 16), (26, 0)):
            result = debug("/frame", {"frames": frames, "mask": mask})
        assert result["state"]["dialogue"] == 1
    world.write_bytes(original)
    run(rgb, "test", "tests/smoke.json", cwd=game)


def exercise_studio(game, run, rgb, env, release_hash):
    rom, = (game / "target/cartridge").glob("*.gb*")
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
    assert hashlib.sha256(rom.read_bytes()).hexdigest() == release_hash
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


if __name__ == "__main__":
    with TemporaryDirectory() as work:
        smoke(Path(sys.argv[1]).resolve(strict=True), Path(work).resolve())
