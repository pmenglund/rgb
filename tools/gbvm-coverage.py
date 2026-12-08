"""List opcode IDs observed in passing C comparisons on each Rust platform."""
import argparse
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
JOURNAL = ROOT / "docs/journal"


def load(path):
    return json.loads(path.read_text())


def coverage(core, native):
    inventory = [json.loads(line) for line in (ROOT / "compatibility/opcodes.jsonl").read_text().splitlines()]
    defined = {record["opcode"] for record in inventory}
    host = {int(opcode, 16) for opcode in load(JOURNAL / "Q01/seeded-results.json")["opcodes"]}
    for case in load(core)["cases"]:
        host.update(case["executed"])
    target = {
        event["opcode"]
        for case in load(JOURNAL / "V02/target-traces.json")["cases"]
        for event in case["target_events"]
        if event["kind"] == "instruction"
    }
    report = load(native)
    target.update(report["executed"])
    for case in report["core_cases"]:
        target.update(case["executed"])
    if (host | target) - defined:
        raise ValueError("trace contains opcode outside the pinned inventory")

    def ids(opcodes):
        return [record["id"] for record in inventory if record["opcode"] in opcodes]

    return {
        "defined": len(defined),
        "host_parity": ids(host),
        "emulator_parity": ids(target),
        "remaining": ids(defined - host - target),
        "evidence": {
            "host": ["../Q01/seeded-results.json", "core.json"],
            "emulator": ["../V02/target-traces.json", "native.json"],
        },
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--core", type=Path, default=JOURNAL / "V03/core.json")
    parser.add_argument("--native", type=Path, default=JOURNAL / "V03/native.json")
    args = parser.parse_args()
    print(json.dumps(coverage(args.core, args.native), indent=2))
