"""Regression checks for the timing gate. These run without an emulator."""
import copy
import runpy
import unittest
from pathlib import Path

bench = runpy.run_path(str(Path(__file__).with_name("benchmark-compact.py")))
baseline = bench["read"](bench["JOURNAL"] / "V10/compact.json")


class CompactBenchmark(unittest.TestCase):
    def test_new_ceilings_preserve_previous_limits(self):
        previous = bench["read"](bench["JOURNAL"] / "V07/compact.json")
        v08 = bench["read"](bench["JOURNAL"] / "V08/compact.json")
        bench["check"](v08, previous)
        bench["check"](baseline, v08)
        with self.assertRaisesRegex(ValueError, "copy_eight_words"):
            bench["check"](previous, v08)
        for key in ("busy", "idle", "stop"):
            altered = copy.deepcopy(baseline)
            altered["overhead"]["rust"][key] = v08["overhead"]["rust"][key]
            with self.assertRaisesRegex(ValueError, key):
                bench["check"](altered, baseline)

    def test_selected_measurements(self):
        revision = (bench["ROOT"] / "reference/vm-revision").read_text().strip()
        directory = bench["JOURNAL"] / revision
        selected = bench["read"](directory / "compact.json")
        intrinsic = bench["read"](directory / "intrinsic.json")
        self.assertEqual(selected["rust_rom_sha256"], intrinsic["rom_sha256"])
        self.assertEqual(selected["frames"], {k: v["frame_cycles"] for k, v in intrinsic["workloads"].items()})
        for row in selected["ranked"]:
            for side in bench["LANGS"]:
                self.assertEqual(row[side], bench["marginal"](row["name"], row["totals"][side]))
            self.assertEqual(row["delta"], row["rust"] - row["c"])
        bench["check"](selected, baseline)

    def test_baseline_and_faster_build(self):
        bench["check"](baseline, baseline)
        faster = copy.deepcopy(baseline)
        faster["ranked"].reverse()
        faster["ranked"][0]["rust"] -= 4
        bench["check"](faster, baseline)

    def test_every_frame_is_bounded(self):
        for name, frames in baseline["frames"].items():
            for i in range(len(frames["rust"])):
                with self.subTest(name=name, frame=i), self.assertRaisesRegex(ValueError, name):
                    altered = copy.deepcopy(baseline)
                    altered["frames"][name]["rust"][i] += 4
                    bench["check"](altered, baseline)

    def test_parity_even_if_ceiling_is_relaxed(self):
        for name in ("copy_eight_words", "input_across_wait"):
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, name):
                altered = copy.deepcopy(baseline)
                frames = altered["frames"][name]
                frames["rust"][-1] = frames["c"][-1] + 4
                bench["check"](altered, altered)

    def test_coverage_controls_and_costs(self):
        for change, reason in [
            (lambda r: r["frames"].pop("stop"), "workload coverage"),
            (lambda r: r["frames"]["input_across_wait"]["rust"].pop(), "input_across_wait"),
            (lambda r: r["ranked"].pop(), "instruction coverage"),
            (lambda r: r["ranked"].append(r["ranked"][0]), "duplicate"),
            (lambda r: r["ranked"][0].update(c=0), "C cost"),
            (lambda r: r["ranked"][0].update(rust=9999), "outside"),
            (lambda r: r["overhead"]["rust"].pop("idle"), "pass coverage"),
            (lambda r: r["overhead"]["rust"].update(busy=9999), "busy"),
        ]:
            with self.subTest(reason=reason), self.assertRaisesRegex(ValueError, reason):
                altered = copy.deepcopy(baseline)
                change(altered)
                bench["check"](altered, baseline)

    def test_output_cannot_overwrite_the_baseline(self):
        path = bench["JOURNAL"] / "V10/compact.json"
        with self.assertRaisesRegex(ValueError, "aliases"):
            bench["read_limits"](path, path)

    def test_sampling_guards(self):
        self.assertEqual(bench["marginal"]("test", [100, 104, 112, 128]), 4)
        with self.assertRaisesRegex(ValueError, "non-linear"):
            bench["marginal"]("test", [100, 104, 116, 128])
        with self.assertRaisesRegex(ValueError, "exceeds"):
            bench["Image"](bytes(16), 0, bytes(9), 8)


if __name__ == "__main__":
    unittest.main()
