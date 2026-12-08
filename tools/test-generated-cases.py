"""Ensure invalid saved cases fail before the C runtime receives them."""
import runpy
import unittest
from pathlib import Path

GEN = runpy.run_path(str(Path(__file__).with_name("generated-parity.py")))


class SavedCases(unittest.TestCase):
    def test_rejects_malformed_programs(self):
        base = GEN["generate"](0)
        for ops in [
            [["raise", 0, 1]], [["constant", 1, 768], ["stop"]],
            [["input", 4, 0], ["stop"]], [["push", -1], ["stop"]],
            [["set", -1, 7], ["stop"]], [["pop", 1], ["stop"]],
            [["stop"], ["stop"]], [["input", True, 0], ["stop"]],
            [["push", 1, 2], ["stop"]], [["unknown"], ["stop"]],
        ]:
            with self.subTest(ops=ops), self.assertRaises(ValueError):
                GEN["encode"](dict(base, ops=ops), 1235)

    def test_rejects_invalid_starting_state(self):
        base = GEN["generate"](42)
        for key, value in [("joy0_by_frame", []), ("joy0_by_frame", [256]),
                           ("initial_globals", [[768, 0]]), ("initial_globals", [[0, -1]])]:
            with self.subTest(key=key,value=value), self.assertRaises(ValueError):
                GEN["encode"](dict(base, **{key:value}), 1235)


if __name__ == "__main__":
    unittest.main()
