"""Offline tests. All GitHub reads and writes use an in-memory fake."""

from copy import deepcopy
from pathlib import Path
import unittest
from unittest.mock import patch

from owner_merge import ACTIVITY, process, request_review


class Policy(unittest.TestCase):
    def setUp(self):
        self.pr = dict(number=11, state="open", draft=False, mergeable_state="clean",
                       user={"id": 2}, requested_reviewers=[], requested_teams=[],
                       created_at="2026-12-10T18:30:00Z",
                       head=dict(sha="abc", ref="topic", repo={"id": 1}), base=dict(ref="main", sha="base"))
        repo = dict(id=1, owner={"id": 2, "login": "pmenglund"}, full_name="pmenglund/rgb", default_branch="main")
        self.runs = [dict(id=i, event="pull_request", status="completed", conclusion="success",
                          actor={"id": 2}, head_sha="abc", head_repository={"id": 1},
                          created_at="2026-12-10T18:31:00Z", pull_requests=[deepcopy(self.pr)],
                          path=f".github/workflows/{name}.yml")
                     for i, name in enumerate(("foundation", "rgb-pocket", "native"), start=1)]
        self.event = dict(repository=repo, workflow_run=deepcopy(self.runs[-1]))
        self.run = self.event["workflow_run"]
        self.run.update(head_branch="topic", head_repository={"id": 1, "full_name": "pmenglund/rgb"})
        self.jobs = {1: dict(name="reference", conclusion="success"),
                     2: dict(name="scripted", conclusion="success"),
                     3: dict(name="linux", conclusion="success"),
                     4: dict(name="install-linux", conclusion="success"),
                     5: dict(name="install-macos", conclusion="success")}
        for job in self.jobs.values():
            job["status"] = "completed"
        self.writes = []
        self.fresh = None
        self.reads = 0

    def api(self, path, method="GET", **body):
        if method != "GET":
            self.writes.append((method, path, body))
            return dict(merged=True, sha="a" * 40)
        if path == "pulls/11":
            self.reads += 1
            return self.fresh if self.reads > 1 and self.fresh else self.pr
        if path == "actions/workflows/pr-policy.yml":
            return {"created_at": "2026-12-10T10:00:00.000-08:00"}
        if path == "actions/runs?event=pull_request&head_sha=abc&per_page=100":
            return dict(total_count=len(self.runs), workflow_runs=self.runs)
        if path.startswith("actions/runs/") and "/jobs?" in path:
            run = int(path.split("/")[2])
            jobs = [self.jobs[i] for i in ((3, 4, 5) if run == 3 else (run,))]
            return dict(total_count=len(jobs), jobs=jobs)
        self.fail(path)

    def test_release_requires_tested_merge_and_current_post_merge_success(self):
        from release import verify

        repo = self.event["repository"]
        main = dict(sha="new", parents=[dict(sha="base"), dict(sha="abc")])
        main["commit"] = {"tree": {"sha": "tested"}}
        head = {"commit": {"tree": {"sha": "tested"}}}
        pr = dict(self.pr, merge_commit_sha="new", merged_at="2026-12-10T18:40:00Z")
        associated = [pr]
        for run in self.runs:
            run["head_branch"] = "topic"
            run["updated_at"] = "2026-12-10T18:39:00Z"
        check = dict(id=6, created_at="today", status="completed", conclusion="success",
                     event="repository_dispatch", head_sha="new", head_branch="main")

        native = dict(check, id=7)
        native_jobs = deepcopy(self.api("actions/runs/3/jobs?filter=latest&per_page=100"))
        reference = dict(name="reference", status="completed", conclusion="success")
        result = dict(total_count=1, jobs=[reference])

        def get(path):
            if path == "actions/runs/6/jobs?filter=latest&per_page=100":
                return result
            if path == "actions/runs/7/jobs?filter=latest&per_page=100":
                return native_jobs
            if path == "actions/workflows/native.yml/runs?head_sha=new&per_page=100":
                return dict(total_count=1, workflow_runs=[native])
            if path == "commits/abc":
                return head
            if path == "commits/abc/pulls":
                return associated
            if path == "commits/main":
                return main
            if path == "commits/new/pulls":
                return [pr]
            if path == "actions/workflows/foundation.yml/runs?head_sha=new&per_page=100":
                return dict(total_count=1, workflow_runs=[check])
            return self.api(path)

        self.assertEqual(verify(repo, "new", "v1.0.0", get), ("base", "abc"))
        for revision, tag in [("old", "v1.0.0"), ("new", "-bad"), ("new", "v1.0.0/next")]:
            with self.assertRaises(ValueError):
                verify(repo, revision, tag, get)
        for obj, field, value in [(native, "head_sha", "old"), (native, "status", "in_progress"),
                                  (native_jobs["jobs"][2], "conclusion", "skipped"),
                                  (self.jobs[4], "conclusion", "failure"),
                                  (check, "conclusion", "failure"), (check, "status", "in_progress"),
                                  (self.jobs[2], "conclusion", "skipped"), (pr, "merged_at", None),
                                  (reference, "name", "renamed"), (reference, "conclusion", "skipped"),
                                  (result, "jobs", []), (result, "total_count", 2),
                                  (main["parents"][0], "sha", "untested")]:
            with patch.dict(obj, {field: value}), self.assertRaises(ValueError):
                verify(repo, "new", "v1.0.0", get)
        # Both workflow runs on merged PR #14 had empty pull_requests arrays.
        for run in self.runs:
            run["pull_requests"] = []
        self.assertEqual(verify(repo, "new", "v1.0.0", get), ("base", "abc"))
        for obj, field, value in [(head["commit"]["tree"], "sha", "different"),
                                  (self.runs[0], "head_branch", "other"),
                                  (self.runs[0], "head_repository", {"id": 88}),
                                  (self.runs[1], "created_at", "2026-12-10T18:29:00Z"),
                                  (self.runs[1], "updated_at", "2026-12-10T18:41:00Z"),
                                  (self.runs[1], "pull_requests", [dict(pr, number=99)]),
                                  (self.jobs[2], "conclusion", "failure")]:
            with patch.dict(obj, {field: value}), self.assertRaises(ValueError):
                verify(repo, "new", "v1.0.0", get)
        associated.append(dict(pr, number=99))
        with self.assertRaises(ValueError):
            verify(repo, "new", "v1.0.0", get)
        self.assertFalse(self.writes)

    def assert_held(self):
        result = process(self.event, self.api)
        self.assertEqual(self.writes, [], result)

    def test_owner_after_all_checks(self):
        process(self.event, self.api)
        self.assertEqual(self.writes, [
            ("PUT", "pulls/11/merge", {"sha": "abc", "merge_method": "merge"}),
            ("POST", "dispatches", {"event_type": "rgb-owner-merged",
                                    "client_payload": {"number": 11, "merge_sha": "a" * 40}})])

    def test_merge_succeeded_but_dispatch_unconfirmed(self):
        def dispatch_failed(path, method="GET", **body):
            result = self.api(path, method, **body)
            if path == "dispatches":
                raise OSError("lost response")
            return result

        with self.assertRaisesRegex(RuntimeError, "Merged PR #11 at " + "a" * 40 + r"\. Dispatch unconfirmed"):
            process(self.event, dispatch_failed)
        self.assertEqual([path for _, path, _ in self.writes], ["pulls/11/merge", "dispatches"])

    def test_ready_after_checks(self):
        self.run["path"] = ACTIVITY
        process(self.event, self.api)
        self.assertEqual(self.writes[0], ("PUT", "pulls/11/merge", {"sha": "abc", "merge_method": "merge"}))

    def test_signal_cannot_replace_a_check(self):
        self.run["path"] = ACTIVITY
        self.runs[-1]["path"] = ACTIVITY
        self.assert_held()

    def test_signal_requires_a_trusted_link_and_current_pr(self):
        self.run["path"] = ACTIVITY
        for field, value in (("path", ".github/workflows/impostor.yml"), ("event", "push"),
                             ("actor", {"id": 3}), ("head_repository", {"id": 4}),
                             ("head_repository", None), ("head_sha", "old"), ("conclusion", "skipped"),
                             ("pull_requests", []), ("pull_requests", [self.pr, self.pr])):
            with self.subTest(field=field), patch.dict(self.run, {field: value}):
                self.assert_held()
        self.assertEqual(self.reads, 0)
        self.pr["draft"] = True
        self.assert_held()
        self.pr.update(draft=False, requested_reviewers=[{"id": 3}])
        self.assert_held()
        self.pr.update(requested_reviewers=[], requested_teams=[{"id": 4}])
        self.assert_held()

    def test_no_direct_pull_request_event(self):
        self.event = dict(repository=self.event["repository"], pull_request=self.pr)
        self.assert_held()
        self.assertEqual(self.reads, 0)

    def test_review_a_fork_without_run_links(self):
        branch = "topic/one&base=other"
        self.run.update(path=ACTIVITY, head_repository={"id": 4, "full_name": "other/rgb"},
                        head_branch=branch, pull_requests=[], actor={"id": 3})
        self.pr.update(user={"id": 3}, head=dict(sha="abc", ref=branch, repo={"id": 4}))
        results = [self.pr]

        def review_api(path, method="GET", **body):
            if method == "GET":
                self.assertEqual(path, "pulls?state=open&base=main&head=other%3Atopic%2Fone%26base%3Dother")
                return results
            return self.api(path, method, **body)

        request_review(self.event, review_api)
        self.assertEqual(self.writes, [
            ("POST", "pulls/11/requested_reviewers", {"reviewers": ["pmenglund"]})])
        self.writes.clear()
        self.assert_held()
        for change in (dict(draft=True), dict(state="closed"), dict(base={"ref": "other"}),
                       dict(user={"id": 2}), dict(requested_reviewers=[{"id": 2}]),
                       dict(head=dict(self.pr["head"], sha="new")), dict(head=dict(self.pr["head"], repo=None)),
                       dict(head=dict(self.pr["head"], ref="other")), dict(head=dict(self.pr["head"], repo={"id": 5}))):
            with self.subTest(change=change), patch.dict(self.pr, change):
                request_review(self.event, review_api)
                self.assertEqual(self.writes, [])
        results.append(self.pr)
        request_review(self.event, review_api)
        self.assertEqual(self.writes, [])

    def test_review_only_for_activity(self):
        for change in (dict(), dict(path=ACTIVITY, event="push"), dict(path=ACTIVITY, conclusion="failure"),
                       dict(path=ACTIVITY, head_repository=None), dict(path=ACTIVITY, head_branch=None)):
            with self.subTest(change=change), patch.dict(self.run, change):
                request_review(self.event, self.api)
                self.assertEqual(self.writes, [])

    def test_activity_in_another_repository_or_branch(self):
        self.run["path"] = ACTIVITY
        for change in (dict(full_name="someone/rgb"), dict(default_branch="other")):
            with patch.dict(self.event["repository"], change):
                request_review(self.event, self.api)
                self.assert_held()
                self.assertEqual(self.reads, 0)

    @patch("owner_merge.time.sleep")
    def test_ineligible(self, sleep):
        for field, value in (("user", {"id": 3}), ("draft", True), ("state", "closed"),
                             ("head", dict(sha="abc", repo={"id": 9})),
                             ("head", dict(sha="abc", repo=None)),
                             ("head", dict(sha="new", repo={"id": 1})),
                             ("base", dict(ref="other", sha="base")),
                             ("requested_reviewers", [{"id": 3}]),
                             ("mergeable_state", "dirty"), ("mergeable_state", "unstable"),
                             ("created_at", "2026-12-10T17:35:12Z")):
            with self.subTest(field=field, value=value), patch.dict(self.pr, {field: value}):
                self.assert_held()

    def test_stale_or_incomplete_checks(self):
        for field, value in (("status", "in_progress"), ("conclusion", "failure"),
                             ("conclusion", "skipped"), ("event", "push"), ("head_sha", "old"),
                             ("actor", {"id": 3}), ("head_repository", {"id": 9}),
                             ("path", ".github/workflows/impostor.yml"), ("pull_requests", [])):
            with self.subTest(field=field, value=value), patch.dict(self.runs[1], {field: value}):
                self.assert_held()
        self.runs[1]["pull_requests"][0]["base"]["sha"] = "old-base"
        self.assert_held()
        self.runs.pop()
        self.assert_held()

    def test_skipped_or_replaced_job(self):
        for key, value in (("conclusion", "skipped"), ("name", "impostor")):
            with patch.dict(self.jobs[1], {key: value}):
                self.assert_held()

    def test_native_gates(self):
        for job in (3, 4, 5):
            for key, value in (("conclusion", "failure"), ("conclusion", "skipped"),
                               ("status", "in_progress"), ("name", "renamed")):
                with self.subTest(job=job, key=key), patch.dict(self.jobs[job], {key: value}):
                    self.assert_held()
        self.runs.pop()
        self.assert_held()

    def test_newer_failed_run_wins(self):
        self.runs.append(dict(self.runs[-1], id=8, conclusion="cancelled"))
        self.assert_held()

    def test_newer_unlinked_attempt_holds_merge(self):
        self.runs.append(dict(self.runs[-1], id=9, pull_requests=[], status="in_progress"))
        self.assert_held()

    def test_duplicate_or_incomplete_job_history_holds_merge(self):
        def incomplete(path, method="GET", **body):
            result = self.api(path, method, **body)
            if path.startswith("actions/runs/3/jobs?"):
                result["total_count"] += 1
                if duplicate:
                    result["jobs"].append(self.jobs[5])
            return result

        for duplicate in (True, False):
            process(self.event, incomplete)
            self.assertFalse(self.writes)

    def test_recheck_before_merge(self):
        for change in (dict(draft=True), dict(user={"id": 3}),
                       dict(head=dict(sha="new", repo={"id": 1})),
                       dict(base=dict(ref="main", sha="new"))):
            self.fresh = dict(self.pr, **change)
            self.reads = 0
            self.assert_held()

    @patch("owner_merge.time.sleep")
    def test_status_catches_up(self, sleep):
        self.fresh = dict(self.pr, mergeable_state="unknown")
        sleep.side_effect = lambda delay: self.fresh.update(mergeable_state="clean")
        process(self.event, self.api)
        self.assertEqual(self.writes[0][0], "PUT")

    def test_unrelated_workflow_event(self):
        self.event["workflow_run"]["pull_requests"] = []
        self.assert_held()
        self.assertEqual(self.reads, 0)


class Workflows(unittest.TestCase):
    def test_activity_and_policy_are_separate(self):
        workflows = Path(__file__).resolve().parents[1] / "workflows"
        signal = (workflows / Path(ACTIVITY).name).read_text()
        policy = (workflows / "pr-policy.yml").read_text()
        self.assertNotIn("pull_request_target", signal + policy)
        self.assertIn("  pull_request:\n    branches: [main]", signal)
        self.assertIn("types: [opened, reopened, ready_for_review, synchronize]", signal)
        self.assertIn("!github.event.pull_request.draft", signal)
        self.assertIn("permissions: {}", signal)
        self.assertEqual(signal.count("permissions:"), 1)
        for forbidden in ("uses:", "secrets.", "github.token", "write-all"):
            self.assertNotIn(forbidden, signal)
        self.assertIn("on:\n  workflow_run:\n    workflows: [Foundation, RGB Pocket, Native RGB, PR activity]", policy)
        self.assertIn("name: PR activity\n", signal)
        self.assertNotIn("  pull_request:", policy)
        self.assertIn(ACTIVITY, policy)
        review, merge = policy.split("  owner-merge:\n")
        for job in (review, merge):
            self.assertIn("ref: ${{ github.sha }}", job)
            self.assertIn("persist-credentials: false", job)
            self.assertNotIn("download-artifact", job)
        self.assertIn("pull-requests: write", review)
        self.assertNotIn("contents: write", review)
        self.assertIn("owner_merge.py --request-review", review)
        self.assertIn("contents: write", merge)
        self.assertNotIn("pull-requests: write", merge)


if __name__ == "__main__":
    unittest.main()
