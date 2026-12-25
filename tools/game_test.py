"""Run bounded gameplay scripts against the inspected cartridge with PyBoy."""
# SPDX-License-Identifier: MIT
import io
import json
from pathlib import Path
import re
import sys
from tempfile import TemporaryDirectory

from pyboy import PyBoy
from frame_png import write_capture
from game_inspection import load_layout, read_state

BUTTONS = {"a", "b", "start", "select", "left", "right", "up", "down"}


def unique(pairs):
    if len(dict(pairs)) != len(pairs):
        raise ValueError("duplicate JSON field")
    return dict(pairs)


def parse(script):
    if not script.is_file() or script.stat().st_size > 1024 * 1024:
        raise ValueError("expected a test file up to 1 MiB")
    steps = json.loads(script.read_bytes(), object_pairs_hook=unique)
    if not isinstance(steps, list) or not 1 <= len(steps) <= 1000:
        raise ValueError("expected 1..1000 steps")
    assertions = 0
    total = 0
    names = {"failure"}
    for i, step in enumerate(steps, 1):
        if not isinstance(step, dict) or step.keys() - {"frames", "buttons", "expect", "screenshot"}:
            raise ValueError(f"step {i}: unknown field or invalid step")
        frames = step.get("frames")
        if type(frames) is not int or not 1 <= frames <= 3600:
            raise ValueError(f"step {i}: expected 1..3600 frames")
        total += frames
        buttons = step.get("buttons", [])
        if (not isinstance(buttons, list) or any(not isinstance(b, str) or b not in BUTTONS for b in buttons)
                or len(set(buttons)) != len(buttons)):
            raise ValueError(f"step {i}: invalid buttons")
        expect = step.get("expect", {})
        if not isinstance(expect, dict) or any(type(v) not in (bool, int) for v in expect.values()):
            raise ValueError(f"step {i}: expected integer or Boolean state fields")
        assertions += len(expect)
        if "screenshot" in step:
            name = step["screenshot"]
            if (not isinstance(name, str) or not re.fullmatch(r"[a-zA-Z0-9_-]{1,64}", name)
                    or name.lower() in names):
                raise ValueError(f"step {i}: invalid or duplicate screenshot name")
            names.add(name.lower())
    if total > 36000 or not assertions:
        raise ValueError("expected at least one assertion and at most 36000 frames")
    return steps


def run(script, rom, layout):
    steps = parse(script)
    folder = Path("target/tests") / script.stem
    if not re.fullmatch(r"[A-Za-z0-9_-]{1,100}", script.stem) or any(
            p.is_symlink() for p in (folder, folder.parent, Path("target"))):
        raise ValueError("expected a simple scenario name and real output directories")
    folder.mkdir(parents=True, exist_ok=True)
    gb = PyBoy(io.BytesIO(rom), window="null", sound_emulated=False, log_level="ERROR",
               color_palette=(0xffffff, 0xaaaaaa, 0x555555, 0))

    def capture(name, record):
        path = folder / (name + ".png")
        if path.is_symlink():
            raise ValueError(f"refusing symlink at {path}")
        with TemporaryDirectory(dir=folder) as scratch:
            staged = Path(scratch) / path.name
            write_capture(staged, gb.screen.ndarray[:, :, :3], record)
            staged.replace(path)
        return path

    try:
        for _ in range(600):
            gb.tick()
            if read_state(gb, layout):
                break
        else:
            raise ValueError(f"no inspected state after boot, see {capture('failure', None)}")
        held = set()
        for index, step in enumerate(steps, 1):
            buttons = set(step.get("buttons", []))
            for key in sorted(held - buttons):
                gb.button_release(key)
            for key in sorted(buttons - held):
                gb.button_press(key)
            held = buttons
            if not gb.tick(step["frames"], True):
                raise ValueError(f"step {index}: emulator stopped")
            record = read_state(gb, layout)
            if record is None:
                raise ValueError(f"step {index}: missing state, see {capture('failure', None)}")
            for key, want in step.get("expect", {}).items():
                got = record["state"].get(key)
                if type(got) is not type(want) or got != want:
                    raise ValueError(f"step {index}, frame {gb.frame_count}: {key} expected {want!r}, "
                                     f"got {got!r}, see {capture('failure', record)}")
            if "screenshot" in step:
                print(capture(step["screenshot"], record))
        (folder / "failure.png").unlink(missing_ok=True)
        print(f"PASS {script} ({len(steps)} steps)")
    finally:
        gb.stop(save=False)


def main(path, *scripts):
    rom = path.read_bytes()
    layout = load_layout(path.with_suffix(".inspect.json"), rom)
    scripts = scripts or sorted(Path("tests").glob("*.json"))
    if not scripts or len({s.stem.lower() for s in scripts}) != len(scripts):
        raise ValueError("provide one or more uniquely named test scripts in tests/")
    for script in scripts:
        try:
            run(script, rom, layout)
        except (OSError, ValueError) as exc:
            raise ValueError(f"{script}: {exc}") from exc


if __name__ == "__main__":
    try:
        main(*map(Path, sys.argv[1:]))
    except (OSError, ValueError) as error:
        sys.exit(f"FAIL {error}")
