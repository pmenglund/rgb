"""Host-only tests. Never open the USB device or invoke an external loader."""
# SPDX-License-Identifier: MIT
from contextlib import contextmanager, nullcontext, redirect_stdout, redirect_stderr
import io
import json
import os
import zipfile
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import cartridge as c
import cli
import picker
import usb


def fixture(size, marker, mapper=0x1B, ram=3):
    data = bytearray(size)
    for i in range(size // 16384):
        data[16384*i:16384*(i+1)] = bytes([(marker+i) % 256]) * 16384
    data[0x147:0x14A] = bytes([mapper, size.bit_length()-16, ram])
    data[0x14D] = (-sum(data[0x134:0x14D])-25) % 256
    data[0x14E:0x150] = b"\0\0"
    data[0x14E:0x150] = (sum(data) % 65536).to_bytes(2, "big")
    return bytes(data)


class Bus:
    """Model the cartridge independently at the four-byte request boundary."""
    def __init__(self):
        self.rom = bytearray(fixture(131072, 23))
        self.save = bytearray(bytes(range(256)) * 128)
        self.bank, self.ram = 1, 0
        self.enabled = self.autoselect = self.erasing = False
        self.unlock = []
        self.sectors = []
        self.relative = False
        self.ignore_erase = False
        self.resets = 0
        self.ident = bytes.fromhex("9d9d7e7e00001a1affffffffffffffffffffffff0000ffffffffffff1d1d0101")

    def exchange(self, request):
        reply = bytearray()
        for op, addr, v in struct.iter_unpack("<BHB", request):
            offset = addr if addr < 16384 else self.bank * 16384 + addr - 16384
            save = 8192 * self.ram + addr - 0xA000
            if op == 1:
                pass
            elif op == 2:
                if self.autoselect:
                    v = self.ident[addr]
                elif addr >= 0xA000:
                    assert self.enabled
                    v = self.save[save]
                else:
                    v = self.rom[offset]
            elif op == 4:
                assert self.rom[offset] == 255 and not self.enabled
                self.rom[offset] = v
            elif op == 3:
                if len(self.unlock) == 2:
                    self.unlock.clear()
                    if v == 0x30 and self.erasing:
                        assert offset % 65536 == 0
                        self.sectors.append(offset)
                        if not self.ignore_erase:
                            self.rom[offset:offset+65536] = b"\xff" * 65536
                        self.erasing = False
                    elif (addr, v) == (0xAAA, 0x80):
                        self.erasing = True
                    elif (addr, v) == (0xAAA, 0x90):
                        self.autoselect = True
                    elif (addr, v) == (0, 0xF0):
                        self.autoselect = False
                        self.resets += 1
                    else:
                        raise AssertionError("Invalid flash command")
                elif (addr, v) == [(0xAAA, 0xAA), (0x555, 0x55)][len(self.unlock)]:
                    self.unlock.append(v)
                elif addr == 0:
                    self.enabled = v == 10
                elif addr == 0x2100:
                    self.bank = v
                elif addr == 0x3000:
                    assert v == 0
                elif addr == 0x4000:
                    self.ram = v
                elif addr >= 0xA000 and self.enabled:
                    self.save[save] = v
                else:
                    raise AssertionError("Unexpected write")
            else:
                raise AssertionError("Unknown command")
            if self.relative and addr >= 0xA000:
                addr -= 0xA000
            elif self.relative and op in (2, 4) and addr >= 0x4000:
                addr -= 0x4000
            reply.extend(struct.pack("<BHB", op, addr, v))
        return bytes(reply)


class TestInputs(unittest.TestCase):
    def test_rules_starter_opt_in(self):
        args = cli.parse(["new", "--template", "relay-rules", "tower"], "rgb")
        self.assertEqual(args.template, "relay-rules")
        self.assertEqual(cli.parse(["new", "tower"], "rgb").template, "top-down")

    def test_mapper_ram_matrix(self):
        for mapper in (0, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 1, 0xFF):
            for ram in (0, 1, 2, 3, 4, 5, 0xFF):
                with self.subTest(mapper=mapper, ram=ram):
                    rom = fixture(32768, 3, mapper, ram)
                    if ((mapper in (0, 0x19, 0x1C) and ram == 0)
                            or (mapper in (0x1A, 0x1B, 0x1D, 0x1E) and ram in (2, 3))):
                        c.validate_rom(rom)
                    else:
                        with self.assertRaises(ValueError):
                            c.validate_rom(rom)

    def test_size_boundaries_and_checksums(self):
        for n in range(8):
            c.validate_rom(fixture(32768 << n, 4))
        rom = fixture(32768, 7)
        for invalid in (b"", rom[:0x14f], rom[:0x150], rom[:-1], rom+b"x",
                        bytes(c.CAPACITY+1), fixture(65536, 1, 0, 0)):
            with self.assertRaises(ValueError):
                c.validate_rom(invalid)
        for offset in (0, 0x134, 0x148, 0x14D, 0x14E, 0x14F, 0x150, -1):
            damaged = bytearray(rom)
            damaged[offset] ^= 255
            with self.assertRaises(ValueError):
                c.validate_rom(damaged)

    def test_rom_bank_boundaries(self):
        exchange = unittest.mock.Mock()
        cart = c.Cartridge(exchange)
        for bank in (-1, 256):
            with self.assertRaises(ValueError):
                cart.select(bank)
        for length in (0, c.BANK-1, c.BANK+1, c.CAPACITY+c.BANK):
            with self.assertRaises(ValueError):
                cart.rom(length)
        for offset in (-c.BANK, 1, c.CAPACITY, c.CAPACITY - c.BANK):
            with self.assertRaises(ValueError):
                cart.rom(2 * c.BANK, offset=offset)
        exchange.assert_not_called()
        exchange.side_effect = lambda request: request
        self.assertEqual(cart.select(255), c.BANK)
        self.assertEqual(exchange.call_args.args[0], bytes.fromhex("03 00 21 ff"))

    def test_cart_clinic_file_and_cache(self):
        with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ, RGB_CART_CLINIC=""), \
                patch.object(usb.tempfile, "gettempdir", return_value=tmp), \
                patch.object(usb, "IMAGE_BYTES", 1024), patch.object(usb, "IMAGE_SHA", c.digest(bytes(1024))):
            archive = Path(tmp)/"firmware/chromatic/cartclinic/v1.2.zip"
            with self.assertRaisesRegex(ValueError, "Open Cart Clinic"):
                usb.image()
            archive.parent.mkdir(parents=True)
            for name, image in (("other.fs", bytes(1024)), (usb.IMAGE, bytes(1025)),
                                (usb.IMAGE, b"x"*1024)):
                with zipfile.ZipFile(archive, "w") as z:
                    z.writestr(name, image)
                with self.assertRaises(ValueError):
                    usb.image()
            with zipfile.ZipFile(archive, "w") as z:
                z.writestr(usb.IMAGE, bytes(1024))
            self.assertEqual(usb.image(), bytes(1024))
            for field, value in (("flag_bits", 1), ("compress_type", 99)):
                info = zipfile.ZipInfo(usb.IMAGE)
                info.file_size = 1024
                setattr(info, field, value)
                with patch.object(zipfile.ZipFile, "getinfo", return_value=info), self.assertRaises(ValueError):
                    usb.image()
            archive.write_bytes(b"truncated")
            with self.assertRaises(zipfile.BadZipFile):
                usb.image()
            with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as z:
                z.writestr(usb.IMAGE, bytes(1024))
            self.assertEqual(usb.image(), bytes(1024))
            with patch.object(zipfile.ZipExtFile, "read", side_effect=usb.zlib.error()):
                with self.assertRaisesRegex(ValueError, "unpack"):
                    usb.image()
            raw = Path(tmp)/"image.fs"
            os.environ["RGB_CART_CLINIC"] = str(raw)
            raw.write_bytes(bytes(1024))
            self.assertEqual(usb.image(), bytes(1024))
            raw.write_bytes(bytes(1025))
            with self.assertRaises(ValueError):
                usb.image()


class TestCartridge(unittest.TestCase):
    def setUp(self):
        self.bus = Bus()
        self.cart = c.Cartridge(self.bus.exchange)
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.game = self.root / "game demo.gbc"
        self.game.write_bytes(fixture(32768, 74))
        for module in (cli, c):
            limit = patch.object(module, "CAPACITY", 131072)
            limit.start()
            self.addCleanup(limit.stop)
        session = patch.object(usb, "session", return_value=nullcontext(self.cart))
        self.live = session.start()
        self.addCleanup(session.stop)

    def command(self, *args):
        with redirect_stdout(io.StringIO()), redirect_stderr(io.StringIO()):
            return cli.execute(cli.parse([str(a) for a in args]))

    def test_legacy_rgb_from_outside_checkout(self):
        launcher = self.root / "rgb"
        launcher.symlink_to(Path(__file__).resolve().parents[1] / "rgb-legacy")
        def run(*args):
            return subprocess.run([str(launcher), *args], cwd=self.root, check=True,
                                  text=True, capture_output=True).stdout

        self.assertIn("usage: rgb ", run("--help"))
        preview = run("load", self.game.name, "--dry-run")
        self.assertIn(c.digest(self.game.read_bytes()), preview)
        self.assertIn("MBC5, 32 KiB RAM", preview)
        self.assertIn("offline preview", run("flash", self.game.name))

    def test_directory_choice(self):
        folder = self.root / "My games"
        folder.mkdir()
        chosen = folder / "Bravo.GBC"
        chosen.write_bytes(fixture(32768, 94))
        (folder / "alpha.gb").write_bytes(fixture(32768, 17))
        (folder / "ignore.txt").touch()
        (folder / "fake.gb").mkdir()
        (folder / "link.gbc").symlink_to(chosen)
        (folder / "hidden\x1b.gb").touch()
        with patch.object(cli, "GAMES", folder), patch.object(picker, "choose", return_value=chosen) as pick:
            for params in ([], [str(folder)]):
                with redirect_stdout(io.StringIO()) as out:
                    cli.execute(cli.parse(["load", *params, "--dry-run"]))
                pick.assert_called_with(folder, [folder/"alpha.gb", chosen])
                self.assertIn(c.digest(chosen.read_bytes()), out.getvalue())
        self.live.assert_not_called()

    def test_directory_safety(self):
        empty = self.root / "empty"
        empty.mkdir()
        with self.assertRaisesRegex(ValueError, "No .gb"):
            self.command("load", empty)
        with patch.object(sys.stdin, "isatty", return_value=False):
            with self.assertRaisesRegex(ValueError, "interactive terminal"):
                self.command("load", self.root, "--dry-run")
        with patch.object(picker, "choose", return_value=None):
            self.assertEqual(self.command("load", self.root), 1)
        with patch.object(picker, "choose", return_value=self.game), \
                patch.object(sys.stdin, "isatty", return_value=True), \
                redirect_stdout(io.StringIO()), patch.object(sys.stdout, "isatty", return_value=True), \
                patch("builtins.input", return_value="") as confirm:
            self.assertEqual(cli.execute(cli.parse(["load", str(self.root)])), 1)
            confirm.assert_called_once()
        self.live.assert_not_called()

    def test_directory_confirmed(self):
        old = bytes(self.bus.rom)
        backup = self.root / "preload"
        with patch.object(sys.stdin, "isatty", return_value=True), redirect_stdout(io.StringIO()), \
                patch.object(sys.stdout, "isatty", return_value=True), redirect_stderr(io.StringIO()), \
                patch.dict("os.environ", TERM="dumb"), patch("builtins.input", side_effect=["0", "1", "y"]):
            args = cli.parse(["load", str(self.root), "--backup", str(backup)])
            self.assertEqual(cli.execute(args), 0)
        self.assertEqual((backup/"game.gbc").read_bytes(), old)
        self.assertEqual(self.bus.rom[:32768], self.game.read_bytes())

    def test_name_lookup_and_list(self):
        with patch.object(cli, "GAMES", self.root), redirect_stdout(io.StringIO()) as out:
            (self.root / "notes.txt").write_text("ignore")
            self.assertEqual(cli.execute(cli.parse(["list"])), 0)
            self.assertEqual(out.getvalue().strip(), self.game.name)
            self.assertEqual(cli.find_game("GAME DEMO"), self.game)
            self.command("load", "game demo", "--dry-run")
            with self.assertRaisesRegex(ValueError, "No game"):
                cli.find_game("unknown")
            self.game.with_suffix(".gb").write_bytes(self.game.read_bytes())
            with self.assertRaisesRegex(ValueError, "Multiple games"):
                cli.find_game("game demo")
        self.live.assert_not_called()

    def test_load_safeguards(self):
        args = cli.parse(["load", str(self.game)])
        with patch.object(Path, "home", return_value=self.root), redirect_stdout(io.StringIO()):
            with patch.object(sys.stdin, "isatty", return_value=False):
                with self.assertRaisesRegex(ValueError, "interactive terminal"):
                    cli.execute(args)
            with patch.object(sys.stdin, "isatty", return_value=True), \
                    patch.object(sys.stdout, "isatty", return_value=True):
                with patch("builtins.input", return_value=""):
                    self.assertEqual(cli.execute(args), 1)
                self.assertFalse((self.root / "RGB Backups").exists())

                destination = self.root / "claimed"
                def claim_backup(_):
                    destination.mkdir()
                    return "yes"
                with patch("builtins.input", side_effect=claim_backup):
                    with self.assertRaisesRegex(ValueError, "new backup directory"):
                        cli.execute(cli.parse(["load", str(self.game), "--backup", str(destination)]))

                def change_rom(_):
                    self.game.write_bytes(fixture(32768, 29))
                    return "yes"
                with patch("builtins.input", side_effect=change_rom):
                    with self.assertRaisesRegex(ValueError, "SHA-256"):
                        cli.execute(args)
        self.live.assert_not_called()

    def test_confirmed_load_backs_up_and_verifies(self):
        old = bytes(self.bus.rom)
        with patch.object(Path, "home", return_value=self.root), redirect_stdout(io.StringIO()), \
                redirect_stderr(io.StringIO()), patch.object(sys.stdin, "isatty", return_value=True), \
                patch.object(sys.stdout, "isatty", return_value=True), patch("builtins.input", return_value="y"):
            self.assertEqual(cli.execute(cli.parse(["load", str(self.game)])), 0)
        backup, = (self.root / "RGB Backups").iterdir()
        self.assertEqual((backup / "game.gbc").read_bytes(), old)
        self.assertEqual((backup / "save.sav").read_bytes(), self.bus.save)
        self.assertEqual(self.bus.rom[:32768], self.game.read_bytes())

    @contextmanager
    def unbacked_load(self, *answers):
        with patch.object(Path, "home", return_value=self.root), \
                patch.object(cli, "backup", side_effect=AssertionError("unexpected backup")), \
                patch.object(sys.stdin, "isatty", return_value=True), redirect_stdout(io.StringIO()) as out, \
                patch.object(sys.stdout, "isatty", return_value=True), redirect_stderr(io.StringIO()) as err, \
                patch.dict(os.environ, TERM="dumb"), patch("builtins.input", side_effect=answers) as prompt:
            yield out, err, prompt
        self.assertFalse((self.root/"RGB Backups").exists())

    def test_no_backup_is_exclusive_and_load_only(self):
        for args in (["load", "--no-backup", "--backup", "copy"], ["load", "--no-back"],
                     ["flash", "game.gb", "--no-backup"],
                     ["restore-save", "save.sav", "--rom", "game.gb", "--no-backup"]):
            with self.subTest(args=args), redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as exc:
                cli.parse(args)
            self.assertEqual(exc.exception.code, 2)
        self.live.assert_not_called()

    def test_no_backup_preview_and_cancel(self):
        with self.unbacked_load() as (out, _, prompt), patch.object(cli, "GAMES", self.root):
            self.assertEqual(cli.execute(cli.parse(["load", "--no-backup", "game demo", "--dry-run"])), 0)
            self.assertIn("No recovery copy", out.getvalue())
            prompt.assert_not_called()
        with self.unbacked_load("1", "") as (out, _, prompt):
            self.assertEqual(cli.execute(cli.parse(["load", str(self.root), "--no-backup"])), 1)
            self.assertIn("without backing up", prompt.call_args.args[0])
            self.assertIn("Cancelled", out.getvalue())
        self.live.assert_not_called()

    def test_no_backup_rechecks_preview(self):
        def change_game(_):
            self.game.write_bytes(fixture(32768, 77))
            return "yes"
        with self.unbacked_load() as (_, _, prompt):
            prompt.side_effect = change_game
            with self.assertRaisesRegex(ValueError, "SHA-256"):
                cli.execute(cli.parse(["load", str(self.game), "--no-backup"]))
        self.live.assert_not_called()

    def test_no_backup_directory_verifies_entire_cartridge(self):
        old, save = bytes(self.bus.rom), bytes(self.bus.save)
        with self.unbacked_load("1", "y") as (out, err, _), \
                patch.object(self.cart, "rom", wraps=self.cart.rom) as read:
            self.assertEqual(cli.execute(cli.parse(["load", str(self.root), "--no-backup"])), 0)
            self.assertEqual(read.call_args_list, [unittest.mock.call(c.SECTOR, offset=c.SECTOR),
                                                  unittest.mock.call(c.CAPACITY)])
            self.assertIn("No backup was created", out.getvalue())
            self.assertNotIn("Backup verified", err.getvalue())
        self.assertEqual(self.bus.rom, self.game.read_bytes() + b"\xff"*32768 + old[c.SECTOR:])
        self.assertEqual(self.bus.save, save)
        self.assertEqual(list(self.root.iterdir()), [self.game])

    def test_no_backup_full_size_game(self):
        self.game.write_bytes(fixture(c.CAPACITY, 16))
        with self.unbacked_load("yes"), patch.object(self.cart, "rom", wraps=self.cart.rom) as read:
            self.assertEqual(cli.execute(cli.parse(["load", str(self.game), "--no-backup"])), 0)
            read.assert_called_once_with(c.CAPACITY)
        self.assertEqual(self.bus.rom, self.game.read_bytes())

    def test_no_backup_blocks_unstable_or_short_reads(self):
        save = bytes(self.bus.save)
        header = bytes(self.bus.rom[0x100:0x150])
        for name, reads in (("identify", [header, bytes(80)]), ("save", [save, bytes(c.SAVE)]),
                            ("save", [b""]), ("rom", [b""])):
            with self.subTest(name=name), self.unbacked_load("y"), patch.object(self.cart, name, side_effect=reads):
                with self.assertRaises(IOError):
                    cli.execute(cli.parse(["load", str(self.game), "--no-backup"]))
                self.assertEqual(self.bus.sectors, [])

    def test_no_backup_reports_unverified_writes(self):
        flash = self.cart.flash

        def faulty_flash(rom):
            flash(rom)
            self.bus.rom[-1] ^= 1

        for fault in (faulty_flash, KeyboardInterrupt):
            with self.unbacked_load("y") as (out, err, _), patch.object(self.cart, "flash", side_effect=fault):
                with self.assertRaises((IOError, KeyboardInterrupt)):
                    cli.execute(cli.parse(["load", str(self.game), "--no-backup"]))
                self.assertIn("Write incomplete or unverified. No backup was created.", err.getvalue())
                self.assertNotIn("Loaded and verified", out.getvalue())

    def test_flash_restore_and_verify(self):
        old, save = bytes(self.bus.rom), bytes(self.bus.save)
        directory = self.root / "snapshot"
        rom = self.game.read_bytes()
        self.command("flash", self.game, "--apply", c.digest(rom), "--backup", directory)
        self.assertEqual((directory/"physical.bin").read_bytes(), old)
        self.assertEqual((directory/"game.gbc").read_bytes(), old)
        self.assertEqual((directory/"save.sav").read_bytes(), save)
        self.assertEqual(self.bus.rom, rom + b"\xff"*32768 + old[65536:])
        self.assertEqual(self.bus.save, save)
        self.assertEqual(self.command("verify", self.game), 0)
        restored = self.root / "other.sav"
        restored.write_bytes(bytes(reversed(save)))
        self.command("restore-save", restored, "--rom", self.game, "--apply",
                     c.digest(restored.read_bytes()), "--backup", self.root/"before-save")
        self.assertEqual(self.bus.save, restored.read_bytes())
        self.assertFalse(self.bus.enabled)
        with self.assertRaises(IOError):
            self.command("verify", directory/"game.gbc")

    def test_window_relative_replies(self):
        self.bus.relative = True
        self.cart.identify()
        self.assertEqual(self.cart.rom(131072), self.bus.rom)
        self.assertEqual(self.cart.save(), self.bus.save)
        self.assertEqual(self.cart.save(b"x"*32768), b"x"*32768)
        game = fixture(131072, 20)
        self.cart.flash(game)
        self.assertEqual(self.cart.rom(len(game)), game)
        for addr, echoed in ((0x4000, 1), (0x4000, 0x8000), (0xA000, 0x2000)):
            with self.assertRaises(IOError):
                c.Cartridge(lambda _: struct.pack("<BHB", 2, echoed, 0)).read(addr, 1)

    def test_poll_failure_resets_flash(self):
        with patch.object(self.cart, "wait_for_erase", side_effect=IOError("bad reply")):
            with self.assertRaisesRegex(IOError, "Reset acknowledged"):
                self.cart.erase(0)
        self.assertEqual(self.bus.resets, 1)

    def test_two_sectors_and_corrupt_readback(self):
        rom = fixture(131072, 52)
        self.cart.flash(rom)
        self.assertEqual(self.bus.sectors, [65536, 0])
        self.assertEqual(self.bus.rom, rom)
        with patch.object(self.cart, "transfer"):
            with self.assertRaisesRegex(IOError, "readback"):
                self.cart.flash(rom)
        self.assertEqual(self.bus.sectors, [65536, 0, 65536])

    def test_incomplete_erase_blocks_programming(self):
        self.bus.rom[:65536] = b"\xff"*65536
        self.bus.rom[65535] = 0
        self.bus.ignore_erase = True
        with patch.object(self.cart, "transfer") as program:
            with self.assertRaisesRegex(IOError, "did not erase completely"):
                self.cart.flash(self.game.read_bytes())
            program.assert_not_called()

    def test_offline_guards(self):
        self.command("flash", self.game)
        for args in (("--apply", ""), ("--apply", "0"*64),
                     ("--apply", c.digest(self.game.read_bytes())),
                     ("--apply", c.digest(self.game.read_bytes()), "--backup", self.root)):
            with self.assertRaises(ValueError):
                self.command("flash", self.game, *args)
        with self.assertRaises(ValueError):
            self.command("restore-save", self.game, "--rom", self.game, "--apply", "bad")
        rom = self.game.read_bytes()
        for broken in (rom[:-1], rom[:-1]+b"X", rom[:0x134]+b"X"+rom[0x135:]):
            self.game.write_bytes(broken)
            with self.assertRaises(ValueError):
                self.command("flash", self.game)
        self.live.assert_not_called()

    def test_save_manifest_and_size(self):
        save = self.root/"snapshot.sav"
        save.write_bytes(bytes(8192))
        args = ("restore-save", save, "--rom", self.game)
        with self.assertRaisesRegex(ValueError, "32768"):
            self.command(*args)
        save.write_bytes(bytes(32768))
        record = self.root/"backup.json"
        record.write_text(json.dumps({"save_sha256": c.digest(save.read_bytes())}))
        with self.assertRaisesRegex(ValueError, "ROM"):
            self.command(*args)
        record.write_text(json.dumps({"save_sha256": c.digest(save.read_bytes()),
                                      "rom_sha256": c.digest(self.game.read_bytes())}))
        self.command(*args)
        save.write_bytes(b"x"*32768)
        with self.assertRaisesRegex(ValueError, "Save differs"):
            self.command(*args)
        self.live.assert_not_called()

    def test_wrong_game_and_backup_failure(self):
        save = self.root / "save.sav"
        save.write_bytes(bytes(32768))
        original = bytes(self.bus.save)
        with self.assertRaisesRegex(ValueError, "Installed ROM"):
            self.command("restore-save", save, "--rom", self.game, "--apply",
                         c.digest(save.read_bytes()), "--backup", self.root/"snapshot")
        self.assertEqual(self.bus.save, original)
        for error in (patch.object(c, "store", side_effect=IOError("disk full")),
                      patch.object(self.cart, "save", side_effect=[original, b"bad"])):
            with error, self.assertRaises(IOError):
                self.command("flash", self.game, "--apply", c.digest(self.game.read_bytes()),
                             "--backup", self.root/str(id(error)))
        self.assertEqual(self.bus.sectors, [])

    def test_reply_failures_and_cleanup(self):
        self.bus.ident = bytes(32)
        with self.assertRaises(ValueError):
            self.cart.identify()
        self.assertFalse(self.bus.autoselect)
        for bad in (b"", b"\x01\0\0\0", b"\x02\x01\0\0", b"\x02\0\0\0more"):
            with self.assertRaises(IOError):
                c.Cartridge(lambda _: bad).read(0, 1)
        with patch.object(self.cart, "read", side_effect=IOError("unplugged")):
            with self.assertRaises(IOError):
                self.cart.save()
            self.assertFalse(self.bus.enabled)
        resets = self.bus.resets
        with patch.object(c.time, "monotonic", side_effect=[0, 11]):
            with self.assertRaises(TimeoutError):
                self.cart.erase(0)
        self.assertEqual(self.bus.resets, resets + 1)

    def test_input_types_fail_before_session(self):
        link = self.root / "linked.gbc"
        link.symlink_to(self.game)
        fifo = self.root / "pipe.gbc"
        os.mkfifo(fifo)
        huge = self.root / "huge.gb"
        with huge.open("wb") as f:
            f.truncate(c.CAPACITY+1)
        for path in (link, self.root, fifo, huge, self.root/"missing.gb"):
            for action in ("verify", "flash"):
                with self.subTest(path=path, action=action), self.assertRaises((OSError, ValueError)):
                    self.command(action, path)
        self.live.assert_not_called()

    def test_changed_input_stops_before_usb(self):
        before = self.game.stat()
        after = unittest.mock.Mock(st_size=before.st_size, st_mtime_ns=before.st_mtime_ns+1)
        with patch.object(os, "fstat", side_effect=[before, before, after]), self.assertRaisesRegex(ValueError, "changed"):
            self.command("verify", self.game)
        self.live.assert_not_called()

    def test_directory_read_closes_descriptor(self):
        descriptors = []
        real_open = os.open

        def track(*args):
            fd = real_open(*args)
            descriptors.append(fd)
            return fd

        with patch.object(os, "open", side_effect=track):
            with self.assertRaises((OSError, ValueError)):
                cli.read(self.root, 10)
        self.assertEqual(len(descriptors), 1)
        with self.assertRaises(OSError):
            os.fstat(descriptors[0])

    def test_save_metadata_never_downgrades_to_raw(self):
        save = self.root / "cart.sav"
        save.write_bytes(bytes(c.SAVE))
        manifest = self.root / "backup.json"
        args = ("restore-save", save, "--rom", self.game, "--backup", self.root/"out",
                "--apply", c.digest(save.read_bytes()))
        for bad in ('[]', 'null', '{', 'x'*4097, '['*1100 + ']'*1100,
                    '{"a":1, "a":2}', '{"rom_sha256":false}'):
            manifest.write_text(bad)
            with self.assertRaises(ValueError):
                self.command(*args)
        manifest.unlink()
        manifest.symlink_to(self.root/"absent")
        with self.assertRaises(ValueError):
            self.command(*args)
        self.live.assert_not_called()

    def test_recheck_before_erase(self):
        rom = self.game.read_bytes()
        header = bytes(self.bus.rom[0x100:0x150])
        save = bytes(self.bus.save)
        for failure, method, reads in (
                ("swapped", "identify", [header, bytes(80)]),
                ("modified", "save", [save, save, bytes(c.SAVE)]),
                ("short", "rom", [b""]),
                ("unstable", "rom", [bytes(self.bus.rom), bytes(c.CAPACITY)])):
            with self.subTest(failure=failure), patch.object(self.cart, method, side_effect=reads):
                with self.assertRaises(IOError):
                    self.command("flash", self.game, "--apply", c.digest(rom),
                                 "--backup", self.root/failure)
                self.assertEqual(self.bus.sectors, [])
                self.assertEqual(bytes(self.bus.save), save)

    def test_failed_save_bank_stops_before_later_banks(self):
        original = bytes(self.bus.save)
        replacement = b"x"*c.SAVE
        def wrong_data(request):
            result = self.bus.exchange(request)
            if request[0] == 2 and self.bus.ram == 1:
                return result[:3] + b"?" + result[4:]
            return result
        with self.assertRaisesRegex(IOError, "bank 1"):
            c.Cartridge(wrong_data).save(replacement)
        self.assertEqual(self.bus.save[:16384], replacement[:16384])
        self.assertEqual(self.bus.save[16384:], original[16384:])
        self.assertFalse(self.bus.enabled)

    def test_interrupted_program_keeps_backup_and_warns(self):
        new = fixture(131072, 52)
        self.game.write_bytes(new)
        old = bytes(self.bus.rom)
        save = bytes(self.bus.save)
        out, err = io.StringIO(), io.StringIO()
        args = cli.parse(["flash", str(self.game), "--apply", c.digest(new),
                          "--backup", str(self.root/"copy")])
        with patch.object(self.cart, "transfer", side_effect=KeyboardInterrupt), \
                redirect_stdout(out), redirect_stderr(err), self.assertRaises(KeyboardInterrupt):
            cli.execute(args)
        self.assertIn("Write incomplete", err.getvalue())
        self.assertEqual(out.getvalue(), "")
        self.assertEqual(self.bus.sectors, [65536])
        self.assertEqual(self.bus.rom[:65536], old[:65536])
        self.assertEqual((self.root/"copy/physical.bin").read_bytes(), old)
        self.assertEqual((self.root/"copy/save.sav").read_bytes(), save)

    def test_final_verification_detects_collateral_damage(self):
        rom = self.game.read_bytes()
        old = bytes(self.bus.rom)
        original = bytes(self.bus.save)
        flash = self.cart.flash

        def faulty_flash(data):
            flash(data)
            self.bus.rom[-1] ^= 1

        with patch.object(self.cart, "flash", side_effect=faulty_flash):
            with self.assertRaisesRegex(IOError, "Final ROM"):
                self.command("flash", self.game, "--apply", c.digest(rom), "--backup", self.root/"copy")
        self.assertEqual((self.root/"copy/physical.bin").read_bytes(), old)
        self.assertEqual((self.root/"copy/save.sav").read_bytes(), original)

    def test_reidentify_after_flash(self):
        old = bytes(self.bus.rom)
        header = old[0x100:0x150]
        for case, result in (("changed", header), ("wrong-chip", ValueError("Unexpected flash ID"))):
            with self.subTest(case=case), patch.object(self.cart, "identify",
                                                       side_effect=[header, header, result]):
                self.bus.rom[:] = old
                with self.assertRaisesRegex((IOError, ValueError), "Unexpected"):
                    self.command("flash", self.game, "--apply", c.digest(self.game.read_bytes()),
                                 "--backup", self.root/case)
                self.assertEqual((self.root/case/"physical.bin").read_bytes(), old)

    def test_corrupt_backup_on_disk_prevents_erase(self):
        with patch.object(c, "read_regular", return_value=b"short"):
            with self.assertRaisesRegex(IOError, "Backup verification"):
                self.command("flash", self.game, "--apply", c.digest(self.game.read_bytes()),
                             "--backup", self.root/"copy")
        self.assertEqual(self.bus.sectors, [])

    def test_save_fails_before_or_after_write(self):
        with self.assertRaises(ValueError):
            self.cart.save(b"")
        self.bus.rom[:32768] = self.game.read_bytes()
        old = bytes(self.bus.save)
        data = b"x" * c.SAVE
        save = self.root / "new.sav"
        save.write_bytes(data)
        for error, reads in (("restore failed", [old]), ("Final ROM", [data, old])):
            with patch.object(self.cart, "save", side_effect=[old]*3 + reads):
                with self.assertRaisesRegex(IOError, error):
                    self.command("restore-save", save, "--rom", self.game, "--apply", c.digest(data),
                                 "--backup", self.root/error)
        self.assertEqual(self.bus.sectors, [])

    def test_unstable_header_and_bad_original(self):
        with patch.object(self.cart, "read", side_effect=[c.CHIP, bytes(80), b"x"*80]):
            with self.assertRaisesRegex(IOError, "Unstable"):
                self.cart.identify()
        with patch.object(self.cart, "identify", return_value=bytes(80)):
            with self.assertRaisesRegex(IOError, "header changed"):
                self.command("flash", self.game, "--apply", c.digest(self.game.read_bytes()),
                             "--backup", self.root/"changed")
        self.assertEqual(self.bus.sectors, [])
        self.bus.rom[0] ^= 1
        dest = self.root / "damaged"
        self.command("backup", dest)
        self.assertEqual((dest/"physical.bin").read_bytes(), self.bus.rom)
        self.assertFalse((dest/"game.gbc").exists())
        self.assertNotIn("rom_sha256", json.loads((dest/"backup.json").read_text()))

    def test_erase_busy_then_ready(self):
        self.bus.rom[:c.SECTOR] = b"\xff"*c.SECTOR
        batch = self.cart.batch

        def busy_once(op, pairs):
            self.cart.batch = batch
            return b"\x00\xff"

        with patch.object(self.cart, "batch", side_effect=busy_once), patch.object(c.time, "sleep") as sleep:
            self.cart.wait_for_erase(0, 0)
            sleep.assert_called_once()

    def test_poll_and_reset_both_fail(self):
        with patch.object(self.cart, "command", side_effect=[None, None, IOError("lost")]), \
                patch.object(self.cart, "wait_for_erase", side_effect=TimeoutError("busy")):
            with self.assertRaisesRegex(IOError, "busy.*reset failed.*lost"):
                self.cart.erase(0)

    def test_probe_backup(self):
        self.command("probe")
        self.command("backup", self.root/"backup")
        self.assertFalse(self.bus.enabled)
        self.assertEqual(self.bus.sectors, [])


TREE = """  | +-o hub@0  <class IOUSBHostDevice, id 1>
  |   +-o GWU2X@00130000  <class IOUSBHostDevice, id 2>
  |   +-o Chromatic - Player 01@00140000  <class IOUSBHostDevice, id 3>"""


class TestPicker(unittest.TestCase):
    def browse(self, keys):
        screen = unittest.mock.Mock()
        screen.getmaxyx.return_value = (9, 56)
        screen.get_wch.side_effect = keys
        with patch.object(picker.curses, "curs_set"), patch.object(picker.curses, "set_escdelay", create=True), \
                patch.object(picker.curses, "has_colors", return_value=False):
            return picker.browse(screen, Path("/games"), [Path(f"Game {i}.gbc") for i in range(10)])

    def test_navigation(self):
        keys = picker.curses
        self.assertEqual(self.browse([keys.KEY_NPAGE, keys.KEY_DOWN, keys.KEY_UP, "\n"]), Path("Game 3.gbc"))
        self.assertEqual(self.browse([keys.KEY_END, keys.KEY_DOWN, "\n"]), Path("Game 9.gbc"))
        for prefix in ("[", "O"):
            self.assertEqual(self.browse(["\x1b", prefix, "B", "\r"]), Path("Game 1.gbc"))
        self.assertIsNone(self.browse(["\x1b", keys.error()]))
        self.assertIsNone(self.browse(["\x03"]))

    def test_filter(self):
        keys = ["z", "\n", "\x15", "G", "a", " ", "2", "\x7f", "7", "\n"]
        self.assertEqual(self.browse(keys), Path("Game 7.gbc"))
        self.assertEqual(picker.fit("漢a", 2), "漢")


class TestUSB(unittest.TestCase):
    def test_topology(self):
        self.assertEqual(usb.pair("USB tree\n"+TREE)[0], "GWU2X@00130000")
        for tree in ("", TREE+TREE, TREE.replace("01@", "02@"),
                     TREE.replace("  |   +-o Chromatic", "  | +-o hub@1\n  |   +-o Chromatic")):
            with self.assertRaises(ValueError):
                usb.pair(tree)

    def test_discovery_and_ambiguous_ports(self):
        adapter = f'<class IOUSBHostDevice,\n"idVendor" = {0x33AA}\n"idProduct" = {0x0120}'
        port = '/dev/cu.usbmodem001'
        serial = f'"IOCalloutDevice" = "{port}"'
        player = f'<class IOUSBHostDevice,\n"idVendor" = {0x374E}\n"idProduct" = {0x0101}\n{serial}'
        with patch.object(sys, "platform", "darwin"), patch.object(Path, "is_char_device", return_value=True), \
                patch.object(usb.subprocess, "check_output") as ioreg:
            ioreg.side_effect = [TREE, adapter, player]
            self.assertEqual(usb.discover(), (usb.pair(TREE), port))
            for tree in (player+player, player+"\n"+serial, player.replace(port, "/dev/other"),
                         player.replace("idVendor", "other"), player.replace("idProduct", "other")):
                ioreg.side_effect = [TREE, adapter, tree]
                with self.assertRaises(ValueError):
                    usb.discover()
        with patch.object(sys, "platform", "linux"), self.assertRaisesRegex(ValueError, "macOS"):
            usb.discover()

    def test_loader_and_doctor(self):
        with patch.object(usb.shutil, "which", return_value=None), self.assertRaises(ValueError):
            usb.loader()
        with patch.object(usb.shutil, "which", return_value="/loader"), \
                patch.object(usb.subprocess, "check_output") as output:
            output.return_value = "gwu2x   0x33AA:01200"
            with self.assertRaises(ValueError):
                usb.loader()
            output.return_value = "gwu2x   0x33AA:0120   USB"
            self.assertEqual(usb.loader(), "/loader")
        with patch.object(usb, "discover", side_effect=ValueError("absent")), \
                patch.object(usb, "loader", return_value="/loader"), \
                patch.object(usb, "image", return_value=b"private"), redirect_stdout(io.StringIO()) as out:
            self.assertEqual(cli.execute(cli.parse(["doctor"])), 1)
            status = json.loads(out.getvalue())
            self.assertFalse(status["USB"]["ok"])
            self.assertEqual(status["image"]["detail"], usb.IMAGE)

    def test_serial_descriptor_closed_on_failure(self):
        with patch.object(usb.os, "open", return_value=42), patch.object(usb.os, "close") as close, \
                patch.object(usb.fcntl, "ioctl"), patch.object(usb.tty, "setraw"), \
                patch.object(usb.termios, "tcgetattr", return_value=[0]*7), \
                patch.object(usb.termios, "tcsetattr"), patch.object(usb.termios, "tcflush"), \
                patch.object(usb, "exchange", side_effect=IOError("lost")):
            with self.assertRaisesRegex(IOError, "lost"), usb.serial("mock") as cart:
                cart.identify()
            close.assert_called_once_with(42)

    def test_serial_transfer(self):
        with patch.object(usb.select, "select", side_effect=lambda a, b, *_: (a, b, [])), \
                patch.object(usb.os, "write", side_effect=[1, 3, 4]) as write, \
                patch.object(usb.os, "read", side_effect=[b"ab", b"cd", b""]):
            self.assertEqual(usb.exchange(42, b"abcd"), b"abcd")
            self.assertEqual(bytes(write.call_args_list[1].args[1]), b"bcd")
            with self.assertRaisesRegex(IOError, "disconnected"):
                usb.exchange(42, b"abcd")

    def test_bounded_serial_io(self):
        with patch.object(usb.select, "select", return_value=([], [42], [])), \
                patch.object(usb.os, "write", side_effect=[1, 0]) as write:
            with patch.object(usb.time, "monotonic", side_effect=[0, 1, 3]):
                with self.assertRaises(TimeoutError):
                    usb.exchange(42, b"abcd")
            self.assertEqual(write.call_count, 1)
            with self.assertRaisesRegex(IOError, "write failed"):
                usb.exchange(42, b"abcd")

    def test_reconnect_requires_same_device(self):
        with patch.object(usb.time, "sleep"), patch.object(usb, "discover") as discover:
            discover.return_value = (("other", "device"), "dev")
            with self.assertRaisesRegex(IOError, "location changed"):
                usb.wait_for_device(usb.pair(TREE))
            discover.side_effect = ValueError("missing")
            with self.assertRaises(TimeoutError):
                usb.wait_for_device(usb.pair(TREE))

    @contextmanager
    def simulated_session(self):
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp)/"Library/Caches").mkdir(parents=True)
            with patch.object(Path, "home", return_value=Path(tmp)), \
                    patch.object(usb, "loader", return_value="loader"), \
                    patch.object(usb, "image", return_value=b"mock"), \
                    patch.object(usb, "discover", return_value=(usb.pair(TREE), "dev")), \
                    patch.object(usb, "ioreg", return_value=TREE), \
                    patch.object(usb, "serial", return_value=nullcontext(None)), \
                    patch.object(usb.time, "sleep"), patch.object(usb.subprocess, "run") as run:
                yield run, Path(tmp)/"Library/Caches/rgb-chromatic.lock"

    def test_lock_rejects_links_and_pipes(self):
        with self.simulated_session() as (run, lock):
            target = lock.with_name("other")
            lock.symlink_to(target)
            with self.assertRaises((OSError, ValueError)), usb.session():
                self.fail("accepted a symlink as a lock")
            self.assertFalse(target.exists())
            lock.unlink()
            os.mkfifo(lock)
            with self.assertRaises((OSError, ValueError)), usb.session():
                self.fail("accepted a FIFO as a lock")
            run.assert_not_called()

    def test_reset_failure_reports_both_errors(self):
        with self.simulated_session() as (run, lock):
            run.side_effect = [None, IOError("reset failed")]
            with self.assertRaisesRegex(IOError, "bank readback.*reset failed.*Power-cycle"), usb.session():
                raise IOError("bank readback failed")
            self.assertEqual(lock.stat().st_mode & 0o777, 0o600)
            run.side_effect = [None, KeyboardInterrupt()]
            with self.assertRaisesRegex(IOError, "KeyboardInterrupt.*Power-cycle"), usb.session():
                pass

    def test_reset_on_session_error(self):
        with self.simulated_session() as (run, _):
            with patch.object(usb.fcntl, "flock", side_effect=BlockingIOError()):
                with self.assertRaisesRegex(IOError, "operation is running"), usb.session():
                    self.fail("entered a concurrent session")
            run.assert_not_called()
            with self.assertRaises(KeyboardInterrupt):
                with usb.session():
                    raise KeyboardInterrupt
            self.assertEqual(run.call_count, 2)
            self.assertIn("--write-sram", run.call_args_list[0].args[0])
            self.assertEqual(run.call_args.args[0], ["loader", "--cable", "gwu2x", "--reset"])
            run.reset_mock()
            run.side_effect = [subprocess.TimeoutExpired("loader", 45), None]
            with self.assertRaises(subprocess.TimeoutExpired), usb.session():
                self.fail("session started after a loader timeout")
            self.assertEqual(run.call_count, 2)
            self.assertIn("--reset", run.call_args.args[0])

    def test_reset_refuses_relocated_player_or_adapter(self):
        with self.simulated_session() as (run, _):
            for moved in ("0013", "0014"):
                run.reset_mock()
                with patch.object(usb, "ioreg", return_value=TREE.replace(moved, "0019")):
                    with self.assertRaisesRegex(IOError, "Power-cycle"), usb.session():
                        pass
                self.assertEqual(run.call_count, 1)


if __name__ == "__main__":
    unittest.main()
