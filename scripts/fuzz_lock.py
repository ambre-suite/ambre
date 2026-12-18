#!/usr/bin/env python3
"""The fuzz lockfile resolves every crate it shares with the workspace to a
version the workspace lockfile holds.

`fuzz/` is a workspace of its own, so its lockfile drifts unless something
holds it. A drifted Loro fuzzes a CRDT the client does not ship: on
2026-12-17 the fuzz lockfile carried Loro 1.16, whose import panics on a root
name Loro 1.13 takes (`AUTHOR-044`). The check reads both lockfiles and names
each shared crate whose fuzz version the workspace does not hold.

Run: `just fuzz-lock`. Repair: `cp Cargo.lock fuzz/Cargo.lock`, then any cargo
command in `fuzz/`, which adds the crates the fuzz workspace alone needs.
"""

from __future__ import annotations

import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WORKSPACE_LOCK = ROOT / "Cargo.lock"
FUZZ_LOCK = ROOT / "fuzz" / "Cargo.lock"


def versions(lock: str) -> dict[str, set[str]]:
    """Each package name of `lock`, with every version it resolves to."""
    held: dict[str, set[str]] = {}
    for package in tomllib.loads(lock).get("package", []):
        held.setdefault(package["name"], set()).add(package["version"])
    return held


def drift(workspace: str, fuzz: str) -> list[str]:
    """One line per shared crate whose fuzz version the workspace lacks."""
    ours, theirs = versions(workspace), versions(fuzz)
    lines = []
    for name in sorted(ours.keys() & theirs.keys()):
        stray = sorted(theirs[name] - ours[name])
        if stray:
            held = ", ".join(sorted(ours[name]))
            lines.append(f"{name}: fuzz {', '.join(stray)}, workspace {held}")
    return lines


def main() -> int:
    lines = drift(WORKSPACE_LOCK.read_text(), FUZZ_LOCK.read_text())
    for line in lines:
        print(f"fuzz-lock: {line}")
    if lines:
        print(
            "fuzz-lock: the fuzz lockfile resolves a shared crate the workspace does not ship. "
            "Run `cp Cargo.lock fuzz/Cargo.lock`, then `cargo metadata` in fuzz/."
        )
        return 1
    print("fuzz-lock: every shared crate matches the workspace")
    return 0


if __name__ == "__main__":
    sys.exit(main())
