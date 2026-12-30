#!/usr/bin/env python3
"""Each vendored crate that carries an `ambre.patch` is the published crate plus that patch.

`CRATES` names them. A copy that drifts from its pair ships code no review
read. So this gate removes the patch from a copy of the vendored tree and
hashes the result. It fails unless the hash is the one of the published crate.

The published crate leaves the registry once the workspace patches it, so CI
holds no copy of the tarball. The gate reads two pinned figures instead:

* `sha256`, the checksum of the `.crate` tarball that `Cargo.lock` recorded
  before the patch;
* `pristine`, the digest of the files the copy keeps, read from that tarball.

When the tarball sits in the cargo cache, the gate also checks both figures
against it, so a forged pin fails on any machine that holds the crate.

Commands:

* `check` (the default) fails on each of these:
  * a directory of `vendor/` with an `ambre.patch` that `CRATES` leaves out;
  * a file of a copy that is neither a kept file of the crate nor one of
    `EXTRAS`;
  * a patch that does not reverse cleanly over the vendored tree;
  * a tree, patch removed, whose digest is not `pristine`;
  * a cached tarball whose checksum is not `sha256`, or whose kept files do
    not hash to `pristine`.
* `write-patch <name>` writes the `ambre.patch` of one crate again from the
  cached tarball and the vendored tree. It needs the tarball in the cargo cache.

Run: `just vendored-crates`.
"""

from __future__ import annotations

import hashlib
import io
import os
import subprocess
import sys
import tarfile
import tempfile
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
VENDOR = ROOT / "vendor"
PATCH = "ambre.patch"
# The files of the copy that the published crate does not hold.
EXTRAS = frozenset({"PATCH.md", PATCH})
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


@dataclass(frozen=True)
class Crate:
    """One published crate that the workspace vendors with a patch."""

    name: str
    version: str
    sha256: str
    pristine: str

    @property
    def release(self) -> str:
        """The directory name inside the tarball, and the stem of its file."""
        return f"{self.name}-{self.version}"


CRATES = (
    Crate(
        name="getrandom",
        version="0.2.17",
        sha256="ff2abc00be7fca6ebc474524697ae276ad847ad0a6b3faa4bcb027e9a4614ad0",
        pristine="c2c03bee2a48a32081ee2eefd078141afc0be678de28179bf151c30a7bc69036",
    ),
    Crate(
        name="naga",
        version="28.0.0",
        sha256="618f667225063219ddfc61251087db8a9aec3c3f0950c916b614e403486f1135",
        pristine="d6e1da30044b1047bc33ab04559adf7e2cce5255649fa4c5a798f4dd21a2ac56",
    ),
    Crate(
        name="reactive_graph",
        version="0.2.16",
        sha256="3bcec36a2d1b9a53a4129b3270b19e3df6f6b88c2e7c97ed9404dc9307f137d7",
        pristine="0557aa50a37198b78184593e11f13236f1755ca610fc2babaa130efc83930da0",
    ),
    Crate(
        name="read-fonts",
        version="0.39.2",
        sha256="c4ed38b89c2c77ff968c524145ad65fb010f38af5c7a224b53b81d47ac2daa81",
        pristine="8edceaff907cf4fc27b73caf0276ade4c9e1b66a365502260d98fda5ac098e8d",
    ),
)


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


def cached_crate(crate: Crate) -> Path | None:
    """The tarball of `crate` in the cargo cache, if any."""
    home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    found = sorted(home.glob(f"registry/cache/*/{crate.release}.crate"))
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


def check(vendor: Path, crate: Crate, tarball: Path | None) -> list[str]:
    """Each fault of the vendored tree against the published crate."""
    faults: list[str] = []
    if tarball is not None:
        data = tarball.read_bytes()
        if hashlib.sha256(data).hexdigest() != crate.sha256:
            faults.append(f"{tarball}: its checksum is not {crate.sha256}")
        elif tree_digest(crate_files(data)) != crate.pristine:
            faults.append(f"{tarball}: its kept files do not hash to {crate.pristine}")
    tree, refused = unpatched(vendor)
    faults += refused
    if tree is None:
        return faults
    for name in sorted(tree):
        if name in DROPPED:
            faults.append(f"{vendor}/{name}: a file the copy leaves out")
    if tree_digest(tree) != crate.pristine:
        faults.append(
            f"{vendor} with {PATCH} reversed is not {crate.release} as published:"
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
    # runs write one patch. A file the copy adds is a creation, so its reverse
    # removes the file and leaves no empty one.
    published = {f"--- a/{name}" for name in crate_files(tarball.read_bytes())}
    lines: list[str] = []
    for line in run.stdout.splitlines(keepends=True):
        if line.startswith(("--- a/", "+++ b/")) and "\t" in line:
            label = line.split("\t", 1)[0]
            created = label.startswith("---") and label not in published
            line = "--- /dev/null" if created else label
        lines.append(line)
    return "".join(line if line.endswith("\n") else line + "\n" for line in lines)


def unlisted(root: Path, crates: tuple[Crate, ...]) -> list[str]:
    """Each directory of `root` that carries a patch and that `crates` leaves out."""
    known = {crate.name for crate in crates}
    return [
        f"{path.parent}: a patched copy that CRATES does not name"
        for path in sorted(root.glob(f"*/{PATCH}"))
        if path.parent.name not in known
    ]


def main(argv: list[str]) -> int:
    command = argv[1] if len(argv) > 1 else "check"
    if command == "write-patch":
        chosen = [crate for crate in CRATES if crate.name in argv[2:]]
        if not chosen:
            print("vendored-crates: name a crate of CRATES", file=sys.stderr)
            return 2
        for crate in chosen:
            tarball = cached_crate(crate)
            if tarball is None:
                print(f"vendored-crates: no {crate.release}.crate in the cargo cache", file=sys.stderr)
                return 1
            target = VENDOR / crate.name / PATCH
            target.write_text(write_patch(VENDOR / crate.name, tarball))
            print(f"vendored-crates: wrote {target}")
        return 0
    if command != "check":
        print(f"vendored-crates: unknown command {command}", file=sys.stderr)
        return 2
    faults = unlisted(VENDOR, CRATES)
    for crate in CRATES:
        tarball = cached_crate(crate)
        found = check(VENDOR / crate.name, crate, tarball)
        faults += found
        if not found:
            source = "the cached tarball and the pins" if tarball else "the pins"
            print(f"vendored-crates: vendor/{crate.name} is {crate.release} plus {PATCH}, read against {source}")
    for fault in faults:
        print(f"ERROR {fault}")
    return 1 if faults else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
