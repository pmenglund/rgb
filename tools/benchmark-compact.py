"""Measure compact GBVM instructions in matched, single-pass SM83 programs."""
import argparse
import hashlib
import io
import json
import runpy
from importlib.metadata import version
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
JOURNAL = ROOT / "docs/journal"
COUNTS = (0, 1, 3, 7)
FIELDS = ("result", "logical_frame", "global_7")
LANGS = ("c", "rust")


def read(path):
    return json.loads(path.read_text())


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


class Image:
    """Present an in-memory copy to the unchanged masked-call timing harness."""

    def __init__(self, rom, origin, program, size):
        require(0 <= origin <= origin + size <= len(rom) and len(program) <= size, "program exceeds linked script slot")
        self.data = rom[:origin] + program + rom[origin + len(program):]

    def read_bytes(self):
        return self.data

    def open(self, mode):
        require(mode == "rb", "benchmark image is read-only")
        return io.BytesIO(self.data)


class Bench:
    def __init__(self, c_dir, rust_dir):
        self.c = runpy.run_path(str(ROOT / "tools/benchmark-reference.py"))
        self.rust = runpy.run_path(str(ROOT / "tools/benchmark-target.py"))
        self.crom = (c_dir / "rom.gb").read_bytes()
        self.rrom = (rust_dir / "rgb-bench-rom.gb").read_bytes()
        self.cs = self.c["read_map"](c_dir / "rom.map")
        self.rs = read(rust_dir / "symbols.json")
        self.case = self.rust["CASES"].index(("stack_32_words", "_STACK"))
        self.co, self.ro = self.cs["_rgb_program"], self.rs["_STACK"]
        builds = [read(JOURNAL / f"B01/{platform}.json") for platform in ("macos", "linux")]
        digest = hashlib.sha256(self.crom).hexdigest()
        self.control = next((b for b in builds if b["rom_sha256"] == digest), None)
        require(self.control is not None, "unreviewed C benchmark image")
        require(version("pyboy") == self.control["pyboy_version"], "wrong PyBoy version")
        # Measure unmodified scripts first. The harness checks the original bytes,
        # clock, physical input samples, results, stack markers and masked calls.
        self.original = self.rust["report"](rust_dir)
        require(hashlib.sha256(self.rrom).hexdigest() == self.original["rom_sha256"],
                "Rust image changed during control run")
        self.size = len(bytes.fromhex(self.control["workloads"]["stack_32_words"]["bytecode"]))
        for name, ref in self.control["workloads"].items():
            result = self.original["workloads"][name]
            require(ref["bytecode"] == result["bytecode"], f"{name}: bytecode mismatch")
            passes = self.measure(bytes.fromhex(ref["bytecode"]), samples=ref["joy0_by_logical_frame"])
            for side, expected in zip(LANGS, (ref["passes"], result["rust_passes"])):
                require([p[side] for p in passes] == [p["t_cycles"] for p in expected],
                        f"{name}: {side} control timing changed in probe slot")

    def measure(self, program, relocated=None, samples=(16,)):
        rust = program if relocated is None else relocated
        image = Image(self.rrom, self.ro, rust, self.size)
        ref = dict(bytecode=rust.hex(), joy0_by_logical_frame=samples)
        runs = []
        for marker in (None, 0xa5, 0x5a):
            c = self.c["play"](self.crom, self.cs, program, marker, samples)
            r = self.rust["measure"](image, self.rs, self.case, "compact", ref, marker)
            runs.append((c, r))
        require(runs[1] == runs[2], "complementary stack markers disagree")
        for unmarked, marked in zip(runs[0], runs[1]):
            require(unmarked and unmarked == [{k: p[k] for k in unmarked[0]} for p in marked],
                    "stack markers changed scheduler results or timing")
        c, r = runs[0]
        require([[p[k] for k in FIELDS] for p in c] == [[p[k] for k in FIELDS] for p in r],
                f"scheduler mismatch for {program.hex()}")
        return [dict(result=a["result"], global_7=a["global_7"], c=a["t_cycles"], rust=b["t_cycles"])
                for a, b in zip(c, r)]

    def probe(self, name, setup, operation, readback, expected):
        # JUMP must target the same relative instruction in different ROMs.
        def program(n, origin):
            prefix = bytes.fromhex(setup)
            if operation is None:
                body = b"".join(b"\x09" + (origin + len(prefix) + 4 * (i + 1)).to_bytes(2, "big")
                                + b"\x00" for i in range(n))
            else:
                body = bytes.fromhex(operation) * n
            return prefix + body + bytes.fromhex(readback + "00")

        samples = []
        for n in COUNTS:
            rows = self.measure(program(n, self.co), program(n, self.ro))
            require(len(rows) == 1 and rows[0]["result"] == "done"
                    and rows[0]["global_7"] == expected(n), f"{name}: bad readback at count {n}")
            samples.append(rows[0])
        totals = {s: [p[s] for p in samples] for s in LANGS}
        costs = {s: marginal(name, values) for s, values in totals.items()}
        return dict(name=name, **costs, delta=costs["rust"] - costs["c"], totals=totals)

    def run(self):
        push, zero, g6, to7 = "011234", "010000", "1401230006", "13ffff0007"

        def changed(n):
            return 0x1234 if n else 0

        def from6(n):
            return 0x123 if n else 0

        def input_value(n):
            return 16 if n else 0

        cases = [
            ("SET stack to global", push, to7, "", changed),
            ("SET global to global", g6, "1300060007", "", from6),
            ("SET global to stack", g6 + zero, "130006ffff", to7, from6),
            ("SET stack to stack", zero + push, "13fffffffe", "13fffe0007", changed),
            ("SET_CONST global", "", "1412340007", "", changed),
            ("SET_CONST stack", zero, "141234ffff", to7, changed),
            ("INPUT_GET global", "", "54000007", "", input_value),
            ("INPUT_GET stack", zero, "5400ffff", to7, input_value),
            ("PUSH_CONST", zero, push, to7, changed),
            ("POP one", "".join(f"01{i:04x}" for i in range(1, 9)), "0201", to7, lambda n: 8 - n),
            ("JUMP over STOP", "", None, "1412340007", lambda n: 0x1234),
            ("RAISE code zero", "", "2702000000", "1412340007", lambda n: 0x1234),
        ]
        ranked = sorted((self.probe(*case) for case in cases), key=lambda r: -r["delta"])
        frames = {k: v["frame_cycles"] for k, v in self.original["workloads"].items()}
        idle = self.measure(bytes.fromhex("1800"), samples=(16, 1))
        require([p["result"] for p in idle] == ["idle", "done"], "wrong idle boundary")
        pushes = {}
        for n in range(15, 19):
            passes = self.measure(bytes.fromhex(push * n + "00"))
            require([p["result"] for p in passes] == (["done"] if n < 17 else ["busy", "done"]),
                    f"wrong busy boundary at {n}")
            pushes[n] = passes
        # The 17th instruction changes the source. The next pass must copy
        # the new value, never repeat the earlier copy or skip the write.
        copy = "1300060007"
        prefix = g6 + copy * 15
        change = "1412340006"
        assignments = []
        for extra in ("", change, change + copy):
            rows = self.measure(bytes.fromhex(prefix + extra + "00"))
            expected = [("busy", 0x123)] if extra else []
            expected.append(("done", 0x1234 if extra.endswith(copy) else 0x123))
            require([(p["result"], p["global_7"]) for p in rows] == expected,
                    "wrong assignment across busy boundary")
            assignments.append(rows)

        overhead = {}
        for side in LANGS:
            costs = {r["name"]: r[side] for r in ranked}
            ticks = {n: sum(p[side] for p in rows) for n, rows in pushes.items()}
            one = costs["PUSH_CONST"]
            require(ticks[18] - ticks[17] == ticks[16] - ticks[15] == one, "push slope mismatch")
            busy = ticks[17] - ticks[16] - one
            wait, stop = (p[side] for p in idle)
            overhead[side] = dict(idle=wait, stop=stop, busy=busy)
            # Check the independently measured push boundary using only SET
            # and SET_CONST, including the split between the two passes.
            assign, constant = costs["SET global to global"], costs["SET_CONST global"]
            prefix_ticks = constant + 15 * assign
            first = prefix_ticks + constant + busy
            require([[p[side] for p in rows] for rows in assignments] ==
                    [[prefix_ticks + stop], [first, stop], [first, assign + stop]],
                    f"{side}: assignment boundary timing mismatch")
            expected = {
                "stop": [stop],
                "copy_eight_words": [8 * (one + costs["SET stack to global"] + costs["POP one"])
                                     + busy + stop],
                "stack_32_words": [32 * one + costs["POP one"] + busy + stop],
                "input_across_wait": [costs["INPUT_GET global"] + x for x in (wait, stop)],
            }
            for name, values in expected.items():
                require(values == frames[name][side], f"{name}: {side} reconstruction mismatch")
        return dict(c_rom_sha256=self.control["rom_sha256"], rust_rom_sha256=self.original["rom_sha256"],
                    pyboy=version("pyboy"), counts=COUNTS, ranked=ranked, overhead=overhead, frames=frames)


def marginal(name, values):
    cost = values[1] - values[0]
    require(cost > 0 and values == [values[0] + cost * n for n in COUNTS],
            f"{name}: non-linear instruction timing {values}")
    return cost


def check(result, baseline):
    """Keep the reviewed ceilings fixed even when measuring a new Rust build."""
    require(list(result["counts"]) == list(baseline["counts"]), "probe counts changed")
    require(result["frames"].keys() == baseline["frames"].keys(), "workload coverage changed")
    for name, frames in result["frames"].items():
        known = baseline["frames"][name]
        require(frames["c"] == known["c"], f"{name}: C workload changed")
        limit = known["rust"]
        if name in ("copy_eight_words", "input_across_wait"):
            limit = [min(r, c) for r, c in zip(limit, known["c"])]
        require(len(frames["rust"]) == len(limit) and all(a <= b for a, b in zip(frames["rust"], limit)),
                f"{name}: Rust {frames['rust']} exceeds {limit}")

    def costs(report, side):
        rows = report["ranked"]
        values = {row["name"]: row[side] for row in rows}
        require(len(values) == len(rows), "duplicate instruction")
        return values

    require(costs(result, "c") == costs(baseline, "c"), "instruction coverage or C cost changed")
    require(result["overhead"]["c"] == baseline["overhead"]["c"], "C pass cost changed")
    for observed, limits in [(costs(result, "rust"), costs(baseline, "rust")),
                             (result["overhead"]["rust"], baseline["overhead"]["rust"])]:
        require(observed.keys() == limits.keys(), "pass coverage changed")
        for name, value in observed.items():
            require(0 < value <= limits[name], f"{name}: {value} outside 1..{limits[name]}")


def read_limits(path, output):
    # RGB_EVIDENCE_DIR may point into the checkout. Never replace the limits
    # and accidentally compare a slower measurement with itself.
    require(not (output.exists() and path.samefile(output)), "output aliases the regression baseline")
    return read(path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("c_dir", type=Path)
    parser.add_argument("rust_dir", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--check", type=Path, help="enforce committed regression ceilings")
    args = parser.parse_args()
    limits = read_limits(args.check, args.output) if args.check else None
    result = Bench(args.c_dir, args.rust_dir).run()
    args.output.write_text(json.dumps(result, indent=2) + "\n")
    print(f"{'T-cycles per instruction':<28} {'C':>7} {'Rust':>7} {'Delta':>7}")
    for row in result["ranked"]:
        print(f"{row['name']:<28} {row['c']:7} {row['rust']:7} {row['delta']:+7}")
    print("Pass costs", result["overhead"])
    for name, frames in result["frames"].items():
        print(name, frames)
    if limits is not None:
        check(result, limits)


if __name__ == "__main__":
    main()
