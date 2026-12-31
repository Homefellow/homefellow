"""Only a fresh, authenticated result can replace the corresponding CI jobs."""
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
        for reason in (private.CANCELLED, private.INCOMPLETE):
            failed = dict(self.row, state="failure", description=reason)
            with self.assertRaises(ValueError) as failure:
                private.status([failed, self.row], self.key, self.sha)
            self.assertEqual(str(failure.exception), f"{reason} Re-run all jobs for a fresh hosted run.")
        wrong_count = dict(self.row, description=f"Verified {self.digest} 5 workers in 500s")
        with self.assertRaisesRegex(ValueError, "Wrong worker count"):
            private.status([wrong_count, self.row], self.key, self.sha)
        for bad in (dict(state="failure", description="unrecognized details"), dict(state="error"),
                    dict(description="Verified")):
            with self.assertRaisesRegex(ValueError, "^Private verification failed or returned an invalid result$"):
                private.status([{**self.row, **bad}, self.row], self.key, self.sha)

    def test_unavailable_before_acceptance_falls_back_but_lost_workers_block(self):
        def replay(entries, claimed=None):
            now = [0]
            def advance(duration):
                now[0] += duration
            def lookup(_):
                if entries:
                    return entries.pop(0)
                raise subprocess.TimeoutExpired("gh", 15)
            return private.wait(ci.ALL, claimed, lookup=lookup, clock=lambda: now[0], sleep=advance)
        self.assertIsNone(replay([]))
        linux = private.HOSTS["linux"]
        self.assertEqual(replay([None, (linux, "pending")]), linux)
        self.assertEqual(replay([(linux, "pending"), None, (linux, self.digest)], linux), self.digest)
        with self.assertRaises(TimeoutError):
            replay([(linux, "pending")], linux)
        with self.assertRaises(ValueError):
            replay([(ci.ALL, self.digest)], linux)

    def test_read_rejects_conflicting_claims_and_partial_host_plans(self):
        def row(areas):
            return dict(self.row, state="pending", context=private.context(1, 1, areas))
        with patch.dict(os.environ, self.env, GITHUB_RUN_ID="1", GITHUB_SHA=self.sha), \
                patch.object(private, "query") as query:
            query.return_value = [row({"browser"})]
            self.assertIsNone(private.read(ci.ALL))
            self.assertEqual(private.read({"browser", "ios"}), ({"browser"}, "pending"))
            query.return_value = [row(ci.ALL), row(private.HOSTS["apple"])]
            with self.assertRaises(ValueError):
                private.read(ci.ALL)
            query.return_value = [self.row]
            self.assertEqual(private.read(ci.ALL), (ci.ALL, self.digest))
            self.assertIsNone(private.read({"ios"}))
            os.environ["GITHUB_EVENT_NAME"] = "push"
            self.assertIsNone(private.read(ci.ALL))
            query.return_value = [dict(self.row, context=private.context(1, 1, ci.ALL, "push"))]
            self.assertEqual(private.read(ci.ALL), (ci.ALL, self.digest))
            os.environ["GITHUB_EVENT_NAME"] = "pull_request"
            self.assertIsNone(private.read(ci.ALL))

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
                self.assertEqual(private.verified(gate, selected), (set(), None))
                ci.verify(needs, selected)
            with self.assertRaises(ValueError):
                private.verified({"private-pr": dict(result="failure")}, selected)

    def test_verified_plan_still_requires_the_hosted_gates(self):
        needs = test_ci.RequiredResults().needs(ci.ALL)
        for job in private.JOBS:
            needs[job]["result"] = "skipped"
        with self.assertRaises(ValueError):
            ci.verify(needs, ci.ALL)
        gate = dict(result="success", outputs=dict(apple="true", linux="true"))
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "event"
            path.write_text(json.dumps(self.event))
            with patch.dict(os.environ, self.env, GITHUB_EVENT_PATH=str(path)), patch.object(private, "wait") as read:
                read.return_value = None
                with self.assertRaises(ValueError):
                    private.verified({"private-pr": gate}, ci.ALL)
                read.return_value = self.digest
                with patch.object(private, "query") as history:
                    history.return_value = []
                    with self.assertRaises(ValueError):
                        private.verified({"private-pr": gate}, ci.ALL)
                    history.return_value = [dict(activity_type="branch_creation", actor={"id": private.REPORTER},
                                                 ref="refs/heads/test", after=self.sha)]
                    self.assertEqual(private.verified({"private-pr": gate}, ci.ALL), (ci.ALL, self.digest))
                read.assert_called_with(ci.ALL, ci.ALL)
        ci.verify(needs, ci.ALL, external_jobs=private.JOBS)
        for other in set(needs) - private.JOBS:
            with self.assertRaises(ValueError, msg=other):
                ci.verify({**needs, other: {"result": "skipped"}}, ci.ALL, external_jobs=private.JOBS)


    def test_partial_claim_requires_success_for_each_hosted_job(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "event"
            path.write_text(json.dumps(self.event))
            event = dict(self.env, GITHUB_EVENT_PATH=str(path))
            push = dict(activity_type="branch_creation", actor={"id": private.REPORTER}, ref="refs/heads/test", after=self.sha)
            for host, areas in private.HOSTS.items():
                needs = test_ci.RequiredResults().needs(ci.ALL)
                needs["private-pr"] = dict(result="success", outputs={host: "true"})
                with patch.dict(os.environ, event), patch.object(private, "wait", return_value=self.digest) as read, \
                        patch.object(private, "query", return_value=[push]):
                    claimed, proof = private.verified(needs, ci.ALL)
                    read.assert_called_once_with(ci.ALL, areas)
                    self.assertEqual(proof, self.digest)
                self.assertEqual(claimed, areas)
                covered = {k for k, area in ci.JOBS.items() if area in claimed}
                for job in covered:
                    needs[job]["result"] = "skipped"
                ci.verify(needs, ci.ALL, external_jobs=covered)
                for job in private.JOBS - covered:
                    with self.assertRaises(ValueError):
                        ci.verify({**needs, job: dict(result="skipped")}, ci.ALL, external_jobs=covered)
