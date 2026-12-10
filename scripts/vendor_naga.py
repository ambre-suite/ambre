#!/usr/bin/env python3
"""The vendored naga is the published crate plus one patch, byte for byte.

`vendor/naga` holds naga 28.0.0 from crates.io with the change of
`vendor/naga/ambre.patch` applied (`vendor/naga/PATCH.md`). A copy that
drifts from that pair ships code no review read. So this gate removes the
patch from a copy of the vendored tree and hashes the result. It fails unless
the hash is the one of the published crate.

The published crate leaves the registry once the workspace patches it, so CI
holds no copy of the tarball. The gate reads two pinned figures instead:

* `CRATE_SHA256`, the checksum of the `.crate` tarball that `Cargo.lock`
  recorded before the patch;
* `PRISTINE_DIGEST`, the digest of the files the copy keeps, read from that
  tarball.

When the tarball sits in the cargo cache, the gate also checks both figures
against it, so a forged pin fails on any machine that holds the crate.

Commands:

* `check` (the default) fails on each of these:
  * a file under `vendor/naga` that is neither a kept file of the crate nor
    one of `EXTRAS`;
  * a patch that does not reverse cleanly over the vendored tree;
  * a tree, patch removed, whose digest is not `PRISTINE_DIGEST`;
  * a cached tarball whose checksum is not `CRATE_SHA256`, or whose kept
    files do not hash to `PRISTINE_DIGEST`.
* `write-patch` writes `ambre.patch` again from the cached tarball and the
  vendored tree. It needs the tarball in the cargo cache.

Run: `just vendor-naga`.
"""

from __future__ import annotations

import hashlib
import io
import os
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
VENDOR = ROOT / "vendor" / "naga"
PATCH = "ambre.patch"
# The files of the copy that the published crate does not hold.
EXTRAS = frozenset({"PATCH.md", PATCH})
CRATE = "naga-28.0.0"
CRATE_SHA256 = "618f667225063219ddfc61251087db8a9aec3c3f0950c916b614e403486f1135"
# The files of the published crate that the copy leaves out: cargo metadata,
# the change log, the lock file and the repository files.
DROPPED = frozenset(
    {
        ".cargo_vcs_info.json",
        ".cargo/config.toml",
        ".gitattributes",
        ".gitignore",
        "CHANGELOG.md",
        "Cargo.lock",
        "Cargo.toml.orig",
    }
)
PRISTINE_DIGEST = "d6e1da30044b1047bc33ab04559adf7e2cce5255649fa4c5a798f4dd21a2ac56"


def tree_digest(files: dict[str, bytes]) -> str:
    """One SHA-256 over each relative path and the SHA-256 of its bytes."""
    outer = hashlib.sha256()
    for name in sorted(files):
        outer.update(name.encode())
        outer.update(b"\0")
        outer.update(hashlib.sha256(files[name]).hexdigest().encode())
        outer.update(b"\n")
    return outer.hexdigest()


def read_tree(root: Path) -> dict[str, bytes]:
    """Every file under `root`, keyed by its path relative to `root`."""
    return {
        path.relative_to(root).as_posix(): path.read_bytes()
        for path in sorted(root.rglob("*"))
        if path.is_file()
    }


def crate_files(tarball: bytes) -> dict[str, bytes]:
    """The kept files of a `.crate` tarball, keyed by their path in the crate."""
    files: dict[str, bytes] = {}
    with tarfile.open(fileobj=io.BytesIO(tarball), mode="r:gz") as archive:
        for member in archive.getmembers():
            if not member.isfile():
                continue
            name = member.name.split("/", 1)[1]
            if name in DROPPED:
                continue
            handle = archive.extractfile(member)
            if handle is not None:
                files[name] = handle.read()
    return files


def cached_crate() -> Path | None:
    """The tarball of the crate in the cargo cache, if any."""
    home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    found = sorted(home.glob(f"registry/cache/*/{CRATE}.crate"))
    return found[0] if found else None


def unpatched(vendor: Path) -> tuple[dict[str, bytes] | None, list[str]]:
    """The vendored tree with its patch reversed, or the faults that stop it."""
    files = read_tree(vendor)
    patch = files.get(PATCH)
    if patch is None:
        return None, [f"{vendor}/{PATCH} is missing"]
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp) / "tree"
        for name, data in files.items():
            if name in EXTRAS:
                continue
            target = work / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
        (Path(tmp) / PATCH).write_bytes(patch)
        run = subprocess.run(
            ["git", "apply", "-R", f"../{PATCH}"],
            cwd=work,
            capture_output=True,
            text=True,
            check=False,
        )
        if run.returncode != 0:
            return None, [f"{PATCH} does not reverse over {vendor}: {run.stderr.strip()}"]
        return read_tree(work), []


def check(vendor: Path, pristine_digest: str, tarball: Path | None) -> list[str]:
    """Each fault of the vendored tree against the published crate."""
    faults: list[str] = []
    if tarball is not None:
        data = tarball.read_bytes()
        if hashlib.sha256(data).hexdigest() != CRATE_SHA256:
            faults.append(f"{tarball}: its checksum is not {CRATE_SHA256}")
        elif tree_digest(crate_files(data)) != pristine_digest:
            faults.append(f"{tarball}: its kept files do not hash to {pristine_digest}")
    tree, refused = unpatched(vendor)
    faults += refused
    if tree is None:
        return faults
    for name in sorted(tree):
        if name in DROPPED:
            faults.append(f"{vendor}/{name}: a file the copy leaves out")
    if tree_digest(tree) != pristine_digest:
        faults.append(
            f"{vendor} with {PATCH} reversed is not {CRATE} as published:"
            " a byte differs, or a file is added or missing"
        )
    return faults


def write_patch(vendor: Path, tarball: Path) -> str:
    """The unified diff from the kept files of the crate to the vendored tree."""
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        for side, files in (
            ("a", crate_files(tarball.read_bytes())),
            ("b", {k: v for k, v in read_tree(vendor).items() if k not in EXTRAS}),
        ):
            for name, data in files.items():
                target = work / side / name
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(data)
        run = subprocess.run(
            ["diff", "-ruN", "a", "b"], cwd=work, capture_output=True, text=True, check=False
        )
    # A label line carries the time of the file after a tab: drop it, so two
    # runs write one patch.
    lines = [
        line.split("\t", 1)[0] if line.startswith(("--- ", "+++ ")) else line
        for line in run.stdout.splitlines(keepends=True)
    ]
    return "".join(line if line.endswith("\n") else line + "\n" for line in lines)


def main(argv: list[str]) -> int:
    command = argv[1] if len(argv) > 1 else "check"
    tarball = cached_crate()
    if command == "write-patch":
        if tarball is None:
            print(f"vendor-naga: no {CRATE}.crate in the cargo cache", file=sys.stderr)
            return 1
        (VENDOR / PATCH).write_text(write_patch(VENDOR, tarball))
        print(f"vendor-naga: wrote {VENDOR / PATCH}")
        return 0
    if command != "check":
        print(f"vendor-naga: unknown command {command}", file=sys.stderr)
        return 2
    faults = check(VENDOR, PRISTINE_DIGEST, tarball)
    for fault in faults:
        print(f"ERROR {fault}")
    if faults:
        return 1
    source = "the cached tarball and the pins" if tarball else "the pins"
    print(f"vendor-naga: vendor/naga is {CRATE} plus {PATCH}, read against {source}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
