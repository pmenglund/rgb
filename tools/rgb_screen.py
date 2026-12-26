"""Play a cartridge and share the visible pixels with a local Codex chat."""
import argparse
from contextlib import contextmanager
import fcntl
import io
import json
import os
import signal
from pathlib import Path
from tempfile import NamedTemporaryFile
from time import monotonic

from frame_png import read_inspection, write_capture
from game_inspection import cgb_only, load_layout, read_state, screen_rgb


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


def inspect_frame(directory):
    png = live_screen(directory).read_bytes()
    record = read_inspection(png)
    if record is None:
        raise SystemExit("Game state unavailable. Start with ./play --inspect and wait for the room.")
    # Keep the pixels immutable while Codex reads the named values and opens the image.
    with NamedTemporaryFile(dir=directory, prefix="capture-", suffix=".png", delete=False) as shot:
        shot.write(png)
    return {**record, "screen": shot.name}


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
        descriptor = rom.with_suffix(".inspect.json")
        layout = None
        cartridge = str(rom)
        save = None
        ram = None
        with rom.open("rb") as source:
            header = source.read(0x14a)
        if descriptor.is_file():
            data = rom.read_bytes()
            layout = load_layout(descriptor, data)
            cartridge = io.BytesIO(data)
        elif (len(header) >= 0x14a and header[0x147] == 0x1b and header[0x149] == 2
              and header[0x148] <= 7 and rom.stat().st_size == 32768 << header[0x148]):
            cartridge = io.BytesIO(rom.read_bytes())
            save = Path(str(rom) + ".ram")
            if save.is_symlink() or (save.exists() and (not save.is_file() or save.stat().st_size != 8192)):
                raise ValueError("Expected an 8 KiB battery file beside the ROM")
            ram = io.BytesIO(save.read_bytes() if save.exists() else bytes([255]) * 8192)
        gb = PyBoy(cartridge, ram_file=ram, window="SDL2", cgb=cgb_only(header),
                   log_level="ERROR", color_palette=(0xffffff, 0xaaaaaa, 0x555555, 0))
        stopping = False

        def stop(*_):
            nonlocal stopping
            stopping = True

        previous_handler = signal.signal(signal.SIGTERM, stop)
        try:
            if layout is not None:
                print("Game state enabled. Run ./tools/rgb-emulator --inspect for a paired capture.", flush=True)
            print(f"Playing {rom.name}. Ask Codex to read {screen}", flush=True)
            previous = None
            next_capture = 0
            while not stopping and gb.tick():
                now = monotonic()
                if now < next_capture:
                    continue
                next_capture = now + 0.1
                pixels = screen_rgb(gb, header)
                current = pixels.tobytes()
                inspection = read_state(gb, layout) if layout else None
                if inspection is not None or current != previous:
                    with NamedTemporaryFile(dir=directory, delete=False) as tmp:
                        pending = Path(tmp.name)
                    try:
                        write_capture(pending, pixels, inspection)
                        pending.replace(screen)
                    finally:
                        pending.unlink(missing_ok=True)
                    previous = current
        finally:
            screen.unlink(missing_ok=True)
            signal.signal(signal.SIGTERM, previous_handler)
            if save is None:
                gb.stop(save=layout is None)
            else:
                result = io.BytesIO()
                gb.stop(ram_file=result)
                if len(result.getvalue()) != 8192:
                    raise ValueError("Unexpected battery size. Existing save left intact")
                with NamedTemporaryFile(dir=save.parent, delete=False) as tmp:
                    tmp.write(result.getvalue())
                os.replace(tmp.name, save)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("rom", nargs="?", type=Path, help="cartridge to play")
    mode.add_argument("--screen", action="store_true", help="print the running game's screen path")
    mode.add_argument("--inspect", action="store_true", help="save a paired game state and frame")
    args = parser.parse_args()
    output = Path.cwd() / "target/rgb-emulator"
    if args.inspect:
        print(json.dumps(inspect_frame(output)))
    elif args.screen:
        print(live_screen(output))
    else:
        play(args.rom, output)
