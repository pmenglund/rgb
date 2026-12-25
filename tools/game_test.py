"""Run bounded gameplay scripts against the inspected cartridge with PyBoy."""
# SPDX-License-Identifier: MIT
from functools import lru_cache
import io
import json
from pathlib import Path
import re
import sys
import subprocess
from tempfile import TemporaryDirectory

import numpy as np
from pyboy import PyBoy
from frame_png import write_capture
from game_inspection import cgb_only, load_layout, read_state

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
    names = {"failure", "diff"}
    for i, step in enumerate(steps, 1):
        if not isinstance(step, dict) or step.keys() - {"frames", "buttons", "expect", "screenshot", "expect_screenshot"}:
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
        if "expect_screenshot" in step:
            name = step["expect_screenshot"]
            if not isinstance(name, str) or not re.fullmatch(r"[A-Za-z0-9_-]{1,64}", name):
                raise ValueError(f"step {i}: invalid reference screenshot name")
            assertions += 1
        if "screenshot" in step:
            name = step["screenshot"]
            if (not isinstance(name, str) or not re.fullmatch(r"[a-zA-Z0-9_-]{1,64}", name)
                    or name.lower() in names):
                raise ValueError(f"step {i}: invalid or duplicate screenshot name")
            names.add(name.lower())
    if total > 36000 or not assertions:
        raise ValueError("expected at least one assertion and at most 36000 frames")
    return steps


@lru_cache(maxsize=1)
def decoder():
    # The launcher has already built inspect. Resolve it once for the whole suite.
    result = subprocess.run(["sh", "tools/rom-tool", "inspect", "--path"],
                            capture_output=True, timeout=30)
    if result.returncode:
        raise ValueError(result.stderr.decode(errors="replace").strip())
    return result.stdout.removesuffix(b"\n")


def reference(name):
    # Use the project's pinned PNG decoder. Compare pixels, ignoring metadata,
    # compression and ancillary chunks such as the build-specific inspection ID.
    path = Path("tests/golden") / (name + ".png")
    if any(p.is_symlink() for p in (path, path.parent, path.parent.parent)):
        raise ValueError(f"refusing symlinked reference {path}")
    try:
        result = subprocess.run([decoder(), "--pixels", path], capture_output=True, timeout=30)
    except (OSError, subprocess.TimeoutExpired) as error:
        raise ValueError(f"cannot decode {path}: {error}") from error
    if result.returncode or len(result.stdout) != 160 * 144 * 3:
        raise ValueError(f"cannot read {path}: {result.stderr.decode(errors='replace').strip()}")
    return np.frombuffer(result.stdout, dtype=np.uint8).reshape((144, 160, 3))


def run(script, rom, layout):
    folder = Path("target/tests") / script.stem
    if not re.fullmatch(r"[A-Za-z0-9_-]{1,100}", script.stem) or any(
            p.is_symlink() for p in (folder, folder.parent, Path("target"))):
        raise ValueError("expected a simple scenario name and real output directories")
    folder.mkdir(parents=True, exist_ok=True)
    for artifact in ("failure.png", "diff.png"):
        (folder / artifact).unlink(missing_ok=True)
    steps = parse(script)
    gb = PyBoy(io.BytesIO(rom), window="null", cgb=cgb_only(rom), sound_emulated=False, log_level="ERROR",
               color_palette=(0xffffff, 0xaaaaaa, 0x555555, 0))

    def capture(name, record, pixels=None):
        path = folder / (name + ".png")
        if path.is_symlink():
            raise ValueError(f"refusing symlink at {path}")
        with TemporaryDirectory(dir=folder) as scratch:
            staged = Path(scratch) / path.name
            write_capture(staged, gb.screen.ndarray[:, :, :3] if pixels is None else pixels, record)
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
            # Input-only steps can finish while the LCD is off during a room load.
            if not step.get("expect") and "screenshot" not in step and "expect_screenshot" not in step:
                continue
            record = read_state(gb, layout)
            if record is None:
                raise ValueError(f"step {index}, frame {gb.frame_count}: missing state, "
                                 f"see {capture('failure', None)}")
            for key, want in step.get("expect", {}).items():
                got = record["state"].get(key)
                if type(got) is not type(want) or got != want:
                    raise ValueError(f"step {index}, frame {gb.frame_count}: {key} expected {want!r}, "
                                     f"got {got!r}, see {capture('failure', record)}")
            if "screenshot" in step:
                print(capture(step["screenshot"], record))
            if "expect_screenshot" in step:
                name = step["expect_screenshot"]
                try:
                    expected = reference(name)
                except ValueError as error:
                    raise ValueError(f"step {index}: {error}, actual {capture('failure', record)}") from error
                changed = np.any(gb.screen.ndarray[:, :, :3] != expected, axis=2)
                count = int(changed.sum())
                if count:
                    y, x = np.argwhere(changed)[0]
                    diff = expected // 3
                    diff[changed] = (255, 0, 64)
                    raise ValueError(f"step {index}, frame {gb.frame_count}: {count} pixels differ from "
                                     f"tests/golden/{name}.png, first at ({x}, {y}), "
                                     f"actual {capture('failure', record)}, diff {capture('diff', None, diff)}")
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
