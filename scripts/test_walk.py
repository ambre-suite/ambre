#!/usr/bin/env python3
"""Which walks `walk.py` reads in the listing of the test runner.

Run: `just test-scripts`, or `python3 -m unittest discover -s scripts`.
"""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import walk  # noqa: E402  -- the module under test


class Names(unittest.TestCase):
    """The listing holds one line a test, and lines of the runner."""

    def test_each_line_of_a_test_is_a_name(self) -> None:
        listing = "Set timeout to 90 seconds...\na::b: test\na::c: test\n\n2 tests, 0 benchmarks\n"
        self.assertEqual(walk.names(listing), ["a::b", "a::c"])

    def test_a_listing_of_none_names_none(self) -> None:
        self.assertEqual(walk.names("0 tests, 0 benchmarks\n"), [])


if __name__ == "__main__":
    unittest.main()
