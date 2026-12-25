"""Authorize a source release of the current, CI-tested main merge only."""
# SPDX-License-Identifier: MIT
import json
import os
from pathlib import Path
import re
import subprocess

from owner_merge import CHECKS, REPO, api, timestamp


def job_passed(get, run, name):
    result = get(f"actions/runs/{run['id']}/jobs?filter=latest&per_page=100")
    jobs = result["jobs"]
    matches = [j for j in jobs if j["name"] == name]
    return (result["total_count"] == len(jobs) and len(matches) == 1
            and matches[0]["status"] == "completed" and matches[0]["conclusion"] == "success")


def merged_checks_passed(repo, main, pr, get):
    """GitHub can drop run.pull_requests after merge. Never relax the open-PR policy."""
    head = pr["head"]["sha"]
    result = get(f"actions/runs?event=pull_request&head_sha={head}&per_page=100")
    runs = result["workflow_runs"]
    if result["total_count"] != len(runs):
        return False
    missing_links = False
    for path, job in CHECKS.items():
        candidates = [r for r in runs if r["event"] == "pull_request" and r["path"] == path]
        if not candidates:
            return False
        run = max(candidates, key=lambda r: (r["created_at"], r["id"]))
        if (run["head_sha"] != head or run["head_branch"] != pr["head"]["ref"]
                or run["head_repository"]["id"] != repo["id"] or run["actor"]["id"] != repo["owner"]["id"]
                or run["status"] != "completed" or run["conclusion"] != "success"
                or not (timestamp(pr["created_at"]) <= timestamp(run["created_at"])
                        <= timestamp(run["updated_at"]) <= timestamp(pr["merged_at"]))
                or not job_passed(get, run, job)):
            return False
        if run["pull_requests"]:
            if not any(link["number"] == pr["number"] and link["head"]["sha"] == head
                       and link["base"]["ref"] == "main" and link["base"]["sha"] == pr["base"]["sha"]
                       for link in run["pull_requests"]):
                return False
        else:
            missing_links = True
    if missing_links:
        # An unlinked run must be unambiguous and the tested branch must
        # contain the complete released tree. Do not infer a link from a title.
        associated = get(f"commits/{head}/pulls")
        if (len(associated) != 1 or associated[0]["number"] != pr["number"]
                or associated[0]["merge_commit_sha"] != main["sha"]
                or get(f"commits/{head}")["commit"]["tree"]["sha"] != main["commit"]["tree"]["sha"]):
            return False
    return True


def verify(repo, revision, tag, get=api):
    if repo["full_name"] != REPO or not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag):
        raise ValueError("Expected the RGB repository and vMAJOR.MINOR.PATCH")
    main = get("commits/main")
    if main["sha"] != revision or len(main["parents"]) != 2:
        raise ValueError("Select the current main merge")
    base, head = [item["sha"] for item in main["parents"]]
    matches = [pr for pr in get(f"commits/{revision}/pulls")
               if pr["merge_commit_sha"] == revision and pr["base"]["ref"] == "main"
               and pr["base"]["sha"] == base and pr["head"]["sha"] == head
               and (pr["head"]["repo"] or {}).get("id") == repo["id"] and pr["merged_at"]]
    if len(matches) != 1 or not merged_checks_passed(repo, main, matches[0], get):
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
    if not job_passed(get, latest, "reference"):
        raise ValueError("The post-merge Foundation reference job must pass")
    return base, head


if __name__ == "__main__":
    repository = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_bytes())["repository"]
    revision = os.environ["GITHUB_SHA"]
    parents = verify(repository, revision, os.environ["TAG"])
    tree = subprocess.check_output(["git", "merge-tree", "--write-tree", *parents], text=True).strip()
    if tree != subprocess.check_output(["git", "rev-parse", revision + "^{tree}"], text=True).strip():
        raise ValueError("Merge tree differs from tested parents")
