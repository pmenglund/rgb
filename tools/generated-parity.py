"""Generate bounded single-context programs and compare the independent C and Rust engines."""
import argparse
import hashlib
import json
import random
import runpy
import subprocess
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ORACLE = runpy.run_path(str(ROOT / "tools/trace-oracle.py"))
HOST = runpy.run_path(str(ROOT / "tools/test-vm-traces.py"))


def word(value):
    return (value & 0xffff).to_bytes(2, "big")


def generate(seed):
    rng = random.Random(seed)
    ops = []
    for _ in range(rng.randrange(5, 27)):
        addr = rng.choice([0, 1, 7, 31, 767])
        kind = rng.randrange(7)
        if kind == 0:
            ops.extend([["push", rng.getrandbits(16)], ["set", -1, addr], ["pop", 1]])
        elif kind == 1:
            ops.append(["constant", rng.getrandbits(16), addr])
        elif kind == 2:
            ops.append(["set", rng.choice([0, 7, 31]), addr])
        elif kind == 3:
            ops.append(["input", rng.randrange(4), addr])
        elif kind == 4:
            ops.append(["idle"])
        elif kind == 5:
            ops.append(["skip_stop"])
        else:
            ops.extend([["push", rng.getrandbits(16)], ["constant", rng.getrandbits(16), -1], ["pop", 1]])
    ops.append(["raise", rng.randint(1, 4), rng.getrandbits(16)] if rng.randrange(2) else ["stop"])
    return {"id":f"seed-{seed}", "seed":seed, "ops":ops,
            "initial_globals":[[0, rng.getrandbits(16)], [7, rng.getrandbits(16)]],
            "joy0_by_frame":[rng.randrange(256) for _ in range(6)]}


def valid(ops):
    depth = 0
    arities = {"push":1, "pop":1, "constant":2, "set":2, "input":2,
               "idle":0, "skip_stop":0, "raise":2, "stop":0}
    if not isinstance(ops, list) or not ops:
        return False
    for index, op in enumerate(ops):
        if not isinstance(op, list) or not op or not isinstance(op[0], str):
            return False
        name, *args = op
        if arities.get(name) != len(args) or any(type(arg) is not int for arg in args):
            return False
        if (name in ("raise", "stop")) != (index == len(ops) - 1):
            return False
        if name in ("push", "constant") and not 0 <= args[0] <= 65535:
            return False
        if name == "push":
            depth += 1
        elif name == "pop":
            if not 0 <= args[0] <= depth:
                return False
            depth -= args[0]
        elif name in ("set", "constant", "input"):
            refs = args if name == "set" else args[1:]
            if any(not -depth <= ref < 768 for ref in refs):
                return False
            if name == "input" and not 0 <= args[0] <= 3:
                return False
        elif name == "raise" and not (1 <= args[0] <= 4 and 0 <= args[1] <= 65535):
            return False
        if depth > 64:
            return False
    return True


def encode(case, origin):
    samples = case["joy0_by_frame"]
    initial = case["initial_globals"]
    if not isinstance(samples, list) or not samples or any(type(x) is not int or not 0 <= x <= 255 for x in samples):
        raise ValueError("invalid joypad replay")
    if not isinstance(initial, list) or any(
        not isinstance(pair, list) or len(pair) != 2 or any(type(x) is not int for x in pair)
        or not 0 <= pair[0] < 768 or not 0 <= pair[1] <= 65535 for pair in initial
    ):
        raise ValueError("invalid initial globals")
    if not valid(case["ops"]):
        raise ValueError("invalid generated program")
    data = bytearray()
    for name, *args in case["ops"]:
        if name == "push":
            data.extend(b"\x01" + word(args[0]))
        elif name == "pop":
            data.extend([2, args[0]])
        elif name == "constant":
            data.extend(b"\x14" + word(args[0]) + word(args[1]))
        elif name == "set":
            data.extend(b"\x13" + word(args[0]) + word(args[1]))
        elif name == "input":
            data.extend(bytes([0x54, args[0]]) + word(args[1]))
        elif name == "idle":
            data.append(0x18)
        elif name == "skip_stop":
            data.extend(b"\x09" + word(origin + len(data) + 4) + b"\x00")
        elif name == "raise":
            data.extend(bytes([0x27, 2, args[0]]) + word(args[1]))
        elif name == "stop":
            data.append(0)
        else:
            raise ValueError(f"unknown generator instruction {name}")
    if len(data) > 256:
        raise ValueError("fixture exceeds the C driver's script slot")
    return bytes(data)


def first_difference(rust, c):
    for index, (actual, expected) in enumerate(zip(rust, c)):
        try:
            HOST["compare"]([actual], [expected])
        except ValueError as error:
            field = str(error).split(":", 1)[0].removeprefix("event 0 ")
            return {"index":index, "field":field, "opcode":expected.get("opcode"),
                    "c":expected, "rust":actual}
    if len(rust) != len(c):
        index = min(len(rust), len(c))
        return {"index":index,"field":"event count","opcode":None,
                "c":c[index:index+1],"rust":rust[index:index+1]}
    return None


class Comparison:
    def __init__(self, build, binary):
        self.rom, self.symbols, self.digest = ORACLE["load_oracle"](build)
        self.origin = self.symbols["_rgb_program"]
        self.binary = binary.resolve()

    def run(self, case):
        program = encode(case, self.origin)
        fixture = dict(case, bytecode=program.hex())
        c = ORACLE["trace"](self.rom, self.symbols, program, case["initial_globals"], case["joy0_by_frame"])
        rust = HOST["replay"](self.binary, fixture, self.origin)
        return first_difference(rust, c), c


def minimize(comparison, case, first):
    ops = case["ops"][:]
    index = 0
    while index < len(ops):
        candidate = ops[:index] + ops[index + 1:]
        if valid(candidate):
            difference, _ = comparison.run(dict(case, ops=candidate))
            if difference and (difference["field"], difference["opcode"]) == (first["field"], first["opcode"]):
                ops = candidate
                index = 0
                continue
        index += 1
    return dict(case, ops=ops)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--first-seed", type=int, default=0)
    parser.add_argument("--count", type=int, default=32)
    parser.add_argument("--case", type=Path, help="replay one saved symbolic program")
    parser.add_argument("--result", type=Path, required=True)
    args = parser.parse_args()
    if args.count < 1:
        parser.error("--count must be positive")
    comparison = Comparison(args.build, args.binary)
    cases = [json.loads(args.case.read_text())] if args.case else (
        generate(seed) for seed in range(args.first_seed, args.first_seed + args.count))
    opcodes, results = Counter(), Counter()
    summaries = []
    report = {"rom_sha256":comparison.digest, "origin":comparison.origin, "cases":summaries}
    for case in cases:
        code = encode(case, comparison.origin)
        try:
            difference, trace = comparison.run(case)
        except (ValueError, OSError, KeyError, subprocess.TimeoutExpired) as error:
            report["execution_error"] = {"case":case, "bytecode":code.hex(), "reason":str(error)}
            args.result.write_text(json.dumps(report, indent=2) + "\n")
            raise SystemExit(f"Execution failure in {case['id']}; evidence in {args.result}") from error
        summaries.append({"seed":case["seed"], "bytecode_sha256":hashlib.sha256(code).hexdigest(),
                          "events":len(trace), "trace_sha256":hashlib.sha256(
                              json.dumps(trace, sort_keys=True, separators=(",", ":")).encode()).hexdigest()})
        for event in trace:
            if event["kind"] == "instruction":
                opcodes[f"{event['opcode']:02x}"] += 1
            else:
                results[event["result"]] += 1
        if difference:
            minimal = minimize(comparison, case, difference)
            final, _ = comparison.run(minimal)
            if not final or (final["field"], final["opcode"]) != (difference["field"], difference["opcode"]):
                raise ValueError("minimized case failed to reproduce the original difference")
            report["failure"] = {"case":case,"bytecode":code.hex(),"difference":difference,
                                 "minimal_case":minimal,"minimal_bytecode":encode(minimal, comparison.origin).hex(),
                                 "minimal_difference":final}
            break
    report.update(opcodes=dict(sorted(opcodes.items())), scheduler_results=dict(sorted(results.items())))
    args.result.write_text(json.dumps(report, indent=2) + "\n")
    if "failure" in report:
        raise SystemExit(f"Mismatch in {case['id']}; evidence in {args.result}")
    print(f"{len(summaries)} programs matched across {sum(opcodes.values())} instructions")


if __name__ == "__main__":
    main()
