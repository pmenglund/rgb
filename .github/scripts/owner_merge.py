"""Merge new owner PRs from trusted default-branch code, using GitHub metadata only."""

from datetime import datetime
import json
import os
from pathlib import Path
import subprocess
import sys
import time
from urllib.parse import urlencode

REPO = "pmenglund/rgb"
ACTIVITY = ".github/workflows/pr-activity.yml"
CHECKS = {
    ".github/workflows/foundation.yml": ("reference",),
    ".github/workflows/rgb-pocket.yml": ("scripted",),
    ".github/workflows/native.yml": ("linux", "install-linux", "install-macos"),
}


def api(path, method="GET", **body):
    command = ["gh", "api", f"repos/{REPO}/{path}", "--method", method]
    if body:
        command += ["--input", "-"]
    response = subprocess.check_output(command, input=json.dumps(body) if body else None, text=True)
    return json.loads(response) if response.strip() else None


def candidate(event):
    run = event.get("workflow_run") or {}
    links = run.get("pull_requests") or []
    repo = event["repository"]
    if (run.get("event") == "pull_request" and run["conclusion"] == "success"
            and (run["path"] in CHECKS or run["path"] == ACTIVITY)
            and (run["head_repository"] or {}).get("id") == repo["id"]
            and run["actor"]["id"] == repo["owner"]["id"]
            and len(links) == 1 and run["head_sha"] == links[0]["head"]["sha"]):
        return links[0]
    return None


def request_review(event, request=api):
    """Review-only token. Resolve fork PRs even when workflow_run has no PR links."""
    repo = event["repository"]
    run = event.get("workflow_run") or {}
    head = run.get("head_repository") or {}
    if (repo["full_name"] != REPO or repo["default_branch"] != "main"
            or run.get("event") != "pull_request" or run["path"] != ACTIVITY
            or run["conclusion"] != "success" or not head or not run["head_branch"]):
        return "No review requested."
    # Branch names are untrusted data. Never interpolate them into shell commands.
    owner = head["full_name"].split("/", 1)[0]
    query = urlencode(dict(state="open", base="main", head=f"{owner}:{run['head_branch']}"))
    matches = [pr for pr in request(f"pulls?{query}")
               if pr["state"] == "open" and pr["base"]["ref"] == "main"
               and (pr["head"]["repo"] or {}).get("id") == head["id"]
               and pr["head"]["ref"] == run["head_branch"] and pr["head"]["sha"] == run["head_sha"]]
    if len(matches) != 1:
        return "No unique current PR for this run."
    pr = matches[0]
    if (pr["draft"] or pr["user"]["id"] == repo["owner"]["id"]
            or any(r["id"] == repo["owner"]["id"] for r in pr["requested_reviewers"])):
        return "No review requested."
    request(f"pulls/{pr['number']}/requested_reviewers", "POST", reviewers=[repo["owner"]["login"]])
    return "Requested owner review."


def eligible(pr, repo, sha):
    return (pr["state"] == "open" and pr["draft"] is False and pr["base"]["ref"] == "main"
            and pr["user"]["id"] == repo["owner"]["id"]
            and (pr["head"]["repo"] or {}).get("id") == repo["id"]
            and pr["head"]["sha"] == sha and not pr["requested_reviewers"]
            and not pr["requested_teams"])


def jobs_passed(get, run, required):
    result = get(f"actions/runs/{run['id']}/jobs?filter=latest&per_page=100")
    jobs = result["jobs"]
    if result["total_count"] != len(jobs):
        return False
    for name in required:
        matches = [job for job in jobs if job["name"] == name]
        if (len(matches) != 1 or matches[0]["status"] != "completed"
                or matches[0]["conclusion"] != "success"):
            return False
    return True


def checks_passed(pr, repo, get):
    sha = pr["head"]["sha"]
    results = get(f"actions/runs?event=pull_request&head_sha={sha}&per_page=100")
    if results["total_count"] != len(results["workflow_runs"]):
        return False
    for path, required in CHECKS.items():
        # A rerun or newer failed attempt must supersede any earlier success.
        # Check the association after selecting the latest attempt. An
        # unlinked rerun must not silently fall back to an older green run.
        matches = [run for run in results["workflow_runs"]
                   if run["path"] == path and run["event"] == "pull_request"]
        if not matches:
            return False
        run = max(matches, key=lambda r: (r["created_at"], r["id"]))
        if (run["status"] != "completed" or run["conclusion"] != "success"
                or run["actor"]["id"] != repo["owner"]["id"]
                or run["head_repository"]["id"] != repo["id"] or run["head_sha"] != sha
                or not any(link["number"] == pr["number"] and link["head"]["sha"] == sha
                           and link["base"]["ref"] == "main" and link["base"]["sha"] == pr["base"]["sha"]
                           for link in run["pull_requests"])):
            return False
        if not jobs_passed(get, run, required):
            return False
    return True


def timestamp(value):
    return datetime.fromisoformat(value.replace("Z", "+00:00"))


def process(event, request=api):
    repo = event["repository"]
    link = candidate(event)
    if repo["full_name"] != REPO or repo["default_branch"] != "main" or not link:
        return "No eligible PR in this event."
    number, sha = link["number"], link["head"]["sha"]
    path = f"pulls/{number}"
    pr = request(path)
    if not eligible(pr, repo, sha):
        return "Not a ready, clean owner PR at this revision."
    # The workflows API can use an offset while the PR API reports UTC.
    started = request("actions/workflows/pr-policy.yml")["created_at"]
    if timestamp(pr["created_at"]) <= timestamp(started):
        return "PR predates this policy. Leave it for manual merge."
    if not checks_passed(pr, repo, request):
        return "Waiting for all three PR workflows on this head and base."
    # The PR status may lag the last successful workflow by a few seconds.
    for delay in (0, 2, 4, 8):
        if delay:
            time.sleep(delay)
        fresh = request(path)
        if not eligible(fresh, repo, sha) or fresh["base"]["sha"] != pr["base"]["sha"]:
            return "PR or base changed while checking."
        if fresh["mergeable_state"] == "clean":
            break
        if fresh["mergeable_state"] not in ("unknown", "unstable"):
            return "GitHub does not report a clean merge."
    else:
        return "Mergeability remained uncertain."
    # GitHub checks the head SHA atomically when accepting the merge.
    result = request(f"{path}/merge", "PUT", sha=sha, merge_method="merge")
    if not result["merged"]:
        raise RuntimeError("GitHub declined the merge")
    # A push made by GITHUB_TOKEN does not itself start the normal main checks.
    try:
        request("dispatches", "POST", event_type="rgb-owner-merged",
                client_payload={"number": number, "merge_sha": result["sha"]})
    except (OSError, subprocess.CalledProcessError) as error:
        # A lost response can mean the dispatch already ran. Never retry a paid check blindly.
        raise RuntimeError(f"Merged PR #{number} at {result['sha']}. Dispatch unconfirmed. "
                           "Check Actions before recovery in .github/PULL_REQUESTS.md.") from error
    return f"Merged PR #{number} at {result['sha']} and requested post-merge checks."


if __name__ == "__main__":
    event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())
    if sys.argv[1:] == ["--request-review"]:
        print(request_review(event))
    elif len(sys.argv) == 1:
        print(process(event))
    else:
        raise SystemExit("Unexpected policy arguments")
