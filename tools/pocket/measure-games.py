"""Compare Pocket releases across production and public DMG/CGB games."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import sys
import tempfile

from measure import compare


def masks(name, frames):
    if name == "life":
        # Start Gosper using the compatibility case's A press, then let it run.
        return bytes(16 if 9 <= i < 12 else 0 for i in range(frames))
    pattern = ([4] * 20 + [8] * 20 if name == "pong" else
               [button for mask in (1, 8, 2, 4) for button in [0] * 5 + [mask] * 5])
    return bytes(pattern[i % len(pattern)] for i in range(frames))


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--trials", type=int, default=5)
    parser.add_argument("--frames", type=int, default=3600)
    args = parser.parse_args()
    if sys.platform not in ("darwin", "linux") or args.frames <= 0 or args.trials <= 0:
        parser.error("requires macOS or Linux and positive frames and trials")
    fixtures = Path(os.environ["RGB_POCKET_FIXTURES"])
    public = Path(os.environ["RGB_POCKET_COMPAT"])
    raven = Path("target/lost-raven")
    report = {"before": sha(args.before), "after": sha(args.after), "games": {}}
    with tempfile.TemporaryDirectory() as tmp:
        for rom in (fixtures / "lantern-room.gb", fixtures / "pressure-plate.gb",
                    public / "pong.gb", public / "life.gbc", raven / "lost-raven.gbc"):
            args.rom = rom
            print(rom.stem, file=sys.stderr)
            if rom.stem == "lost-raven":
                route, buttons = raven / "six.route", None
            else:
                route, buttons = "-", Path(tmp) / "buttons"
                buttons.write_bytes(masks(rom.stem, args.frames))
            row = compare(args, route, 10, args.frames, args.trials, buttons)
            row.update(rom_sha256=sha(rom), input_sha256=sha(buttons or route))
            report["games"][rom.stem] = row
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
