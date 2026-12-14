"""Host-only regressions for RGB Arcade. No compiler, display or ROM required."""

from pathlib import Path
import json
import os
import runpy
import struct
import subprocess
import tempfile
import unittest
from unittest.mock import patch

cart = runpy.run_path(str(Path(__file__).with_name("package-multicart.py")))
games = ["pressure-plate", "lantern-room"]


class Toolchain(unittest.TestCase):
    def test_default_install_and_explicit_shell(self):
        with tempfile.TemporaryDirectory(prefix="rgb tools ") as tmp:
            home = Path(tmp)
            install = home / ".local/share/rgb/sm83"
            stage = install / "rust-z80/build/test-host/stage1/bin"
            emulator = install / "emulator/bin"
            pin = json.loads(Path("reference/rust-target.json").read_text())["rust"]["commit"]
            env = dict(HOME=tmp, PATH=f"{home}:{os.environ['PATH']}")
            script = """
                . tools/multicart-env.sh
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
                ["sh", "-eu", "-c", ". tools/multicart-env.sh; sh tools/check-target-toolchain.sh"],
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
            for name in cart["FILES"]:
                (source / name).write_bytes(b"fresh")
                (out / name).write_bytes(b"good")
            replace = os.replace

            def fail_last(src, dst):
                if dst.name == "manifest.json":
                    raise OSError("disk full")
                replace(src, dst)

            with (
                patch("os.replace", side_effect=fail_last),
                self.assertRaisesRegex(OSError, "disk full"),
            ):
                cart["install"](source, out)
            for name in cart["FILES"]:
                self.assertEqual((out / name).read_bytes(), b"good")


if __name__ == "__main__":
    unittest.main()
