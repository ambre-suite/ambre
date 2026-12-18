#!/usr/bin/env python3
"""What `fuzz_lock.py` refuses, and what it lets through.

Run: `just test-scripts`, or `python3 -m unittest discover -s scripts`.
"""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import fuzz_lock  # noqa: E402  -- the module under test


def lock(*packages: tuple[str, str]) -> str:
    """A lockfile that resolves each `(name, version)` of `packages`."""
    return "version = 4\n" + "".join(
        f'\n[[package]]\nname = "{name}"\nversion = "{version}"\n' for name, version in packages
    )


class Drift(unittest.TestCase):
    def test_a_shared_crate_at_another_version_is_named(self) -> None:
        workspace = lock(("loro", "1.13.6"), ("serde", "1.0.0"))
        fuzz = lock(("loro", "1.16.2"), ("serde", "1.0.0"))
        self.assertEqual(
            fuzz_lock.drift(workspace, fuzz), ["loro: fuzz 1.16.2, workspace 1.13.6"]
        )

    def test_a_crate_of_the_fuzz_workspace_alone_passes(self) -> None:
        workspace = lock(("loro", "1.13.6"))
        fuzz = lock(("loro", "1.13.6"), ("libfuzzer-sys", "0.4.10"))
        self.assertEqual(fuzz_lock.drift(workspace, fuzz), [])

    def test_a_version_the_workspace_holds_beside_another_passes(self) -> None:
        workspace = lock(("rand", "0.8.5"), ("rand", "0.9.2"))
        fuzz = lock(("rand", "0.8.5"))
        self.assertEqual(fuzz_lock.drift(workspace, fuzz), [])

    def test_the_repository_lockfiles_agree(self) -> None:
        self.assertEqual(
            fuzz_lock.drift(fuzz_lock.WORKSPACE_LOCK.read_text(), fuzz_lock.FUZZ_LOCK.read_text()),
            [],
        )


if __name__ == "__main__":
    unittest.main()
