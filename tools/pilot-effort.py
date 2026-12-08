"""Reconcile one measured token subtotal and wall interval per pilot ID."""
import json
import re
import sys
from datetime import datetime
from pathlib import Path

def utc(value):
    return datetime.fromisoformat(value.replace("Z", "+00:00"))


dest = Path(sys.argv[1])
ids = re.findall(r"^\| ([A-Z][0-9]{2}) \|", Path("PILOT.md").read_text(), re.M)
records, windows, elapsed = [], [], []
for task in ids:
    directory = Path("docs/journal")/task
    path = directory/"token-usage.json"
    row = dict(id=task, measured_tokens=None, elapsed_seconds=None,
               status="deferred" if task.startswith("D") else "open")
    if path.is_file():
        usage = json.loads(path.read_text())
        runs = [json.loads(p.read_text()) for p in directory.glob("*.json") if p != path]
        run, = [r for r in runs if isinstance(r,dict) and r.get("task_id")==task and r.get("elapsed_seconds") is not None]
        duration = (utc(run["ended_at_utc"])-utc(run["started_at_utc"])).total_seconds()
        if duration != run["elapsed_seconds"] or usage["measured_total_tokens"] != sum(r["total_tokens"] for r in usage["runs"]):
            raise ValueError("inconsistent effort record "+task)
        if usage["task_id"] != task or usage["status"] != "partial":
            raise ValueError("unexpected usage scope "+task)
        windows.append((usage["window_start_utc"],usage["window_end_utc"]))
        elapsed.append((run["started_at_utc"],run["ended_at_utc"]))
        row.update(status="partial",measured_tokens=usage["measured_total_tokens"],elapsed_seconds=int(duration),
                   result_commit=run["result_commit"],started_at_utc=run["started_at_utc"],ended_at_utc=run["ended_at_utc"],
                   usage_source=str(path),breakdown=usage["runs"])
    records.append(row)
for previous, current in zip(sorted(windows), sorted(windows)[1:]):
    if previous[1]>=current[0]:
        raise ValueError("overlapping token windows require reconciliation")
merged = []
for start,end in sorted(elapsed):
    if merged and start<=merged[-1][1]:
        merged[-1][1]=max(merged[-1][1],end)
    else:
        merged.append([start,end])
wall = sum((utc(b)-utc(a)).total_seconds() for a,b in merged)
total = sum(r["measured_tokens"] or 0 for r in records)
(dest/"effort.json").write_text(json.dumps(dict(ids=records,partial_measured_tokens=total,
    summed_elapsed_seconds=sum(r["elapsed_seconds"] or 0 for r in records),union_elapsed_seconds=int(wall)),indent=2)+"\n")
lines = ["# Recorded pilot effort", "",
    "Token subtotals include measured input and output from each task window, including cached input once. They exclude unmeasured work. Elapsed time includes waiting. Active time is unavailable.", "",
    "| Task | Elapsed | Measured tokens |", "|---|---:|---:|"]
for r in records:
    if r["measured_tokens"] is None:
        lines.append(f"| {r['id']} | {r['status']} | — |")
    else:
        minutes, seconds = divmod(r["elapsed_seconds"],60)
        lines.append(f"| [{r['id']}](../{r['id']}/PROGRESS.md) | {minutes}m {seconds}s | {r['measured_tokens']:,} partial |")
lines+=["",f"Measured subtotal across nonoverlapping token windows: **{total:,} tokens (partial)**. [Task windows and run breakdowns](effort.json)"]
(dest/"EFFORT.md").write_text("\n".join(lines)+"\n")
