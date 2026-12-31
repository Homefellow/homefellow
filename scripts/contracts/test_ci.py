"""Offline CI rehearsal. No credentials, API calls or branch settings."""
from contextlib import chdir
import hashlib
import json
import os
import re
import subprocess
import sys
import tarfile
import tempfile
import textwrap
import unittest
from pathlib import Path
from unittest.mock import patch

import ci
import native_cache
import private_pr


class Selection(unittest.TestCase):
    def test_mac_inputs(self):
        project = Path("apps/macos/project.yml").read_text()
        paths = set()
        for source in re.findall(r" - path: (\.\./ios/\S+)", project):
            path = (Path("apps/macos") / source).resolve()
            paths.update(path.rglob("*.swift") if path.is_dir() else [path])
        names = {p.relative_to(Path.cwd()).as_posix() for p in paths}
        self.assertIn("apps/ios/Screens/Setup/CopyWords.swift", names)
        self.assertTrue(any("/Tests/" in p for p in names))
        for name in names:
            self.assertTrue({"ios", "macos"} <= ci.consumers(name), name)

    def test_selective_and_broad(self):
        # The parity fingerprint includes product and architecture. Unknown docs
        # can be build inputs too, including inside subdirectories.
        for name in ("product", "architecture", "schema", "new", "adr/new"):
            self.assertEqual(ci.select([f"docs/{name}.md"]), ci.ALL)
        self.assertEqual(ci.select(["services/new/index.ts"]), ci.ALL)
        self.assertIn("browser", ci.select(["docs/ffi.md"]))
        for path in ["Cargo.lock", "crates/commands/src/catalog.rs", "assets/new", "new/input"]:
            self.assertEqual(ci.select([path]), ci.ALL)
        self.assertEqual(ci.select([]), ci.ALL)

    def test_reviewed_documents(self):
        paths = ["AGENTS.md", "CLAUDE.md", "CONTRIBUTING.md", "README.md",
                 ".github/PULL_REQUEST_TEMPLATE.md", "docs/environments.md",
                 "docs/qualification.md", "docs/releases.md", "docs/rules.md",
                 "services/links/README.md"]
        self.assertEqual(ci.MAIN_GUIDES, set(paths))
        self.assertEqual(ci.select(paths), set())
        for path in paths:
            self.assertEqual(ci.select([path]), set())
        for other in ["CHANGELOG.md", "docs/releases.md\n", "docs/AGENTS.md",
                      "crates/core/README.md", "services/links/build.py", "docs/rules.md.bak",
                      "docs/ffi.md", "apps/web/ui/main.ts", ".github/workflows/ci.yml",
                      "scripts/release-preflight.sh", "apps/android/app/build.gradle.kts"]:
            with self.subTest(path=other):
                self.assertEqual(ci.select([*paths, other]), ci.ALL)

    def test_android_jobs_use_the_build_script_ndk(self):
        build = Path("apps/android/scripts/build-core.sh").read_text()
        workflow = Path(".github/workflows/ci.yml").read_text()
        pins = re.findall(r'ANDROID_NDK_VERSION:-([^}]+)\}', build)
        self.assertEqual(len(pins), 1, "Expected one default NDK version in build-core.sh")
        jobs = [job for job, area in ci.JOBS.items() if area == "android"]
        setting = r"""^ +ANDROID_NDK_VERSION: *['"]?([0-9.]+)['"]? *(?:#.*)?$"""
        for job in jobs:
            with self.subTest(job=job):
                body = workflow.split(f"\n  {job}:\n", 1)[1]
                block = re.split(r"^  \S", body, maxsplit=1, flags=re.M)[0]
                self.assertEqual(re.findall(setting, block, re.M), pins, "Check the Android NDK pin")
        self.assertEqual(len(re.findall(r"^ +ANDROID_NDK_VERSION:", workflow, re.M)), len(jobs))

    def test_reviewed_decisions_and_research(self):
        self.assertEqual(ci.select(["docs/adr/004-family-screen.md",
                                    "docs/research/frame-devices.md"]), set())
        for path in ("docs/adr/011-unknown.md", "docs/research/new.md",
                     "docs/research/ontology-checks/unknown.md"):
            self.assertEqual(ci.select([path]), ci.ALL)

    def test_push_event(self):
        with tempfile.TemporaryDirectory() as root:
            path = Path(root, "event.json")
            repo = dict(id=21, full_name="example/project", private=False, fork=False)
            ref = "refs/heads/main"
            before, after = "1"*40, "2"*40
            env = dict(GITHUB_EVENT_NAME="push", GITHUB_REF_PROTECTED="true", GITHUB_REF=ref,
                       GITHUB_REPOSITORY=repo["full_name"], GITHUB_REPOSITORY_ID="21",
                       GITHUB_EVENT_PATH=str(path), GITHUB_SHA=after)
            event = dict(repository=repo, ref=ref, before=before, after=after,
                         head_commit=dict(id=after), forced=False, created=False, deleted=False)

            def plan(**override):
                with patch.dict("os.environ", {**env, **override}):
                    return ci.main_base(after)

            self.assertIsNone(plan())
            for payload in (None, [], {}, dict(event, repository=None), dict(event, head_commit=None),
                            dict(event, ref="refs/heads/release/1.0"), dict(event, after=before),
                            dict(event, head_commit=dict(id=before)),
                            dict(event, repository=dict(repo, fork=True)),
                            dict(event, repository=dict(repo, private=True)),
                            dict(event, repository=dict(repo, full_name="other/homefellow"))):
                path.write_text(json.dumps(payload))
                self.assertIsNone(plan())
            for key in ("forced", "created", "deleted"):
                for flag in (True, None, 0, "false"):
                    path.write_text(json.dumps({**event, key: flag}))
                    self.assertIsNone(plan())
            path.write_text("{")
            self.assertIsNone(plan())
            path.write_text(json.dumps(event))
            self.assertEqual(plan(), before)
            for key, value in (("GITHUB_REF_PROTECTED", "false"), ("GITHUB_REF", "refs/heads/release/1.0"),
                               ("GITHUB_REPOSITORY_ID", "22"), ("GITHUB_REPOSITORY", "other/homefellow")):
                self.assertIsNone(plan(**{key: value}))

    def test_delete_and_rename_across_platforms(self):
        with tempfile.TemporaryDirectory() as root:
            def git(*args):
                return subprocess.check_output(["git", "-C", root, *args]).decode().strip()

            git("init", "-q")
            paths = ["apps/ios/a b.swift", "services/other/gone.ts", "apps/android/b\n.kt"]
            for path in paths:
                (Path(root) / path).parent.mkdir(parents=True, exist_ok=True)
            for path in paths[:2]:
                (Path(root) / path).write_text("example")
                git("add", path)
            before = git("write-tree")
            git("mv", paths[0], paths[2])
            git("rm", "-fq", paths[1])
            after = git("write-tree")
            with patch.dict("os.environ", GIT_DIR=str(Path(root) / ".git")):
                self.assertEqual(set(ci.changed(before, after)), set(paths))


class MergeSelection(unittest.TestCase):
    def git(self, *args):
        return subprocess.check_output(["git", "-C", self.root, *args], text=True).strip()

    def commit(self, *parents):
        flags = [value for parent in parents for value in ("-p", parent)]
        return self.git("-c", "user.name=Test", "-c", "user.email=test@example.org",
                        "commit-tree", self.git("write-tree"), *flags, "-m", "test")

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.git("init", "-q")
        self.path = self.root / "AGENTS.md"
        self.path.write_text("one")
        self.git("add", self.path.name)
        self.base = self.commit()
        self.path.write_text("two")
        self.git("add", self.path.name)
        self.head = self.commit(self.base)
        self.merge = self.commit(self.base, self.head)

    def plan(self, revision=None, **env):
        revision = revision or self.merge
        self.git("update-ref", "HEAD", revision)
        default = dict(GIT_DIR=str(self.root / ".git"), GITHUB_EVENT_NAME="pull_request",
                       PR_BASE=self.base, PR_HEAD=self.head, GITHUB_SHA=revision, GITHUB_EVENT_PATH="")
        with patch.dict("os.environ", {**default, **env}):
            return ci.selection()

    def test_requires_the_expected_merge(self):
        self.assertEqual(self.plan(), set())
        for change in (dict(revision=self.head), dict(GITHUB_SHA=self.head), dict(PR_BASE=self.head),
                       dict(PR_BASE=""), dict(PR_HEAD=self.base)):
            with self.assertRaises(ValueError):
                self.plan(**change)
        for event in ("push", "workflow_dispatch", "schedule", "workflow_call"):
            self.assertEqual(self.plan(GITHUB_EVENT_NAME=event), ci.ALL)

    def test_queue_recomputes_from_the_group_base_and_rejects_stale_inputs(self):
        event = self.root / "event.json"
        ref = "refs/heads/gh-readonly-queue/main/example"

        def queue(head, **override):
            group = dict(base_sha=self.base, head_sha=head, head_ref=ref)
            event.write_text(json.dumps(dict(merge_group={**group, **override})))
            return self.plan(head, GITHUB_EVENT_NAME="merge_group", GITHUB_REF=ref,
                             GITHUB_EVENT_PATH=str(event))

        self.assertEqual(queue(self.merge), set())
        for change in (dict(head_sha=self.head), dict(head_ref="other"), dict(base_sha=self.merge),
                       dict(base_sha="HEAD")):
            with self.assertRaises(ValueError):
                queue(self.merge, **change)
        # A browser change following Android must still test the Android jobs.
        self.git("restore", "--staged", "--source", self.base, self.path.name)
        for area in ("android", "web"):
            file = self.root / "apps" / area / "example"
            file.parent.mkdir(parents=True)
            file.write_text(area)
            self.git("add", "apps")
            if area == "android":
                first = self.commit(self.base)
        combined = self.commit(first)
        required = {"android", "browser"}
        self.assertEqual(queue(combined), required)
        results = RequiredResults().needs
        ci.verify(results(required), queue(combined))
        with self.assertRaises(ValueError):
            ci.verify(results({"browser"}), queue(combined))
        failed = results(required)
        failed["android"]["result"] = "failure"
        with self.assertRaises(ValueError):
            ci.verify(failed, queue(combined))
        self.git("add", self.path.name)
        self.assertEqual(queue(self.commit(combined)), ci.ALL)

    def test_push_needs_the_same_tree_and_both_parents(self):
        with patch.object(ci, "main_base", return_value=self.base):
            self.assertEqual(self.plan(GITHUB_EVENT_NAME="push"), set())
            self.assertEqual(self.plan(self.head, GITHUB_EVENT_NAME="push"), ci.ALL)
            self.assertEqual(self.plan(GITHUB_EVENT_NAME="push", GITHUB_SHA=self.base), ci.ALL)
            self.path.write_text("different merge resolution")
            self.git("add", self.path.name)
            merged = self.commit(self.base, self.head)
            self.assertEqual(self.plan(merged, GITHUB_EVENT_NAME="push"), ci.ALL)
        with patch.object(ci, "main_base", return_value=self.head):
            self.assertEqual(self.plan(GITHUB_EVENT_NAME="push"), ci.ALL)

    def test_private_integration_requires_a_trusted_merge_and_records_its_own_proof(self):
        # An Apple-only PR must still exercise every platform on main.
        source = self.root / "apps/ios/example.swift"
        source.parent.mkdir(parents=True)
        source.write_text("example")
        self.git("restore", "--source", self.base, "--staged", "--worktree", self.path.name)
        self.git("add", "apps")
        head = self.commit(self.base)
        merge = self.commit(self.base, head)
        self.git("update-ref", "HEAD", merge)
        owner = dict(id=private_pr.REPORTER)
        repo = dict(id=private_pr.REPOSITORY_ID, full_name=private_pr.REPOSITORY, private=False, fork=False)
        event = dict(ref="refs/heads/main", before=self.base, after=merge, head_commit=dict(id=merge),
                     created=False, forced=False, deleted=False, sender=owner, repository=repo)
        path = self.root / "event.json"
        path.write_text(json.dumps(event))
        needs = RequiredResults().needs(ci.ALL)
        for job in private_pr.JOBS:
            needs[job]["result"] = "skipped"
        needs["private-pr"] = dict(result="success", outputs=dict(apple="true", linux="true"))
        env = dict(GITHUB_EVENT_NAME="push", GITHUB_RUN_ID="51", GITHUB_RUN_ATTEMPT="1",
                   GITHUB_ACTOR="owner", GITHUB_TRIGGERING_ACTOR="owner", GITHUB_ACTOR_ID=str(owner["id"]),
                   GITHUB_REF=event["ref"], GITHUB_REF_PROTECTED="true", GITHUB_SHA=merge,
                   GITHUB_REPOSITORY=repo["full_name"], GITHUB_REPOSITORY_ID=str(repo["id"]),
                   GITHUB_EVENT_PATH=str(path), CI_NEEDS=json.dumps(needs), RUNNER_TEMP=str(self.root))
        row = dict(ref=event["ref"], before=self.base, after=merge, activity_type="pr_merge", actor=owner)
        proof = "c" * 64
        status = dict(context=private_pr.context(51, 1, ci.ALL, "push"), creator=owner, state="success",
                      description=f"Verified {proof} 6 workers in 513s",
                      url=f"https://api.github.com/repos/{private_pr.REPOSITORY}/statuses/{merge}")
        with chdir(self.root), patch.dict(os.environ, env), patch.object(sys, "argv", ["ci.py", "verify"]), \
                patch.object(sys, "path", sys.path.copy()), patch.object(private_pr, "query") as query:
            self.assertTrue(private_pr.eligible(event, env))
            for change in [dict(forced=True), dict(before=head), dict(sender=dict(id=3))]:
                self.assertFalse(private_pr.eligible({**event, **change}, env))
            for change in [dict(GITHUB_RUN_ATTEMPT="2"), dict(GITHUB_REF_PROTECTED="false"),
                           dict(GITHUB_REF="refs/heads/release/1.0"), dict(GITHUB_EVENT_NAME="schedule")]:
                self.assertFalse(private_pr.eligible(event, {**env, **change}))
            for bad in [dict(activity_type="push"), dict(actor=dict(id=2)), dict(before=head), dict(after=head)]:
                query.side_effect = [[status], [{**row, **bad}]]
                with self.assertRaisesRegex(ValueError, "trusted main merge"):
                    ci.main()
            self.assertFalse((self.root / "integration.json").exists())
            query.side_effect = [[status], [dict(row, before=merge, after="f"*40), row]]
            ci.main()
            decision = json.loads((self.root / "integration.json").read_text())
            self.assertEqual(decision["revision"], merge)
            self.assertEqual(decision["private"], dict(areas=sorted(ci.ALL), digest=proof))
            self.assertEqual(decision["jobs"]["changes"]["outputs"], ci.outputs(ci.ALL))
            self.assertFalse((self.root / "verified-jobs.json").exists())

    def test_push_never_uses_pr_platform_selection(self):
        self.git("restore", "--staged", "--source", self.base, self.path.name)
        web = self.root / "apps/web/client.ts"
        web.parent.mkdir(parents=True)
        web.write_text("client")
        self.git("add", "apps")
        code = self.commit(self.base)
        merged = self.commit(self.base, code)
        self.assertEqual(self.plan(merged, PR_HEAD=code), {"browser"})
        with patch.object(ci, "main_base", return_value=self.base):
            self.assertEqual(self.plan(merged, GITHUB_EVENT_NAME="push"), ci.ALL)

    def test_ordinary_text_edits_only(self):
        def expect_all():
            head = self.commit(self.base)
            merged = self.commit(self.base, head)
            self.assertEqual(self.plan(merged, PR_HEAD=head), ci.ALL)
            with patch.object(ci, "main_base", return_value=self.base):
                self.assertEqual(self.plan(merged, GITHUB_EVENT_NAME="push"), ci.ALL)

        for data in (b"opaque\0input", b"bad\xff", b"", b"one"):
            self.path.write_bytes(data)
            self.git("add", self.path.name)
            expect_all()
        self.git("update-index", "--chmod=+x", self.path.name)
        expect_all()
        self.git("rm", "-fq", self.path.name)
        expect_all()
        self.path.symlink_to("VERSION")
        self.git("add", self.path.name)
        expect_all()
        self.git("mv", self.path.name, "CONTRIBUTING.md")
        expect_all()


class RequiredResults(unittest.TestCase):
    def needs(self, selected):
        results = {job: {"result": "success" if area in selected else "skipped"}
                   for job, area in ci.JOBS.items()}
        results["changes"] = {"result": "success", "outputs": ci.outputs(selected)}
        results["fast-gate"] = {"result": "success"}
        results["submissions"] = {"result": "success"}
        return results

    def test_review_keeps_only_required_outputs(self):
        for selected in (ci.ALL, set(), {"browser", "ios", "macos"}):
            needs = self.needs(selected)
            needs["browser-build"]["outputs"] = {"extra": "private"}
            self.assertEqual(ci.verified_jobs(needs, selected), self.needs(selected))

    def test_fail(self):
        for job, outcome in [("changes", "failure"), ("macos", "skipped"),
                             ("browser", "failure"), ("macos", "cancelled"),
                             ("rust-histories", "skipped"), ("android-arm32", "failure"), ("android-gradle", "cancelled"),
                             ("android-test-apks", "skipped"), ("android-installed", "failure"),
                             ("fast-gate", "skipped"), ("fast-gate", "failure")]:
            with self.subTest(job=job, result=outcome), self.assertRaises(ValueError):
                selected = set() if job == "changes" else ci.ALL
                needs = self.needs(selected)
                needs[job]["result"] = outcome
                ci.verify(needs, selected)

    def test_fast_path_still_requires_all_decisions(self):
        for name, result in (("fast-gate", "failure"), ("changes", "skipped"),
                             ("ios", "success"), ("browser", "cancelled")):
            with self.subTest(name=name), self.assertRaises(ValueError):
                needs = self.needs(set())
                needs[name]["result"] = result
                ci.verify(needs, set())
        with self.assertRaises(ValueError):
            ci.verify(self.needs(set()), {"browser"})

    def test_omissions(self):
        for job in self.needs(ci.ALL):
            needs = self.needs(ci.ALL)
            del needs[job]
            with self.assertRaises(ValueError):
                ci.verified_jobs(needs, ci.ALL)
        needs = self.needs(ci.ALL)
        del needs["changes"]["outputs"]["macos"]
        with self.assertRaises(ValueError):
            ci.verify(needs, ci.ALL)
        with self.assertRaises(ValueError):
            ci.verify(self.needs(set()), ci.ALL)

    def test_main_evidence_never_impersonates_full_qualification(self):
        for event, ref, name in [
            ("push", "refs/heads/main", "integration.json"),
            ("push", "refs/heads/release/1.0", None),
            ("pull_request", "refs/pull/1/merge", None),
            ("merge_group", "refs/heads/gh-readonly-queue/main/test", None),
            ("workflow_dispatch", "refs/heads/main", "verified-jobs.json"),
            ("schedule", "refs/heads/main", "verified-jobs.json"),
        ]:
            self.assertEqual(ci.decision_file(event, ref), name)
        workflow = Path(".github/workflows/ci.yml").read_text()
        final = workflow.split("\n  ci-status:\n")[1]
        block = final.split("name: integration-checks-", 1)
        self.assertEqual(len(block), 2)
        self.assertIn("github.event_name == 'push' && github.ref == 'refs/heads/main'",
                      block[0].split("- uses:")[-1])
        self.assertIn("path: ${{ runner.temp }}/integration.json", block[1])
        self.assertLess(final.index("ci.py verify"), final.index("integration.json"))

    def test_simulator_archive_matches_the_expected_receipts_without_shipping_release(self):
        workflow = Path(".github/workflows/ci.yml").read_text()
        share = workflow.split("- name: Share simulator products from this attempt", 1)[1]
        script = share.split("run: |\n", 1)[1].split("\n      - uses:", 1)[0]
        debug = {"build/Build/Products/Debug-iphonesimulator/Homefellow.app/binary",
                 "build/Build/Products/Homefellow.xctestrun", "build/homefellow-mailbox"}
        generated = {"Generated/Info.plist"}
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in debug | generated | {"build/Build/Products/Release-iphonesimulator/Homefellow.app/binary"}:
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("fixture")
            for event, ref, split in [
                ("pull_request", "refs/pull/23/merge", True),
                ("push", "refs/heads/main", True),
                ("push", "refs/heads/release/1.0", False),
                ("schedule", "refs/heads/main", False),
                ("workflow_dispatch", "refs/heads/main", False),
                ("merge_group", "refs/heads/gh-readonly-queue/main/example", False),
            ]:
                with self.subTest(event=event, ref=ref):
                    self.assertEqual(ci.split_ios(event, ref), split)
                    output = root / "outputs"
                    output.write_text("")
                    env = dict(os.environ, GITHUB_OUTPUT=str(output), RUNNER_TEMP=tmp, SPLIT_IOS=str(split).lower())
                    subprocess.run(["bash", "-eo", "pipefail", "-c", script], cwd=tmp, env=env, check=True)
                    values = dict(line.split("=", 1) for line in output.read_text().splitlines())
                    self.assertEqual(json.loads(values["shards"]), ["household", "rest"] if split else ["all"])
                    archive = root / "ios.tgz"
                    self.assertEqual(values["digest"], hashlib.sha256(archive.read_bytes()).hexdigest())
                    with tarfile.open(archive) as files:
                        self.assertEqual({f.name for f in files if f.isfile()}, debug if split else generated)

    def test_hosted_apple_profiles_use_distinct_workers_and_records(self):
        workflow = Path(".github/workflows/ci.yml").read_text()
        ios = workflow.split("\n  ios:\n")[1].split("\n  macos:\n")[0]
        self.assertIn("fail-fast: false", ios)
        self.assertIn("profile: [phone, tablet]", ios)
        self.assertIn("needs: [changes, ios-build]", ios)
        self.assertIn("needs.ios-build.outputs.digest", ios)
        self.assertIn('PROFILE: ${{ matrix.profile }}', ios)
        self.assertIn("path: receipts/${{ steps.tests.outputs.key }}.json", ios)
        step = ios.split("- name: Installed ", 1)[1].split("run: |\n", 1)[1].split("\n      - uses:", 1)[0]
        with tempfile.TemporaryDirectory() as tmp:
            python = Path(tmp, "python3")
            python.write_text('''#!/bin/bash
set -eu
printf '%s\\n' "$@" >> commands
''')
            python.chmod(0o700)
            for shard in ("household", "rest", "all"):
                for profile in ("phone", "tablet"):
                    with self.subTest(shard=shard, profile=profile), tempfile.TemporaryDirectory() as root:
                        env = dict(os.environ, GITHUB_OUTPUT="output", GITHUB_SHA="tested-sha", PROFILE=profile,
                                   SHARD=shard, PATH=tmp + ":" + os.environ["PATH"])
                        subprocess.run(["bash", "-ec", textwrap.dedent(step)], env=env, cwd=root, check=True, timeout=10)
                        key = profile if shard == "all" else f"{profile}-{shard}"
                        flags = [] if shard == "all" else ["--no-video"]
                        self.assertEqual(Path(root, "output").read_text().strip(), f"key={key}")
                        self.assertEqual(Path(root, "commands").read_text().splitlines(),
                                         ["tools/harness/ask_cards.py", "python3", "tools/harness/apple_tests.py",
                                          profile, "--shard", shard, *flags, "--revision", "tested-sha",
                                          "--output", f"receipts/{key}.json"])
        build = workflow.split("\n  ios-build:\n")[1].split("\n  ios:\n")[0]
        self.assertIn("sh scripts/build-ffi.sh aarch64-apple-ios-sim", build)
        self.assertIn("sh build.sh\n", build)
        self.assertIn("name: staging-ios-", build)

    def test_workflow_wiring(self):
        workflow = Path(".github/workflows/ci.yml").read_text().split("\njobs:\n")[1]
        jobs = set(re.findall(r"^  ([\w-]+):$", workflow, re.M))
        self.assertEqual(jobs, set(self.needs(ci.ALL)) | {"ci-status", "private-pr"})
        final = workflow.split("\n  ci-status:\n")[1]
        self.assertEqual(set(re.search(r"needs: \[(.+)\]", final)[1].split(", ")), jobs - {"ci-status"})
        self.assertIn("if: always()", final)
        self.assertIn("ci.py verify", final)
        for lane in (workflow.split("\n  fast-gate:", 1)[0], final):
            self.assertIn("fetch-depth: 0", lane)
            self.assertIn("PR_BASE: ${{ github.event.pull_request.base.sha }}", lane)
            self.assertIn("PR_HEAD: ${{ github.event.pull_request.head.sha }}", lane)
        self.assertIn("name: verified-jobs-${{ github.run_attempt }}", final)
        self.assertLess(final.index("ci.py verify"), final.index("verified-jobs.json"))
        self.assertIn("actions/download-artifact@", final)
        self.assertIn("merge-multiple: false", final)
        self.assertIn("pattern: receipt-${{ github.run_attempt }}-*", final)
        fast = workflow.split("  fast-gate:", 1)[1].split("\n  rust-core-and-matrix:", 1)[0]
        self.assertIn("run: node scripts/coverage.mjs", fast)
        self.assertEqual(workflow.count("run: scripts/test.sh browser"), 1)
        self.assertIn("needs: [changes, browser-build]", workflow)
        self.assertIn("needs.browser-build.outputs.manifest", workflow)
        self.assertIn('["smoke","1","2","3","4","5","6"]', workflow)
        for group in ("ios-${{ steps.tests.outputs.key }}", "macos", "android-${{ matrix.profile }}",
                      "browser-plan", "browser-${{ matrix.suite }}"):
            self.assertIn("name: receipt-${{ github.run_attempt }}-" + group, workflow)
        for job, area in ci.JOBS.items():
            block = workflow.split(f"\n  {job}:\n")[1]
            self.assertIn(f"if: needs.changes.outputs.{area} == 'true'", block.split("    runs-on:")[0])


class NativeCache(unittest.TestCase):
    def test_job_inputs_follow_the_build_and_shared_steps(self):
        workflow = Path(native_cache.WORKFLOW).read_bytes()
        host = Path(native_cache.HOST).read_bytes()
        with tempfile.TemporaryDirectory() as tmp, chdir(tmp):
            subprocess.run(["git", "init", "-q"], check=True)

            def stage(name, content=b"updated"):
                path = Path(name)
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(content)
                subprocess.run(["git", "add", name], check=True)

            def keys(job):
                return [native_cache.tracked(job, native=flag) for flag in (False, True)]

            stage(native_cache.WORKFLOW, workflow)
            stage(native_cache.HOST, host)
            ios = keys("ios-build")
            android = keys("android")
            mac = keys("macos")
            def edit(path, source, marker, addition):
                self.assertIn(marker, source)
                stage(path, source.replace(marker, marker + addition))

            edit(native_cache.HOST, host, b"\n    android-installed)\n", b"        sdkmanager --list\n")
            edit(native_cache.WORKFLOW, workflow, b"\n  android-installed:\n", b"    # split the workers\n")
            self.assertEqual(keys("android"), android)
            stage("tools/harness/apple_tests.py")
            self.assertNotEqual(keys("macos")[1], mac[1])
            stage("apps/android/scripts/build-core.sh")
            self.assertEqual(keys("ios-build"), ios)
            for after, before in zip(keys("android"), android):
                self.assertNotEqual(after, before)
            for path, original, marker, addition in (
                (native_cache.HOST, host, b"brew install", b" cmake"),
                (native_cache.HOST, host, b"\n    android-installed)", b" # changed layout"),
                (native_cache.WORKFLOW, workflow, b"\n  ios-build:\n", b"    # active job\n"),
                (native_cache.WORKFLOW, workflow, b"\n  android-installed:\n", b"    name: &shared test\n"),
                (native_cache.WORKFLOW, workflow, b"\n      - &native-verify\n", b"        # shared step\n"),
                (native_cache.WORKFLOW, workflow, b"\n      - &cargo-key\n", b"        # shared step\n"),
                (native_cache.WORKFLOW, workflow, b"\nenv:\n", b"  RUSTFLAGS: changed\n"),
            ):
                edit(path, original, marker, addition)
                for after, before in zip(keys("ios-build"), ios):
                    self.assertNotEqual(after, before, marker)
                stage(path, original)
            stage("apps/ios/scripts/build-ffi.sh")
            for after, before in zip(keys("ios-build"), ios):
                self.assertNotEqual(after, before)

    def test_exact_keys_follow_the_build_and_embedded_inputs(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp, "repo")
            root.mkdir()
            tools = Path(tmp, "bin")
            tools.mkdir()
            ndk = Path(tmp, "ndk")
            clang = ndk / "toolchains/llvm/prebuilt/linux-x86_64/bin/clang"
            clang.parent.mkdir(parents=True)
            (ndk / "source.properties").write_text("Pkg.Revision = 29\n")
            for tool in [clang, *(tools / name for name in ("cargo", "rustc", "xcodebuild", "xcrun", "openssl"))]:
                tool.write_text('#!/bin/sh\necho "$0 $* ${VERSION:-1}"\n')
                tool.chmod(0o700)
            output = Path(tmp, "output")
            env = dict(os.environ, GITHUB_JOB="android", GITHUB_EVENT_NAME="pull_request",
                       RUNNER_OS="Linux", RUNNER_ARCH="X64", ImageVersion="image-1",
                       HF_RUNNER_ENVIRONMENT="github-hosted", RUNNER_TEMP=tmp,
                       GITHUB_OUTPUT=str(output), CARGO_TARGET_DIR=str(Path(tmp, "target")),
                       ANDROID_NDK_HOME=str(ndk), ANDROID_NDK_VERSION="29",
                       HOMEFELLOW_ANDROID_ABIS="arm64-v8a", HOMEFELLOW_VOICE_LOCAL="0",
                       PATH=str(tools) + ":" + os.environ["PATH"])

            def key(field="native", **changes):
                output.write_text("")
                subprocess.run(["bash", "scripts/ci-cargo-cache.sh", "key"],
                               cwd=root, env={**env, **changes}, check=True)
                return dict(line.split("=", 1) for line in output.read_text().splitlines()).get(field)

            def git(*args):
                subprocess.run(["git", "-c", "user.name=Test", "-c", "user.email=test@example.org", *args],
                               cwd=root, check=True)

            def change(*paths):
                for name in paths:
                    path = root / name
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_text("changed" if path.exists() else "new")
                git("add", ".")
                git("commit", "-qm", "test")

            git("init", "-q")
            for script in ("scripts/ci-cargo-cache.sh", "scripts/contracts/native_cache.py"):
                (root / script).parent.mkdir(parents=True, exist_ok=True)
                (root / script).write_bytes(Path(script).read_bytes())
            change("Cargo.toml")
            before = key()
            self.assertTrue(before.startswith("native-android-"))
            change("apps/apple/Sources/Shared.swift", "apps/ios/Screens/A.swift",
                   "apps/android/app/src/main/java/Screen.kt", "assets/brand/rendered/icon.png",
                   "docs/environments.md", "docs/clients.md", "apps/android/scripts/test-installed.sh",
                   "scripts/contracts/test_ci.py", "tools/harness/receipts.py",
                   "crates/sim/tests/all/home.rs", "crates/core/src/tests/home.rs")
            self.assertEqual(key(), before)
            for name in ("crates/core/src/lib.rs", "crates/core/src/ask/guidance.txt",
                         "assets/lists/vehicles.json", "crates/protocol/README.md", "vendor/new", "Cargo.toml",
                         ".cargo/config.toml", "Cargo.lock", "apps/android/scripts/build-core.sh",
                         ".github/workflows/ci.yml", "docs/new.md", "unexpected/input"):
                change(name)
                current = key()
                self.assertTrue(current)
                self.assertNotEqual(current, before, name)
                before = current
            self.assertNotEqual(key(RUSTFLAGS="-Copt-level=2"), before)
            self.assertNotEqual(key(VERSION="2"), before)
            self.assertNotEqual(key(ImageVersion="image-2"), before)
            self.assertTrue(key(GITHUB_JOB="android-test-apks", HOMEFELLOW_ANDROID_ABIS="x86_64")
                            .startswith("native-android-test-apks-"))
            main = dict(GITHUB_EVENT_NAME="push", GITHUB_REF="refs/heads/main")
            self.assertEqual(key(**main), before)
            self.assertIsNone(key(GITHUB_EVENT_NAME="push", GITHUB_REF="refs/heads/release/1.0"))
            self.assertTrue(key(GITHUB_JOB="android-arm32", HOMEFELLOW_ANDROID_ABIS="armeabi-v7a")
                            .startswith("native-android-arm32-"))
            mac = dict(GITHUB_JOB="macos", RUNNER_OS="macOS", RUNNER_ARCH="ARM64", OPENSSL_ROOT_DIR=tmp)
            self.assertTrue(key(**mac).startswith("native-macos-"))
            self.assertEqual(key(**mac), key(**mac, **main))
            self.assertIsNone(key(**(mac | {"OPENSSL_ROOT_DIR": ""})))
            ios = dict(GITHUB_JOB="ios-build", RUNNER_OS="macOS", RUNNER_ARCH="ARM64")
            self.assertNotEqual(key(**ios), key(**ios, **main))
            self.assertTrue(key(**ios, **main).startswith("native-ios-build-"))
            self.assertEqual(key("optimized", **ios), key(**ios, **main))
            self.assertIsNone(key("optimized", **ios, **main))
            for changes in (dict(HOMEFELLOW_ANDROID_ABIS="x86"), dict(ANDROID_NDK_VERSION="30"),
                            dict(HOMEFELLOW_VOICE_LOCAL="1"), dict(ImageVersion=""),
                            dict(GITHUB_EVENT_NAME="schedule"), dict(GITHUB_JOB="macos")):
                self.assertIsNone(key(**changes))
            (root / "Cargo.toml").write_text("dirty")
            self.assertIsNone(key())
            (root / "apps/android/app/src/main/jniLibs/other").mkdir(parents=True)
            with self.assertRaises(subprocess.CalledProcessError):
                key()

    def test_only_complete_native_outputs_can_skip_a_build(self):
        for job, triples in (("ios-build", ["aarch64-apple-ios-sim"]),
                             ("macos", ["aarch64-apple-darwin"]),
                             ("android", ["aarch64-linux-android"]),
                             ("android-arm32", ["armv7-linux-androideabi"]),
                             ("android-test-apks", ["x86_64-linux-android"])):
            with self.subTest(job=job), tempfile.TemporaryDirectory() as tmp, chdir(tmp):
                cache = Path.cwd() / "native"
                target = Path("target")
                paths = [target / triple / "release/libhomefellow_ffi.d" for triple in triples]
                if job in ("ios-build", "macos"):
                    paths.append(target / "debug/homefellow-mailbox.d")
                for path in paths:
                    self.assertFalse(native_cache.verified_dependencies(job, target))
                    path.parent.mkdir(parents=True)
                    path.write_text("lib: /repo/crates/ffi/src/lib.rs /repo/assets/lists/models.json")
                self.assertTrue(native_cache.verified_dependencies(job, target))
                paths[-1].write_text("unrecognized dep-info")
                self.assertFalse(native_cache.verified_dependencies(job, target))
                for excluded in ("apps/ios/App.swift", "docs/environments.md", "scripts/contracts/test_ci.py",
                                 "tools/harness/receipts.py", "crates/core/src/tests/home.rs",
                                 ".github/workflows/ci.yml", "scripts/ci-host.sh"):
                    paths[-1].write_text(f"lib: /repo/crates/ffi/src/../../../{excluded}")
                    self.assertFalse(native_cache.verified_dependencies(job, target), excluded)
                files = native_cache.outputs(job)
                for name in files:
                    name.parent.mkdir(parents=True, exist_ok=True)
                    name.write_text(str(name))
                    if name.name == "homefellow-mailbox":
                        name.chmod(0o700)
                (files[0].parent / "unrelated").touch()
                native_cache.stage(cache, "expected", files)
                self.assertEqual({p.relative_to(cache) for p in cache.rglob("*") if p.is_file()},
                                 {*files, Path("manifest.json")})
                for name in files:
                    name.unlink()
                self.assertFalse(native_cache.restore(cache, "other", files))
                for name in files:
                    cached = cache / name
                    mode = cached.stat().st_mode
                    cached.unlink()
                    self.assertFalse(native_cache.restore(cache, "expected", files))
                    cached.write_text("wrong")
                    cached.chmod(mode)
                    self.assertFalse(native_cache.restore(cache, "expected", files))
                    cached.write_text(str(name))
                self.assertFalse(any(name.exists() for name in files))
                self.assertTrue(native_cache.restore(cache, "expected", files))
                for name in files:
                    self.assertEqual(name.read_text(), str(name))
                files[-1].unlink()
                with self.assertRaises(ValueError):
                    native_cache.stage(cache, "expected", files)

    def test_only_same_repository_prs_can_reuse_verified_native_builds(self):
        workflow = Path(".github/workflows/ci.yml").read_text()
        gate = workflow.split("- &cargo-key", 1)[1].split("- &cargo-restore", 1)[0]
        self.assertIn("github.repository == 'Homefellow/homefellow'", gate)
        self.assertIn("github.event.pull_request.head.repo.full_name == github.repository", gate)
        self.assertIn("if: github.event_name == 'pull_request' && steps.cargo-key.outputs.native != ''", workflow)
        self.assertNotIn("restore-keys:", workflow)
        self.assertIn("if: steps.native-cache.outputs.cache-hit == 'true'", workflow)
        self.assertIn("if: steps.native-stage.outputs.ready == 'true'", workflow)
        self.assertEqual(workflow.count("path: ${{ runner.temp }}/native\n"), 3)
        for job in ("android", "android-test-apks", "ios-build", "macos"):
            block = re.split(r"^  \S", workflow.split(f"\n  {job}:\n", 1)[1], maxsplit=1, flags=re.M)[0]
            order = ["*cargo-key", "native-restore", "native-verify", "*cargo-restore",
                     "scripts/build-ffi.sh" if job in ("ios-build", "macos") else "android-core",
                     "native-stage", "native-save", "*cargo-prune"]
            positions = [block.index(step) for step in order]
            self.assertEqual(positions, sorted(positions))
        self.assertIn('if [ "${HF_NATIVE_HIT:-}" = true ]; then\n              sh scripts/assets.sh', workflow)
        self.assertIn("if: env.HF_NATIVE_HIT != 'true'", workflow)


class LocalRunners(unittest.TestCase):
    def test_compiled_cache_keeps_dependencies_but_no_debug_or_release_app(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            target = root / "target"
            env = dict(os.environ, HF_RUNNER_ENVIRONMENT="github-hosted", RUNNER_TEMP=temp,
                       CARGO_TARGET_DIR=str(target), GITHUB_JOB="ios-build")
            (root / "rust-toolchain.toml").write_bytes(Path("rust-toolchain.toml").read_bytes())
            for name in ("app", "dep"):
                folder = root / name
                folder.mkdir()
                (folder / "lib.rs").write_text("pub fn value() -> u8 { 1 }")
                manifest = f'[package]\nname = "{name}"\nversion = "1.0.0"\nedition = "2021"\n[lib]\npath = "lib.rs"\n'
                if name == "app":
                    manifest += '[dependencies]\ndep = { path = "../dep" }\n'
                (folder / "Cargo.toml").write_text(manifest)
            for flags in ([], ["--release"]):
                subprocess.run(["cargo", "build", "--offline", "--quiet", *flags],
                               cwd=root / "app", env=env, check=True)
            script = Path("scripts/ci-cargo-cache.sh").resolve()
            subprocess.run(["bash", script, "prune"], cwd=root / "app", env=env, check=True)
            for profile in ("debug", "release"):
                libs = {p.name.split("-")[0] for p in (target / profile / "deps").glob("*.rlib")}
                self.assertEqual(libs, {"libdep"})

    def test_mobile_checks_wait_for_both_profiles_and_propagate_either_failure(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            fake = base / "python3"
            fake.write_text("""#!/bin/bash
set -eu
test "$1" = tools/harness/ask_cards.py
test "$3" = tools/harness/apple_tests.py
case "$4" in
  phone) other=tablet ;;
  tablet) other=phone ;;
  *) exit 2 ;;
esac
echo "$*" > "$4"
for i in {1..80}; do
  if test -e "$other"; then
    echo done >> "$4"
    test "$4" != "$FAIL"
    exit
  fi
  sleep 0.025
done
exit 2
""")
            fake.chmod(0o700)
            for failure in ("", "phone", "tablet"):
                dest = base / (failure or "pass")
                dest.mkdir()
                env = dict(os.environ, FAIL=failure, RUNNER_ENVIRONMENT="self-hosted",
                           PATH=tmp + ":" + os.environ["PATH"])
                script = Path("tools/harness/apple_mobile.sh").resolve()
                run = subprocess.run(["bash", script, "test-sha", "out"], cwd=dest, env=env, timeout=10)
                self.assertEqual(run.returncode == 0, not failure)
                for name in ("phone", "tablet"):
                    line, done = (dest / name).read_text().splitlines()
                    self.assertEqual(done, "done")
                    self.assertIn(f"{name} --revision test-sha --output out/{name}.json", line)
                    self.assertEqual("--isolated-build" in line, name == "tablet")

    def test_hosted_mobile_profiles_run_in_order_and_preserve_both_results(self):
        script = Path("tools/harness/apple_mobile.sh").resolve()
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            fake = base / "python3"
            fake.write_text("""#!/bin/bash
set -eu
echo "start $4" >> events
if test "$4" = phone; then
  sleep 0.1
else
  test "${!#}" = --isolated-build
fi
echo "finish $4" >> events
test "$4" != "$FAIL"
""")
            fake.chmod(0o700)
            for failure in ("", "phone", "tablet"):
                dest = base / (failure or "pass")
                dest.mkdir()
                env = dict(os.environ, FAIL=failure, RUNNER_ENVIRONMENT="github-hosted",
                           PATH=tmp + ":" + os.environ["PATH"])
                run = subprocess.run(["bash", script, "test-sha", "out"], cwd=dest, env=env, timeout=10)
                self.assertEqual((dest / "events").read_text().splitlines(),
                                 ["start phone", "finish phone", "start tablet", "finish tablet"])
                self.assertEqual(run.returncode == 0, not failure)

    def test_only_replaced_pr_runs_are_cancelled(self):
        workflow = Path(".github/workflows/ci.yml").read_text()
        group = workflow.split("\nconcurrency:\n", 1)[1].split("\n\n", 1)[0]
        self.assertIn("github.event.pull_request.number || github.run_id", group)
        self.assertIn("cancel-in-progress: ${{ github.event_name == 'pull_request' }}", group)
        browser = workflow.split("\n  browser:\n", 1)[1].split("\n  android:\n", 1)[0]
        self.assertIn("max-parallel: 3", browser)
        self.assertIn("fail-fast: false", browser)

    def test_nightly_is_manual_until_enabled(self):
        nightly = Path(".github/workflows/nightly.yml").read_text()
        self.assertIn("\n  workflow_dispatch:", nightly)
        self.assertIn("\n  schedule:", nightly)
        jobs = re.split(r"^  ([\w-]+):\n", nightly.split("\njobs:\n")[1], flags=re.M)
        self.assertTrue({"clients", "sim-fuzz-and-scale", "cloudflare-workers"} <= set(jobs[1::2]))
        for job, body in zip(jobs[1::2], jobs[2::2]):
            self.assertIn("    if: github.event_name == 'workflow_dispatch' || "
                          "vars.HF_NIGHTLY_ENABLED == 'true'\n", body, job)

    def test_only_disposable_read_only_workflows(self):
        workflows = list(Path(".github/workflows").glob("*.y*ml"))
        self.assertEqual({p.name for p in workflows}, {"ci.yml", "nightly.yml", "bench-submissions.yml"})
        for path in workflows:
            workflow = path.read_text()
            self.assertIn("permissions:\n  contents: read\n", workflow)
            for forbidden in ("self-hosted", "pull_request_target", "secrets.", ": write", "HF_EXCHANGE",
                              "actions/cache@", "continue-on-error:", "workflow_run:"):
                self.assertNotIn(forbidden, workflow, path)
            for action in re.findall(r"\buses: (\S+)", workflow):
                if action.startswith("./"):
                    self.assertTrue(Path(action).is_file())
                elif action.startswith("actions/cache/"):
                    self.assertEqual(path.name, "ci.yml")
                    self.assertRegex(action, r"^actions/cache/(restore|save)@[0-9a-f]{40}$")
                else:
                    self.assertRegex(action, r"^actions/[\w-]+@[0-9a-f]{40}$")
            self.assertEqual(workflow.count("actions/checkout@"), workflow.count("persist-credentials: false"))
            for job, body in re.findall(r"^  ([\w-]+):\n((?:    [^\n]*\n|\n)+)", workflow.split("\njobs:\n")[1], re.M):
                if job in ("clients", "submissions"):
                    self.assertIn("uses: ./.github/workflows/", body)
                    continue
                pool = "macos-26" if job in ("ios-build", "ios", "macos") else "ubuntu-24.04"
                self.assertIn(f"runs-on: {pool}", body, (path, job))

    def test_queue_and_artifact_wiring(self):
        flow = Path(".github/workflows/ci.yml").read_text()
        self.assertIn("merge_group:\n    types: [checks_requested]", flow)
        self.assertIn("submissions:\n    uses: ./.github/workflows/bench-submissions.yml", flow)
        for artifact, count in (("apks", 2), ("tested-web", 3), ("first-release", 2)):
            self.assertEqual(flow.count("name: " + artifact + "-${{ github.run_attempt }}"), count)
        self.assertIn("scripts/test-household.sh first-release", flow)
        self.assertIn("needs.android-test-apks.outputs.manifest", flow)
        self.assertIn("android_artifact.py verify", flow)
        self.assertLess(flow.index("keep-ci-evidence.py"), flow.index("name: candidate-"))

    def test_android_install_verifies_both_abis_before_copying_either(self):
        from android_artifact import ARM, install, manifest
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            identity = ("b" * 40, dict(tree="a" * 40, id="14", attempt="2"), "ndk", "rust")
            expected = {}
            for job in ARM:
                source = root / f"arm-2-{job}"
                for name in native_cache.outputs(job):
                    (source / name).parent.mkdir(parents=True, exist_ok=True)
                    (source / name).write_text(job)
                expected[job] = manifest(source, *identity, native_cache.outputs(job))
            dest = root / "checkout"
            with self.assertRaises(ValueError):
                install(root, dest, identity, expected | {"android-arm32": expected["android"]})
            self.assertFalse(dest.exists())
            install(root, dest, identity, expected)
            app = dest / "apps/android/app"
            self.assertEqual((app / "build/generated/uniffi/uniffi/homefellow_ffi/homefellow_ffi.kt").read_text(), "android")
            for abi, job in (("arm64-v8a", "android"), ("armeabi-v7a", "android-arm32")):
                self.assertEqual((app / "src/main/jniLibs" / abi / "libhomefellow_ffi.so").read_text(), job)

    def test_android_artifact_requires_exact_run_and_both_apks(self):
        from android_artifact import APKS, manifest
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            context = dict(tree="a" * 40, id="14", attempt="1")
            for name in APKS:
                path = root / name
                path.parent.mkdir(parents=True)
                path.write_text(name)
            args = ["b" * 40, context, "ndk", "rust"]
            expected = manifest(root, *args)
            for field in context:
                self.assertNotEqual(expected, manifest(root, args[0], dict(context, **{field: "other"}), *args[2:]))
            for i in (0, 2, 3):
                changed = args.copy()
                changed[i] = "other"
                self.assertNotEqual(expected, manifest(root, *changed))
            for name in APKS:
                (root / name).write_bytes(b"other")
                self.assertNotEqual(expected, manifest(root, *args))
                (root / name).unlink()
                with self.assertRaises(FileNotFoundError):
                    manifest(root, *args)
                (root / name).write_text(name)
