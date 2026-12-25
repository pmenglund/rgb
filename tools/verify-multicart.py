"""Verify private candidates before replacing any successful local build."""

from hashlib import sha256
from itertools import permutations
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
package = runpy.run_path(str(ROOT / "tools/package-multicart.py"))
test = runpy.run_path(str(ROOT / "tools/test-multicart.py"))
require = test["require"]
GAMES = test["NAMES"]
ROM = "rgb-multicart.gbc"


def command(args, cwd, log, **env):
    with log.open("wb") as stream:
        result = subprocess.run(
            args, cwd=cwd, stdout=stream, stderr=subprocess.STDOUT, env={**os.environ, **env}
        )
    if result.returncode:
        print(log.read_text()[-2000:], file=sys.stderr)
        result.check_returncode()


def build(dest, games, root=ROOT):
    dest.mkdir()
    command(
        ["sh", "tools/build-multicart.sh", *games],
        root,
        dest / "build.log",
        RGB_MULTICART_OUT=str(dest),
    )
    return dest / ROM


def check(rom, games):
    manifest, data = package["read_build"](rom.parent)
    require(manifest["games"] == list(games), "wrong game order")
    require(package["validate"](data, games) == manifest["views"], "wrong art offsets")
    package["layout"](manifest["sections"], manifest["symbols"], games, data)
    return manifest


def disposable(root):
    # Isolate both the standalone control and source-level negative controls.
    for folder in (
        "examples/demo-rom",
        "examples/lost-raven-rom",
        "examples/multicart-rom",
        "examples/pressure-plate-rom",
        "crates/rgb-hal",
        "crates/rgb-inspect",
        "crates/rgb-arcade",
        "crates/rgb-target",
        "crates/rgb-vm",
    ):
        shutil.copytree(
            ROOT / folder, root / folder, ignore=shutil.ignore_patterns("target", "__pycache__")
        )
    shutil.copytree(ROOT / "tools/rom", root / "tools/rom", ignore=shutil.ignore_patterns("target"))
    for file in (
        "tools/build-lost-raven.sh",
        "tools/build-multicart.sh",
        "tools/target-env.sh",
        "tools/managed_tools.py",
        "tools/rom-tool",
        "tools/package-multicart.py",
        "tools/game_inspection.py",
        "tools/multicart_menu.py",
        "tools/check-target-toolchain.sh",
        "tools/room-assets.py",
        "reference/rust-target.json",
        "demo/room.json",
    ):
        (root / file).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / file, root / file)


def standalone(root, run, rom):
    command(["sh", "tools/build-lost-raven.sh"], root, run / "standalone.log")
    ref = run / "target/lost-raven"
    ref.mkdir(parents=True)
    cart = root / "target/lost-raven/lost-raven.gbc"
    require(cart.read_bytes()[32768:] == rom.read_bytes()[32768:], "standalone art mismatch")
    shutil.copyfile(cart, ref / cart.name)
    for route in run.glob("*.route"):
        shutil.copyfile(route, ref / route.name)
    command(
        [
            sys.executable,
            "-B",
            str(ROOT / "examples/lost-raven-rom/tests/replay.py"),
            "six",
            "bare",
            "return",
            "retry",
        ],
        run,
        run / "reference.log",
    )


def negatives(root, run, rom, probe):
    good = rom.read_bytes()
    manifest = check(rom, GAMES)
    rejected = {}

    def expect(label, reason, attempt):
        try:
            attempt()
        except (AssertionError, ValueError) as failure:
            require(reason in str(failure), f"{label} failed for a different reason: {failure}")
            rejected[label] = str(failure)
        else:
            raise AssertionError(f"{label} escaped detection")

    sections = manifest["sections"]
    symbols = manifest["symbols"]
    bad = bytearray(good)
    bad[0x14F] ^= 1
    expect("checksum", "global checksum", lambda: package["validate"](bad, GAMES))
    bad = bytearray(good)
    bad[32768 + 59 * 8192] ^= 1
    package["checksums"](bad)
    expect("last-card", "Raven art", lambda: package["validate"](bad, GAMES))
    bad = bytearray(good)
    start, length = symbols["_transfer"]
    require(
        bad[start + length - 6 : start + length] == bytes.fromhex("3e01ea0020c9"),
        "restore signature",
    )
    bad[start + length - 5] = 2
    package["checksums"](bad)
    package["validate"](bad, GAMES)
    expect("bank", "bank restore", lambda: package["layout"](sections, symbols, GAMES, bad))
    overlap = {**sections, ".bss": [0xC000, 0x801]}
    expect("ram", "overlaps", lambda: package["layout"](overlap, symbols, GAMES, good))

    def mutate(folder, file, old, new):
        source = root / "examples" / file
        text = source.read_text()
        require(text.count(old) == 1, f"missing mutation site {file}")
        source.write_text(text.replace(old, new))
        try:
            mutant = build(folder, GAMES, root)
            check(mutant, GAMES)
            require(mutant.read_bytes() != good, "mutation did not change ROM")
            with test["session"](test["Pocket"], mutant, probe, folder) as core:
                test["select"](core, GAMES, "pressure-plate", folder)
                test["plate"](core)
        finally:
            source.write_text(text)

    # Exchange two linked targets in a private copy. Require both the
    # packer and the real joypad replay to reject this checksummed variant.
    wrong = run / "wrong-dispatch"
    wrong.mkdir()
    pos = symbols["_GAMES"][0] + 6 + 4
    bad = bytearray(good)
    bad[pos : pos + 2], bad[pos + 6 : pos + 8] = bad[pos + 6 : pos + 8], bad[pos : pos + 2]
    package["checksums"](bad)
    package["validate"](bad, GAMES)
    (wrong / ROM).write_bytes(bad)
    expect(
        "dispatch",
        "incorrect menu dispatch",
        lambda: package["layout"](sections, symbols, GAMES, bad),
    )

    def launch_wrong():
        with test["session"](test["Pocket"], wrong / ROM, probe, wrong) as core:
            test["select"](core, GAMES, "pressure-plate", wrong)

    expect("wrong-game", "pressure-plate did not start", launch_wrong)
    expect(
        "door",
        "plate map plate-opens-door",
        lambda: mutate(
            run / "missing-door",
            "pressure-plate-rom/src/lib.rs",
            "if was_open == room.door_open { 2 } else { 3 }",
            "2",
        ),
    )
    require(len(rejected) == 7, "missing negative control")
    return rejected


def invalid(build_dir):
    def digests():
        return [sha256((build_dir / f).read_bytes()).hexdigest() for f in package["FILES"]]

    before = digests()
    cases = [
        "",
        "lost-raven",
        "lost-raven lost-raven",
        "../lost-raven pressure-plate",
        "other pressure-plate",
        "lost-raven pressure-plate verify",
        "lost-raven pressure-plate lantern-room demo",
    ]
    for args in cases:
        proc = subprocess.run(
            ["cargo", "xtask", "multicart", *args.split()],
            cwd=ROOT,
            env={**os.environ, "RGB_MULTICART_OUT": str(build_dir)},
            capture_output=True,
            text=True,
        )
        require(
            proc.returncode == 2
            and "Usage:" in proc.stderr
            and all(g in proc.stderr for g in GAMES)
            and digests() == before,
            f"unsafe invalid invocation {args}",
        )
    return len(cases)


def verify(mode, output, run):
    test["PLATE"]["INPUT"]["boot"]["check_emulator"]()
    probe = run / "pocket-run"
    ci = mode == "--ci"
    rom = Path(os.environ["RGB_MULTICART_BUILT"]) / ROM if ci else build(run / "candidate", GAMES)
    manifest = check(rom, GAMES)
    report = {
        "mode": mode,
        "rom_sha256": manifest["rom_sha256"],
        "orders": [],
        "hardware": "pending",
        "layout": manifest["sections"],
    }
    if mode == "--full":
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            disposable(root)
            standalone(root, run, rom)
            report["negative_controls"] = negatives(root, run, rom, probe)
        report["invalid_arguments"] = invalid(rom.parent)
        repeat = build(run / "repeat", GAMES)
        for file in [ROM, "manifest.json"]:
            require(
                (repeat.parent / file).read_bytes() == (rom.parent / file).read_bytes(),
                f"unreproducible {file}",
            )
        for order in [*permutations(GAMES, 2), *permutations(GAMES)]:
            if order == GAMES:
                continue
            dest = run / "-".join(order)
            alt = build(dest, order)
            alt_manifest = check(alt, order)
            shutil.copyfile(run / "bare.route", dest / "bare.route")
            results = test["play"](alt, probe, dest, order, False)
            report["orders"].append(
                dict(
                    games=order,
                    rom_sha256=alt_manifest["rom_sha256"],
                    results=results,
                    folder=dest.name,
                )
            )
    games = test["play"](rom, probe, run, GAMES, mode == "--full")
    report["orders"].append(
        dict(games=GAMES, rom_sha256=manifest["rom_sha256"], results=games, folder=".")
    )
    pocket = [
        row for order in report["orders"] for row in order["results"] if row["emulator"] == "Pocket"
    ]
    if mode == "--full":
        transitions = {(row["game"], row["reset"]["game"]) for row in pocket}
        require(transitions == set(permutations(GAMES, 2)), "incomplete reset coverage")
    low = min(min(row["lowest_sp"], row["reset"]["lowest_sp"]) for row in pocket)
    report.update(lowest_sp=low, free_stack_bytes=low - package["RESERVED"]["text"][1])
    if not ci:
        package["install"](rom.parent, output)
    (run / "summary.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    print(
        f"Verified {len(report['orders'])} cartridge order(s)",
        report["rom_sha256"],
        run / "summary.json",
    )


if __name__ == "__main__":
    verify(sys.argv[1], Path(sys.argv[2]).resolve(), Path(sys.argv[3]).resolve())
