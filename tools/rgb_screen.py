"""Play a cartridge and share the visible pixels with a local Codex chat."""
import argparse
from contextlib import contextmanager
import fcntl
import os
from pathlib import Path
from tempfile import NamedTemporaryFile
from time import monotonic

from frame_png import write_capture


@contextmanager
def directory_handle(directory):
    fd = os.open(directory, os.O_RDONLY | os.O_DIRECTORY)
    try:
        yield fd
    finally:
        os.close(fd)


def live_screen(directory):
    screen = directory / "screen.png"
    if directory.exists():
        with directory_handle(directory) as fd:
            try:
                fcntl.flock(fd, fcntl.LOCK_SH | fcntl.LOCK_NB)
            except BlockingIOError:
                if screen.is_file():
                    return screen
                raise SystemExit("The emulator is starting. Try again in a moment.")
    raise SystemExit("No running emulator here. Start the game with ./play.")


def play(rom, directory):
    try:
        from pyboy import PyBoy
    except ModuleNotFoundError as error:
        if error.name != "pyboy":
            raise
        raise SystemExit("PyBoy is missing from this Python. Follow Build and play in README.md "
                         "and set RGB_EMULATOR_PYTHON to the emulator environment.") from None

    directory.mkdir(parents=True, exist_ok=True)
    screen = directory / "screen.png"
    with directory_handle(directory) as fd:
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            raise SystemExit("An emulator is already sharing this project's screen.")
        screen.unlink(missing_ok=True)
        gb = PyBoy(str(rom), window="SDL2", log_level="ERROR", color_palette=(0xffffff, 0xaaaaaa, 0x555555, 0))
        try:
            print(f"Playing {rom.name}. Ask Codex to read {screen}", flush=True)
            previous = None
            next_capture = 0
            while gb.tick():
                now = monotonic()
                if now < next_capture:
                    continue
                next_capture = now + 0.1
                pixels = gb.screen.ndarray[:, :, :3]
                current = pixels.tobytes()
                if current != previous:
                    with NamedTemporaryFile(dir=directory, delete=False) as tmp:
                        pending = Path(tmp.name)
                    try:
                        write_capture(pending, pixels)
                        pending.replace(screen)
                    finally:
                        pending.unlink(missing_ok=True)
                    previous = current
        finally:
            screen.unlink(missing_ok=True)
            gb.stop()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("rom", nargs="?", type=Path, help="cartridge to play")
    mode.add_argument("--screen", action="store_true", help="print the running game's screen path")
    args = parser.parse_args()
    output = Path.cwd() / "target/rgb-emulator"
    if args.screen:
        print(live_screen(output))
    else:
        play(args.rom, output)
