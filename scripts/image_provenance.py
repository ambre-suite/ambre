#!/usr/bin/env python3
"""The provenance of the images of a release: its gate, and its verification.

A release pushes the images of the relay, the SFU, the client and the store
preparation (`SRV-308`). An operator who pulls one must prove which commit and
which workflow built it. Each job that pushes an image therefore attests the
digest it pushed, signed through the OIDC token of the job, and pushes the
attestation to the registry beside the image.

`check` reads each workflow under `.github/workflows/` and the `justfile`, and
fails on each of these:

* a workflow that grants `id-token` or `attestations` to every job (`SRV-355`);
* a job that pushes an image and attests no digest of it with
  `actions/attest-build-provenance`, pinned by a commit, pushed to the registry
  (`SRV-354`);
* a job that pushes an image outside `docker/build-push-action`, whose digest
  no step can name: `docker push`, a `buildx` build with `--push` or a
  registry output, `oras`, `crane` or `skopeo` (`SRV-354`);
* a job that pushes a chart with `helm push` from a step with no id, or with
  no attestation of the digest that step writes to its outputs (`SRV-403`);
* a job that holds `id-token: write` or `attestations: write` and pushes no
  image, or a job that pushes one and lacks either (`SRV-355`);
* a release whose chart test does not verify the images, or a chart pushed
  before that test passes (`SRV-356`);
* a chart test of a release that loads or pulls an image before the
  verification of `pull`, or pulls one outside it (`SRV-356`);
* a chart test of a release that loads an image into kind by its name, or
  loads no archive of `pull` (`SRV-376`);
* a chart test of a release that installs the chart before it audits the
  client files of the web image against the published manifest, or a job of
  it that fetches no manifest (`ZK-064`);
* a release with no job that refuses a commit `main` does not hold, or a job
  that runs before it (`SRV-404`);
* a job of a release that writes the release or the registry outside the
  environment `release` (`SRV-405`);
* a release with no job, after the chart job, that installs the pushed chart
  from the archive of `chart-pull`, or a node that does not pull each image
  from the registry itself (`SRV-450`).

`verify LIST --source-ref REF --source-digest SHA` verifies each image of LIST,
one `registry/repository/name@sha256:...` per line, as `ambre-images.txt` on a
release lists them. `pull` with the same arguments and `--archives DIR`
verifies every image first, then pulls each one by its digest and tags it
`ambre-<name>:local`, the name the values of the chart test read. It then
writes each one into `DIR/ambre-<name>.tar` with `docker save`, for the
platform of the release alone, and the recipe hands each archive to
`kind load image-archive`. A line that names a tag and no digest fails before
any call: a tag moves, a digest does not.

Why an archive, and why one platform (`SRV-376`): under the containerd image
store of Docker, a pulled image is the index of the registry. That index also
names the provenance manifest of `docker/build-push-action`, whose blobs the
pull never fetches. `kind load docker-image` then exports the whole index, and
the import on the node fails on a missing blob. `docker save --platform` writes
the one manifest the pull fetched. An engine older than that flag has no such
store, so a plain `docker save` is its fallback.

The verification is `gh attestation verify`, against this repository, the
release workflow, the ref and the commit of the release. It reads the bundle
from the registry, so the check proves the attestation travels with the image.

`chart-pull LIST --source-ref REF --source-digest SHA --version V --dest DIR`
runs after the chart is pushed (`SRV-450`). LIST holds the images and the one
line of `ambre-chart.txt`. It verifies every line first, then pulls the chart
at version V into DIR with `helm pull`. The digest that `helm pull` reports
must be the digest of the verified line: a chart replaced in the registry
between the push and the pull then fails, and its archive is deleted.

Run: `just image-provenance` for the gate. It writes nothing.
"""

from __future__ import annotations

import re
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path

try:
    import yaml
except ImportError:  # pragma: no cover - the message is the whole behaviour
    sys.exit("image_provenance.py needs PyYAML: install python3-yaml")

ROOT = Path(__file__).resolve().parent.parent
WORKFLOWS = ROOT / ".github/workflows"
JUSTFILE = ROOT / "justfile"

# The repository and the workflow an attestation must name. They are constants
# and not read from the environment: a fork or a compromised job then fails.
REPOSITORY = "ambre-suite/ambre"
RELEASE = "release.yml"
SIGNER_WORKFLOW = f"{REPOSITORY}/.github/workflows/{RELEASE}"
ATTEST = "actions/attest-build-provenance@"
BUILD_PUSH = "docker/build-push-action@"
PINNED = re.compile(r"@[0-9a-f]{40}$")
# The recipe and the job of the release that install its images on a cluster.
RECIPE = "chart-test-release"
PULL = "scripts/image_provenance.py pull"
# The steps of a recipe that put an image on the cluster or on the runner.
LOADS = ("kind load", "docker pull", "helm install", "helm --kube-context")
# The one load of the recipe: the archives that `pull` writes (`SRV-376`).
LOAD_ARCHIVE = "kind load image-archive"
LOAD_BY_NAME = "kind load docker-image"
# The platform of the runner that builds each image of the release: the images
# job names no other, so the archive holds this manifest alone.
PLATFORM = "linux/amd64"
SIGNING = ("id-token", "attestations")
# A push of an image that names no digest a later step can attest (`SRV-354`).
OTHER_PUSH = re.compile(
    r"docker push|buildx\b[^\n]*--push|type=registry|push=true|\boras (push|cp|copy)\b"
    r"|\bcrane (push|copy|cp|append|mutate)\b|\bskopeo (copy|sync)\b"
)
CHART_PUSH = "helm push"
# The audit of the client a release image serves, before its install (`ZK-064`).
AUDIT = "scripts/client_digest.py audit"
MANIFEST_FETCH = "--pattern ambre-client.manifest"
# The ancestry check of a release, and the environment of each job that publishes.
ANCESTRY = 'git merge-base --is-ancestor "$GITHUB_SHA" origin/main'
ENVIRONMENT = "release"
PUBLISHING = ("contents", "packages")
# The install of the pushed chart from the registry (`SRV-450`).
REGISTRY_RECIPE = "chart-test-registry"
CHART_PULL = "scripts/image_provenance.py chart-pull"
CHART_FETCH = "--pattern ambre-chart.txt"
CHART_REF = re.compile(r"^(?P<repo>[a-z0-9.-]+(?:/[a-z0-9._-]+)*/charts/ambre)@(?P<digest>sha256:[0-9a-f]{64})$")
VERSION = re.compile(r"^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$")
PULLED_DIGEST = re.compile(r"^Digest: (sha256:[0-9a-f]{64})\s*$", re.M)

IMAGE = re.compile(r"^(?P<repo>[a-z0-9.-]+(?::[0-9]+)?(?:/[a-z0-9._-]+)+?)/(?P<name>[a-z0-9-]+)@sha256:[0-9a-f]{64}$")
COMMIT = re.compile(r"^[0-9a-f]{40}$")
GIT_REF = re.compile(r"^refs/tags/v[0-9A-Za-z.+-]+$")

Run = Callable[[list[str]], int]
# A runner that also returns what the command printed, on both streams.
Capture = Callable[[list[str]], tuple[int, str]]


def steps(job: dict) -> list[dict]:
    """The steps of a job."""
    return [s for s in job.get("steps", []) if isinstance(s, dict)]


def uses(step: dict) -> str:
    """The action a step uses, or the empty string."""
    return str(step.get("uses", ""))


def grants(permissions: object) -> set[str]:
    """The signing scopes a `permissions` value writes."""
    if permissions == "write-all":
        return set(SIGNING)
    if not isinstance(permissions, dict):
        return set()
    return {scope for scope in SIGNING if permissions.get(scope) == "write"}


def pushes(step: dict) -> bool:
    """Whether a step of `docker/build-push-action` pushes its image."""
    push = step.get("with", {}).get("push")
    return uses(step).startswith(BUILD_PUSH) and (push is True or str(push).lower() == "true")


def check_job(where: str, job: dict) -> list[str]:
    """The faults of one job against `SRV-354`, `SRV-355` and `SRV-403`."""
    faults = []
    all_steps = steps(job)
    pushed = [(i, s) for i, s in enumerate(all_steps) if pushes(s) or CHART_PUSH in str(s.get("run", ""))]
    for s in all_steps:
        if OTHER_PUSH.search(str(s.get("run", ""))):
            faults.append(f"{where}: a step pushes an image outside {BUILD_PUSH[:-1]}, so no step attests its digest")
    for index, step in pushed:
        name = step.get("id")
        if not name:
            faults.append(f"{where}: a step pushes an image and has no id, so no step can name its digest")
            continue
        digest = f"${{{{ steps.{name}.outputs.digest }}}}"
        attests = [
            s
            for s in all_steps[index + 1 :]
            if uses(s).startswith(ATTEST) and s.get("with", {}).get("subject-digest") == digest
        ]
        if not attests:
            faults.append(f"{where}: the image of step {name} is pushed with no attestation of its digest")
        for s in attests:
            if not PINNED.search(uses(s)):
                faults.append(f"{where}: {uses(s)} names no commit")
            if s.get("with", {}).get("push-to-registry") is not True:
                faults.append(f"{where}: the attestation of step {name} stays off the registry")
            if not s.get("with", {}).get("subject-name"):
                faults.append(f"{where}: the attestation of step {name} names no image")
    held = grants(job.get("permissions"))
    if pushed and held != set(SIGNING):
        missing = sorted(set(SIGNING) - held)
        faults.append(f"{where}: the job pushes an image and cannot sign: no {', '.join(missing)} write")
    if not pushed and held:
        faults.append(f"{where}: the job pushes no image and holds {', '.join(sorted(held))} write")
    return faults


def check_workflow(name: str, workflow: dict) -> list[str]:
    """The faults of one workflow against `SRV-354` and `SRV-355`."""
    faults = []
    held = grants(workflow.get("permissions"))
    if held:
        faults.append(f"{name}: the workflow grants {', '.join(sorted(held))} write to every job")
    for job_name, job in (workflow.get("jobs") or {}).items():
        if isinstance(job, dict):
            faults += check_job(f"{name} job {job_name}", job)
    return faults


def recipe(justfile: str, name: str) -> list[str]:
    """The body lines of one recipe of the justfile, or an empty list."""
    lines = justfile.splitlines()
    head = re.compile(rf"^{re.escape(name)}(\s[^:]*)?:")
    for i, line in enumerate(lines):
        if head.match(line):
            body = []
            for line in lines[i + 1 :]:
                if line and not line[0].isspace():
                    break
                body.append(line)
            return body
    return []


def check_install(release: dict, justfile: str) -> list[str]:
    """The faults of the install path of a release against `SRV-356`."""
    faults = []
    jobs = release.get("jobs") or {}
    testers = [
        name
        for name, job in jobs.items()
        if any(f"just {RECIPE}" in str(s.get("run", "")) for s in steps(job))
    ]
    if not testers:
        faults.append(f"{RELEASE}: no job runs `just {RECIPE}`, so no chart test verifies the images")
    for name in testers:
        for s in steps(jobs[name]):
            run = str(s.get("run", ""))
            if any(load in run for load in LOADS):
                faults.append(f"{RELEASE} job {name}: a step loads an image outside `just {RECIPE}`")
    needs = (jobs.get("chart") or {}).get("needs", [])
    needs = [needs] if isinstance(needs, str) else needs
    if testers and not set(testers) & set(needs):
        faults.append(f"{RELEASE}: the chart is pushed before the chart test verifies its images")
    body = recipe(justfile, RECIPE)
    if not body:
        return faults + [f"justfile: no recipe `{RECIPE}`"]
    verify = next((i for i, line in enumerate(body) if PULL in line), None)
    if verify is None:
        faults.append(f"justfile: `{RECIPE}` never runs `{PULL}`")
    for i, line in enumerate(body):
        if "docker pull" in line:
            faults.append(f"justfile: `{RECIPE}` pulls an image outside `{PULL}`")
        elif any(load in line for load in LOADS) and (verify is None or i < verify):
            faults.append(f"justfile: `{RECIPE}` loads an image before `{PULL}` verifies it")
        if LOAD_BY_NAME in line:
            faults.append(f"justfile: `{RECIPE}` loads an image by its name, not from the archive of `{PULL}`")
    if verify is not None and "--archives" not in body[verify]:
        faults.append(f"justfile: `{RECIPE}` runs `{PULL}` with no `--archives`")
    if not any(LOAD_ARCHIVE in line for line in body):
        faults.append(f"justfile: `{RECIPE}` loads no archive with `{LOAD_ARCHIVE}`")
    audit = next((i for i, line in enumerate(body) if AUDIT in line), None)
    install = next((i for i, line in enumerate(body) if "helm " in line and " install " in line), None)
    if audit is None or (verify is not None and audit < verify) or (install is not None and audit > install):
        faults.append(f"justfile: `{RECIPE}` installs the chart before `{AUDIT}` reads the web image")
    for name in testers:
        if not any(MANIFEST_FETCH in str(s.get("run", "")) for s in steps(jobs[name])):
            faults.append(f"{RELEASE} job {name}: fetches no published manifest for the audit of the client")
    return faults


def needs_of(job: dict) -> set[str]:
    """The jobs one job waits for."""
    needs = job.get("needs", [])
    return {needs} if isinstance(needs, str) else set(needs)


def check_publishing(release: dict) -> list[str]:
    """The faults of a release against `SRV-404` and `SRV-405`."""
    faults = []
    jobs = {name: job for name, job in (release.get("jobs") or {}).items() if isinstance(job, dict)}
    gates = [name for name, job in jobs.items() if any(ANCESTRY in str(s.get("run", "")) for s in steps(job))]
    if not gates:
        faults.append(f"{RELEASE}: no job refuses a commit that `main` does not hold")
    for name, job in jobs.items():
        if name in gates:
            continue
        seen, todo = set(), list(needs_of(job))
        while todo:
            other = todo.pop()
            if other not in seen:
                seen.add(other)
                todo += list(needs_of(jobs.get(other, {})))
        if gates and not seen & set(gates):
            faults.append(f"{RELEASE} job {name}: runs before the ancestry of the commit is checked")
        written = job.get("permissions")
        publishes = written == "write-all" or (
            isinstance(written, dict) and any(written.get(scope) == "write" for scope in PUBLISHING)
        )
        environment = job.get("environment")
        environment = environment.get("name") if isinstance(environment, dict) else environment
        if publishes and environment != ENVIRONMENT:
            faults.append(f"{RELEASE} job {name}: publishes outside the environment `{ENVIRONMENT}`")
    return faults


def check_registry_install(release: dict, justfile: str) -> list[str]:
    """The faults of the install of the pushed chart against `SRV-450`."""
    faults = []
    jobs = {name: job for name, job in (release.get("jobs") or {}).items() if isinstance(job, dict)}
    testers = [
        name for name, job in jobs.items() if any(f"just {REGISTRY_RECIPE}" in str(s.get("run", "")) for s in steps(job))
    ]
    if not testers:
        faults.append(f"{RELEASE}: no job runs `just {REGISTRY_RECIPE}`, so no cluster installs the pushed chart")
    for name in testers:
        if "chart" not in needs_of(jobs[name]):
            faults.append(f"{RELEASE} job {name}: installs the chart before the chart job pushes it")
        if not any(CHART_FETCH in str(s.get("run", "")) for s in steps(jobs[name])):
            faults.append(f"{RELEASE} job {name}: fetches no `ambre-chart.txt` of the release")
        for s in steps(jobs[name]):
            run = str(s.get("run", ""))
            if any(load in run for load in (*LOADS, "helm pull")):
                faults.append(f"{RELEASE} job {name}: a step installs or pulls outside `just {REGISTRY_RECIPE}`")
    body = recipe(justfile, REGISTRY_RECIPE)
    if not body:
        return faults + [f"justfile: no recipe `{REGISTRY_RECIPE}`"]
    pull = next((i for i, line in enumerate(body) if CHART_PULL in line), None)
    if pull is None:
        faults.append(f"justfile: `{REGISTRY_RECIPE}` never runs `{CHART_PULL}`")
    installs = [i for i, line in enumerate(body) if "helm " in line and " install " in line]
    if not installs:
        faults.append(f"justfile: `{REGISTRY_RECIPE}` installs no chart")
    for i in installs:
        if pull is None or i < pull:
            faults.append(f"justfile: `{REGISTRY_RECIPE}` installs the chart before `{CHART_PULL}` verifies it")
        if "oci://" in body[i] or ".tgz" not in body[i]:
            faults.append(f"justfile: `{REGISTRY_RECIPE}` installs a chart other than the archive `{CHART_PULL}` wrote")
    for line in body:
        if "helm pull" in line:
            faults.append(f"justfile: `{REGISTRY_RECIPE}` pulls the chart outside `{CHART_PULL}`")
        if "kind load" in line:
            faults.append(f"justfile: `{REGISTRY_RECIPE}` loads an image the node must pull from the registry")
    return faults


def check() -> int:
    """Runs the gate."""
    faults = []
    found = sorted([*WORKFLOWS.glob("*.yml"), *WORKFLOWS.glob("*.yaml")])
    for path in found:
        faults += check_workflow(path.name, yaml.safe_load(path.read_text()) or {})
    release = WORKFLOWS / RELEASE
    if release.exists():
        parsed = yaml.safe_load(release.read_text()) or {}
        justfile = JUSTFILE.read_text()
        faults += check_install(parsed, justfile) + check_publishing(parsed) + check_registry_install(parsed, justfile)
    else:
        faults.append(f"no {RELEASE} under {WORKFLOWS}")
    for fault in faults:
        print(f"image-provenance: {fault}", file=sys.stderr)
    if faults:
        return 1
    print(f"image-provenance: {len(found)} workflows hold")
    return 0


def images(text: str) -> list[tuple[str, str]]:
    """The reference and the name of each image of a list, or an exit on a tag."""
    out = []
    for line in text.splitlines():
        ref = line.strip()
        if not ref:
            continue
        m = IMAGE.match(ref)
        if not m:
            raise SystemExit(f"image-provenance: {ref} names no sha256 digest")
        out.append((ref, m.group("name")))
    if not out:
        raise SystemExit("image-provenance: the list names no image")
    return out


def verify_command(ref: str, source_ref: str, source_digest: str) -> list[str]:
    """The `gh attestation verify` call that proves where one image comes from."""
    return [
        "gh", "attestation", "verify", f"oci://{ref}",
        "--repo", REPOSITORY,
        "--signer-workflow", SIGNER_WORKFLOW,
        "--source-ref", source_ref,
        "--source-digest", source_digest,
        "--deny-self-hosted-runners",
        "--bundle-from-oci",
    ]


def verify(refs: list[tuple[str, str]], source_ref: str, source_digest: str, run: Run) -> int:
    """Verifies every image, and names each one that fails."""
    if not GIT_REF.match(source_ref):
        raise SystemExit(f"image-provenance: {source_ref} is no release tag ref")
    if not COMMIT.match(source_digest):
        raise SystemExit(f"image-provenance: {source_digest} is no commit")
    failed = [ref for ref, _ in refs if run(verify_command(ref, source_ref, source_digest)) != 0]
    for ref in failed:
        print(f"image-provenance: {ref} carries no provenance of {source_ref}", file=sys.stderr)
    return 1 if failed else 0


def save_commands(name: str, archive: Path) -> list[list[str]]:
    """The `docker save` of one tagged image, then its fallback on an older engine."""
    return [
        ["docker", "save", "--platform", PLATFORM, "-o", str(archive), name],
        ["docker", "save", "-o", str(archive), name],
    ]


def pull(refs: list[tuple[str, str]], source_ref: str, source_digest: str, archives: Path, run: Run) -> int:
    """Pulls each image by its digest and saves its archive, once every image verifies."""
    if verify(refs, source_ref, source_digest, run) != 0:
        return 1
    archives.mkdir(parents=True, exist_ok=True)
    for ref, name in refs:
        local = f"ambre-{name}:local"
        if run(["docker", "pull", "--platform", PLATFORM, ref]) != 0 or run(["docker", "tag", ref, local]) != 0:
            print(f"image-provenance: {ref} did not pull", file=sys.stderr)
            return 1
        if not any(run(cmd) == 0 for cmd in save_commands(local, archives / f"ambre-{name}.tar")):
            print(f"image-provenance: {ref} did not save", file=sys.stderr)
            return 1
    return 0


def chart_pull(
    refs: list[tuple[str, str]], source_ref: str, source_digest: str, version: str, dest: Path, run: Run, capture: Capture
) -> int:
    """Verifies every line, then pulls the chart and checks the digest the pull reports."""
    charts = [m for m in (CHART_REF.match(ref) for ref, _ in refs) if m]
    if len(charts) != 1:
        raise SystemExit(f"image-provenance: the list names {len(charts)} charts, not one")
    if not VERSION.match(version):
        raise SystemExit(f"image-provenance: {version} is no semantic version")
    if verify(refs, source_ref, source_digest, run) != 0:
        return 1
    chart = charts[0]
    dest.mkdir(parents=True, exist_ok=True)
    status, out = capture(["helm", "pull", f"oci://{chart['repo']}", "--version", version, "--destination", str(dest)])
    if status != 0:
        print(f"image-provenance: oci://{chart['repo']} {version} did not pull", file=sys.stderr)
        return 1
    pulled = PULLED_DIGEST.search(out)
    if pulled is None or pulled.group(1) != chart["digest"]:
        (dest / f"ambre-{version}.tgz").unlink(missing_ok=True)
        named = pulled.group(1) if pulled else "no digest"
        print(f"image-provenance: the pull named {named}, the attestation {chart['digest']}", file=sys.stderr)
        return 1
    return 0


def captured(cmd: list[str]) -> tuple[int, str]:
    done = subprocess.run(cmd, check=False, capture_output=True, text=True)
    sys.stdout.write(done.stdout)
    sys.stderr.write(done.stderr)
    return done.returncode, done.stdout + done.stderr


def system(cmd: list[str]) -> int:
    """Runs one command and returns its exit code."""
    return subprocess.run(cmd, check=False).returncode


def main(argv: list[str], run: Run = system, capture: Capture = captured) -> int:
    if argv[:1] == ["check"]:
        return check()
    sourced = len(argv) >= 6 and argv[2] == "--source-ref" and argv[4] == "--source-digest"
    if argv[:1] == ["verify"] and sourced and len(argv) == 6:
        return verify(images(Path(argv[1]).read_text()), argv[3], argv[5], run)
    if argv[:1] == ["pull"] and sourced and len(argv) == 8 and argv[6] == "--archives":
        return pull(images(Path(argv[1]).read_text()), argv[3], argv[5], Path(argv[7]), run)
    if argv[:1] == ["chart-pull"] and sourced and len(argv) == 10 and argv[6] == "--version" and argv[8] == "--dest":
        return chart_pull(images(Path(argv[1]).read_text()), argv[3], argv[5], argv[7], Path(argv[9]), run, capture)
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
