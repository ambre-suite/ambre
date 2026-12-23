#!/usr/bin/env python3
"""Every exclusion of `.cargo/mutants.toml` still matches a mutant.

An entry of `exclude_re` names a function or a file. A rename leaves the entry
in place with nothing to match. The mutant it excluded then survives the nightly
run, and the reason beside the entry describes code that is gone. This check
lists the mutants of the scope with no exclusion applied, and fails on each
entry that matches none.

`cargo mutants --list` reads the sources and builds nothing, so the check takes
a few seconds. It needs `cargo-mutants`, which the nightly job installs.

Run: `just mutant-exclusions`. It writes nothing in the repository.
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CONFIG = ROOT / ".cargo" / "mutants.toml"
SCOPE = ("examine_globs", "exclude_globs")


def unmatched(patterns: list[str], mutants: list[str]) -> list[str]:
    """The entries of `patterns` that match no line of `mutants`, in order."""
    return [p for p in patterns if not any(re.search(p, m) for m in mutants)]


def scope_only(config: dict) -> str:
    """The TOML text of `config` with its scope and no exclusion by name."""
    # A JSON array of strings is a TOML array too.
    return "".join(f"{key} = {json.dumps(config.get(key, []))}\n" for key in SCOPE)


def listed(config: dict) -> list[str]:
    """One line per mutant of the scope, as `cargo mutants --list` prints it."""
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "mutants.toml"
        path.write_text(scope_only(config), encoding="utf-8")
        run = subprocess.run(
            ["cargo", "mutants", "--list", "--colors", "never", "--config", str(path)],
            cwd=ROOT, stdout=subprocess.PIPE, text=True, check=True)
    return run.stdout.splitlines()


def main() -> int:
    config = tomllib.loads(CONFIG.read_text(encoding="utf-8"))
    patterns = config.get("exclude_re", [])
    mutants = listed(config)
    if not patterns or not mutants:
        print(f"ERROR: read {len(patterns)} exclusions and {len(mutants)} mutants. "
              "A check that reads nothing holds nothing.")
        return 1
    dead = unmatched(patterns, mutants)
    for pattern in dead:
        print(f"ERROR .cargo/mutants.toml: `{pattern}` matches no mutant. "
              "Name the code where it is now, or remove the entry with its reason.")
    print(f"mutant exclusions: {len(patterns)} read against {len(mutants)} mutants, "
          f"{len(dead)} dead")
    return 1 if dead else 0


if __name__ == "__main__":
    sys.exit(main())
