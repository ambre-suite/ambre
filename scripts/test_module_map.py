#!/usr/bin/env python3
"""What `module_map.py` prints, and what it leaves out.

A map is read and never checked, so nothing in CI notices when it drops a
module: the tree still looks whole, one branch shorter. Each case below builds
a small crate on disk and freezes one shape the workspace holds: a `mod.rs`
with children, a `#[path]` test sibling, an attribute on the line of its
`mod`, a module the `cfg` of a target guards, and a path into the tree.

Run: `just test-scripts`, or `python3 -m unittest discover -s scripts`.
"""

from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import module_map  # noqa: E402  -- the module under test

LIB = """//! A crate.

#![forbid(unsafe_code)]

/// The engine.
pub mod logic;
/// The chrome, on wasm alone.
#[cfg(target_arch = "wasm32")]
pub mod chrome;
/// The tests of the crate root.
#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;

pub use logic::Engine;
"""

LOGIC = """/// The document and its reads.
pub mod document;
/// The undo history.
mod history;
"""

DOCUMENT = """/// The anchors in a body.
pub mod anchors;
"""

HISTORY = """pub struct History;

/// The tests of the history.
#[cfg(test)] #[path = "history_tests.rs"] mod tests;
"""


class Crate(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.folder = Path(self.tmp.name) / "ambre-thing"
        files = {
            "src/lib.rs": LIB,
            "src/lib_tests.rs": "",
            "src/chrome.rs": "",
            "src/logic/mod.rs": LOGIC,
            "src/logic/document/mod.rs": DOCUMENT,
            "src/logic/document/anchors.rs": "",
            "src/logic/history.rs": HISTORY,
            "src/logic/history_tests.rs": "",
        }
        for rel, text in files.items():
            path = self.folder / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def printed(self, tests: bool = False, dotted: str = "") -> list[str]:
        root = module_map.tree(self.folder / "src/lib.rs", "ambre-thing", "", tests, set())
        node = module_map.subtree(root, dotted)
        assert node is not None
        return module_map.lines(node, self.folder)

    def test_each_module_prints_its_file_and_its_purpose_by_depth(self) -> None:
        self.assertEqual(
            self.printed(),
            [
                "ambre-thing  src/lib.rs",
                "  logic  src/logic/mod.rs  The engine.",
                "    document  src/logic/document/mod.rs  The document and its reads.",
                "      anchors  src/logic/document/anchors.rs  The anchors in a body.",
                "    history  src/logic/history.rs  The undo history.",
                "  chrome  src/chrome.rs  The chrome, on wasm alone.",
            ],
        )

    def test_the_test_modules_print_under_tests_through_their_path(self) -> None:
        printed = self.printed(tests=True)
        self.assertIn("  tests  src/lib_tests.rs  The tests of the crate root.", printed)
        self.assertIn(
            "      tests  src/logic/history_tests.rs  The tests of the history.", printed
        )

    def test_a_path_prints_its_subtree_alone(self) -> None:
        self.assertEqual(
            self.printed(dotted="logic::document"),
            [
                "document  src/logic/document/mod.rs  The document and its reads.",
                "  anchors  src/logic/document/anchors.rs  The anchors in a body.",
            ],
        )

    def test_a_path_that_names_no_module_finds_none(self) -> None:
        root = module_map.tree(self.folder / "src/lib.rs", "ambre-thing", "", False, set())
        self.assertIsNone(module_map.subtree(root, "logic::nothing"))


class CrateNames(unittest.TestCase):
    def test_a_crate_answers_with_and_without_its_prefix(self) -> None:
        known = {"ambre-prose": Path("p"), "driver": Path("d")}
        self.assertEqual(module_map.resolve_crate("prose", known), "ambre-prose")
        self.assertEqual(module_map.resolve_crate("ambre-prose", known), "ambre-prose")
        self.assertEqual(module_map.resolve_crate("driver", known), "driver")
        self.assertIsNone(module_map.resolve_crate("nothing", known))

    def test_the_workspace_crates_are_found(self) -> None:
        known = module_map.crates()
        self.assertIn("ambre-prose", known)
        self.assertIn("ambre-server", known)


if __name__ == "__main__":
    unittest.main()
