"""Exercise extraction failures against the same verified source as the inventory."""
import json
import sys
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
import inventory

ARCHIVE = Path(sys.argv.pop(1))
PIN = json.loads((inventory.ROOT / "reference/lock.json").read_text())["gbvm"]


class DriftTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.sources = inventory.load_sources(ARCHIVE, PIN)

    def changed(self, path, old, new, message):
        self.assertIn(old, self.sources[path])
        sources = dict(self.sources)
        sources[path] = sources[path].replace(old, new, 1)
        with self.assertRaisesRegex(ValueError, message):
            inventory.inventory(sources, PIN)

    def test_duplicate(self):
        self.changed(inventory.ENCODER, "OP_VM_POP          = 0x02", "OP_VM_POP = 0x01", "duplicate")

    def test_operand_width(self):
        self.changed(inventory.ENCODER, ".db OP_VM_POP, #N", ".db OP_VM_POP", "encoder width")

    def test_unknown_group(self):
        self.changed(inventory.TABLE, "BANK(VM_MAIN)", "BANK(VM_UNKNOWN)", "unknown dispatch")

    def test_removed_slot(self):
        self.changed(inventory.TABLE, "{0, 0, 0},", "", "dispatch position")

    def test_missing_handler(self):
        self.changed(inventory.TABLE, "{vm_push,", "{vm_no_such_handler,", "one definition")

    def test_stop_guard(self):
        self.changed(inventory.DECODER, "ret z                   ; exit if VM_STOP",
                     "ret nz                  ; exit if VM_STOP", "stop guard")

    def test_indexing(self):
        self.changed(inventory.DECODER, "add hl, hl              ; hl = instruction",
                     "inc hl                  ; hl = instruction", "dispatch indexing")

    def test_macro_separator(self):
        _, forms = inventory.encoders(self.sources[inventory.ENCODER])
        self.assertEqual(forms[0x1c][0]["macro"], "VM_RATE_LIMIT_CONST")
        self.assertEqual(forms[0x1c][0]["arguments"], "N, IDX, LABEL")

    def test_linked_fields(self):
        records = inventory.inventory(self.sources, PIN)
        summary = json.loads(records["inventory.json"])
        symbols = {"_script_cmds":0}
        table = bytearray(summary["table_slots"] * 4)
        for row in map(json.loads, records["opcodes.jsonl"].splitlines()):
            code = row["opcode"]
            if code == 0:
                continue
            group = next(key for key, value in inventory.GROUPS.items() if value == row["subsystem"])
            symbols["___bank_" + group] = 2
            symbols["_" + row["handler"]] = 0x4000 + code
            start = 4 * (code - 1)
            table[start:start + 4] = bytes([code, 0x40, 2, row["dispatch_argument_bytes"]])
        inventory.check_table_bytes(table, symbols, records)
        for offset in (0, 2, 3):
            with self.subTest(byte_offset=offset):
                bad = bytearray(table)
                bad[offset] ^= 1
                with self.assertRaisesRegex(ValueError, "linked dispatch mismatch"):
                    inventory.check_table_bytes(bad, symbols, records)

    def test_wrong_digest(self):
        with self.assertRaisesRegex(ValueError, "archive digest"):
            inventory.load_sources(ARCHIVE, dict(PIN, source_archive_sha256="0" * 64))


if __name__ == "__main__":
    unittest.main()
