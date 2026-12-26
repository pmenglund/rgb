"""Create, relocate, edit and play a standalone Pressure Plate project."""
from hashlib import sha256
import json
import os
from pathlib import Path
import runpy
import shlex
import subprocess
import sys
from tempfile import TemporaryDirectory

from game_inspection import load_layout

HERE = Path(__file__).resolve()
ROOT = HERE.parent.parent
RGB = ROOT / "tools/rgb-legacy"


MOVED = [
    ("down", (6, 9), False, "approach-old-switch"),
    ("right", (7, 9), False, "old-switch-is-floor"),
    ("left", (6, 9), False, "leave-old-switch"),
    ("up", (6, 8), False, "return-to-start"),
    ("right", (7, 8), True, "moved-switch-opens-door"),
    ("right", (8, 8), True, "leave-switch"),
    ("right", (9, 8), True, "cross-door"),
    ("right", (10, 8), True, "through-door"),
]


def contents(project):
    return {p.relative_to(project): p.read_bytes() for p in project.rglob("*") if p.is_file()}


def verify_players(tmp, game, env, *, build):
    # Foundation has no SM83 compiler. Use cargo-gb's one-ROM argument
    # contract there and exercise real builds and packaging in verify-starter.
    def executable(name, body):
        path = tmp / name
        path.write_text("#!/bin/sh\n" + body + "\n")
        path.chmod(0o700)
        return str(path)

    rom = game / "target/pressure-plate.gb"
    if not build:
        from test_development import installation
        installation(tmp)
        env = dict(env, HOME=str(tmp))
        executable("cargo", 'test "$*" = "gb run" || exit 1\nexec "$EMULATOR" "$PWD/target/pressure-plate.gb"')
    executable("uname", 'echo "$TEST_SYSTEM"')
    log = tmp / "launch"
    record = r'''printf '%s\n' "$@" > "$TEST_LOG"'''
    executable("open", record + '\nexit "${TEST_EXIT:-0}"')
    player = executable("pyboy-python", record)
    env = dict(env, PATH=f"{tmp}:{env['PATH']}", TEST_LOG=str(log),
               RGB_EMULATOR_PYTHON=player, RGB_POCKET_APP=env.get("RGB_POCKET_APP", "") if build else "",
               TEST_EXIT="0")

    def play(system, *args, **settings):
        log.unlink(missing_ok=True)
        command = [RGB, "play"] if build else [game / "play"]
        subprocess.run([*command, *args], cwd=game if build else tmp, check=True,
                       env=dict(env, TEST_SYSTEM=system, **settings))
        return log.read_text().splitlines()

    production = rom.read_bytes() if build else None
    selection = ["-b", "org.rgb.pocket"]
    if env["RGB_POCKET_APP"]:
        selection = [env["RGB_POCKET_APP"]]
    elif os.access("/Applications/RGBPocket.app/Contents/MacOS/RGBPocket", os.X_OK):
        selection = ["/Applications/RGBPocket.app"]
    if play("Darwin") != ["-n", *selection, "--args", "--rom", str(rom)]:
        raise ValueError("macOS did not open the production game in Pocket")
    if build:
        app = str(tmp / "My Apps/RGBPocket.app")
        inspected = rom.parent / "inspection" / rom.name
        if play("Darwin", "--inspect", RGB_POCKET_APP=app) != ["-n", app, "--args", "--rom", str(inspected)]:
            raise ValueError("Pocket did not receive the inspected cartridge")
        load_layout(inspected.with_suffix(".inspect.json"), inspected.read_bytes())
        if inspected.read_bytes() == production:
            raise ValueError("inspection did not change the cartridge")
        descriptor = inspected.with_suffix(".inspect.json")
        actual = descriptor.read_bytes()
        subprocess.run([sys.executable, "-B", ROOT / "tools/game_inspection.py", rom],
                       cwd=game, env=env, check=True)
        if actual != descriptor.read_bytes():
            raise ValueError("Rust and Python inspection descriptors differ")
        refused = subprocess.run(["sh", "tools/rom-tool", "inspect", "--release", rom],
                                 cwd=game, env=env, capture_output=True, text=True)
        if not refused.returncode or "production starter" not in refused.stderr:
            raise ValueError("inspection cartridge accepted for loading")
        preview = subprocess.check_output([RGB, "load", "--dry-run"], cwd=game, env=env, text=True)
        if sha256(production).hexdigest() not in preview or "No device access" not in preview:
            raise ValueError("load must preview the last production build after inspection")
    pyboy = ["-B", str(game / "tools/rgb_screen.py"), str(rom)]
    if play("Linux") != pyboy or play("Darwin", "--pyboy") != pyboy:
        raise ValueError("PyBoy did not receive the regular build")
    if build and rom.read_bytes() != production:
        raise ValueError("regular play retained the inspection build")
    failure = subprocess.run([game / "play"], cwd=tmp, capture_output=True, text=True,
                             env=dict(env, TEST_SYSTEM="Darwin", TEST_EXIT="1"))
    if not failure.returncode or "RGB_POCKET_APP" not in failure.stderr:
        raise ValueError("missing Pocket must fail with setup instructions")
    print("Checked macOS and Linux defaults, PyBoy override and missing Pocket.")


def verify_identity(tmp):
    game = tmp / "Moon Jump"
    env = dict(os.environ, CARGO_NET_OFFLINE="true")
    env.pop("CARGO_TARGET_DIR", None)
    rejected = subprocess.run([RGB, "new", game, "--name", "../unsafe"], env=env, capture_output=True)
    if not rejected.returncode or game.exists():
        raise ValueError("invalid package name published a starter")
    subprocess.run([RGB, "new", game], env=env, check=True)
    game = game.rename(tmp / "Relocated")
    config = game / "rgb.toml"
    header = game / "header.toml"
    header.write_text(header.read_text() + "# Keep this comment.\n")
    folder = game / "target/cartridge"
    record = folder / "build.json"

    def command(*args, ok=True):
        result = subprocess.run([RGB, *args], env=env, cwd=game, text=True, capture_output=True)
        if (result.returncode == 0) != ok:
            raise ValueError(f"unexpected {args} result: {result.stdout} {result.stderr}")
        return result.stdout

    def check(filename, title, flag):
        command("build")
        rom = (folder / filename).read_bytes()
        if rom[0x134:0x144] != title.ljust(15, b"\0") + bytes([flag]):
            raise ValueError("wrong cartridge identity")
        if sha256(rom).hexdigest() not in command("load", "--dry-run"):
            raise ValueError("did not select the latest build")

    def check_package(name):
        graph = json.loads(subprocess.check_output(
            ["cargo", "metadata", "--locked", "--offline", "--format-version=1"], env=env, cwd=game))
        package = next(p for p in graph["packages"] if p["id"] == graph["resolve"]["root"])
        if package["name"] != name or f'name = "{name}"' not in (game / "Cargo.lock").read_text():
            raise ValueError("package name and lockfile differ")

    check_package("moon-jump")
    check("moon-jump.gb", b"MOON JUMP", 0)
    for target, flag in (("hybrid", 128), ("cgb", 192)):
        config.write_text(f'[game]\nname = "voyager"\ntitle = "Space! 12345678"\noutput = "probe"\ntarget = "{target}"\n')
        command("load", "--dry-run", ok=False)
        check("probe.gbc", b"Space! 12345678", flag)
    check_package("voyager")
    if 'name = "voyager"' not in (game / "Cargo.toml").read_text() or "# Keep" not in header.read_text():
        raise ValueError("project configuration lost edits")
    # Use a stub player to check the renamed inspection ROM and descriptor.
    player = tmp / "player"
    player.write_text('#!/bin/sh\nprintf "%s" "$3" > "$PWD/launched"\n')
    player.chmod(0o700)
    env["RGB_EMULATOR_PYTHON"] = str(player)
    command("play", "--pyboy", "--inspect")
    inspected = game / "target/inspection/voyager.gbc"
    if Path((game / "launched").read_text()) != inspected:
        raise ValueError("wrong inspection cartridge")
    load_layout(inspected.with_suffix(".inspect.json"), inspected.read_bytes())
    command("load", "--dry-run")
    info = json.loads(record.read_bytes())
    record.write_text(json.dumps(dict(info, file="../voyager.gbc")))
    command("load", "--dry-run", ok=False)
    record.write_text(json.dumps(dict(info, rom_sha256="0" * 64)))
    command("load", "--dry-run", ok=False)
    valid = config.read_text()
    for invalid in (valid + 'unknown = "extra"\n', valid.replace('title = "Space! 12345678"', '')):
        config.write_text(invalid)
        command("build", ok=False)
    for field, value in (("title", "too many characters"), ("name", "gb-rt"), ("output", "../unsafe"),
                         ("target", "unknown")):
        settings = dict(name="valid", title="VALID", output="valid", target="dmg")
        settings[field] = value
        config.write_text('[game]\n' + ''.join(f'{k} = "{v}"\n' for k, v in settings.items()))
        command("build", ok=False)


def verify(tmp, output):
    verify_identity(tmp)
    dest = tmp / "First game"
    dest.mkdir()
    # Preserve the canonical name for byte-for-byte comparisons with P02.
    create = [RGB, "new", dest.name, "--name", "pressure-plate"]
    subprocess.run(create, cwd=tmp, check=True)
    rules = dest / "src/game.rs"
    original = rules.read_text()
    rules.write_text(original + "\n// My unfinished game rule.\n")
    notes = dest / "level notes.txt"
    notes.write_text("Try a second switch here.\n")
    before = contents(dest)
    retry = subprocess.run(create, cwd=tmp, capture_output=True, text=True)
    if retry.returncode == 0 or "already exists" not in retry.stderr or contents(dest) != before:
        raise ValueError("creating a game over an existing project must fail safely")

    notes.unlink()
    rules.write_text(original)
    game = dest.rename(tmp / "Moved game")
    env = dict(os.environ, CARGO_NET_OFFLINE="true")
    env.pop("CARGO_TARGET_DIR", None)

    def cargo(*args, **kwargs):
        return subprocess.run(["cargo", *args], cwd=game, env=env, check=True, **kwargs)

    locked = (game / "Cargo.lock").read_bytes()
    graph = json.loads(cargo("metadata", "--locked", "--offline", "--format-version", "1",
                             capture_output=True).stdout)
    if any(not Path(p["manifest_path"]).resolve().is_relative_to(game)
           for p in graph["packages"] if p["source"] is None):
        raise ValueError("a path dependency points outside the new game")
    missing = subprocess.run([RGB, "load", "--dry-run"], cwd=game, capture_output=True, text=True)
    if not missing.returncode or "rgb build" not in missing.stderr:
        raise ValueError("missing production build should explain how to build")
    subprocess.run([RGB, "build"], cwd=game, env=env, check=True)
    rom = game / "target/pressure-plate.gb"
    verify_players(tmp, game, env, build=True)
    baseline = tmp / "baseline"
    replay(rom, baseline)
    default = json.loads((ROOT / "docs/journal/P02/replay.json").read_text())
    build = json.loads((ROOT / "docs/journal/V09/plate.json").read_text())["production"]
    default.update(rom_sha256=build["rom_sha256"], boot_frame=build["boot_frame"])
    if json.loads((baseline / "replay.json").read_text()) != default:
        raise ValueError("the unedited starter differs from the recorded P02 game")

    old = "pub const PLATE: Cell = (7, 9);"
    if original.count(old) != 1:
        raise ValueError("could not locate the switch in src/game.rs")
    (game / "src/game.rs").write_text(original.replace(old, old.replace("7, 9", "7, 8")))
    # cargo-gb passes the built cartridge to EMULATOR as its sole argument.
    launcher = tmp / "Play edited game"
    edited = tmp / "edited"
    launcher.write_text("#!/bin/sh\nexec " + shlex.join([sys.executable, "-B", str(HERE),
                         "--play", str(edited)]) + ' "$@"\n')
    launcher.chmod(0o700)
    env["EMULATOR"] = str(launcher)
    cargo("gb", "run")
    changed = json.loads((edited / "replay.json").read_text())
    if changed["rom_sha256"] == default["rom_sha256"]:
        raise ValueError("moving the switch must change the cartridge")
    if (game / "Cargo.lock").read_bytes() != locked:
        raise ValueError("building changed the starter lockfile")

    output.mkdir(parents=True, exist_ok=True)
    report = {"default_rom_sha256": default["rom_sha256"], "default_checkpoints": len(default["checks"]),
              "edited_replay": changed}
    (output / "starter-test.json").write_text(json.dumps(report, indent=2) + "\n")
    (output / "changed-game.png").write_bytes((edited / "through-door.png").read_bytes())
    print(f"Played both builds. The moved switch opened the door. Evidence: {output}")


if __name__ == "__main__":
    if sys.argv[1] == "--launchers":
        with TemporaryDirectory() as scratch:
            tmp = Path(scratch).resolve()
            game = tmp / "New game"
            subprocess.run(["cargo", "xtask", "new-game", game], cwd=ROOT, check=True)
            verify_players(tmp, game.rename(tmp / "Moved game"), os.environ, build=False)
        sys.exit(0)

    replay = runpy.run_path(str(HERE.with_name("test-pressure-plate.py")))["replay"]
    if sys.argv[1] == "--play":
        out, rom = map(Path, sys.argv[2:])
        if rom.resolve() != (Path.cwd() / "target/pressure-plate.gb").resolve():
            raise ValueError("Cargo launched a different cartridge")
        replay(rom, out, plate=(7, 8), route=MOVED)
    else:
        with TemporaryDirectory() as tmp:
            verify(Path(tmp).resolve(), Path(sys.argv[1]).resolve())
