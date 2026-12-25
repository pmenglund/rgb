"""Host-only regressions for RGB Arcade. No compiler, display or ROM required."""

from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import json
import os
import runpy
import shutil
import struct
import subprocess
import tempfile
import unittest
from unittest.mock import patch

cart = runpy.run_path(str(Path(__file__).with_name("package-multicart.py")))
games = ["pressure-plate", "lantern-room"]


class Toolchain(unittest.TestCase):
    def test_shell_selects_profile_output_and_target_cfgs(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            tools = root / "tools"
            tools.mkdir()
            shutil.copyfile("tools/build-multicart.sh", tools / "build-multicart.sh")
            for script in ("target-env.sh", "check-target-toolchain.sh"):
                (tools / script).touch()
            (tools / "rom-tool").write_text('echo "$PWD/tools/fake-rom"\n')
            (tools / "fake-rom").write_text("""#!/usr/bin/env python3
import json, os, pathlib, sys
work = pathlib.Path(sys.argv[2])
if sys.argv[1] == "prepare":
    (work / "examples/multicart-rom").mkdir(parents=True)
    (work / "Cargo.lock").touch()
else:
    print(json.dumps([sys.argv[4], os.environ["RUSTFLAGS"],
                      os.environ.get("CARGO_ENCODED_RUSTFLAGS")]))
""")
            (tools / "fake-rom").chmod(0o700)
            example = root / "examples/multicart-rom"
            example.mkdir(parents=True)
            (example / "Cargo.lock").touch()
            cargo = root / "cargo"
            cargo.write_text("#!/bin/sh\nexit 0\n")
            cargo.chmod(0o700)
            env = dict(os.environ, PATH=f"{root}:{os.environ['PATH']}", RGB_LLVM_BIN="unused",
                       RUSTFLAGS="-C debug-assertions=no", RGB_MULTICART_OUT="",
                       RGB_ARCADE_TEST_MISSED_DOOR="0", CARGO_ENCODED_RUSTFLAGS="unused")
            command = ["sh", "tools/build-multicart.sh", *games]
            for inspect, save, suffix in [
                (0, 0, ""), (1, 0, "/inspect"), (0, 1, "/save"), (1, 1, "/inspect-save")
            ]:
                env.update(RGB_MULTICART_INSPECT=str(inspect), RGB_MULTICART_SAVE=str(save))
                output, flags, encoded = json.loads(subprocess.check_output(
                    command, cwd=root, env=env, text=True
                ))
                self.assertEqual(output, f"target/multicart{suffix}")
                self.assertEqual(flags, "-C debug-assertions=no"
                                 + " --cfg arcade_inspect" * inspect + " --cfg arcade_save" * save)
                self.assertIsNone(encoded)
            env.update(RGB_MULTICART_OUT="literal output", RGB_ARCADE_TEST_MISSED_DOOR="1")
            output, _, _ = json.loads(subprocess.check_output(command, cwd=root, env=env, text=True))
            self.assertEqual(output, "literal output")
            env.update(RGB_MULTICART_INSPECT="0")
            rejected = subprocess.run(command, cwd=root, env=env, capture_output=True, text=True)
            self.assertEqual(rejected.returncode, 2)
            self.assertIn("inspect-only door test", rejected.stderr)

    def test_default_install_and_explicit_shell(self):
        with tempfile.TemporaryDirectory(prefix="rgb tools ") as tmp:
            home = Path(tmp)
            install = home / ".local/share/rgb/sm83"
            stage = install / "rust-z80/build/test-host/stage1/bin"
            emulator = install / "emulator/bin"
            pin = json.loads(Path("reference/rust-target.json").read_text())["rust"]["commit"]
            env = dict(HOME=tmp, PATH=f"{home}:{os.environ['PATH']}")
            script = """
                . tools/target-env.sh
                command -v rustc
                printf '%s\\n' "${RGB_EMULATOR_PYTHON:-unset}"
            """

            def selected():
                return subprocess.check_output(
                    ["sh", "-eu", "-c", script], env=env, text=True
                ).splitlines()

            host = home / "rustc"
            host.write_text('#!/bin/sh\necho "host: test-host"\necho "commit-hash: $PIN"\n')
            host.chmod(0o700)
            env["PIN"] = "host"
            self.assertEqual(selected(), [str(host), "unset"])
            stage.mkdir(parents=True)
            emulator.mkdir(parents=True)
            (stage / "rustc").symlink_to(host)
            (emulator / "python").symlink_to(host)
            self.assertEqual(selected(), [str(stage / "rustc"), str(emulator / "python")])
            rejected = subprocess.run(
                ["sh", "-eu", "-c", ". tools/target-env.sh; sh tools/check-target-toolchain.sh"],
                env=env,
                text=True,
                capture_output=True,
            )
            self.assertNotEqual(rejected.returncode, 0)
            self.assertIn(pin, rejected.stderr)
            env.update(PIN=pin, RGB_EMULATOR_PYTHON="/explicit/python")
            self.assertEqual(selected(), [str(host), "/explicit/python"])


class Cartridge(unittest.TestCase):
    def setUp(self):
        self.data = bytearray(b"\xff" * cart["SIZE"])
        self.data[0x134:0x13E] = b"RGB ARCADE"
        self.data[0x143] = 0xC0
        self.data[0x147:0x14A] = bytes([25, 4, 0])
        self.data[0x150:0x15C] = bytes.fromhex("140001000018140002000000")
        self.data[0x4000:0x401A] = b"PRESSURE PLATELANTERN ROOM"
        self.data[0x300:0x30C] = struct.pack("<6H", 0x4000, 14, 0x500, 0x400E, 12, 0x600)
        cart["checksums"](self.data)
        self.sections = {
            ".text.rrt0": [0x150, 12],
            ".text": [0x15C, 0x4000],
            ".data": [0xC000, 2],
            ".bss": [0xC002, 100],
        }
        self.symbols = {
            "s__INITIALIZER": [0x415C, 0],
            "l__INITIALIZER": [2, 0],
            "_GAMES": [0x300, 12],
            "_ROOM_SCRIPT": [0x150, 12],
            "pressure-plate": [0x500, 200],
            "lantern-room": [0x600, 300],
        }

    def test_checked_bounds(self):
        check = cart["layout"]
        check(self.sections, self.symbols, games, self.data)
        for section, bounds in [
            (".bss", [0xC002, 0x7FF]),
            (".text.rrt0", [0x150, 0x4000]),
            (".text", [0x15C, 0x8000]),
        ]:
            with self.subTest(section=section), self.assertRaises(ValueError):
                check({**self.sections, section: bounds}, self.symbols, games, self.data)
        for name, bounds in [
            ("_ROOM_SCRIPT", [0x3FF8, 12]),
            ("s__INITIALIZER", [0x7FFF, 0]),
            ("_GAMES", [0x7FFA, 12]),
            ("lost-raven", [0x700, 100]),
        ]:
            with self.subTest(symbol=name), self.assertRaises(ValueError):
                check(self.sections, {**self.symbols, name: bounds}, games, self.data)
        with self.assertRaisesRegex(ValueError, "dispatch"):
            check(self.sections, self.symbols, games[::-1], self.data)

    def test_untouched_room_banks_and_checksums(self):
        validate = cart["validate"]
        self.assertEqual(validate(self.data, games), [])
        for address in [0x143, 0x147, 0x148, 0x149, 0x14D, 0x14F, 0x8000]:
            with self.subTest(address=address), self.assertRaises(ValueError):
                bad = self.data.copy()
                bad[address] ^= 1
                if address not in [0x14D, 0x14F]:
                    cart["checksums"](bad)
                validate(bad, games)
        with self.assertRaises(ValueError):
            validate(self.data[:-1], games)

    def test_battery_profile_requires_the_exact_mapper_and_ram(self):
        validate = cart["validate"]
        data = self.data.copy()
        data[0x147:0x14A] = bytes([0x1B, 4, 2])
        cart["checksums"](data)
        self.assertEqual(validate(data, games, save=True), [])
        with self.assertRaisesRegex(ValueError, "header"):
            validate(data, games)
        with self.assertRaisesRegex(ValueError, "header"):
            validate(self.data, games, save=True)
        data[0x149] = 3
        cart["checksums"](data)
        with self.assertRaisesRegex(ValueError, "header"):
            validate(data, games, save=True)

    def stage(self, work, variant):
        example = work / "examples/multicart-rom"
        linked = example / "target/rgb-multicart"
        linked.parent.mkdir(parents=True)
        flat = self.data[:0x8000]
        flat[0x147:0x14A] = bytes([0x19, 0, 0])
        flat[0x1000] = variant
        linked.with_suffix(".gbc").write_bytes(flat)
        linked.with_suffix(".elf").write_bytes(bytes([variant]))
        (work / "Cargo.lock").touch()
        (example / "inspect-fields.json").write_text(json.dumps({
            "version": 2,
            "symbol": "_RGB_INSPECT_V2",
            "slot_size": 3,
            "game_update": {"offset": 0, "type": "u16le"},
            "objects": [{"name": "plate", "fields": [
                {"name": "door_open", "offset": 2, "type": "bool"},
            ]}],
        }))

    def test_concurrent_packaging_keeps_each_launch_build(self):
        with tempfile.TemporaryDirectory() as tmp, ThreadPoolExecutor() as pool:
            root = Path(tmp)
            output = root / "shared"
            builds = [(root / f"work-{n}", root / f"launch-{n}") for n in (1, 2)]
            for variant, (work, _) in enumerate(builds, 1):
                self.stage(work, variant)
            listing = "0000c004 00000007 B _RGB_INSPECT_V2"
            pack = cart["pack"]
            with patch.dict(pack.__globals__, inspect=lambda *_: (
                self.sections, self.symbols, listing
            )):
                first = pool.submit(pack, builds[0][0], games, None, output, True,
                                    False, builds[0][1])
                second = pool.submit(pack, builds[1][0], games, None, output, False,
                                     True, builds[1][1])
                first.result()
                second.result()
            manifests = []
            for variant, (work, launch) in enumerate(builds, 1):
                info, rom = cart["read_build"](launch)
                manifests.append(info)
                self.assertEqual(rom[0x1000], variant)
                self.assertEqual(info["games"], games)
                self.assertEqual(info["save"], variant == 2)
                self.assertEqual(info["inspect"], variant == 1)
                self.assertEqual(rom, (work / "rgb-multicart.gbc").read_bytes())
                self.assertEqual((launch / "rgb-multicart.gbc").stat().st_mode & 0o222, 0)
                self.assertEqual((launch / cart["DESCRIPTOR"]).exists(), variant == 1)
            self.assertIn(cart["read_build"](output)[0], manifests)

    def test_inspection_descriptor_must_match_final_image(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            work, out = root / "work", root / "out"
            self.stage(work, 1)
            listing = "0000c004 00000007 B _RGB_INSPECT_V2"
            pack = cart["pack"]
            with patch.dict(pack.__globals__, inspect=lambda *_: (
                self.sections, self.symbols, listing
            )):
                pack(work, games, None, out, inspect_enabled=True)
            info, rom = cart["read_build"](out)
            sibling = out / cart["DESCRIPTOR"]
            descriptor = json.loads(sibling.read_text())
            self.assertEqual(descriptor["address"], 0xC004)
            self.assertEqual(descriptor["rom_sha256"], cart["digest"](rom))
            sibling.unlink()
            with self.assertRaisesRegex(ValueError, "expected a regular file"):
                cart["read_build"](out)
            descriptor["rom_sha256"] = "0" * 64
            sibling.write_text(json.dumps(descriptor))
            with self.assertRaisesRegex(ValueError, "inconsistent.*descriptor"):
                cart["read_build"](out)
            info["inspect_sha256"] = cart["digest"](sibling.read_bytes())
            (out / "manifest.json").write_text(json.dumps(info))
            with self.assertRaisesRegex(ValueError, "belongs to another cartridge"):
                cart["read_build"](out)

    def test_artifact_identity(self):
        with tempfile.TemporaryDirectory() as tmp:
            source = Path(tmp)
            out = source / "out"
            elf, rom, manifest = cart["FILES"]
            (source / elf).write_bytes(b"elf")
            (source / rom).write_bytes(b"rom")
            info = {"rom_sha256": cart["digest"](b"rom"), "elf_sha256": cart["digest"](b"elf")}
            (source / manifest).write_text(json.dumps(info))
            cart["install"](source, out)
            self.assertEqual(cart["read_build"](out), (info, b"rom"))
            (out / cart["DESCRIPTOR"]).write_bytes(b"stale")
            with self.assertRaisesRegex(ValueError, "stale"):
                cart["read_build"](out)
            cart["install"](source, out)
            self.assertEqual(cart["read_build"](out), (info, b"rom"))
            for name in [elf, rom]:
                (out / name).write_bytes(b"other build")
                with self.assertRaisesRegex(ValueError, "inconsistent"):
                    cart["read_build"](out)
                (out / name).write_bytes((source / name).read_bytes())

    def test_failed_replacement_restores_previous_set(self):
        with tempfile.TemporaryDirectory() as tmp:
            source = Path(tmp)
            out = source / "out"
            out.mkdir()
            for name in cart["PUBLISHED_FILES"]:
                (out / name).write_bytes(b"good")
                if name != cart["DESCRIPTOR"]:
                    (source / name).write_bytes(b"fresh")
            replace = os.replace

            def fail_last(src, dst):
                if dst.name == "manifest.json":
                    raise OSError("disk full")
                replace(src, dst)

            for with_descriptor in (False, True):
                with self.subTest(with_descriptor=with_descriptor):
                    if with_descriptor:
                        (source / cart["DESCRIPTOR"]).write_bytes(b"fresh descriptor")
                    with (
                        patch("os.replace", side_effect=fail_last),
                        self.assertRaisesRegex(OSError, "disk full"),
                    ):
                        cart["install"](source, out)
                    for name in cart["PUBLISHED_FILES"]:
                        self.assertEqual((out / name).read_bytes(), b"good")


if __name__ == "__main__":
    unittest.main()
