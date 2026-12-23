#!/usr/bin/env python3
"""What a CI job restores of `target/`, and what lets cargo reuse it.

`.cargo/config.toml` builds `std` from source on every target (`-Z build-std`):
multi-threaded wasm needs it, and cargo applies it to the host build too. Two
facts then made each restored cache useless, and every job compiled every
dependency again (run 43574018216 of 2026-11-14):

* **`rust-cache` deletes `std`.** Before it saves `target/`, it keeps only the
  artifacts of the packages `cargo metadata` names. `std`, `core`, `alloc` and
  the rest of the sysroot are not among them. Cargo then rebuilds them, and
  each crate above them is newer than its dependent, so every crate rebuilds.
* **rustup dates the `std` sources at install.** Each job installs the pinned
  toolchain, so each source of `std` carries the time of that job. Cargo reads
  a path dependency as stale when a source is newer than its last build, and
  `std` is a path dependency under `build-std`.

The two subcommands remove both facts:

* `pin-std` dates every source of `std` at `PINNED`, so a build restored from
  another job reads `std` as fresh. Run it before the first build.
* `prune` removes, from each profile of `target/`, the artifacts of the
  workspace's own crates, and every file beside `build/`, `.fingerprint/` and
  `deps/`. It keeps everything else, `std` included. It reads both layouts of
  cargo: `deps/libserde-<hash>.rlib`, and `build/serde/<hash>/` of the
  build directory that the pinned nightly writes. A fresh checkout dates
  every workspace source at the clone, so a workspace artifact never survives
  into a later job: the cache would carry it for nothing. Run it last, before
  the cache saves.

A job that runs both caches `target/` through `cache-directories`, with
`cache-targets: false`, so that `rust-cache` saves what `prune` left. Its
`workspaces` input names a target directory that does not exist: `rust-cache`
cleans the target of each workspace before it saves, even under
`cache-targets: false`, and finds nothing to clean there.

Two more subcommands keep the entries shared and within the free cache of
GitHub, 10 GB per repository, where an entry unread for seven days goes:

* `keep-pinned` removes each toolchain of rustup but the pinned one.
  `rust-cache` hashes every installed toolchain into its key, and a runner
  image that ships another stable Rust than the others changed the key of one
  job alone (2026-12-02). Run it before `rust-cache`, on a runner alone.
* `check` reads `.github/workflows/ci.yml` and holds `ARCH-144`: each
  `rust-cache` step names a family by `shared-key`, after a `keep-pinned`
  step; one step writes each family; a job of the nightly schedule reads each
  family; and the workflow sets `CARGO_PROFILE_DEV_DEBUG` to `0`. It also holds
  the shape of the job that runs `purge` (`ARCH-147`).
* `purge` deletes the older generations of each family. The key of an entry
  ends with a hash of the environment and a hash of the lockfiles, so a changed
  `Cargo.lock` saves a second entry beside the first. Two generations of every
  family pass 10 GB, and GitHub then evicts the entries read least recently,
  such as `mutants`, which one run a day reads. `purge` keeps the newest entry
  of each family and deletes the others.

`purge` runs in the last job of a run of `main`, after each job that reads or
writes an entry. It deletes nothing while another run of `main` is active, such
as a push beside the nightly: the run that ends last purges. A job that still
asks for a deleted entry fails on nothing. `rust-cache` then restores the newest
entry of the same toolchain by its prefix, and cargo compiles what differs.

Run: `just ci-cache pin-std`, `just ci-cache prune`, `just ci-cache keep-pinned`,
`just ci-cache check`. The job `purge-caches` of `ci.yml` runs `purge`.
"""

from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import sys
import tomllib
from collections.abc import Callable
from dataclasses import dataclass
from datetime import datetime
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# Any instant before the first build of a job. A fixed one keeps a restored
# `std` fresh in every later job.
PINNED = 946684800  # 2000-01-01T00:00:00Z

# What cargo keeps in a profile directory between two builds. The rest of a
# profile, such as `incremental/` or the binaries, is rebuilt or relinked.
KEPT = {"build", ".fingerprint", "deps"}

# A cargo artifact name: the crate, a hyphen, sixteen hexadecimal digits, then
# an extension or nothing.
HASHED = re.compile(r"^(?P<name>.+)-[0-9a-f]{16}(\..*)?$")


def library_sources() -> Path:
    """The `std` sources of the active toolchain, which `build-std` compiles."""
    sysroot = subprocess.run(
        ["rustc", "--print", "sysroot"],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    return Path(sysroot) / "lib" / "rustlib" / "src" / "rust" / "library"


def pin(tree: Path, instant: int = PINNED) -> int:
    """Date every file and directory under `tree` at `instant`; the count dated.

    Raises `SystemExit` when `tree` is not a directory: without `rust-src`,
    `build-std` cannot run at all."""
    if not tree.is_dir():
        raise SystemExit(f"{tree}: no std sources; is the `rust-src` component installed?")
    count = 0
    for parent, dirs, files in os.walk(tree):
        for name in [*files, *dirs]:
            os.utime(Path(parent) / name, (instant, instant), follow_symlinks=False)
            count += 1
    return count


def workspace_names(metadata: dict) -> set[str]:
    """Every name a workspace crate's artifacts carry: each package and each target,
    under its own spelling, with `-` turned to `_`, and with `lib` before it."""
    names = set()
    for package in metadata["packages"]:
        for name in [package["name"], *(t["name"] for t in package["targets"])]:
            under = name.replace("-", "_")
            names |= {name, under, f"lib{under}"}
    return names


def crate_of(entry: str) -> str:
    """The crate an artifact entry belongs to: the name before its hash."""
    match = HASHED.match(entry)
    return match.group("name") if match else entry


def is_profile(path: Path) -> bool:
    """Whether a directory of `target/` is a profile: it holds a cargo artifact directory."""
    return any((path / kept).is_dir() for kept in KEPT)


def remove(path: Path) -> None:
    """Remove one file, link or directory tree."""
    if path.is_dir() and not path.is_symlink():
        shutil.rmtree(path)
    else:
        path.unlink()


def prune_profile(profile: Path, workspace: set[str]) -> int:
    """Remove the workspace's artifacts and every entry outside `KEPT`; the count removed."""
    count = 0
    for entry in profile.iterdir():
        if entry.name not in KEPT:
            remove(entry)
            count += 1
    for kept in KEPT:
        directory = profile / kept
        if not directory.is_dir():
            continue
        for entry in directory.iterdir():
            if crate_of(entry.name) in workspace:
                remove(entry)
                count += 1
    return count


def prune(target: Path, workspace: set[str]) -> int:
    """Prune each profile under `target`, at any depth; the count removed.

    A target triple directory, such as `wasm32-unknown-unknown/`, holds profiles
    of its own. A loose file beside them is removed, `CACHEDIR.TAG` aside."""
    count = 0
    for entry in target.iterdir():
        if entry.is_dir() and not entry.is_symlink():
            if is_profile(entry):
                count += prune_profile(entry, workspace)
            else:
                count += prune(entry, workspace)
        elif entry.name != "CACHEDIR.TAG":
            remove(entry)
            count += 1
    return count


def size_of(tree: Path) -> int:
    """The bytes of every file under `tree`, links not followed."""
    return sum(p.lstat().st_size for p in tree.rglob("*") if p.is_file() and not p.is_symlink())


def pinned_channel() -> str:
    """The channel `rust-toolchain.toml` pins, such as `nightly-2026-11-11`."""
    with (ROOT / "rust-toolchain.toml").open("rb") as f:
        return tomllib.load(f)["toolchain"]["channel"]


def strays(toolchains: Path, channel: str) -> list[Path]:
    """Each toolchain directory under `toolchains` that is not the pinned one.

    rustup names a toolchain by its channel and its host triple, such as
    `nightly-2026-11-11-x86_64-unknown-linux-gnu`."""
    if not toolchains.is_dir():
        return []
    return sorted(p for p in toolchains.iterdir() if not p.name.startswith(f"{channel}-"))


# The workflow `check` reads, and the key of each `rust-cache` step it holds.
WORKFLOW = ROOT / ".github" / "workflows" / "ci.yml"
RUST_CACHE = re.compile(r"^\s*(- )?uses:\s*Swatinem/rust-cache@")
KEEP_PINNED = "just ci-cache keep-pinned"
DEBUG_VAR = "CARGO_PROFILE_DEV_DEBUG"
PURGE = "ci_cache.py purge"
# When the purge job runs, and the condition of a job that never runs on `main`.
PURGE_IF = "always() && github.ref == 'refs/heads/main'"
PULL_REQUEST_ALONE = "github.event_name == 'pull_request'"
ACTIONS_WRITE = re.compile(r"^\s*actions:\s*write\b")
USES = re.compile(r"^\s*(?:- )?uses:\s*(\S+)")
JOB = re.compile(r"^  ([A-Za-z0-9_-]+):\s*$")
ENTRY = re.compile(r"^(\s*)(- )?([A-Za-z0-9_.-]+):\s*(.*)$")


# What `purge` may delete: an entry of `main` whose key `rust-cache` wrote under
# the `prefix-key` of `ci.yml`. The key reads the family, the system, the
# architecture, a hash of the environment and a hash of the lockfiles.
MAIN = "refs/heads/main"
PREFIX = "v1-rust-"
RUST_KEY = re.compile(
    rf"^(?P<family>{PREFIX}[a-z0-9-]+-[A-Z][A-Za-z]*-[a-z0-9]+)-[0-9a-f]{{8}}-[0-9a-f]{{8}}$")


@dataclass(frozen=True)
class CacheStep:
    """One `rust-cache` step: its job, its line, and the inputs the rule reads."""

    job: str
    line: int
    shared_key: str | None
    key: str | None
    save_if: str | None
    after_keep_pinned: bool
    on_schedule: bool


def bare(value: str) -> str:
    """A YAML scalar without its trailing comment and its quotes."""
    return re.sub(r"\s+#.*$", "", value).strip().strip("\"'")


def block(lines: list[str], head: int) -> list[str]:
    """The lines under line `head`: down to the next line, not blank and not a
    comment, at the column of `head` or less."""
    column = len(lines[head]) - len(lines[head].lstrip())
    out = []
    for line in lines[head + 1:]:
        if line.strip() and not line.lstrip().startswith("#") \
                and len(line) - len(line.lstrip()) <= column:
            break
        out.append(line)
    return out


def runs_on_schedule(condition: str | None) -> bool:
    """Whether a job of the given `if` runs on the nightly schedule. A job with
    no condition runs on every event; the lanes spell the others."""
    if condition is None:
        return True
    return "!= 'push'" in condition or "== 'schedule'" in condition


def job_condition(body: list[str]) -> str | None:
    """The job-level `if` of a job, its folded lines joined."""
    for index, line in enumerate(body):
        found = ENTRY.match(line)
        if found and found.group(1) == "    " and found.group(3) == "if":
            rest = [part.strip() for part in block(body, index)]
            return " ".join([bare(found.group(4)), *rest]).strip()
    return None


def job_bodies(text: str) -> list[tuple[str, int, list[str]]]:
    """Each job of the workflow: its name, the index of its first line, and its body."""
    lines = text.splitlines()
    jobs = next((i for i, line in enumerate(lines) if line.rstrip() == "jobs:"), None)
    if jobs is None:
        return []
    return [(found.group(1), head, block(lines, head))
            for head in range(jobs + 1, len(lines))
            if (found := JOB.match(lines[head]))]


def cache_steps(text: str) -> list[CacheStep]:
    """Each `rust-cache` step of the workflow, job by job."""
    out = []
    for name, head, body in job_bodies(text):
        condition = job_condition(body)
        kept = False
        for index, line in enumerate(body):
            if line.lstrip().startswith("#"):
                continue
            if KEEP_PINNED in line:
                kept = True
            if not RUST_CACHE.match(line):
                continue
            inputs = {}
            for other in step_body(body, index):
                entry = ENTRY.match(other)
                if entry and not other.lstrip().startswith("#"):
                    inputs[entry.group(3)] = bare(entry.group(4))
            out.append(CacheStep(
                job=name,
                line=head + 2 + index,
                shared_key=inputs.get("shared-key"),
                key=inputs.get("key"),
                save_if=inputs.get("save-if"),
                after_keep_pinned=kept,
                on_schedule=runs_on_schedule(condition),
            ))
    return out


def step_body(body: list[str], index: int) -> list[str]:
    """The lines of the list item that holds line `index`, from its dash down."""
    head = index
    while head > 0 and not body[head].lstrip().startswith("- "):
        head -= 1
    dash = len(body[head]) - len(body[head].lstrip())
    out = [body[head].replace("- ", "  ", 1)]
    for line in body[head + 1:]:
        if line.strip() and not line.lstrip().startswith("#") \
                and len(line) - len(line.lstrip()) <= dash:
            break
        out.append(line)
    return out


def debug_off(text: str) -> bool:
    """Whether the top-level `env` of the workflow sets `CARGO_PROFILE_DEV_DEBUG` to 0."""
    lines = text.splitlines()
    for head, line in enumerate(lines):
        if line.rstrip() == "env:":
            for other in block(lines, head):
                entry = ENTRY.match(other)
                if entry and entry.group(3) == DEBUG_VAR:
                    return bare(entry.group(4)) in {"0", "false"}
    return False


def breaches(text: str) -> list[str]:
    """Each breach of `ARCH-144` in the text of the workflow."""
    steps = cache_steps(text)
    out = [] if steps else ["no `rust-cache` step read"]
    families: dict[str, list[CacheStep]] = {}
    for step in steps:
        where = f"ci.yml:{step.line} ({step.job})"
        if step.key is not None:
            out.append(f"{where}: `key` adds the job id to the cache key, so no other job "
                       "reads the entry: name the family with `shared-key` alone")
        if step.shared_key is None:
            if step.key is None:
                out.append(f"{where}: no `shared-key`")
            continue
        if not step.after_keep_pinned:
            out.append(f"{where}: no `{KEEP_PINNED}` step before `rust-cache`, so a "
                       "toolchain of the runner image enters the key")
        families.setdefault(step.shared_key, []).append(step)
    for family, members in sorted(families.items()):
        writers = [s.job for s in members if s.save_if != "false"]
        if len(writers) != 1:
            out.append(f"family `{family}`: {len(writers)} writing steps ({', '.join(writers)}), "
                       "one expected; a reader sets `save-if: false`")
        if not any(s.on_schedule for s in members):
            out.append(f"family `{family}`: no job of the nightly schedule reads it, so the "
                       "entry goes after seven days unread")
    if not debug_off(text):
        out.append(f"the top-level `env` sets no `{DEBUG_VAR}: '0'`, so the dev and test "
                   "profiles write debug info into every entry")
    return out


def job_entry(body: list[str], key: str) -> tuple[str, list[str]]:
    """The value of a job-level key and the lines under it, comments and blanks left out."""
    for index, line in enumerate(body):
        found = ENTRY.match(line)
        if found and found.group(1) == "    " and found.group(3) == key:
            under = [other.strip() for other in block(body, index)]
            return bare(found.group(4)), [o for o in under if o and not o.startswith("#")]
    return "", []


def needed(body: list[str]) -> set[str]:
    """The jobs a job waits for, spelled as one name, a flow list or a block list."""
    value, under = job_entry(body, "needs")
    names = [*value.strip("[]").split(","), *(bare(item.removeprefix("- ")) for item in under)]
    return {name.strip(" []") for name in names} - {""}


def purge_breaches(text: str) -> list[str]:
    """Each breach of `ARCH-147` in the text of the workflow."""
    bodies = job_bodies(text)
    code = {name: [line for line in body if not line.lstrip().startswith("#")]
            for name, _, body in bodies}
    purging = [name for name, body in code.items() if any(PURGE in line for line in body)]
    if len(purging) != 1:
        return [f"{len(purging)} jobs run `{PURGE}`, one expected"]
    name = purging[0]
    body = code[name]
    out = []
    grants = [line for line in text.splitlines() if ACTIONS_WRITE.match(line)]
    if len(grants) != 1 or "actions: write" not in job_entry(body, "permissions")[1]:
        out.append(f"`{name}` alone must hold `actions: write`: {len(grants)} grants read")
    if any("write-all" in line for lines in ([text.split("jobs:")[0]], *code.values())
           for line in lines):
        out.append("a `write-all` permission hands `actions: write` to a job")
    if job_condition(body) != bare(PURGE_IF):
        out.append(f"`{name}` must run under `if: {PURGE_IF}`, so no pull request deletes an entry")
    if job_entry(body, "continue-on-error")[0] != "true":
        out.append(f"`{name}` must set `continue-on-error: true`, so a failed purge leaves "
                   "`main` green")
    foreign = [m.group(1) for line in body if (m := USES.match(line))
               and not m.group(1).startswith("actions/")]
    if foreign:
        out.append(f"`{name}` holds `actions: write` and runs {', '.join(foreign)}: "
                   "an action of GitHub alone may run there")
    users = {step.job for step in cache_steps(text)}
    on_main = {job for job in users if job_condition(code[job]) != bare(PULL_REQUEST_ALONE)}
    missing = sorted(on_main - needed(body))
    if missing:
        out.append(f"`{name}` must wait for each job that reads or writes an entry on `main`: "
                   f"{', '.join(missing)} missing from `needs`")
    return out


@dataclass(frozen=True)
class Entry:
    """One entry of the Actions cache, as the API of GitHub lists it."""

    id: int
    ref: str
    key: str
    created: datetime
    size: int


def entry_of(record: dict) -> Entry:
    """The entry of one record of `GET /repos/{repo}/actions/caches`."""
    return Entry(
        id=record["id"],
        ref=record["ref"],
        key=record["key"],
        created=datetime.fromisoformat(record["created_at"]),
        size=record["size_in_bytes"],
    )


def family_of(key: str) -> str | None:
    """The family a key belongs to, its platform included; `None` for another cache."""
    found = RUST_KEY.match(key)
    return found.group("family") if found else None


def superseded(entries: list[Entry]) -> list[Entry]:
    """Each entry of `main` that a newer entry of its own family replaces, oldest first."""
    families: dict[str, list[Entry]] = {}
    for entry in entries:
        family = family_of(entry.key)
        if entry.ref == MAIN and family is not None:
            families.setdefault(family, []).append(entry)
    old = []
    for members in families.values():
        old += sorted(members, key=lambda e: (e.created, e.id))[:-1]
    return sorted(old, key=lambda e: (e.created, e.id))


def others_active(runs: list[dict], own: int) -> list[int]:
    """The runs of `main` but `own` whose jobs may still read an entry.

    A run its concurrency group holds back reads `pending`: it starts later, on
    a newer commit, so it asks for the newest entry. A pull request from the
    `main` branch of a fork carries that branch name too, and is left out."""
    return [run["id"] for run in runs
            if run["id"] != own and run["event"] != "pull_request"
            and run["status"] in {"queued", "in_progress"}]


# One call to the API of GitHub: the method and the path under the repository.
Api = Callable[[str, str], dict]


class Gone(Exception):
    """The API answered 404: another run deleted the entry first."""


def github(method: str, path: str) -> dict:
    """Calls the API through `gh`, which reads its token from `GH_TOKEN`."""
    done = subprocess.run(
        ["gh", "api", "-X", method, f"repos/{os.environ['GITHUB_REPOSITORY']}/{path}"],
        capture_output=True,
        text=True,
    )
    if done.returncode != 0:
        if "HTTP 404" in done.stderr:
            raise Gone(path)
        raise SystemExit(f"ci-cache purge: {method} {path}: {done.stderr.strip()}")
    return json.loads(done.stdout) if done.stdout.strip() else {}


def pages(api: Api, path: str, field: str) -> list[dict]:
    """Every record of a listing, 100 a page."""
    out: list[dict] = []
    for page in range(1, 101):
        records = api("GET", f"{path}&per_page=100&page={page}")[field]
        out += records
        if len(records) < 100:
            break
    return out


def purge(api: Api, own: int) -> int:
    """Delete each superseded entry of `main`, unless another run of `main` is active;
    the count deleted."""
    runs = [run for status in ("queued", "in_progress")
            for run in pages(api, f"actions/workflows/ci.yml/runs?branch=main&status={status}",
                             "workflow_runs")]
    active = others_active(runs, own)
    if active:
        print(f"ci-cache: runs {active} of main are active, nothing deleted: "
              "the last one to end purges")
        return 0
    entries = [entry_of(r) for r in pages(
        api, f"actions/caches?ref={MAIN}&key={PREFIX}", "actions_caches")]
    count = 0
    for entry in superseded(entries):
        try:
            api("DELETE", f"actions/caches/{entry.id}")
        except Gone:
            print(f"ci-cache: {entry.key} is gone already")
            continue
        count += 1
        print(f"ci-cache: deleted {entry.key}, {entry.size // (1024 * 1024)} MiB, "
              f"saved {entry.created:%Y-%m-%d %H:%M}")
    print(f"ci-cache: {count} of {len(entries)} Rust entries of main deleted")
    return count


def metadata(workspace: Path) -> dict:
    """`cargo metadata` of the workspace's own packages."""
    out = subprocess.run(
        ["cargo", "metadata", "--no-deps", "--format-version", "1"],
        cwd=workspace,
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    return json.loads(out)


def main(argv: list[str]) -> int:
    if argv[:1] == ["pin-std"] and len(argv) == 1:
        tree = library_sources()
        print(f"ci-cache: {pin(tree)} std sources dated 2000-01-01 under {tree}")
        return 0
    if argv[:1] == ["prune"] and len(argv) <= 2:
        workspace = ROOT / (argv[1] if len(argv) == 2 else ".")
        meta = metadata(workspace)
        target = Path(meta["target_directory"])
        if not target.is_dir():
            print(f"ci-cache: no {target}, nothing to prune")
            return 0
        removed = prune(target, workspace_names(meta))
        kept = size_of(target) // (1024 * 1024)
        print(f"ci-cache: {removed} workspace entries removed from {target}, {kept} MiB kept")
        return 0
    if argv == ["keep-pinned"]:
        if os.environ.get("GITHUB_ACTIONS") != "true":
            raise SystemExit("ci-cache keep-pinned: removes toolchains, so it runs on a runner alone")
        home = Path(os.environ.get("RUSTUP_HOME", Path.home() / ".rustup"))
        gone = strays(home / "toolchains", pinned_channel())
        for path in gone:
            remove(path)
        print(f"ci-cache: {len(gone)} toolchains removed: {[p.name for p in gone]}")
        return 0
    if argv == ["check"]:
        text = WORKFLOW.read_text(encoding="utf-8")
        errors = breaches(text) + purge_breaches(text)
        if errors:
            print("\n".join(errors), file=sys.stderr)
            print(f"ci-cache check: {len(errors)} breach(es) of ARCH-144 or ARCH-147", file=sys.stderr)
            return 1
        print("ci-cache check: each Rust cache is shared, read nightly, free of debug info, "
              "and purged on main alone")
        return 0
    if argv == ["purge"]:
        if os.environ.get("GITHUB_ACTIONS") != "true" or os.environ.get("GITHUB_REF") != MAIN:
            raise SystemExit("ci-cache purge: deletes entries, so it runs in a run of main alone")
        purge(github, int(os.environ["GITHUB_RUN_ID"]))
        return 0
    print("usage: ci_cache.py pin-std | prune [workspace] | keep-pinned | check | purge", file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
