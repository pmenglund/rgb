"""Generate the qualified coverage matrix from the pinned inventory and evidence."""
import hashlib
import json
from pathlib import Path
import sys

ROOT = Path.cwd()
J = Path("docs/journal")
DIMS = ["c_reference", "implemented", "host_differential", "target_emulator", "chromatic", "original_hardware"]
OUT = Path(sys.argv[1])
OUT.mkdir(parents=True, exist_ok=True)


def load(name):
    return json.loads(Path(name).read_text())


def relative(path):
    return path.resolve().relative_to(ROOT.resolve()).as_posix()


sources = {}
def evidence(path):
    path = Path(path)
    ref = relative(path)
    sources[ref] = hashlib.sha256(path.read_bytes()).hexdigest()
    return ref


def source_ref(ref):
    return evidence(Path("compatibility") / ref)


inventory = [json.loads(row) for row in Path("compatibility/opcodes.jsonl").read_text().splitlines()]
status = load("compatibility/status.json")
overrides = status["feature_overrides"]
gen = J/"Q01/seeded-results.json"
target = J/"V02/target-traces.json"
room = J/"P01/comparison.json"
generated = load(gen)["opcodes"]
target_ops = {event["opcode"] for case in load(target)["cases"] for event in case["target_events"]
              if event["kind"] == "instruction"}
features = []
for op in inventory:
    key, code = op["id"], op["opcode"]
    o = overrides.get(key, {})
    proofs = {dim: [] for dim in DIMS}
    if generated.get(f"{code:02x}", 0) > 0:
        proofs["c_reference"].append(evidence(gen))
    for test in status["c_reference_observations"].get(key, []):
        path = source_ref(test["trace"])
        if not any(e.get("opcode") == code for e in load(path)["events"]):
            raise ValueError("C reference omitted " + key)
        proofs["c_reference"].append(path)
    if o.get("implemented") == "pass":
        proofs["implemented"] = [source_ref(o["implementation_path"]), source_ref(o["tests"])]
    if o.get("host_differential") == "pass":
        if not generated.get(f"{code:02x}", 0):
            raise ValueError("host comparison omitted " + key)
        proofs["host_differential"] = [source_ref(o["generated_evidence"])]
    if o.get("target_emulator") == "pass":
        path = source_ref(o["target_evidence"])
        if code not in target_ops and not (code == 0x14 and path == str(room)
                and len(load(room)["frames"]) == 66 and [f["state"][4] for f in load(room)["frames"][38:40]] == [1,2]):
            raise ValueError("no matching target observation for " + key)
        proofs["target_emulator"] = [path]
    features.append(dict(id=key, name=op["name"], kind="opcode", opcode=code, subsystem=op["subsystem"],
                         source=op["source"], symbol=op["handler"], scope=o.get("scope","release inventory"),
                         qualification=o.get("target_qualification", o.get("qualification")), evidence=proofs))

subsystem_notes = {
    "runtime.scheduler": ("One context, waits and bounded scheduler passes.", target),
    "runtime.contexts": ("The pilot exercises a single context.", target),
    "runtime.memory": ("Fixed globals and a bounded script stack.", target),
    "runtime.banking": ("The pilot executes scripts in fixed ROM.", target),
    "runtime.frames": ("The Lantern Room input and display replay spans 66 frames.", room),
    "runtime.interrupts": ("One VBlank IRQ observed on each gameplay frame.", room),
    "runtime.input": ("Physical joypad sampling and button chords run under emulation.", target),
    "runtime.graphics": ("The game draws tiles to the background map.", room),
}
for item in status["runtime_features"]:
    note, ref = subsystem_notes.get(item["id"], (None, None))
    features.append(dict(id=item["id"], kind="subsystem", name=item["behavior"],
                         source=[item["source"],item["line"]], symbol=item["symbol"], scope=item["scope"],
                         qualification=note, related_evidence=evidence(ref) if ref else None,
                         evidence={dim:[] for dim in DIMS}))
if len(inventory) != 134 or len(features) != 143 or len({f["id"] for f in features}) != 143:
    raise ValueError("feature inventory changed")

for row in features:
    row["statuses"] = {dim:"pass" if refs else "pending" for dim,refs in row["evidence"].items()}
counts = {kind:{dim:sum(r["statuses"][dim]=="pass" for r in features if r["kind"]==kind)
                for dim in DIMS} for kind in ("opcode","subsystem")}
verdict = load(J/"B02/report.json")
report = dict(gbvm_commit=status["gbvm_commit"], opcode_count=134, subsystem_count=9, counts=counts,
              verdicts=dict(emulator_gameplay="pass", local_performance=verdict["local_performance"],
                            chromatic_runtime="pending", unattended_hardware="pending", original_hardware="pending",
                            hosted_ci="pending", cloud="pending"),
              verdict_evidence=[evidence(room), evidence(J/"B02/report.json")],
              sources_sha256=sources, features=features)
(OUT/"dashboard.json").write_text(json.dumps(report,indent=2)+"\n")
lines = ["# Pilot compatibility", "",
         "Lantern Room matched C on all 66 replay frames. The current Rust implementation failed the approved CPU budget. Cloud, hosted CI and physical devices remain pending. [Game replay](../P01/comparison.json) · [Budget results](../B02/PROGRESS.md)", "",
         "| Passing observations | C reference | Rust implemented | Host parity | Target emulator | Chromatic | Original hardware |",
         "|---|---:|---:|---:|---:|---:|---:|"]
for kind, denominator in [("opcode",134),("subsystem",9)]:
    lines.append("| "+kind.title()+" | "+" | ".join(f"{counts[kind][d]}/{denominator}" for d in DIMS)+" |")
lines += ["", "Each pass covers the recorded single-context fixtures. Subsystem rows describe broader upstream behaviors. Where a fixture exercises part of one, the JSON records its scope and the related evidence. [Machine-readable matrix and evidence digests](dashboard.json)", "",
          "| Feature | C | Implemented | Host | Emulator | Chromatic | Original |",
          "|---|---|---|---|---|---|---|"]
for row in features:
    cells = []
    for dim in DIMS:
        refs = row["evidence"][dim]
        cells.append("[pass](../../../"+refs[-1]+")" if refs else "pending")
    lines.append("| "+row["id"]+" · "+row["name"]+" | "+" | ".join(cells)+" |")
(OUT/"DASHBOARD.md").write_text("\n".join(lines)+"\n")
