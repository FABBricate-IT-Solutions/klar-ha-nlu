#!/usr/bin/env python3
"""The aggregate gate `release-gates` and the workflow wiring around it."""

from __future__ import annotations

import json
import os
import re
import subprocess
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[1]
WORKFLOWS = ROOT / ".github" / "workflows"


def workflow(name: str) -> dict:
    return yaml.safe_load((WORKFLOWS / name).read_text(encoding="utf-8"))


def gate_step() -> dict:
    steps = [step for step in workflow("ci.yml")["jobs"]["release-gates"]["steps"] if "run" in step]
    if len(steps) != 1:
        raise AssertionError(f"release-gates must have exactly one run step, found {len(steps)}")
    return steps[0]


def run_gate(needs: dict) -> subprocess.CompletedProcess[str]:
    """Run the shell of the release-gates step the way the runner does, with a `needs` context."""
    env = dict(os.environ, NEEDS=json.dumps(needs))
    return subprocess.run(
        ["bash", "--noprofile", "--norc", "-eo", "pipefail", "-c", gate_step()["run"]],
        env=env,
        capture_output=True,
        text=True,
        check=False,
    )


class ReleaseGatesStepTests(unittest.TestCase):
    def test_passes_when_every_needed_job_succeeded(self) -> None:
        done = run_gate({"test": {"result": "success", "outputs": {}}, "web": {"result": "success", "outputs": {}}})
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn("test: success", done.stdout)

    def test_fails_and_names_the_job_that_did_not_succeed(self) -> None:
        for result in ("failure", "cancelled", "skipped"):
            with self.subTest(result=result):
                done = run_gate({"test": {"result": "success"}, "datasets": {"result": result}})
                self.assertNotEqual(done.returncode, 0, done.stdout)
                self.assertIn("not successful: datasets", done.stderr)
                self.assertNotIn("test,", done.stderr)


class CiWorkflowTests(unittest.TestCase):
    def setUp(self) -> None:
        self.jobs = workflow("ci.yml")["jobs"]
        self.gate = self.jobs["release-gates"]

    def test_release_gates_needs_every_other_job(self) -> None:
        others = sorted(job for job in self.jobs if job != "release-gates")
        self.assertEqual(sorted(self.gate["needs"]), others, "a ci.yml job is not listed under release-gates.needs")

    def test_release_gates_runs_after_failures_with_the_needs_context(self) -> None:
        self.assertEqual(self.gate["if"], "always()")
        self.assertEqual(gate_step()["env"], {"NEEDS": "${{ toJSON(needs) }}"})

    def test_no_job_can_be_skipped_by_a_condition(self) -> None:
        for job_id, job in self.jobs.items():
            if job_id != "release-gates":
                self.assertNotIn("if", job, f"{job_id}: a skipped job fails release-gates")

    def test_dataset_job_runs_the_ignored_full_tier_explicitly(self) -> None:
        job = self.jobs["datasets"]
        self.assertEqual(job["name"], "dataset-suites")
        run = " ".join(step.get("run", "") for step in job["steps"])
        self.assertIn("--profile ci-datasets", run)
        self.assertIn("--run-ignored all", run)
        self.assertIn("binary(voice_suite)", run)
        self.assertNotIn("--test voice_suite", run)

    def test_jobs_reuse_the_single_build_per_arch(self) -> None:
        self.assertEqual(workflow("ci.yml")["env"]["CARGO_INCREMENTAL"], "0")
        build = " ".join(step.get("run", "") for step in self.jobs["build"]["steps"])
        build_arm64 = " ".join(step.get("run", "") for step in self.jobs["build-arm64"]["steps"])
        self.assertIn("cargo nextest archive --locked --cargo-profile gate", build)
        self.assertIn("--target x86_64-unknown-linux-musl", build)
        self.assertIn("--archive-file klar-tests.tar.zst", build)
        self.assertIn("cargo build --profile gate --locked --target aarch64-unknown-linux-musl --bin klar", build_arm64)
        self.assertNotIn("nextest", build_arm64)
        self.assertNotIn("dockerfile-root", self.jobs)
        for job_id in ("test", "datasets", "budget"):
            job = self.jobs[job_id]
            run = " ".join(step.get("run", "") for step in job["steps"])
            self.assertEqual(job["needs"], ["build"], job_id)
            self.assertIn("--archive-file archives/klar-tests.tar.zst", run, job_id)
            self.assertIn("--workspace-remap", run, job_id)
            self.assertNotIn("cargo nextest archive", run, job_id)
            self.assertFalse(
                any(str(step.get("uses", "")).startswith("Swatinem/rust-cache@") for step in job["steps"]),
                f"{job_id} still compiles",
            )
            self.assertFalse(
                any(str(step.get("uses", "")).startswith("dtolnay/rust-toolchain@") for step in job["steps"]),
                f"{job_id} does not need rust-toolchain to run a nextest archive",
            )
        generated_job = self.jobs["generated"]
        self.assertEqual(generated_job["needs"], ["build"])
        self.assertTrue(
            any(step.get("with", {}).get("name") == "ci-export-web-contract" for step in generated_job["steps"]),
            "generated should reuse the pre-built export_web_contract binary",
        )
        for job_id in ("web-smoke", "benchmark"):
            job = self.jobs[job_id]
            self.assertIn("build", job["needs"], job_id)
            self.assertTrue(
                any(step.get("with", {}).get("name") == "ci-klar-linux-x86_64" for step in job["steps"]),
                f"{job_id} should reuse ci-klar-linux-x86_64",
            )
            self.assertFalse(
                any(str(step.get("uses", "")).startswith("Swatinem/rust-cache@") for step in job["steps"]),
                f"{job_id} still compiles",
            )
        package_job = self.jobs["release-targets"]
        self.assertEqual(package_job["needs"], ["build", "build-arm64", "web"])
        self.assertTrue(
            any(str(step.get("uses", "")).startswith("aquasecurity/trivy-action@") for step in package_job["steps"]),
            "release-targets should scan local images with Trivy",
        )

    def test_rust_jobs_do_not_share_a_cache_key(self) -> None:
        keys: dict[str, str] = {}
        for name in ("ci.yml", "language-parity.yml"):
            for job_id, job in workflow(name)["jobs"].items():
                for step in job.get("steps", []):
                    if str(step.get("uses", "")).startswith("Swatinem/rust-cache@"):
                        keys[f"{name}:{job_id}"] = step["with"]["shared-key"]
        self.assertEqual(sorted(keys), ["ci.yml:build", "ci.yml:build-arm64", "ci.yml:clippy", "language-parity.yml:parity"])
        self.assertEqual(len(set(keys.values())), len(keys), keys)


class RequiredCheckNameTests(unittest.TestCase):
    def test_cut_release_checks_are_job_names(self) -> None:
        script = (ROOT / "scripts" / "cut-release.sh").read_text(encoding="utf-8")
        block = re.search(r"^REQUIRED_CHECKS=\(\n(.*?)^\)", script, flags=re.M | re.S)
        self.assertIsNotNone(block)
        required = block.group(1).split()
        self.assertEqual(len(required), 10)
        names = {
            job.get("name", job_id)
            for file in ("ci.yml", "security.yml", "validate.yml")
            for job_id, job in workflow(file)["jobs"].items()
        }
        self.assertEqual([name for name in required if name not in names], [])


if __name__ == "__main__":
    unittest.main()
