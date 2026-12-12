"""Validate published extended timings and exercise the regression checks offline."""
import copy
import json
from pathlib import Path
import runpy
import unittest

BENCH = runpy.run_path(str(Path(__file__).with_name("benchmark-extended.py")))
BASE = json.loads((BENCH["JOURNAL"] / "V11/extended.json").read_text())
REVISION = Path("reference/extended-revision").read_text().strip()
SELECTED = json.loads((BENCH["JOURNAL"] / REVISION / "extended.json").read_text())


class ExtendedBenchmark(unittest.TestCase):
    def test_selected_measurements(self):
        selected = SELECTED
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
                changed = copy.deepcopy(SELECTED)
                mutate(changed)
                BENCH["check"](changed, BASE)
        changed = copy.deepcopy(SELECTED)
        changed["ranked"][0]["rust"]["t_cycles"] += 4
        changed["ranked"][0]["delta"] += 4
        with self.assertRaisesRegex(ValueError, "exceeds"):
            BENCH["check"](changed, SELECTED)

    def test_five_times_c_is_inclusive_for_passes_and_increments(self):
        # Both workloads have enough headroom in V11 to isolate the ratio check.
        for group, name in (("ranked", "stop"), ("marginal", "branch_taken")):
            with self.subTest(group=group):
                report = copy.deepcopy(SELECTED)
                row = next(r for r in report[group] if r["name"] == name)
                for extra in (0, 1):
                    if group == "ranked":
                        c = row["c"]["t_cycles"]
                        row["rust"]["t_cycles"] = 5 * c + extra
                    else:
                        c = row["c"]
                        row["rust"] = 5 * c + extra
                        start = row["totals"]["rust"][0]
                        row["totals"]["rust"] = [start + n * row["rust"] for n in report["counts"]]
                    row["delta"] = 4 * c + extra
                    if extra:
                        with self.assertRaisesRegex(ValueError, "exceeds 5x C"):
                            BENCH["check"](report, BASE)
                    else:
                        BENCH["check"](report, BASE)

    def test_native_memory(self):
        revision = REVISION
        journal = BENCH["JOURNAL"]
        counts = runpy.run_path(str(Path(__file__).with_name("native-memory.py")))["COUNTS"]
        for name in ("native", "launches"):
            base = json.loads((journal / f"V12/before-{name}.json").read_text())
            current = json.loads((journal / revision / f"{name}-memory.json").read_text())
            old, new = base["memory"], current["memory"]
            self.assertEqual(new["fixed_used"] + new["fixed_free"], 16384)
            self.assertLess(new["fixed_used"], old["fixed_used"])
            self.assertLessEqual(new["wram_extent"], old["wram_extent"])
            self.assertEqual(new["overlays"].keys(), old["overlays"].keys())
            self.assertLessEqual(max(new["overlays"].values()), 16384)
            self.assertEqual(current["initializer_bytes"], 0)
            if name == "native":
                self.assertGreaterEqual(new["fixed_free"], 512)
                continue
            for record, stage in ((base, "V11"), (current, revision)):
                report = json.loads((journal / stage / "extended.json").read_text())
                self.assertEqual(record["rust_rom_sha256"], report["rust_rom_sha256"])
                self.assertEqual(record["memory"], report["memory"])
                self.assertEqual(tuple(row["arguments"] for row in record["launches"]), counts)
                single = next(r for r in report["ranked"] if r["name"] == "child_argument")
                self.assertEqual(record["launches"][1], dict(arguments=1, **single["rust"]))
            for a, b in zip(base["launches"], current["launches"]):
                self.assertEqual((b["global_7"], b["result"]), (0x1234, "done"))
                self.assertEqual(b["entry_sp"], a["entry_sp"])
                self.assertLessEqual(b["t_cycles"], a["t_cycles"])
                saving = 64 if a["arguments"] <= 4 else 0
                self.assertLessEqual(b["stack_bytes"], a["stack_bytes"] - saving)

    def test_fixture_limits(self):
        with self.assertRaisesRegex(ValueError, "slot"):
            BENCH["fixture"](b"", bytes(257))
        with self.assertRaisesRegex(ValueError, "occupied"):
            BENCH["fixture"](bytes(131072), b"\0")


if __name__ == "__main__":
    unittest.main()
