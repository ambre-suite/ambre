#!/usr/bin/env python3
"""Walk over every control of a page, each walk in a browser of its own.

A walk of `crates/ambre-app/src/shell/*_walk_tests.rs` opens a page about two
hundred times, and each page leaves some 2 MB in the memory of the module. The
walks of one application together would pass the 4 GB a module can address, so
no suite runs them: each is `#[ignore]`d, and this script starts one browser
for each.

It prints what each walk cost, and fails when one fails.

Run: `just walk <app>`, or `just walk-branch` for the walks of each branch.
"""

from __future__ import annotations

import os
import subprocess
import sys
import time

# No `-q`: cargo hands it on to the runner, which refuses it after `--list`.
CARGO = ("cargo", "test", "--target", "wasm32-unknown-unknown", "-p", "ambre-app", "--lib", "--")
# One walk takes 20 to 140 s on a slow machine.
WALK_SECONDS = "300"


def names(listing: str) -> list[str]:
    """The tests a `--list` of the runner names, in order."""
    suffix = ": test"
    return [line.removesuffix(suffix) for line in listing.splitlines() if line.endswith(suffix)]


def main(argv: list[str]) -> int:
    """Run each walk whose name holds the one argument."""
    if len(argv) != 1:
        print("usage: walk.py <part of the name of a walk>", file=sys.stderr)
        return 2
    env = {**os.environ, "WASM_BINDGEN_TEST_TIMEOUT": WALK_SECONDS}
    listing = subprocess.run([*CARGO, "--list", argv[0]], env=env, stdout=subprocess.PIPE, text=True, check=True)
    walks = names(listing.stdout)
    if not walks:
        print(f"no walk holds {argv[0]!r} in its name", file=sys.stderr)
        return 1
    failed = []
    for walk in walks:
        began = time.monotonic()
        run = subprocess.run(
            [*CARGO, "--include-ignored", "--exact", walk],
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
        )
        # A filter that names no test passes with none run.
        passed = run.returncode == 0 and "1 passed" in run.stdout
        print(f"{time.monotonic() - began:6.0f} s  {'ok' if passed else 'FAIL'}  {walk}", flush=True)
        if not passed:
            print(run.stdout)
            failed.append(walk)
    print(f"{len(walks) - len(failed)} of {len(walks)} walks passed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
