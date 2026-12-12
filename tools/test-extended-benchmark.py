"""Validate published extended timings and exercise the regression checks offline."""
import copy
import json
from pathlib import Path
import runpy
import unittest

BENCH = runpy.run_path(str(Path(__file__).with_name("benchmark-extended.py")))
BASE = json.loads((BENCH["JOURNAL"] / "V11/extended.json").read_text())


class ExtendedBenchmark(unittest.TestCase):
    def test_selected_measurements(self):
        revision = Path("reference/extended-revision").read_text().strip()
        selected = json.loads((BENCH["JOURNAL"] / revision / "extended.json").read_text())
        BENCH["check"](selected, BASE)
        self.assertEqual(set(BENCH["CASES"]), {r["name"] for r in selected["ranked"]})
        self.assertEqual(set(BENCH["REPEATED"]), {r["name"] for r in selected["marginal"]})
        self.assertTrue(selected["rejected_wrong_immediate"])
        self.assertEqual(BENCH["COUNTS"], selected["counts"])
        for row in selected["ranked"]:
            BENCH["validate"](row["name"], BENCH["CASES"][row["name"]][1], row["c"], row["rust"])

    def test_rejects_incomplete_or_slower_reports(self):
        for mutate, message in [
            (lambda r: r["ranked"].pop(), "missing"),
            (lambda r: r["marginal"].append(r["marginal"][0]), "duplicate"),
            (lambda r: r["ranked"][0]["rust"].update(global_7=0), "bad Rust"),
            (lambda r: r["ranked"][0]["rust"].update(stack_bytes=999), "stack grew"),
            (lambda r: r["ranked"][0]["c"].update(t_cycles=1), "C result"),
            (lambda r: r["marginal"][0]["totals"]["rust"].pop(), "non-linear"),
        ]:
            with self.subTest(message=message), self.assertRaisesRegex(ValueError, message):
                changed = copy.deepcopy(BASE)
                mutate(changed)
                BENCH["check"](changed, BASE)
        changed = copy.deepcopy(BASE)
        changed["ranked"][0]["rust"]["t_cycles"] += 4
        changed["ranked"][0]["delta"] += 4
        with self.assertRaisesRegex(ValueError, "exceeds"):
            BENCH["check"](changed, BASE)

    def test_fixture_limits(self):
        with self.assertRaisesRegex(ValueError, "slot"):
            BENCH["fixture"](b"", bytes(257))
        with self.assertRaisesRegex(ValueError, "occupied"):
            BENCH["fixture"](bytes(131072), b"\0")


if __name__ == "__main__":
    unittest.main()
