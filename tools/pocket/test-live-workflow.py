"""Check the actual live gates, merge selection and failure scripts offline."""
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import textwrap

workflow = Path(".github/workflows/rgb-pocket-live.yml").read_text()
# Both jobs must be skipped while paid execution is paused. The first job
# receives only read access to GitHub metadata, never the live environment.
gate = ("github.repository == 'pmenglund/rgb' && github.event.repository.private && "
        "github.ref == 'refs/heads/main' && vars.RGB_POCKET_LIVE_ENABLED == 'true'")
triggers, jobs = workflow.split("jobs:\n", 1)
revision, live = jobs.split("  live:\n", 1)
if (" ".join(triggers.split("on:\n", 1)[1].split()) !=
        "push: branches: [main] repository_dispatch: types: [rgb-owner-merged] permissions: contents: read"):
    raise ValueError("unexpected live workflow trigger or token permission")
if (" ".join(revision.split("    runs-on:", 1)[0].split()) !=
        "revision: if: >- " + gate + " && (github.event_name == 'push' || "
        "(github.event_name == 'repository_dispatch' && "
        "(github.actor == 'github-actions[bot]' || github.actor == github.repository_owner)))"
        or any(word in revision for word in ("environment:", "secrets.", "checkout@", ": write"))):
    raise ValueError("untrusted dispatch or privileged revision selection")
if (" ".join(live.split("    environment: rgb-pocket-live\n", 1)[0].split()) !=
        "needs: revision if: >- " + gate + " && needs.revision.result == 'success' && needs.revision.outputs.sha != ''"):
    raise ValueError("live job requires opt-in on private main and a verified revision")
if ("sha: ${{ steps.select.outputs.sha }}" not in revision
        or "RGB_POCKET_REVISION: ${{ needs.revision.outputs.sha }}" not in live
        or "ref: ${{ env.RGB_POCKET_REVISION }}" not in live
        or "name: pocket-live-${{ env.RGB_POCKET_REVISION }}-${{ github.run_attempt }}" not in live
        or "github.sha" in live or workflow.count("retention-days: 90") != 2):
    raise ValueError("the checkout, build and artifact must identify the verified merge")

# Only the verified checkout may run preparation with a read token. The helper
# drops it before calling ci.sh. Later steps start with a fresh environment.
toolchain = live.split("        id: toolchain\n", 1)[1].split("      - name:", 1)[0]
if (toolchain != """        env:
          GH_TOKEN: ${{ github.token }}
        run: |
          test "$(git rev-parse HEAD)" = "$RGB_POCKET_REVISION"
          sh tools/pocket/prepare-pr.sh "$RUNNER_TEMP/pocket"
""" or live.count("github.token") != 1 or live.count("GH_TOKEN") != 1
        or "persist-credentials: false" not in live or "permissions:" in live
        or "ci.sh prepare" in live or live.count("secrets.") != 2
        or "AVAILABLE: ${{ secrets.OPENAI_API_KEY != '' }}" not in live
        or "POCKET_KEY: ${{ secrets.OPENAI_API_KEY }}" not in live.split("        id: investigation\n", 1)[1]):
    raise ValueError("only verified compiler preparation may use the live job's read token")

pending, upload = revision.split("      - name: Retain revision failure in private storage\n")
if ("if: failure()\n        id: pending\n" not in pending
        or "if: failure() && steps.pending.outcome == 'success'\n" not in upload
        or "uses: actions/upload-artifact@" not in upload
        or "name: pocket-live-pending-${{ github.run_id }}-${{ github.run_attempt }}\n" not in upload
        or "path: ${{ runner.temp }}/manifest.json\n" not in upload
        or "if-no-files-found: error\n" not in upload or "retention-days: 90\n" not in upload):
    raise ValueError("revision failure must retain only the pending manifest for 90 days")

select, failure = [textwrap.dedent(block.split("      - name: ", 1)[0])
                   for block in revision.split("        run: |\n")[1:]]
merge, tip = "a"*40, "b"*40
repo = "pmenglund/rgb"
pr = dict(merged=True, merged_by={"login": "github-actions[bot]"}, merge_commit_sha=merge,
          base={"ref": "main", "repo": {"full_name": repo, "owner": {"id": 10}}},
          head={"repo": {"full_name": repo}}, user={"id": 10})
comparison = dict(status="ahead", merge_base_commit={"sha": merge})
payload = dict(number=11, merge_sha=merge)


def resolve(expected, *, event="repository_dispatch", sha=tip, client=payload, metadata=pr, ancestry=comparison):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "event").write_text(json.dumps({"client_payload": client}))
        (root / "pr").write_text(json.dumps(metadata))
        (root / "ancestry").write_text(json.dumps(ancestry))
        out = root / "output"
        env = dict(PATH=os.environ["PATH"], GITHUB_EVENT_NAME=event, GITHUB_EVENT_PATH=str(root / "event"),
                   GITHUB_OUTPUT=str(out), GITHUB_REPOSITORY=repo, GITHUB_SHA=sha, RUNNER_TEMP=tmp)
        # A function keeps the test independent of gh and executable temporary files.
        stub = """gh() {
            echo "$*" >> calls
            case "$*" in
                "api repos/pmenglund/rgb/pulls/11") cat pr ;;
                "api repos/pmenglund/rgb/compare/$MERGE...$GITHUB_SHA") cat ancestry ;;
                *) return 1 ;;
            esac
        }
        """
        result = subprocess.run(["bash", "-e", "-c", stub + select], cwd=tmp, env=dict(env, MERGE=merge),
                                capture_output=True, text=True)
        if expected:
            if result.returncode or out.read_text() != f"sha={expected}\n":
                raise ValueError("lost exact post-merge revision: " + result.stderr)
            if (root / "calls").exists() != (event != "push"):
                raise ValueError("unexpected revision metadata lookup")
        elif not result.returncode or out.exists():
            raise ValueError("selected an unverified revision")
        else:
            subprocess.run(["bash", "-e", "-c", failure], env=env, cwd=tmp, check=True)
            if json.loads((root / "manifest.json").read_bytes()) != dict(
                    revision=None, event_revision=sha, result="pending", retention_days=90,
                    stages={"revision": "failure"}):
                raise ValueError("failure leaked the unverified revision or lost pending status")


resolve(tip, event="push", client={})
resolve(merge, sha=merge)
resolve(merge)
# Parse the documented recovery payload as data. Never run commands from the guide.
guide = Path(".github/PULL_REQUESTS.md").read_text()
example = guide.split("<!-- pocket-merge-recovery -->\n```json\n", 1)[1].split("\n```", 1)[0]
recovery = json.loads(example)
if recovery != dict(event_type="rgb-owner-merged", client_payload=payload):
    raise ValueError("recovery must send the original PR and merge revision")
resolve(merge, client=recovery["client_payload"])
for invalid in ({}, dict(payload, number="11"), dict(payload, number=True), dict(payload, number=-2),
                dict(payload, number=0.5), dict(payload, merge_sha="refs/pull/11/head"),
                dict(payload, merge_sha=merge + "\n"), dict(payload, merge_sha=merge + "\nrevision=wrong"),
                dict(payload, merge_sha=tip)):
    resolve(None, client=invalid)
for changes in (dict(merged=False), dict(merged_by={"login": "someone"}), dict(user={"id": 2}),
                dict(head={"repo": {"full_name": "other/rgb"}}), dict(base=dict(pr["base"], ref="dev")),
                dict(base=dict(ref="main", repo=dict(full_name="other/rgb", owner={"id": 10}))),
                dict(merge_commit_sha=tip), dict(merged_by=None),
                dict(user={}, base=dict(ref="main", repo=dict(full_name=repo)))):
    resolve(None, metadata=dict(pr, **changes))
resolve(None, ancestry=dict(comparison, status="diverged"))
resolve(None, ancestry=dict(comparison, merge_base_commit={"sha": tip}))
print("Verified private opt-in, push, policy merge, later main and invalid revision handling.")

steps, evidence = live.split("        id: evidence\n")
step = evidence.split("      - name: Retain selected")[0]
stages = "credential checkout toolchain prepare offline investigation".split()
bindings = re.findall(r"^          (\w+): \$\{\{ steps\.(\w+)\.outcome \}\}$", step, re.M)
if (re.findall(r"^      (?:- |  )id: (\w+)$", steps, re.M) != stages
        or bindings != [(stage.upper(), stage) for stage in stages]):
    raise ValueError("unexpected live step order or failure evidence bindings")
script = textwrap.dedent(step.split("        run: |\n")[1])
for failed in [*stages, None]:
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        dest = root / "pocket/run/selected"
        output = root / "output"
        env = dict(PATH=os.environ["PATH"], RGB_POCKET_REVISION="a"*40, RUNNER_TEMP=tmp,
                   GITHUB_OUTPUT=str(output))
        skipped = False
        for stage in stages:
            env[stage.upper()] = "failure" if stage == failed else "skipped" if skipped else "success"
            skipped |= stage == failed
        if not failed:
            dest.mkdir(parents=True)
            (dest / "manifest.json").write_text("{}")
        subprocess.run(["bash", "-e", "-c", script], env=env, check=True)
        selected = Path(output.read_text().strip().removeprefix("directory="))
        manifest = json.loads((selected / "manifest.json").read_bytes())
        if failed:
            if manifest != dict(revision="a"*40, result="pending", retention_days=90,
                                stages={stage: env[stage.upper()] for stage in stages}):
                raise ValueError("lost failure stage or retention")
        elif selected != dest or manifest != {}:
            raise ValueError("replaced the recording")
print("Verified compiler token scope, six live failure stages and recording selection.")
