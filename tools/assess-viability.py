"""Apply the owner's B01 limits to the measured pilot cartridges."""
import argparse
import json
from pathlib import Path


def assess(demo, intrinsic):
    game = demo.get("rust", {})
    memory = game.get("memory", {})
    workloads = intrinsic.get("workloads", {})
    gates = {}

    def gate(name, observed, operation, limit, evidence):
        status = "pending"
        if observed is not None:
            passed = {"max": observed <= limit, "min": observed >= limit,
                      "equal": observed == limit}[operation]
            status = "pass" if passed else "fail"
        gates[name] = dict(observed=observed, comparison=operation, threshold=limit,
                           status=status, evidence=evidence)

    frames = game.get("frames", [])
    references = demo["c_builds"].values() if "c_builds" in demo else [demo.get("c", {})]
    complete = bool(references) and len(frames) == 66 and all(
        len(build.get("frames", [])) == 66 for build in references)
    gate("matched_replay_frames", 66 if complete else None, "equal", 66, "../P01/comparison.json")
    for name in ("stop", "copy_eight_words", "input_across_wait", "stack_32_words"):
        ticks = workloads.get(name, {}).get("frame_cycles", {}).get("rust", [])
        required = 2 if name == "input_across_wait" else 1
        gate(name, max(ticks) if len(ticks) == required else None, "max", 56179, "intrinsic.json")
    upper = [row["upper"] for row in frames if "upper" in row]
    gate("demo_active_t_cycles_upper", max(upper) if complete and len(upper)==66 else None,
         "max", 56179, "demo.json")
    gate("cartridge_bytes", memory.get("cartridge_bytes"), "equal", 131072, "demo.json")
    banks = memory.get("free_banks")
    gate("empty_16k_banks", None if banks is None else len(banks), "min", 2, "demo.json")
    for name, field, limit in [("fixed_rom_bytes_free","fixed_free_bytes",512),
                                ("initial_stack_gap_bytes","initial_gap",512),
                                ("live_stack_clearance_bytes","live_clearance",256)]:
        gate(name, memory.get(field), "min", limit, "demo.json")
    statuses = {g["status"] for g in gates.values()}
    verdict = "fail" if "fail" in statuses else "pending" if "pending" in statuses else "pass"
    return dict(local_performance=verdict, gates=gates,
                missed_gameplay_frames=[i for i,f in enumerate(frames) if f.get("upper",0)>56179],
                chromatic_runtime="pending", unattended_hardware="pending", cloud="pending", hosted_ci="pending")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    for key in ("demo", "intrinsic", "output"):
        p.add_argument(key, type=Path)
    p.add_argument("--show-cycles", action="store_true",
                   help="print peak frame T-cycles for each C and Rust workload")
    args = p.parse_args()
    demo = json.loads(args.demo.read_text())
    intrinsic = json.loads(args.intrinsic.read_text())
    result = assess(demo, intrinsic)
    args.output.write_text(json.dumps(result, indent=2) + "\n")
    if args.show_cycles:
        print(f"{'Peak T-cycles per frame':<26} {'C':>9} {'Rust':>9}")
        for name, workload in intrinsic["workloads"].items():
            cycles = workload["frame_cycles"]
            print(f"{name:<26} {max(cycles['c']):>9,} {max(cycles['rust']):>9,}")
        c_builds = demo["c_builds"].values() if "c_builds" in demo else [demo["c"]]
        c_peak = max(frame["active"] for build in c_builds for frame in build["frames"])
        rust_peak = max(frame["active"] for frame in demo["rust"]["frames"])
        print(f"{'Lantern Room (active)':<26} {c_peak:>9,} {rust_peak:>9,}")
    print("Local Rust performance verdict:", result["local_performance"].upper())
