"""Codex cartridge operations. Protocol provenance is in THIRD_PARTY_NOTICES.md."""
# SPDX-License-Identifier: MIT
import hashlib
import json
import os
import struct
import time

from inputs import read_regular

BANK = 16 * 1024
SECTOR = 4 * BANK
CAPACITY = 256 * BANK
SAVE = 32768
BATCH = 120
PACKET = struct.Struct("<BHB")
ECHO, READ, WRITE, PROGRAM = range(1, 5)
# Fingerprint recorded from the owner's 4 MiB IS29GL032-70TLET-TR.
CHIP = bytes.fromhex("9d9d7e7e00001a1affffffffffffffffffffffff0000ffffffffffff1d1d0101")


def digest(data):
    return hashlib.sha256(data).hexdigest()


def validate_rom(data):
    if len(data) < 0x150 or len(data) > CAPACITY:
        raise ValueError("Expected a Game Boy image of at most 4 MiB")
    if data[0x148] > 7 or len(data) != 32768 << data[0x148]:
        raise ValueError("ROM length disagrees with the Game Boy header")
    if data[0x147] not in (0, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E):
        raise ValueError("Only ROM-only and MBC5 games are supported")
    mapper, ram = data[0x147], data[0x149]
    if mapper == 0 and len(data) != 32768:
        raise ValueError("A ROM-only cartridge must contain 32 KiB")
    has_ram = mapper in (0x1A, 0x1B, 0x1D, 0x1E)
    if ram not in ((2, 3) if has_ram else (0,)):
        raise ValueError(f"Unsupported RAM code {ram:#04x} for cartridge type {mapper:#04x}")
    if (sum(data[0x134:0x14E]) + 25) & 255:
        raise ValueError("Invalid header checksum")
    if (sum(data[:0x14E]) + sum(data[0x150:])) % 65536 != int.from_bytes(data[0x14E:0x150], "big"):
        raise ValueError("Invalid global checksum")


class Cartridge:
    def __init__(self, exchange):
        self.exchange = exchange

    def batch(self, op, pairs):
        request = b"".join(PACKET.pack(op, addr, value) for addr, value in pairs)
        reply = self.exchange(request)
        if len(reply) != len(request):
            raise IOError("Incomplete Cart Clinic reply")
        for (addr, value), (code, echoed, got) in zip(pairs, PACKET.iter_unpack(reply)):
            # Some Cart Clinic replies use an offset in the selected ROM or RAM
            # window. Accept exactly those two representations, never arbitrary high bits.
            offset = addr
            if op in (READ, PROGRAM) and BANK <= addr < 2 * BANK:
                offset -= BANK
            elif op in (READ, WRITE) and 0xA000 <= addr < 0xC000:
                offset -= 0xA000
            if code != op or echoed not in (addr, offset) or (op != READ and got != value):
                raise IOError(f"Cart Clinic reply mismatch at {addr:#06x} for command {op}")
        return reply[3::4]

    def write(self, addr, value):
        self.batch(WRITE, [(addr, value)])

    def read(self, base, length):
        result = bytearray()
        for start in range(base, base + length, BATCH):
            end = min(base + length, start + BATCH)
            result.extend(self.batch(READ, [(a, 0) for a in range(start, end)]))
        return bytes(result)

    def command(self, address, value):
        self.batch(WRITE, [(0xAAA, 0xAA), (0x555, 0x55), (address, value)])

    def identify(self):
        self.batch(ECHO, [(0x4752, 0x42)])
        try:
            self.command(0xAAA, 0x90)
            chip = self.read(0, len(CHIP))
        finally:
            self.command(0, 0xF0)
        if chip != CHIP:
            raise ValueError("Unexpected flash ID. Only the recorded Codex IS29GL032 is supported")
        header = self.read(0x100, 80)
        if self.read(0x100, 80) != header:
            raise IOError("Unstable cartridge header")
        return header

    def select(self, bank):
        if not 0 <= bank < CAPACITY // BANK:
            raise ValueError("Invalid ROM bank")
        if bank == 0:
            return 0
        self.write(0x3000, 0)
        self.write(0x2100, bank)
        return BANK

    def rom(self, size, *, offset=0):
        if offset < 0 or offset % BANK or size % BANK or not BANK <= size <= CAPACITY - offset:
            raise ValueError("Invalid ROM read length or offset")
        banks = range(offset // BANK, (offset + size) // BANK)
        return b"".join(self.read(self.select(i), BANK) for i in banks)

    def save(self, replacement=None):
        if replacement is not None and len(replacement) != SAVE:
            raise ValueError("Expected a full 32 KiB Codex save")
        data = bytearray()
        try:
            self.write(0, 10)
            for bank in range(4):
                self.write(0x4000, bank)
                if replacement is not None:
                    start = bank * 8192
                    self.transfer(WRITE, 0xA000, replacement[start:start+8192])
                actual = self.read(0xA000, 8192)
                if replacement is not None and actual != replacement[start:start+8192]:
                    raise IOError(f"Save bank {bank} failed readback")
                data.extend(actual)
        finally:
            self.write(0, 0)
        return bytes(data)

    def transfer(self, opcode, base, data):
        for start in range(0, len(data), BATCH):
            pairs = [(base + start + i, v) for i, v in enumerate(data[start:start+BATCH])
                     if opcode != PROGRAM or v != 255]
            if pairs:
                self.batch(opcode, pairs)

    def erase(self, index):
        base = self.select(index * 4)
        try:
            self.command(0xAAA, 0x80)
            self.command(base, 0x30)
            self.wait_for_erase(index, base)
        except OSError as error:
            try:
                self.command(0, 0xF0)
            except OSError as reset_error:
                raise IOError(f"{error}. Flash reset failed: {reset_error}") from error
            raise type(error)(f"{error}. Reset acknowledged, state unverified") from error

    def wait_for_erase(self, index, base):
        deadline = time.monotonic() + 10
        while time.monotonic() < deadline:
            if self.batch(READ, [(base, 0), (base, 0)]) == b"\xff\xff":
                for bank in range(index * 4, index * 4 + 4):
                    if self.read(self.select(bank), BANK) != b"\xff" * BANK:
                        raise IOError(f"Sector {index} did not erase completely at bank {bank}")
                return
            time.sleep(0.02)
        raise TimeoutError(f"Sector {index} erase timed out")

    def flash(self, image):
        validate_rom(image)
        padded = image + b"\xff" * (-len(image) % SECTOR)
        # Preserve the old entry point until all higher sectors have verified.
        for index in reversed(range(len(padded) // SECTOR)):
            self.erase(index)
            for bank in range(index * 4, index * 4 + 4):
                chunk = padded[bank*BANK:(bank+1)*BANK]
                base = self.select(bank)
                self.transfer(PROGRAM, base, chunk)
                if self.read(base, BANK) != chunk:
                    raise IOError(f"Bank {bank} failed readback")


def store(directory, name, data):
    path = directory / name
    with path.open("xb") as output:
        output.write(data)
        output.flush()
        os.fsync(output.fileno())
    if read_regular(path, len(data)) != data:
        raise IOError(f"Backup verification failed for {path}")


def backup(cart, directory):
    directory.mkdir(mode=0o700)
    rom = cart.rom(CAPACITY)
    save = cart.save()
    if len(rom) != CAPACITY or len(save) != SAVE:
        raise IOError("Incomplete cartridge backup")
    if cart.save() != save or cart.rom(CAPACITY) != rom:
        raise IOError("Cartridge changed between backup reads")
    store(directory, "physical.bin", rom)
    store(directory, "save.sav", save)
    record = {"physical_sha256": digest(rom), "save_sha256": digest(save)}
    if rom[0x148] <= 7:
        game = rom[:32768 << rom[0x148]]
        try:
            validate_rom(game)
        except ValueError:
            pass  # Preserve the physical image even when the previous flash failed.
        else:
            store(directory, "game.gbc", game)
            record["rom_sha256"] = digest(game)
    store(directory, "backup.json", (json.dumps(record, indent=2) + "\n").encode())
    for folder in (directory, directory.parent):
        fd = os.open(folder, os.O_RDONLY)
        try:
            os.fsync(fd)
        finally:
            os.close(fd)
    return rom, save
