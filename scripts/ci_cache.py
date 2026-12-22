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
  family; and the workflow sets `CARGO_PROFILE_DEV_DEBUG` to `0`.

Run: `just ci-cache pin-std`, `just ci-cache prune`, `just ci-cache keep-pinned`,
`just ci-cache check`.
"""

from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import sys
import tomllib
from dataclasses import dataclass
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
JOB = re.compile(r"^  ([A-Za-z0-9_-]+):\s*$")
ENTRY = re.compile(r"^(\s*)(- )?([A-Za-z0-9_.-]+):\s*(.*)$")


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


def cache_steps(text: str) -> list[CacheStep]:
    """Each `rust-cache` step of the workflow, job by job."""
    lines = text.splitlines()
    jobs = next((i for i, line in enumerate(lines) if line.rstrip() == "jobs:"), None)
    if jobs is None:
        return []
    out = []
    for head in range(jobs + 1, len(lines)):
        found = JOB.match(lines[head])
        if not found:
            continue
        body = block(lines, head)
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
                job=found.group(1),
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
        errors = breaches(WORKFLOW.read_text(encoding="utf-8"))
        if errors:
            print("\n".join(errors), file=sys.stderr)
            print(f"ci-cache check: {len(errors)} breach(es) of ARCH-144", file=sys.stderr)
            return 1
        print("ci-cache check: each Rust cache is shared, read nightly, and free of debug info")
        return 0
    print("usage: ci_cache.py pin-std | prune [workspace] | keep-pinned | check", file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
