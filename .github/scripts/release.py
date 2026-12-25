"""Authorize a source release of the current, CI-tested main merge only."""
# SPDX-License-Identifier: MIT
import json
import os
from pathlib import Path
import re
import subprocess

from owner_merge import REPO, api, checks_passed


def verify(repo, revision, tag, get=api):
    if repo["full_name"] != REPO or not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag):
        raise ValueError("Expected the RGB repository and vMAJOR.MINOR.PATCH")
    main = get("commits/main")
    if main["sha"] != revision or len(main["parents"]) != 2:
        raise ValueError("Select the current main merge")
    base, head = [item["sha"] for item in main["parents"]]
    matches = [pr for pr in get(f"commits/{revision}/pulls")
               if pr["merge_commit_sha"] == revision and pr["base"]["ref"] == "main"
               and pr["head"]["sha"] == head and pr["merged_at"]]
    if len(matches) != 1 or not checks_passed(
            {"number": matches[0]["number"], "head": {"sha": head}, "base": {"sha": base}}, repo, get):
        raise ValueError("The merged PR needs successful Foundation and RGB Pocket checks")
    runs = get(f"actions/workflows/foundation.yml/runs?head_sha={revision}&per_page=100")
    if runs["total_count"] != len(runs["workflow_runs"]):
        raise ValueError("Incomplete post-merge history")
    latest = max((run for run in runs["workflow_runs"]
                  if run["head_sha"] == revision and run["head_branch"] == "main"
                  and run["event"] in ("push", "repository_dispatch")),
                 key=lambda run: (run["created_at"], run["id"]), default=None)
    if not latest or latest["conclusion"] != "success" or latest["status"] != "completed":
        raise ValueError("Wait for the current Foundation run on main")
    result = get(f"actions/runs/{latest['id']}/jobs?filter=latest&per_page=100")
    jobs = result["jobs"]
    reference = [j for j in jobs if j["name"] == "reference"]
    if (result["total_count"] != len(jobs) or len(reference) != 1
            or reference[0]["status"] != "completed" or reference[0]["conclusion"] != "success"):
        raise ValueError("The post-merge Foundation reference job must pass")
    return base, head


if __name__ == "__main__":
    repository = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_bytes())["repository"]
    revision = os.environ["GITHUB_SHA"]
    parents = verify(repository, revision, os.environ["TAG"])
    tree = subprocess.check_output(["git", "merge-tree", "--write-tree", *parents], text=True).strip()
    if tree != subprocess.check_output(["git", "rev-parse", revision + "^{tree}"], text=True).strip():
        raise ValueError("Merge tree differs from tested parents")
