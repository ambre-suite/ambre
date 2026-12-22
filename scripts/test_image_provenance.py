#!/usr/bin/env python3
"""What `image_provenance.py` refuses, and what it lets through.

Each test plants one breach into the release workflow or the recipe of the tree
and asserts the fault, so a gate that reads nothing fails here. The
verification runs against a recording runner: no test calls `gh` or `docker`.

Run: `just test-scripts`, or `python3 -m unittest discover -s scripts`.
"""

from __future__ import annotations

import copy
import sys
import tempfile
import unittest
from pathlib import Path

import yaml

sys.path.insert(0, str(Path(__file__).resolve().parent))

import image_provenance as ip  # noqa: E402  -- the module under test

RELEASE = yaml.safe_load((ip.WORKFLOWS / ip.RELEASE).read_text())
JUSTFILE = ip.JUSTFILE.read_text()
DIGEST = "sha256:" + "a" * 64
COMMIT = "b" * 40
TAG = "refs/tags/v0.1.0"
LIST = [(f"ghcr.io/ambre-suite/ambre/{t}@{DIGEST}", t) for t in ("relay", "sfu", "web", "init")]
# A directory of its own, so no test writes into the tree.
ARCHIVES = Path(tempfile.mkdtemp()) / "archives"


def release() -> dict:
    return copy.deepcopy(RELEASE)


def attest_step(workflow: dict) -> dict:
    return next(s for s in workflow["jobs"]["images"]["steps"] if ip.uses(s).startswith(ip.ATTEST))


def faults(workflow: dict, justfile: str = JUSTFILE) -> list[str]:
    return (
        ip.check_workflow("release.yml", workflow)
        + ip.check_install(workflow, justfile)
        + ip.check_publishing(workflow)
        + ip.check_registry_install(workflow, justfile)
    )


class Recorder:
    """A runner that records each command and fails the ones it is told to."""

    def __init__(self, failing: str = "") -> None:
        self.calls: list[list[str]] = []
        self.failing = failing

    def __call__(self, cmd: list[str]) -> int:
        self.calls.append(cmd)
        return 1 if self.failing and any(self.failing in part for part in cmd) else 0


class TheTree(unittest.TestCase):
    def test_the_workflows_and_the_recipe_of_the_tree_hold(self) -> None:
        self.assertEqual(ip.check(), 0)

    def test_the_release_holds_with_no_fault(self) -> None:
        self.assertEqual(faults(release()), [])


class Attestation(unittest.TestCase):
    def test_an_image_pushed_with_no_attestation_fails(self) -> None:
        w = release()
        w["jobs"]["images"]["steps"].remove(attest_step(w))
        self.assertTrue(any("no attestation of its digest" in f for f in faults(w)))

    def test_an_attestation_of_another_digest_fails(self) -> None:
        w = release()
        attest_step(w)["with"]["subject-digest"] = "${{ steps.other.outputs.digest }}"
        self.assertTrue(any("no attestation of its digest" in f for f in faults(w)))

    def test_an_attestation_kept_off_the_registry_fails(self) -> None:
        w = release()
        del attest_step(w)["with"]["push-to-registry"]
        self.assertTrue(any("stays off the registry" in f for f in faults(w)))

    def test_an_attestation_action_pinned_by_a_tag_fails(self) -> None:
        w = release()
        attest_step(w)["uses"] = "actions/attest-build-provenance@v4"
        self.assertTrue(any("names no commit" in f for f in faults(w)))

    def test_a_push_outside_build_push_action_fails(self) -> None:
        w = release()
        w["jobs"]["chart"]["steps"].append({"run": "docker push ghcr.io/x/y:z"})
        self.assertTrue(any("outside docker/build-push-action" in f for f in faults(w)))

    def test_a_pushing_step_with_no_id_fails(self) -> None:
        w = release()
        build = next(s for s in w["jobs"]["images"]["steps"] if ip.pushes(s))
        del build["id"]
        self.assertTrue(any("has no id" in f for f in faults(w)))


class OtherPushes(unittest.TestCase):
    """`SRV-354`, audit `W619`: each other way to push an image fails."""

    def test_each_push_outside_build_push_action_fails(self) -> None:
        for run in (
            "docker buildx build --push -t ghcr.io/x/y .",
            "docker buildx build --output type=registry .",
            "oras push ghcr.io/x/y:z file",
            "crane copy a b",
            "skopeo copy docker://a docker://b",
        ):
            with self.subTest(run=run):
                w = release()
                w["jobs"]["chart-test"]["steps"].append({"run": run})
                self.assertTrue(any("outside docker/build-push-action" in f for f in faults(w)))


class ChartAttestation(unittest.TestCase):
    """`SRV-403`, audit `W619`: the chart of a release carries its provenance."""

    def chart_attest(self, w: dict) -> dict:
        return next(s for s in w["jobs"]["chart"]["steps"] if ip.uses(s).startswith(ip.ATTEST))

    def test_a_chart_pushed_with_no_attestation_fails(self) -> None:
        w = release()
        w["jobs"]["chart"]["steps"].remove(self.chart_attest(w))
        self.assertTrue(any("job chart: the image of step chart is pushed with no attestation" in f for f in faults(w)))

    def test_a_chart_pushed_from_a_step_with_no_id_fails(self) -> None:
        w = release()
        push = next(s for s in w["jobs"]["chart"]["steps"] if ip.CHART_PUSH in str(s.get("run", "")))
        del push["id"]
        self.assertTrue(any("has no id" in f for f in faults(w)))


class Publishing(unittest.TestCase):
    """`SRV-404`, `SRV-405`, audit `W620`: a release publishes a commit of `main`, under its environment."""

    def test_a_release_with_no_ancestry_check_fails(self) -> None:
        w = release()
        del w["jobs"]["ancestry"]
        self.assertTrue(any("does not hold" in f for f in faults(w)))

    def test_a_job_that_runs_before_the_ancestry_check_fails(self) -> None:
        w = release()
        w["jobs"]["images"]["needs"] = []
        self.assertTrue(any("job images: runs before the ancestry" in f for f in faults(w)))

    def test_a_publishing_job_outside_the_environment_fails(self) -> None:
        for job in ("client-digest", "images", "chart"):
            with self.subTest(job=job):
                w = release()
                del w["jobs"][job]["environment"]
                self.assertTrue(any(f"job {job}: publishes outside" in f for f in faults(w)))


class ClientAudit(unittest.TestCase):
    """`ZK-064`, audit `W610`: the chart test audits the client of the web image first."""

    def test_a_recipe_with_no_audit_fails(self) -> None:
        justfile = "\n".join(line for line in JUSTFILE.splitlines() if ip.AUDIT not in line)
        self.assertTrue(any("before" in f and ip.AUDIT in f for f in faults(release(), justfile)))

    def test_a_job_that_fetches_no_manifest_fails(self) -> None:
        w = release()
        w["jobs"]["chart-test"]["steps"] = [
            s for s in w["jobs"]["chart-test"]["steps"] if ip.MANIFEST_FETCH not in str(s.get("run", ""))
        ]
        self.assertTrue(any("fetches no published manifest" in f for f in faults(w)))


class SigningToken(unittest.TestCase):
    def test_a_pushing_job_with_no_signing_token_fails(self) -> None:
        w = release()
        del w["jobs"]["images"]["permissions"]["id-token"]
        self.assertTrue(any("cannot sign: no id-token" in f for f in faults(w)))

    def test_a_job_that_pushes_no_image_and_signs_fails(self) -> None:
        w = release()
        w["jobs"]["chart-test"]["permissions"]["id-token"] = "write"
        self.assertTrue(any("job chart-test: the job pushes no image and holds id-token" in f for f in faults(w)))

    def test_a_signing_grant_to_every_job_fails(self) -> None:
        w = release()
        w["permissions"] = "write-all"
        self.assertTrue(any("to every job" in f for f in faults(w)))


class InstallPath(unittest.TestCase):
    def test_a_release_with_no_chart_test_fails(self) -> None:
        w = release()
        del w["jobs"]["chart-test"]
        self.assertTrue(any("no chart test verifies" in f for f in faults(w)))

    def test_a_chart_pushed_before_the_chart_test_fails(self) -> None:
        w = release()
        w["jobs"]["chart"]["needs"] = ["client-digest", "images"]
        self.assertTrue(any("pushed before the chart test" in f for f in faults(w)))

    def test_a_job_step_that_loads_an_image_itself_fails(self) -> None:
        w = release()
        w["jobs"]["chart-test"]["steps"].append({"run": "docker pull ghcr.io/x/y@" + DIGEST})
        self.assertTrue(any("loads an image outside" in f for f in faults(w)))

    def test_a_recipe_that_loads_before_it_verifies_fails(self) -> None:
        body = "\n".join(ip.recipe(JUSTFILE, ip.RECIPE))
        load = next(line for line in body.splitlines() if "kind load" in line)
        planted = body.replace(load + "\n", "").replace("    set -euo pipefail\n", "    set -euo pipefail\n" + load + "\n")
        self.assertTrue(any("before" in f for f in faults(release(), JUSTFILE.replace(body, planted))))

    def test_a_recipe_that_pulls_by_itself_fails(self) -> None:
        body = "\n".join(ip.recipe(JUSTFILE, ip.RECIPE))
        planted = body + "\n    docker pull ghcr.io/x/y:latest"
        self.assertTrue(any("outside" in f for f in faults(release(), JUSTFILE.replace(body, planted))))

    def test_a_recipe_that_loads_an_image_by_its_name_fails(self) -> None:
        body = "\n".join(ip.recipe(JUSTFILE, ip.RECIPE))
        planted = body + "\n    kind load docker-image --name ambre-chart ambre-relay:local"
        self.assertTrue(any("by its name" in f for f in faults(release(), JUSTFILE.replace(body, planted))))

    def test_a_recipe_that_loads_no_archive_fails(self) -> None:
        body = "\n".join(ip.recipe(JUSTFILE, ip.RECIPE))
        planted = body.replace(ip.LOAD_ARCHIVE, "true")
        self.assertTrue(any("loads no archive" in f for f in faults(release(), JUSTFILE.replace(body, planted))))

    def test_a_pull_that_writes_no_archive_fails(self) -> None:
        body = "\n".join(ip.recipe(JUSTFILE, ip.RECIPE))
        planted = body.replace(' --archives "$archives"', "")
        self.assertNotEqual(planted, body)
        self.assertTrue(any("no `--archives`" in f for f in faults(release(), JUSTFILE.replace(body, planted))))

    def test_a_recipe_that_never_verifies_fails(self) -> None:
        body = "\n".join(ip.recipe(JUSTFILE, ip.RECIPE))
        planted = body.replace(ip.PULL, "scripts/other.py")
        self.assertTrue(any("never runs" in f for f in faults(release(), JUSTFILE.replace(body, planted))))


class Verification(unittest.TestCase):
    def test_the_call_pins_the_repository_the_workflow_the_ref_and_the_commit(self) -> None:
        cmd = ip.verify_command(LIST[0][0], TAG, COMMIT)
        self.assertEqual(cmd[:4], ["gh", "attestation", "verify", f"oci://{LIST[0][0]}"])
        pairs = dict(zip(cmd[4::2], cmd[5::2]))
        self.assertEqual(pairs["--repo"], "ambre-suite/ambre")
        self.assertEqual(pairs["--signer-workflow"], "ambre-suite/ambre/.github/workflows/release.yml")
        self.assertEqual(pairs["--source-ref"], TAG)
        self.assertEqual(pairs["--source-digest"], COMMIT)
        self.assertIn("--bundle-from-oci", cmd)
        self.assertIn("--deny-self-hosted-runners", cmd)

    def test_a_tag_with_no_digest_fails_before_any_call(self) -> None:
        with self.assertRaises(SystemExit):
            ip.images("ghcr.io/ambre-suite/ambre/relay:v0.1.0\n")

    def test_an_empty_list_fails(self) -> None:
        with self.assertRaises(SystemExit):
            ip.images("\n")

    def test_the_list_names_each_image(self) -> None:
        text = "".join(ref + "\n" for ref, _ in LIST)
        self.assertEqual(ip.images(text), LIST)

    def test_one_refusal_pulls_no_image(self) -> None:
        run = Recorder(failing="oci://ghcr.io/ambre-suite/ambre/web@")
        self.assertEqual(ip.pull(LIST, TAG, COMMIT, ARCHIVES, run), 1)
        self.assertFalse([c for c in run.calls if c[0] == "docker"])
        self.assertEqual(len(run.calls), len(LIST))

    def test_every_image_verifies_before_the_first_pull(self) -> None:
        run = Recorder()
        self.assertEqual(ip.pull(LIST, TAG, COMMIT, ARCHIVES, run), 0)
        first_pull = next(i for i, c in enumerate(run.calls) if c[0] == "docker")
        self.assertEqual([c[0] for c in run.calls[:first_pull]], ["gh"] * len(LIST))
        self.assertIn(["docker", "pull", "--platform", "linux/amd64", LIST[0][0]], run.calls)
        self.assertIn(["docker", "tag", LIST[0][0], "ambre-relay:local"], run.calls)


class Archive(unittest.TestCase):
    """`pull` hands kind an archive of one platform, never the name of a pulled index."""

    def setUp(self) -> None:
        self.dir = Path(tempfile.mkdtemp()) / "archives"

    def docker(self, run: Recorder) -> list[list[str]]:
        return [c[1:] for c in run.calls if c[0] == "docker"]

    def test_each_image_is_pulled_tagged_then_saved_for_one_platform(self) -> None:
        run = Recorder()
        self.assertEqual(ip.pull(LIST, TAG, COMMIT, self.dir, run), 0)
        self.assertTrue(self.dir.is_dir())
        expected = []
        for ref, name in LIST:
            expected += [
                ["pull", "--platform", "linux/amd64", ref],
                ["tag", ref, f"ambre-{name}:local"],
                ["save", "--platform", "linux/amd64", "-o", str(self.dir / f"ambre-{name}.tar"), f"ambre-{name}:local"],
            ]
        self.assertEqual(self.docker(run), expected)

    def test_an_engine_without_the_platform_flag_saves_the_whole_image(self) -> None:
        # The pull carries the flag too, so this engine refuses the flag on a save alone.
        calls = []

        def engine(cmd: list[str]) -> int:
            calls.append(cmd)
            return 1 if cmd[:2] == ["docker", "save"] and "--platform" in cmd else 0

        self.assertEqual(ip.pull(LIST[:1], TAG, COMMIT, self.dir, engine), 0)
        saves = [c for c in calls if c[:2] == ["docker", "save"]]
        self.assertEqual(saves[1], ["docker", "save", "-o", str(self.dir / "ambre-relay.tar"), "ambre-relay:local"])

    def test_a_save_that_fails_twice_fails_the_pull(self) -> None:
        run = Recorder(failing="save")
        self.assertEqual(ip.pull(LIST, TAG, COMMIT, self.dir, run), 1)
        self.assertEqual(len([c for c in run.calls if c[:2] == ["docker", "save"]]), 2)

    def test_the_command_line_names_the_archive_directory(self) -> None:
        with tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False) as f:
            f.write(LIST[0][0] + "\n")
        run = Recorder()
        argv = ["pull", f.name, "--source-ref", TAG, "--source-digest", COMMIT, "--archives", str(self.dir)]
        self.assertEqual(ip.main(argv, run), 0)
        self.assertIn(str(self.dir / "ambre-relay.tar"), run.calls[-1])
        self.assertEqual(ip.main(argv[:6], run), 2)
        Path(f.name).unlink()

    def test_a_ref_other_than_a_release_tag_fails_before_any_call(self) -> None:
        run = Recorder()
        with self.assertRaises(SystemExit):
            ip.pull(LIST, "refs/heads/main", COMMIT, ARCHIVES, run)
        self.assertEqual(run.calls, [])

    def test_a_short_commit_fails_before_any_call(self) -> None:
        run = Recorder()
        with self.assertRaises(SystemExit):
            ip.verify(LIST, TAG, "b" * 7, run)
        self.assertEqual(run.calls, [])

    def test_a_failed_verification_exits_non_zero_from_the_command_line(self) -> None:
        with tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False) as f:
            f.write(LIST[0][0] + "\n")
        run = Recorder(failing="gh")
        self.assertEqual(ip.main(["verify", f.name, "--source-ref", TAG, "--source-digest", COMMIT], run), 1)
        Path(f.name).unlink()


CHART = f"ghcr.io/ambre-suite/charts/ambre@{DIGEST}"
VERSION = "0.1.0"


def registry_recipe(justfile: str, edit) -> str:
    """The justfile with the body of `chart-test-registry` passed through `edit`."""
    lines = justfile.splitlines()
    start = next(i for i, line in enumerate(lines) if line.startswith(f"{ip.REGISTRY_RECIPE} "))
    end = next(i for i in range(start + 1, len(lines)) if lines[i] and not lines[i][0].isspace())
    return "\n".join(lines[: start + 1] + edit(lines[start + 1 : end]) + lines[end:])


class Pulled:
    """A capturing runner that reports one digest for `helm pull`."""

    def __init__(self, digest: str | None, status: int = 0) -> None:
        self.calls: list[list[str]] = []
        self.out = f"Pulled: x\nDigest: {digest}\n" if digest else "Pulled: x\n"
        self.status = status

    def __call__(self, cmd: list[str]) -> tuple[int, str]:
        self.calls.append(cmd)
        return self.status, self.out


class RegistryInstall(unittest.TestCase):
    """`SRV-450`: the release installs the pushed chart from the registry."""

    def test_a_release_with_no_registry_install_fails(self) -> None:
        w = release()
        del w["jobs"]["chart-test-release"]
        self.assertTrue(any("no cluster installs the pushed chart" in f for f in faults(w)))

    def test_an_install_that_does_not_wait_for_the_chart_job_fails(self) -> None:
        w = release()
        w["jobs"]["chart-test-release"]["needs"] = ["images"]
        self.assertTrue(any("before the chart job pushes it" in f for f in faults(w)))

    def test_a_job_that_fetches_no_chart_list_fails(self) -> None:
        w = release()
        for s in w["jobs"]["chart-test-release"]["steps"]:
            if ip.CHART_FETCH in str(s.get("run", "")):
                s["run"] = s["run"].replace(ip.CHART_FETCH, "")
        self.assertTrue(any("fetches no `ambre-chart.txt`" in f for f in faults(w)))

    def test_a_job_step_that_installs_by_itself_fails(self) -> None:
        w = release()
        w["jobs"]["chart-test-release"]["steps"].append({"run": "helm install ambre oci://x --version 1.0.0"})
        self.assertTrue(any("outside `just chart-test-registry`" in f for f in faults(w)))

    def test_a_recipe_that_installs_before_it_verifies_fails(self) -> None:
        def edit(body: list[str]) -> list[str]:
            return [line for line in body if ip.CHART_PULL not in line]

        found = faults(release(), registry_recipe(JUSTFILE, edit))
        self.assertTrue(any("never runs" in f for f in found))
        self.assertTrue(any("before `scripts/image_provenance.py chart-pull` verifies it" in f for f in found))

    def test_a_recipe_that_installs_from_the_registry_by_name_fails(self) -> None:
        def edit(body: list[str]) -> list[str]:
            return body + ["    helm install ambre oci://ghcr.io/ambre-suite/charts/ambre --version 0.1.0"]

        self.assertTrue(any("other than the archive" in f for f in faults(release(), registry_recipe(JUSTFILE, edit))))

    def test_a_recipe_that_pulls_the_chart_by_itself_fails(self) -> None:
        def edit(body: list[str]) -> list[str]:
            return body + ["    helm pull oci://ghcr.io/ambre-suite/charts/ambre --version 0.1.0"]

        self.assertTrue(any("pulls the chart outside" in f for f in faults(release(), registry_recipe(JUSTFILE, edit))))

    def test_a_recipe_that_loads_an_image_into_kind_fails(self) -> None:
        def edit(body: list[str]) -> list[str]:
            return body + ["    kind load image-archive --name ambre-chart x.tar"]

        self.assertTrue(any("must pull from the registry" in f for f in faults(release(), registry_recipe(JUSTFILE, edit))))

    def test_the_pull_names_the_version_and_follows_every_verification(self) -> None:
        run, capture = Recorder(), Pulled(DIGEST)
        dest = Path(tempfile.mkdtemp())
        self.assertEqual(ip.chart_pull([*LIST, (CHART, "ambre")], TAG, COMMIT, VERSION, dest, run, capture), 0)
        self.assertEqual(len(run.calls), len(LIST) + 1)
        self.assertTrue(all(c[:3] == ["gh", "attestation", "verify"] for c in run.calls))
        self.assertIn(f"oci://{CHART}", {c[3] for c in run.calls})
        self.assertEqual(
            capture.calls,
            [["helm", "pull", "oci://ghcr.io/ambre-suite/charts/ambre", "--version", VERSION, "--destination", str(dest)]],
        )

    def test_one_refusal_pulls_no_chart(self) -> None:
        capture = Pulled(DIGEST)
        dest = Path(tempfile.mkdtemp())
        self.assertEqual(ip.chart_pull([*LIST, (CHART, "ambre")], TAG, COMMIT, VERSION, dest, Recorder("gh"), capture), 1)
        self.assertEqual(capture.calls, [])

    def test_a_chart_of_another_digest_fails_and_is_deleted(self) -> None:
        dest = Path(tempfile.mkdtemp())
        archive = dest / f"ambre-{VERSION}.tgz"
        archive.write_text("replaced")
        other = Pulled("sha256:" + "c" * 64)
        self.assertEqual(ip.chart_pull([(CHART, "ambre")], TAG, COMMIT, VERSION, dest, Recorder(), other), 1)
        self.assertFalse(archive.exists())

    def test_a_pull_that_names_no_digest_fails(self) -> None:
        dest = Path(tempfile.mkdtemp())
        self.assertEqual(ip.chart_pull([(CHART, "ambre")], TAG, COMMIT, VERSION, dest, Recorder(), Pulled(None)), 1)

    def test_a_failed_pull_fails(self) -> None:
        dest = Path(tempfile.mkdtemp())
        self.assertEqual(ip.chart_pull([(CHART, "ambre")], TAG, COMMIT, VERSION, dest, Recorder(), Pulled(DIGEST, 1)), 1)

    def test_a_list_with_no_chart_fails_before_any_call(self) -> None:
        run, capture = Recorder(), Pulled(DIGEST)
        with self.assertRaises(SystemExit):
            ip.chart_pull(LIST, TAG, COMMIT, VERSION, Path(tempfile.mkdtemp()), run, capture)
        self.assertEqual(run.calls + capture.calls, [])

    def test_a_version_that_is_not_semantic_fails_before_any_call(self) -> None:
        run, capture = Recorder(), Pulled(DIGEST)
        with self.assertRaises(SystemExit):
            ip.chart_pull([(CHART, "ambre")], TAG, COMMIT, "latest", Path(tempfile.mkdtemp()), run, capture)
        self.assertEqual(run.calls + capture.calls, [])

    def test_the_command_line_names_the_version_and_the_destination(self) -> None:
        with tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False) as f:
            f.write(f"{LIST[0][0]}\n{CHART}\n")
        dest = Path(tempfile.mkdtemp())
        capture = Pulled(DIGEST)
        argv = ["chart-pull", f.name, "--source-ref", TAG, "--source-digest", COMMIT, "--version", VERSION, "--dest", str(dest)]
        self.assertEqual(ip.main(argv, Recorder(), capture), 0)
        self.assertEqual(capture.calls[0][4], VERSION)
        Path(f.name).unlink()


if __name__ == "__main__":
    unittest.main()
