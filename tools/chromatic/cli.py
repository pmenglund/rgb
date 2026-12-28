"""RGB Chromatic CLI. Every hardware operation other than doctor interrupts playback."""
# SPDX-License-Identifier: MIT
import argparse
from datetime import datetime, timezone
import json
import os
import re
from pathlib import Path
import subprocess
import sys
import zipfile

from inputs import read_regular as read
import picker
import usb
from cartridge import CAPACITY, SAVE, SECTOR, backup, digest, validate_rom


ROOT = Path(__file__).resolve().parents[2]
BUNDLED = (ROOT / "bundle.json").is_file()
GAMES = (Path(os.environ.get("RGB_GAMES_DIR", Path.home() / "RGB Games")) if BUNDLED
         else ROOT / "games")


def games(folder=None):
    folder = GAMES if folder is None else folder
    if not folder.is_dir():
        return []
    return sorted((p for p in folder.iterdir() if p.suffix.lower() in (".gb", ".gbc")
                   and p.is_file() and not p.is_symlink() and p.name.isprintable()),
                  key=lambda p: p.name.casefold())


def find_game(name):
    path = Path(os.path.expanduser(name))
    if "/" in name or (path.suffix.lower() in (".gb", ".gbc") and os.path.lexists(path)):
        return path.absolute()
    matches = [p for p in games() if name.casefold() in (p.name.casefold(), p.stem.casefold())]
    if len(matches) == 1:
        return matches[0]
    if matches:
        raise ValueError(f"Multiple games match {name!r}. Supply a full path")
    raise ValueError(f"No game named {name!r} in {GAMES}. Supply a file path or run list")


def parse(argv, prog="cargo xtask chromatic"):
    parser = argparse.ArgumentParser(
        prog=prog, allow_abbrev=False,
        description="RGB development and cartridge tools. Finish playing before a live operation. "
                    "Flash and restore are offline previews until --apply is supplied.",
        epilog=f"Try {prog} list or {prog} load starforge --dry-run")
    tasks = parser.add_subparsers(dest="action", required=True)
    tasks.add_parser("list", help="list .gb and .gbc files in the games folder")
    load = tasks.add_parser("load", help="choose a game, confirm and flash",
                            description="Check the game offline, then ask before replacing the "
                                        "cartridge. A full backup is made by default.", allow_abbrev=False)
    load.add_argument("game", nargs="?", metavar="GAME_OR_FOLDER",
                      help="game name, ROM file or directory (defaults to the project build or games/)")
    load.add_argument("--dry-run", action="store_true", help="preview without USB access")
    backups = load.add_mutually_exclusive_group()
    backups.add_argument("--backup", type=Path, help="new backup directory (default under ~/RGB Backups)")
    backups.add_argument("--no-backup", action="store_true",
                         help="skip the game and save backup for this load only")
    if prog == "rgb":
        new = tasks.add_parser("new", allow_abbrev=False, help="create a standalone Rust game")
        new.add_argument("directory", type=Path)
        new.add_argument("--name", help="package name (default derived from the directory)")
        new.add_argument("--template", choices=("top-down", "blank", "platformer", "camera", "dungeon", "relay", "relay-rules", "objects"), default="top-down")
        edit = tasks.add_parser("edit", allow_abbrev=False, help="paint tiles and place game objects")
        edit.add_argument("--no-open", action="store_true", help="print the local URL without opening a browser")
        dev = tasks.add_parser("dev", allow_abbrev=False, help="rebuild and restart the player on edits")
        dev.add_argument("--pyboy", action="store_true", help="use PyBoy even on macOS")
        test = tasks.add_parser("test", allow_abbrev=False, help="run headless PyBoy scenarios")
        test.add_argument("scripts", nargs="*", type=Path, help="default: tests/*.json")
        for mode, help_text in (("debug", "debug live game state in RGB Pocket"),
                                ("record", "record a gameplay test with screenshot checkpoints")):
            command = tasks.add_parser(mode, help=help_text, allow_abbrev=False)
            command.add_argument("--no-open", action="store_true", help="only print the local URL")
            if mode == "record":
                command.add_argument("name", help="new scenario name in tests/")
        stats = tasks.add_parser("stats", help="build and measure cartridge, memory, sprites and frame timing")
        stats.add_argument("--json", action="store_true")
        stats.add_argument("--frames", type=int, default=120, help="idle frames to sample (1..3600)")
        tasks.add_parser("build", help="build the current game for the cartridge")
        play = tasks.add_parser("play", allow_abbrev=False, help="build and play the current game")
        play.add_argument("--inspect", action="store_true", help="publish game state for inspection")
        play.add_argument("--pyboy", action="store_true", help="use PyBoy even on macOS")
        setup = tasks.add_parser("setup", allow_abbrev=False, help="prepare the pinned game development tools")
        setup.add_argument("--from-source", action="store_true", help="build a missing compiler from pinned sources")
        setup.add_argument("--offline", action="store_true", help="use only installed tools and cached inputs")
        diagnose = tasks.add_parser("doctor", allow_abbrev=False, help="check development tools without using USB")
        diagnose.add_argument("--json", action="store_true", help="print machine-readable checks")
        mode = diagnose.add_mutually_exclusive_group()
        mode.add_argument("--hardware", action="store_true", help="run the original cartridge diagnostics only")
        for command in (setup, mode):
            command.add_argument("--pyboy", action="store_true", help="require PyBoy also on macOS")
    else:
        tasks.add_parser("doctor", help="check USB, loader and cached image without interrupting play")
    tasks.add_parser("probe", help="temporarily start Cart Clinic and identify the cartridge")
    tasks.add_parser("backup", help="back up the full ROM and save twice and compare").add_argument(
        "directory", type=Path, help="new private directory")
    tasks.add_parser("verify", help="compare a game with the installed ROM").add_argument("rom", type=Path)
    for name, help_text in (("flash", "program a homebrew ROM"),
                            ("restore-save", "replace the full 32 KiB save for the installed ROM")):
        command = tasks.add_parser(name, help=help_text, description=help_text.capitalize() +
                                   ". Defaults to an offline preview.", allow_abbrev=False)
        if name == "restore-save":
            command.add_argument("save", type=Path)
            command.add_argument("--rom", required=True, type=Path, help="matching installed ROM")
        else:
            command.add_argument("rom", type=Path)
        command.add_argument("--apply", metavar="SHA256", help="write only this exact previewed file")
        command.add_argument("--backup", type=Path, help="new backup directory required with --apply")
    return parser.parse_args(argv)


def doctor():
    status = {}
    for name, check in (("USB", usb.discover), ("loader", usb.loader), ("image", usb.image)):
        try:
            value = check()
            status[name] = {"ok": True, "detail": usb.IMAGE if name == "image" else value}
        except (OSError, ValueError, subprocess.SubprocessError, zipfile.BadZipFile) as error:
            status[name] = {"ok": False, "detail": str(error)}
    print(json.dumps(status, indent=2))
    return 0 if all(v["ok"] for v in status.values()) else 1


def unique_fields(pairs):
    record = dict(pairs)
    if len(record) != len(pairs):
        raise ValueError("Duplicate field in backup manifest")
    return record


def load_game(args):
    folder = GAMES if args.game is None else Path(os.path.expanduser(args.game))
    if args.game is None or (args.game and folder.is_dir()):
        folder = folder.absolute()
        if not str(folder).isprintable():
            raise ValueError("Use a directory path without control characters")
        path = picker.choose(folder, games(folder))
        if path is None:
            print("Cancelled. No device access.")
            return 1
    else:
        path = find_game(args.game)
    if not str(path).isprintable():
        raise ValueError("Use a ROM path without control characters")
    data = read(path, CAPACITY)
    validate_rom(data)
    sha = digest(data)
    if getattr(args, "project_hash", None) is not None and args.project_hash != sha:
        raise ValueError("Cartridge changed since the build. Run rgb build")
    directory = None
    if not args.no_backup:
        stamp = datetime.now(timezone.utc).strftime("%Y%m%d-%H%M%S-%fZ")
        directory = (args.backup or Path.home() / "RGB Backups" / stamp).absolute()
        if not str(directory).isprintable() or os.path.lexists(directory):
            raise ValueError("Choose a new backup directory without control characters")
        if args.backup and not directory.parent.is_dir():
            raise ValueError("The backup parent directory must already exist")
    mapper = "ROM only" if data[0x147] == 0 else "MBC5"
    ram = {0: 0, 2: 8, 3: 32}[data[0x149]]
    print(f"Game     {path} ({len(data) // 1024} KiB)\nHeader   {mapper}, {ram} KiB RAM"
          f"\nSHA-256  {sha}\nBackup   {directory or 'Disabled for this load. No recovery copy will be made.'}")
    if args.dry_run:
        print("Preview only. No device access.")
        return 0
    if not sys.stdin.isatty() or not sys.stdout.isatty():
        raise ValueError("Load requires an interactive terminal. Use --dry-run or flash --help")
    print("This replaces the game on Player 01. The new game may overwrite the previous save.")
    prompt = ("Load without backing up the current game and save?" if args.no_backup
              else "Back up the cartridge and load this game?")
    try:
        answer = input(f"{prompt} [y/N] ")
    except (EOFError, KeyboardInterrupt):
        answer = ""
    if answer.strip().casefold() not in ("y", "yes"):
        print("Cancelled. No device access.")
        return 1
    if directory is not None and not args.backup:
        directory.parent.mkdir(mode=0o700, exist_ok=True)
    # Reuse flash's second file read and hash gate, including for a changed file.
    result = execute(argparse.Namespace(action="flash", rom=path, apply=sha, backup=directory,
                                        no_backup=args.no_backup), show_json=False)
    status = "No backup was created." if args.no_backup else f"Backup saved in {directory}"
    print(f"Loaded and verified {path.name}. {status}")
    return result


def expected_flash(cart, rom, previous):
    """Include erased padding and all sectors that the write must leave alone."""
    padded = rom + b"\xff" * (-len(rom) % SECTOR)
    if previous is not None:
        return padded + previous[len(padded):]
    remaining = CAPACITY - len(padded)
    tail = cart.rom(remaining, offset=len(padded)) if remaining else b""
    if len(tail) != remaining:
        raise IOError("Incomplete cartridge read before write")
    return padded + tail


def execute(args, *, show_json=True):
    if args.action == "list":
        files = games()
        if not files:
            print(f"No .gb or .gbc files found in {GAMES}")
        for path in files:
            print(path.name)
        return 0
    if args.action == "load":
        return load_game(args)
    if args.action == "doctor":
        return doctor()
    if args.action not in ("probe", "verify", "backup", "flash", "restore-save"):
        raise ValueError("Unknown cartridge operation")
    # Only a confirmed interactive load can opt out. The flash and restore
    # parsers never accept --no-backup.
    skip_backup = args.action == "flash" and getattr(args, "no_backup", False)
    result = {"action": args.action}
    if hasattr(args, "rom"):
        rom = read(args.rom, CAPACITY)
        validate_rom(rom)
        result.update(rom_bytes=len(rom), rom_sha256=digest(rom))
    if args.action in ("flash", "restore-save"):
        data = rom if args.action == "flash" else read(args.save, SAVE)
        if args.action == "restore-save" and len(data) != SAVE:
            raise ValueError("Save must contain exactly 32768 bytes")
        if args.action == "restore-save":
            manifest = args.save.parent / "backup.json"
            try:
                metadata = read(manifest, 4096)
            except FileNotFoundError:
                if manifest.is_symlink():
                    raise ValueError("Broken backup manifest link")
                print("Raw save has no backup manifest. Confirm its origin before writing.", file=sys.stderr)
            else:
                try:
                    info = json.loads(metadata, object_pairs_hook=unique_fields)
                except RecursionError as error:
                    raise ValueError("Backup manifest is nested too deeply") from error
                if not isinstance(info, dict) or info.get("save_sha256") != digest(data):
                    raise ValueError("Save differs from its RGB backup record")
                if info.get("rom_sha256") != digest(rom):
                    raise ValueError("Backup does not identify this ROM")
        result.update(input_sha256=digest(data), input_bytes=len(data))
        if args.apply is None:
            print(json.dumps(dict(result, mode="offline preview"), indent=2))
            print(f"To write, add --apply {digest(data)} --backup <new-directory>")
            return 0
        if args.apply.lower() != digest(data):
            raise ValueError("--apply requires the full SHA-256 from the preview")
        if not skip_backup:
            if args.backup is None:
                raise ValueError("--apply requires --backup <new-directory>")
            args.directory = args.backup
    if hasattr(args, "directory"):
        if os.path.lexists(args.directory) or not args.directory.parent.is_dir():
            raise ValueError("Use a new backup directory inside an existing folder")
        result["backup"] = str(args.directory)
    print("Starting temporary Cart Clinic session. Keep USB and power connected.", file=sys.stderr)
    with usb.session() as cart:
        header = cart.identify()
        if args.action == "probe":
            result.update(chip="ISSI IS29GL032", header_sha256=digest(header),
                          mapper=header[0x47], header_valid=(sum(header[0x34:0x4E]) + 25) % 256 == 0)
        elif args.action == "verify":
            if cart.rom(len(rom)) != rom:
                raise IOError("Installed ROM differs from input")
            result["verified"] = True
        else:
            if skip_backup:
                print("No backup. Checking the save and untouched sectors…", file=sys.stderr)
                old_rom, old_save = None, cart.save()
                if len(old_save) != SAVE:
                    raise IOError("Incomplete save read before write")
            else:
                print("Comparing two complete ROM and save reads…", file=sys.stderr)
                old_rom, old_save = backup(cart, args.directory)
                if old_rom[0x100:0x150] != header:
                    raise IOError("Cartridge header changed during backup")
                if args.action != "backup":
                    print(f"Backup verified at {args.directory}. Keep power connected.", file=sys.stderr)
            if args.action != "backup":
                if args.action == "flash":
                    expected, expected_save = expected_flash(cart, rom, old_rom), old_save
                else:
                    if old_rom[:len(rom)] != rom:
                        raise ValueError("Save restore refused. Installed ROM differs from --rom")
                    expected, expected_save = old_rom, data
                if cart.identify() != header or cart.save() != old_save:
                    raise IOError("Cartridge or save changed before write")
                try:
                    if args.action == "flash":
                        cart.flash(rom)
                    elif cart.save(data) != data:
                        raise IOError("Save restore failed readback")
                    if cart.identify() != expected[0x100:0x150]:
                        raise IOError("Unexpected cartridge header after write")
                    if cart.rom(CAPACITY) != expected or cart.save() != expected_save:
                        raise IOError("Final ROM or save check failed")
                except (Exception, KeyboardInterrupt):
                    recovery = ("No backup was created." if skip_backup
                                else f"Retain {args.directory} for recovery.")
                    print(f"Write incomplete or unverified. {recovery}", file=sys.stderr)
                    raise
                result["verified"] = True
    if show_json:
        print(json.dumps(result, indent=2))
    return 0


def project():
    marker = Path(".rgb-project")
    if not os.path.lexists(marker):
        return False
    version = read(marker, 64)
    if version not in (b"rgb-starter-v1\n", b"rgb-starter-v2\n"):
        raise ValueError("Unrecognized .rgb-project format")
    return 2 if version == b"rgb-starter-v2\n" else 1


def project_cartridge(version):
    # Only consume a bounded, fixed-location receipt. Never execute project code on load.
    target = Path("target")
    if target.is_symlink():
        raise ValueError("Refusing a symlinked target")
    if version == 1:
        rom = target / "cartridge.gb"
        expected = None
    else:
        folder = target / "cartridge"
        if folder.is_symlink():
            raise ValueError("Refusing a symlinked cartridge directory")
        try:
            info = json.loads(read(folder / "build.json", 1024), object_pairs_hook=unique_fields)
            config = read(Path("rgb.toml"), 65536)
        except FileNotFoundError:
            raise ValueError("No production cartridge. Run rgb build in this game first") from None
        if (not isinstance(info, dict) or info.get("project_sha256") != digest(config)
                or not isinstance(info.get("file"), str)
                or not re.fullmatch(r"[a-z][a-z0-9_-]{0,63}\.gbc?", info["file"])
                or not isinstance(info.get("rom_sha256"), str)):
            raise ValueError("Stale or invalid build record. Run rgb build")
        rom, expected = folder / info["file"], info["rom_sha256"]
    if rom.is_symlink() or not rom.is_file():
        raise ValueError("No production cartridge. Run rgb build in this game first")
    return str(rom), expected


def development_command(args):
    if args.action == "new":
        dest = args.directory.expanduser().absolute()
        name = args.name
        if name is None:
            name = re.sub("[^a-z0-9]+", "-", dest.name.lower()).strip("-")
            if not name or name[0].isdigit():
                name = "game-" + name if name else "game"
            name = name[:64].rstrip("-")
        if BUNDLED:
            return subprocess.run([ROOT / "bin/rgb-new", name, args.template, dest], cwd=ROOT).returncode
        return subprocess.run(["cargo", "xtask", "new-game", "--name", name,
                               "--template", args.template, dest], cwd=ROOT).returncode
    if not project():
        raise ValueError("Run this inside a game created with rgb new DIRECTORY")
    if args.action == "build" and Path("tools/rom/src/studio.rs").is_file():
        from workbench import build_report
        return build_report()
    if args.action in ("stats", "debug", "record") or (
            args.action == "edit" and os.path.lexists("assets/studio.json")):
        from workbench import launch
        return launch(args)
    if args.action == "edit":
        from map_editor import serve
        return serve(args.no_open)
    if args.action in ("dev", "test"):
        if not Path("tools/game_test.py").is_file():
            raise ValueError("This project predates dev and test. Create a new starter with rgb new")
        if args.action == "test":
            return subprocess.run(["./play", "--test", *args.scripts]).returncode
        from watch_game import watch
        return watch(args.pyboy)
    if args.action == "build":
        return subprocess.run(["./play", "--build-only"]).returncode
    flags = [flag for flag in ("--pyboy", "--inspect") if getattr(args, flag[2:])]
    return subprocess.run(["./play", *flags]).returncode


def main(prog="cargo xtask chromatic"):
    try:
        args = parse(sys.argv[1:] or ["--help"], prog)
        if prog == "rgb" and args.action in ("setup", "doctor") and not getattr(args, "hardware", False):
            from development import run
            return run(ROOT, args)
        if prog == "rgb" and args.action in ("new", "build", "play", "edit", "dev", "test", "stats", "debug", "record"):
            return development_command(args)
        if prog == "rgb" and args.action == "load" and args.game is None:
            version = project()
            if version:
                args.game, args.project_hash = project_cartridge(version)
        return execute(args)
    except (OSError, ValueError, subprocess.SubprocessError, zipfile.BadZipFile) as exc:
        sys.exit(f"{'RGB' if prog == 'rgb' else 'Chromatic'} error: {exc}")


if __name__ == "__main__":
    sys.exit(main())
