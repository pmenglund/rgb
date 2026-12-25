"""Inspect a generated game's live PNG from a separate process as SDL handles input."""
from contextlib import contextmanager
import ctypes
import hashlib
import json
import os
from pathlib import Path
import runpy
import shlex
import signal
import subprocess
import sys
import tempfile
import threading
import time

import sdl2
import sdl2.ext
import sdl2.sdlimage

HERE = Path(__file__).resolve()
ROOT = HERE.parent.parent


def drive(script, rom):
    # Test keyboard input inside the SDL process. The launcher and game loop are production code.
    def keyboard():
        for line in sys.stdin:
            name = line.strip()
            event = sdl2.SDL_Event()
            if name == "quit":
                event.type = sdl2.SDL_QUIT
            else:
                action, key = name.split()
                event.type = sdl2.SDL_KEYDOWN if action == "press" else sdl2.SDL_KEYUP
                event.key.keysym.sym = getattr(sdl2, "SDLK_" + (key if len(key) == 1 else key.upper()))
            sdl2.SDL_PushEvent(ctypes.byref(event))

    threading.Thread(target=keyboard, daemon=True).start()
    sys.path.insert(0, str(Path(script).parent))
    sys.argv = [script, rom]
    runpy.run_path(script, run_name="__main__")


def screen_pixels(path):
    surface = sdl2.sdlimage.IMG_Load(os.fsencode(path))
    if not surface:
        raise ValueError("incomplete or unreadable PNG")
    try:
        pixels = sdl2.ext.pixels3d(surface.contents)
        if pixels.shape[:2] != (160, 144):
            raise ValueError("incorrect screen dimensions")
        return pixels[:, :, 0].T.copy()
    finally:
        sdl2.SDL_FreeSurface(surface)


@contextmanager
def session(tmp, game, *args):
    driver = tmp / "test-keyboard"
    driver.write_text('#!/bin/sh\nif [ "$1" = -B ]; then shift; fi\nexec ' + shlex.join([sys.executable, "-B", str(HERE), "--drive"]) + ' "$@"\n')
    driver.chmod(0o700)
    env = dict(os.environ, RGB_EMULATOR_PYTHON=str(driver), SDL_VIDEODRIVER="dummy",
               SDL_AUDIODRIVER="dummy", CARGO_NET_OFFLINE="true")
    proc = subprocess.Popen(["./play", "--pyboy", *args], cwd=game, env=env, stdin=subprocess.PIPE,
                            text=True, start_new_session=True)
    try:
        yield proc
    finally:
        if proc.poll() is None:
            os.killpg(proc.pid, signal.SIGKILL)
            proc.wait()
        proc.stdin.close()


def send(proc, event):
    proc.stdin.write(event + "\n")
    proc.stdin.flush()


def verify(tmp, output):
    game = tmp / "My game"
    subprocess.run(["cargo", "xtask", "new-game", game], cwd=ROOT, check=True)
    screen = game / "target/rgb-emulator/screen.png"
    expected = {row["checkpoint"]: row["screen_sha256"] for row in
                json.loads((ROOT / "docs/journal/P02/replay.json").read_text())["checks"]}
    output.mkdir(parents=True, exist_ok=True)

    def expect(label):
        deadline = time.monotonic() + 45
        while time.monotonic() < deadline:
            if proc.poll() is not None:
                raise RuntimeError(f"emulator exited before {label}")
            if screen.exists() and hashlib.sha256(screen_pixels(screen).tobytes()).hexdigest() == expected[label]:
                (output / (label + ".png")).write_bytes(screen.read_bytes())
                return
            time.sleep(0.03)
        raise RuntimeError(f"did not observe {label} in the shared PNG")

    def locate():
        return subprocess.run(["./tools/rgb-emulator", "--screen"], cwd=game, capture_output=True,
                              text=True, timeout=5)

    with session(tmp, game) as proc:
        expect("start")
        result = locate()
        if result.returncode or Path(result.stdout.strip()) != screen:
            raise ValueError("reader did not find the running game")
        no_state = subprocess.run(["./tools/rgb-emulator", "--inspect"], cwd=game, capture_output=True,
                                  text=True, timeout=5)
        if no_state.returncode == 0 or "Game state unavailable" not in no_state.stderr:
            raise ValueError("plain game unexpectedly exposed inspection data")
        again = subprocess.run(["./tools/rgb-emulator", "target/pressure-plate.gb"], cwd=game,
                               capture_output=True, text=True, timeout=5)
        if again.returncode == 0 or "already sharing" not in again.stderr:
            raise ValueError("a second player must leave the running session alone")
        send(proc, "press right")
        expect("approach")
        send(proc, "release right")
        time.sleep(0.12)
        send(proc, "press down")
        expect("plate-opens-door")
        send(proc, "quit")
        if proc.wait(timeout=8) or screen.exists() or locate().returncode == 0:
            raise ValueError("the closed game still reports a live screen")
        # A process killed before cleanup can leave its last complete PNG behind.
        screen.write_bytes((output / "start.png").read_bytes())
        if locate().returncode == 0:
            raise ValueError("a leftover PNG was reported as a running game")
    print("Read three recorded game states from the live PNG and detected shutdown.")


if __name__ == "__main__":
    if sys.argv[1] == "--drive":
        drive(*sys.argv[2:])
    else:
        with tempfile.TemporaryDirectory() as tmp:
            verify(Path(tmp).resolve(), Path(sys.argv[1]).resolve())
