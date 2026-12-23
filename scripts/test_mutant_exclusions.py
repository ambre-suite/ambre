"""`mutant_exclusions.py` names an exclusion that matches nothing, and no other.

The list of mutants is given: no test runs `cargo-mutants`.
"""

import contextlib
import io
import sys
import tempfile
import tomllib
import unittest
import unittest.mock
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import mutant_exclusions as me  # noqa: E402  -- the module under test

MUTANTS = [
    "crates/demo/src/http/request.rs:12:5: replace fetch -> bool with true",
    "crates/demo/src/state.rs:40:9: replace > with >= in State::kept",
]


class MutantExclusions(unittest.TestCase):
    def run_on(self, config: str, mutants: list[str]) -> tuple[int, str]:
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "mutants.toml"
            path.write_text(config)
            out = io.StringIO()
            with (unittest.mock.patch.object(me, "CONFIG", path),
                  unittest.mock.patch.object(me, "listed", lambda _: mutants),
                  contextlib.redirect_stdout(out)):
                return me.main(), out.getvalue()

    def test_an_exclusion_that_matches_passes(self):
        code, out = self.run_on(
            r"exclude_re = ['http/request\.rs:.*replace fetch -> ', 'in State::kept']", MUTANTS)
        self.assertEqual(code, 0, out)

    def test_an_exclusion_of_a_file_that_moved_fails_and_is_named(self):
        code, out = self.run_on(
            r"exclude_re = ['http\.rs:.*replace fetch -> ', 'in State::kept']", MUTANTS)
        self.assertEqual(code, 1)
        self.assertIn(r"http\.rs:.*replace fetch", out)
        self.assertNotIn("`in State::kept`", out)

    def test_a_check_that_reads_nothing_fails(self):
        self.assertEqual(self.run_on("exclude_re = []", MUTANTS)[0], 1)
        self.assertEqual(self.run_on("exclude_re = ['in State::kept']", [])[0], 1)

    def test_the_list_keeps_the_scope_and_drops_the_exclusions(self):
        kept = tomllib.loads(me.scope_only({
            "examine_globs": ["crates/demo/src/**/*.rs"],
            "exclude_globs": ["crates/demo/src/mock.rs"],
            "exclude_re": ["in State::kept"],
        }))
        self.assertEqual(kept, {
            "examine_globs": ["crates/demo/src/**/*.rs"],
            "exclude_globs": ["crates/demo/src/mock.rs"],
        })


if __name__ == "__main__":
    unittest.main()
