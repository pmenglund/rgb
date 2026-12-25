"""Watch one standalone project's inputs and own only the player we start."""
# SPDX-License-Identifier: MIT
from pathlib import Path
import signal
import subprocess
import sys
import time

from development import target_environment


def snapshot():
    inputs = [Path("rgb.toml"), Path("Cargo.toml"), Path("header.toml"), Path("build.rs")]
    for directory in ("assets", "src", "crates"):
        inputs.extend(p for p in Path(directory).rglob("*")
                      if "target" not in p.parts and p not in GENERATED)
    result = {}
    for path in inputs:
        try:
            info = path.stat()
            if path.is_file():
                result[path] = (info.st_mtime_ns, info.st_size, info.st_ino)
        except FileNotFoundError:
            continue  # Editors can swap files during a scan.
    return result


GENERATED = {Path("assets/tiles.bin"), Path("assets/cells.bin"), Path("assets/objects.bin")}


def command(pyboy, rom, env):
    if sys.platform == "darwin" and not pyboy:
        app = env.get("RGB_POCKET_APP")
        if not app or not Path(app).is_absolute():
            raise ValueError("Run rgb setup or set RGB_POCKET_APP to the full app path")
        return [Path(app) / "Contents/MacOS/RGBPocket", "--rom", rom]
    return ["./tools/rgb-emulator", rom]


def stop(player):
    if player is not None and player.poll() is None:
        player.terminate()
        try:
            player.wait(timeout=3)
        except subprocess.TimeoutExpired:
            player.kill()
            player.wait()


def watch(pyboy):
    def interrupt(*_):
        raise KeyboardInterrupt

    player = None
    previous = None
    handler = signal.signal(signal.SIGTERM, interrupt)
    print("Watching game files. Press Ctrl-C to stop.", flush=True)
    try:
        while True:
            current = snapshot()
            if current != previous:
                time.sleep(0.2)
                if snapshot() != current:
                    continue
                previous = current
                print("Building preview…", flush=True)
                build = subprocess.run(["./play", "--preview"], stdout=subprocess.PIPE, text=True)
                if build.returncode:
                    print("Build failed. Save a change to retry.", file=sys.stderr, flush=True)
                    continue
                rom = Path(build.stdout.strip()).resolve()
                if not rom.is_file() or rom.suffix not in (".gb", ".gbc"):
                    raise ValueError("Preview build did not return a ROM")
                env = target_environment(Path.cwd())
                args = command(pyboy, rom, env)
                stop(player)
                player = subprocess.Popen(args, env=env)
                print(f"Started {rom.name}", flush=True)
            if player is not None and player.poll() is not None:
                print(f"Player exited ({player.returncode}). Save to restart.", flush=True)
                player = None
            time.sleep(0.25)
    except KeyboardInterrupt:
        return 0
    finally:
        signal.signal(signal.SIGTERM, handler)
        stop(player)
