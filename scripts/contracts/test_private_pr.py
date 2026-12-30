"""Only a fresh, authenticated result can replace the corresponding PR jobs."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import ci
import private_pr as private
import test_ci


class PrivateWorkers(unittest.TestCase):
    def setUp(self):
        self.env = dict(GITHUB_EVENT_NAME="pull_request", GITHUB_RUN_ATTEMPT="1",
                        GITHUB_ACTOR_ID=str(private.REPORTER), GITHUB_REPOSITORY=private.REPOSITORY,
                        GITHUB_ACTOR="person", GITHUB_TRIGGERING_ACTOR="person")
        repo = {"id": private.REPOSITORY_ID}
        owner = {"id": private.REPORTER}
        self.event = dict(action="synchronize", repository=repo, sender=owner, pull_request={
            "user": owner,
            "base": {"ref": "main", "repo": repo}, "head": {"repo": repo, "ref": "test", "sha": "a" * 40}})
        self.sha = "a" * 40
        self.key = private.context("1", "1", ci.ALL)
        self.digest = "b" * 64
        self.row = dict(context=self.key, creator={"id": private.REPORTER}, state="success",
                        url=f"https://api.github.com/repos/{private.REPOSITORY}/statuses/{self.sha}",
                        description=f"Verified {self.digest} 6 workers in 560s")

    def test_forks_other_events_and_reruns_stay_hosted(self):
        self.assertTrue(private.eligible(self.event, self.env))
        for key, value in (("GITHUB_EVENT_NAME", "push"), ("GITHUB_RUN_ATTEMPT", "2"),
                           ("GITHUB_TRIGGERING_ACTOR", "other"), ("GITHUB_REPOSITORY", "someone/else")):
            self.assertFalse(private.eligible(self.event, {**self.env, key: value}))
        self.assertFalse(private.eligible(dict(self.event, sender={"id": 12}), self.env))
        self.assertFalse(private.eligible(dict(self.event, pull_request=dict(
            self.event["pull_request"], user={"id": 12})), self.env))
        self.event["pull_request"]["head"]["repo"] = {"id": 10}
        self.assertFalse(private.eligible(self.event, self.env))

    def test_trust_every_push_including_before_an_owner_update(self):
        push = dict(activity_type="push", actor={"id": private.REPORTER}, ref="refs/heads/feature",
                    before="old", after=self.sha)
        created = dict(push, activity_type="branch_creation", after="old")
        self.assertTrue(private.trusted_pushes([push, created], "feature", self.sha))
        for events in ([push], [dict(push, actor=None), created], [push, dict(created, actor={"id": 55})],
                       [dict(push, after="newer"), created], [push, dict(created, after="other")]):
            self.assertFalse(private.trusted_pushes(events, "feature", self.sha))

    def test_private_status_cannot_cross_merges_publishers_or_plans(self):
        self.assertEqual(private.status([self.row], self.key, self.sha), self.digest)
        for key in (private.context("2", "1", ci.ALL), private.context("1", "2", ci.ALL),
                    private.context("1", "1", {"ios"})):
            self.assertIsNone(private.status([self.row], key, self.sha))
        self.assertIsNone(private.status([dict(self.row, creator={"id": 1})], self.key, self.sha))
        with self.assertRaises(ValueError):
            private.status([self.row], self.key, "c" * 40)
        for bad in (dict(state="failure"), dict(state="error"), dict(description="Verified"),
                    dict(description=f"Verified {self.digest} 5 workers in 500s")):
            with self.assertRaises(ValueError):
                private.status([{**self.row, **bad}, self.row], self.key, self.sha)

    def test_unavailable_before_acceptance_falls_back_but_lost_workers_block(self):
        def replay(entries):
            now = [0]
            def advance(duration):
                now[0] += duration
            def lookup(_):
                if entries:
                    return entries.pop(0)
                raise subprocess.TimeoutExpired("gh", 15)
            return private.wait({"android"}, lookup, lambda: now[0], advance)
        self.assertIsNone(replay([]))
        self.assertEqual(replay([None, "pending", self.digest]), self.digest)
        with self.assertRaises(TimeoutError):
            replay(["pending"])

    def test_plan_covers_each_selected_platform_and_requires_both_android_workers(self):
        self.assertEqual(set(private.WORKERS), ci.ALL)
        self.assertEqual(private.JOBS, set(ci.JOBS))
        self.assertEqual(private.worker_names({"android", "browser"}), {"android", "arm", "browser"})
        self.assertEqual(private.worker_names({"browser"}), {"browser"})
        self.assertEqual(private.worker_names({"ios", "macos", "browser"}), {"ios", "macos", "browser"})
        self.assertEqual(private.worker_names(ci.ALL), {"android", "arm", "browser", "rust", "ios", "macos"})
        for selected in (set(), {"android", "browser"}, ci.ALL):
            needs = test_ci.RequiredResults().needs(selected)
            for outcome in ("skipped", "success"):
                gate = {"private-pr": dict(result=outcome, outputs={})}
                self.assertFalse(private.verified(gate, selected))
                ci.verify(needs, selected)
            with self.assertRaises(ValueError):
                private.verified({"private-pr": dict(result="failure")}, selected)

    def test_verified_plan_still_requires_the_hosted_gates(self):
        needs = test_ci.RequiredResults().needs(ci.ALL)
        for job in private.JOBS:
            needs[job]["result"] = "skipped"
        with self.assertRaises(ValueError):
            ci.verify(needs, ci.ALL)
        gate = dict(result="success", outputs={"proof": self.digest})
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "event"
            path.write_text(json.dumps(self.event))
            with patch.dict(os.environ, self.env, GITHUB_EVENT_PATH=str(path)), patch.object(private, "read") as read:
                read.return_value = "c" * 64
                with self.assertRaises(ValueError):
                    private.verified({"private-pr": gate}, ci.ALL)
                read.return_value = self.digest
                with patch.object(private, "query") as history:
                    history.return_value = []
                    with self.assertRaises(ValueError):
                        private.verified({"private-pr": gate}, ci.ALL)
                    history.return_value = [dict(activity_type="branch_creation", actor={"id": private.REPORTER},
                                                 ref="refs/heads/test", after=self.sha)]
                    self.assertEqual(private.verified({"private-pr": gate}, ci.ALL), ci.ALL)
                read.assert_called_with(ci.ALL)
        ci.verify(needs, ci.ALL, external_jobs=private.JOBS)
        for other in set(needs) - private.JOBS:
            with self.assertRaises(ValueError, msg=other):
                ci.verify({**needs, other: {"result": "skipped"}}, ci.ALL, external_jobs=private.JOBS)
