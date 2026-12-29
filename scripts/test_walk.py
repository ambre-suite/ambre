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


class Reached(unittest.TestCase):
    """The changed files name the applications to read again."""

    CSS = ".ambre-kit-label,\n.ambre-trame-view-note {\n    color: red;\n}\n.ambre-prose-band {\n    top: 0;\n}\n.murmure-entry {\n    top: 0;\n}\n"

    def test_a_file_of_one_application_reaches_it_alone(self) -> None:
        for path, app in {
            "crates/ambre-trame/src/chrome/panel.rs": "trame",
            "crates/ambre-app/src/shell/prose_page_tests.rs": "prose",
        }.items():
            self.assertEqual(walk.reached({path: [1]}, self.CSS), {app})

    def test_a_shared_control_or_style_reaches_them_all(self) -> None:
        for path in ("crates/ambre-chrome/src/kit.rs", "crates/ambre-canvas/src/theme.css", "crates/ambre-app/src/shell/mod.rs"):
            self.assertEqual(walk.reached({path: [1]}, self.CSS), set(walk.APPS))

    def test_a_rule_of_the_stylesheet_reaches_whom_it_styles(self) -> None:
        self.assertEqual(walk.reached({walk.STYLES: [6]}, self.CSS), {"prose"})
        self.assertEqual(walk.reached({walk.STYLES: [9]}, self.CSS), {"murmure"})
        self.assertEqual(walk.reached({walk.STYLES: [3]}, self.CSS), set(walk.APPS))

    def test_a_file_that_draws_no_screen_reaches_none(self) -> None:
        self.assertEqual(walk.reached({"crates/ambre-crypto/src/lib.rs": [1], "README.md": [1]}, self.CSS), set())

    def test_a_diff_names_its_files_and_lines(self) -> None:
        diff = "diff --git a/x.css b/x.css\n@@ -3 +4,2 @@\n+a\n+b\n@@ -9,2 +11,0 @@\n-c\n-d\n"
        self.assertEqual(walk.changed_lines(diff), {"x.css": [4, 5, 11]})


class Filter(unittest.TestCase):
    """A filter names walks by application and part of a name."""

    def test_an_application_and_a_part_name_its_walks_alone(self) -> None:
        chart = "shell::trame_walk::each_night::phone_with_a_chart"
        self.assertTrue(walk.holds(chart, "trame/chart"))
        self.assertTrue(walk.holds(chart, "_walk::each_night"))
        self.assertTrue(walk.holds(chart, "trame/"))
        self.assertFalse(walk.holds(chart, "toile/chart"))
        self.assertFalse(walk.holds(chart, "trame/row"))


class Known(unittest.TestCase):
    """A line of the list lives as long as a walk meets it."""

    def test_a_line_no_walk_met_is_named(self) -> None:
        known = "# state\tapps\ndefect\ttrame,prose\ta\ndefect\ttoile\tb\n"
        self.assertEqual(walk.unmet(known, "trame", {2}), [])
        self.assertEqual(walk.unmet(known, "trame", set()), ["line 2: defect\ttrame,prose\ta"])
        self.assertEqual(walk.unmet(known, "prose", {3}), ["line 2: defect\ttrame,prose\ta"])

    def test_each_walk_has_a_short_name(self) -> None:
        self.assertEqual(walk.screen("shell::trame_walk::each_night::phone_with_a_chart"), "trame/phone_with_a_chart")


if __name__ == "__main__":
    unittest.main()
