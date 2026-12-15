"""Each rule of `module_layout.py`, against a tree that breaches it.

A check that cannot fail holds no rule: each case writes one breach into a
scratch tree and asserts the run names it, and that a held crate fails.
"""

import tempfile
import unittest
from pathlib import Path

import module_layout as ml


class Tree:
    """The module pointed at a scratch tree, restored on exit."""

    def __init__(self, root: Path, held: set[str]):
        self.root = root
        self.held = held
        self.was = (ml.ROOT, ml.HELD)

    def __enter__(self):
        ml.ROOT, ml.HELD = self.root, self.held
        return self

    def __exit__(self, *_):
        ml.ROOT, ml.HELD = self.was


def write(root: Path, rel: str, text: str) -> None:
    path = root / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


GOOD_LIB = """//! The demo crate.

#![forbid(unsafe_code)]

/// The state the crate owns.
mod state;
/// The tests of the state.
#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;

pub use state::{
    State,
    Other,
};
"""


class ModuleLayout(unittest.TestCase):
    def run_on(self, files: dict[str, str]) -> dict[str, list[str]]:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        for rel, text in files.items():
            write(root, rel, text)
        with Tree(root, {"ambre-demo"}):
            return ml.breaches()

    def test_a_declaration_file_passes(self):
        found = self.run_on({"crates/ambre-demo/src/lib.rs": GOOD_LIB})
        self.assertEqual(found, {})

    def test_an_item_in_a_declaration_file_is_refused(self):
        lib = GOOD_LIB + "\npub struct Leftover;\n"
        found = self.run_on({"crates/ambre-demo/src/logic/mod.rs": lib})
        self.assertIn("Leftover", found["ambre-demo"][0])

    def test_an_inline_module_is_refused(self):
        lib = GOOD_LIB + "\n/// Inline.\nmod inline {\n    fn f() {}\n}\n"
        found = self.run_on({"crates/ambre-demo/src/lib.rs": lib})
        self.assertIn("mod inline", found["ambre-demo"][0])

    def test_a_module_without_a_purpose_is_refused(self):
        lib = "mod state;\n"
        found = self.run_on({"crates/ambre-demo/src/lib.rs": lib})
        self.assertIn("has 0", found["ambre-demo"][0])

    def test_a_glob_use_is_refused(self):
        for line in ("pub use state::*;", "pub(crate) use state::*;", "use state::*;",
                     "pub(super) use super::*;", "pub use state::{Other, *};"):
            found = self.run_on({"crates/ambre-demo/src/lib.rs": GOOD_LIB + line + "\n"})
            self.assertIn("hides the names", found["ambre-demo"][0], line)

    def test_the_pool_a_prelude_and_a_test_glob_pass(self):
        lines = "use super::*;\nuse leptos::prelude::*;\n#[cfg(test)]\nuse state::*;\n"
        found = self.run_on({"crates/ambre-demo/src/logic/mod.rs": GOOD_LIB + lines})
        self.assertEqual(found, {})

    def test_a_long_file_is_refused_and_its_tests_do_not_count(self):
        body = "fn f() {}\n" * (ml.BUDGET - 10)
        tests = "#[cfg(test)]\nmod tests {\n" + "    fn t() {}\n" * 500 + "}\n"
        found = self.run_on({"crates/ambre-demo/src/state.rs": body + tests})
        self.assertEqual(found, {})
        found = self.run_on({"crates/ambre-demo/src/state.rs": body * 2})
        self.assertIn("over the budget", found["ambre-demo"][0])

    def test_an_exception_line_keeps_a_long_file(self):
        body = "// layout-exception: one walk read in order\n" + "fn f() {}\n" * 900
        self.assertEqual(self.run_on({"crates/ambre-demo/src/walk.rs": body}), {})

    def test_a_test_file_has_no_budget(self):
        body = "fn t() {}\n" * 900
        self.assertEqual(self.run_on({"crates/ambre-demo/src/state_tests.rs": body}), {})

    def test_a_file_beside_its_folder_of_modules_is_refused(self):
        found = self.run_on(
            {"crates/ambre-demo/src/state.rs": "fn f() {}\n", "crates/ambre-demo/src/state/part.rs": "fn g() {}\n"}
        )
        self.assertIn("move it to state/mod.rs", found["ambre-demo"][0])

    def test_a_folder_of_data_beside_a_file_passes(self):
        found = self.run_on(
            {"crates/ambre-demo/src/state.rs": "fn f() {}\n", "crates/ambre-demo/src/state/case.json": "{}\n"}
        )
        self.assertEqual(found, {})


if __name__ == "__main__":
    unittest.main()
