"""List opcode IDs observed in passing C comparisons on each Rust platform."""
import argparse
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
JOURNAL = ROOT / "docs/journal"


def load(path):
    return json.loads(path.read_text())


def coverage(core, native, require_complete=False):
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

    if require_complete:
        native_names = {"OP_VM_ASM", "OP_VM_INVOKE", "OP_VM_CALL_NATIVE"}
        native_only = {record["opcode"] for record in inventory if record["name"] in native_names}
        if target != defined or host != defined - native_only:
            raise ValueError(
                f"incomplete C comparisons: target missing {ids(defined - target)}, "
                f"host missing {ids(defined - host)}"
            )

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
    parser.add_argument("--require-complete", action="store_true")
    args = parser.parse_args()
    print(json.dumps(coverage(args.core, args.native, args.require_complete), indent=2))
