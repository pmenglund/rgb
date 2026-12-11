"""Offline tests. All GitHub reads and writes use an in-memory fake."""

from copy import deepcopy
import unittest
from unittest.mock import patch

from owner_merge import process


class Policy(unittest.TestCase):
    def setUp(self):
        self.pr = dict(number=11, state="open", draft=False, mergeable_state="clean",
                       user={"id": 2}, requested_reviewers=[], requested_teams=[],
                       created_at="2026-12-10T18:30:00Z",
                       head=dict(sha="abc", repo={"id": 1}), base=dict(ref="main", sha="base"))
        repo = dict(id=1, owner={"id": 2}, full_name="pmenglund/rgb", default_branch="main")
        self.runs = [dict(id=i, event="pull_request", status="completed", conclusion="success",
                          actor={"id": 2}, head_sha="abc", head_repository={"id": 1},
                          created_at="2026-12-10T18:31:00Z", pull_requests=[deepcopy(self.pr)],
                          path=f".github/workflows/{name}.yml")
                     for i, name in enumerate(("foundation", "rgb-pocket"), start=1)]
        self.event = dict(repository=repo, workflow_run=deepcopy(self.runs[-1]))
        self.jobs = {1: dict(name="reference", conclusion="success"),
                     2: dict(name="scripted", conclusion="success")}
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
            return {"jobs": [self.jobs[int(path.split("/")[2])]]}
        self.fail(path)

    def assert_held(self):
        result = process(self.event, self.api)
        self.assertEqual(self.writes, [], result)

    def test_owner_after_both_checks(self):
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
        self.event["pull_request"] = deepcopy(self.pr)
        del self.event["workflow_run"]
        process(self.event, self.api)
        self.assertEqual(self.writes[0][0], "PUT")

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

    def test_newer_failed_run_wins(self):
        self.runs.append(dict(self.runs[-1], id=3, conclusion="cancelled"))
        self.assert_held()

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


if __name__ == "__main__":
    unittest.main()
