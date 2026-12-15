#!/usr/bin/env python3
"""What `next_id.py` answers, against a repository with sibling branches.

Two sessions cut from one integration branch each took the next free id of a
prefix, and the clash showed only at merge. The answer this script gives is
only worth something if it reads every branch, takes the highest of them, and
says when two branches already gave one id to two rules.

Run: `just test-scripts`, or `python3 -m unittest discover -s scripts`.
"""

from __future__ import annotations

import contextlib
import io
import os
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import next_id  # noqa: E402  -- the module under test

TABLE = (
    "| ID | Kind | Statement | Sources | Gap | Mechanism | Status |\n"
    "| :--- | :--- | :--- | :--- | :--- | :--- | :--- |\n"
)
MAIN = {"ARCH-001": "The relay MUST seal.", "ARCH-002": "The relay MUST drop."}


def contract_row(rid: str, statement: str) -> str:
    return f"| `{rid}` | `INV` | {statement} | -- | none | not built | unimplemented |\n"


class SiblingBranches(unittest.TestCase):
    """`main` holds 002; `one` took 003 and 004, `two` took 003 for another rule."""

    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.origin = Path(tmp.name) / "origin"
        self.work = Path(tmp.name) / "work"
        self.origin.mkdir()
        self.env = {"GIT_AUTHOR_NAME": "a", "GIT_AUTHOR_EMAIL": "a@a", "GIT_COMMITTER_NAME": "a",
                    "GIT_COMMITTER_EMAIL": "a@a", "PATH": "/usr/bin:/bin", "HOME": tmp.name}
        self.git(self.origin, "init", "-q", "-b", "main")
        self.commit("main", MAIN)
        self.commit("one", {**MAIN, "ARCH-003": "The worker MUST wait.", "ARCH-004": "The worker MUST stop."})
        self.commit("two", {**MAIN, "ARCH-003": "The relay MUST log."})
        # Squash-landed: its rule is ARCH-001 on main, under the number it held before.
        self.commit("landed", {**MAIN, "ARCH-009": "The relay MUST seal."})
        # A tip older than the window is not read.
        old = time.strftime("%Y-%m-%dT%H:%M:%S", time.gmtime(time.time() - 60 * 86400))
        self.commit("old", {**MAIN, "ARCH-020": "The relay MUST wait."}, date=old)
        self.git(self.origin, "checkout", "-q", "main")
        self.git(self.work.parent, "clone", "-q", str(self.origin), str(self.work))

    def git(self, cwd: Path, *args: str, date: str | None = None) -> str:
        env = {**self.env, **({"GIT_COMMITTER_DATE": date} if date else {})}
        return subprocess.run(["git", *args], cwd=cwd, env=env, check=True,
                              capture_output=True, text=True).stdout.strip()

    def commit(self, branch: str, rows: dict[str, str], date: str | None = None) -> None:
        if branch != "main":
            self.git(self.origin, "checkout", "-q", "-B", branch, "main")
        doc = self.origin / "specs" / "1-Foundations" / "a.md"
        doc.parent.mkdir(parents=True, exist_ok=True)
        doc.write_text(TABLE + "".join(contract_row(r, s) for r, s in rows.items()))
        self.git(self.origin, "add", "-A")
        self.git(self.origin, "commit", "-q", "-m", branch, date=date)

    def run_it(self, *argv: str) -> tuple[int, str, str]:
        out, err = io.StringIO(), io.StringIO()
        saved = dict(os.environ)
        os.environ.update(self.env)
        try:
            with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
                code = next_id.main(list(argv), root=self.work)
        finally:
            os.environ.clear()
            os.environ.update(saved)
        return code, out.getvalue(), err.getvalue()

    def test_the_next_free_number_follows_the_highest_of_every_branch(self) -> None:
        code, out, _ = self.run_it("ARCH", "2")
        self.assertEqual(0, code)
        self.assertIn("ARCH on origin/main: highest 002, next free ARCH-003..004", out)
        self.assertIn("next free ARCH-005..006 <- use this", out)

    def test_each_id_above_main_names_the_branches_that_hold_it(self) -> None:
        _, out, _ = self.run_it("ARCH")
        self.assertIn("  ARCH-003  one, two\n", out)
        self.assertIn("  ARCH-004  one\n", out)

    def test_two_branches_giving_one_id_to_two_rules_is_a_warning(self) -> None:
        _, out, _ = self.run_it("ARCH")
        self.assertIn("warning: ARCH-003 carries different rules: one vs two", out)
        self.assertNotIn("warning: ARCH-004", out)

    def test_an_id_whose_rule_main_states_under_another_id_is_ignored(self) -> None:
        _, out, _ = self.run_it("ARCH")
        self.assertIn("ignored 1 id of landed branches", out)
        self.assertNotIn("ARCH-010", out)

    def test_a_branch_older_than_the_window_is_not_read(self) -> None:
        _, out, _ = self.run_it("ARCH")
        self.assertNotIn("ARCH-020", out)
        _, out, _ = self.run_it("ARCH", "--days", "90")
        self.assertIn("next free ARCH-021 <- use this", out)

    def test_the_work_tree_counts_as_a_source(self) -> None:
        doc = self.work / "specs" / "1-Foundations" / "a.md"
        doc.write_text(doc.read_text() + contract_row("ARCH-005", "The worker MUST hold."))
        _, out, _ = self.run_it("ARCH", "--no-fetch")
        self.assertIn("next free ARCH-006 <- use this", out)
        self.assertIn("  ARCH-005  work tree\n", out)

    def test_a_branch_pushed_after_the_clone_shows_after_a_fetch_alone(self) -> None:
        self.commit("three", {**MAIN, "ARCH-003": "The worker MUST wait.", "ARCH-007": "A MUST b."})
        _, out, _ = self.run_it("ARCH", "--no-fetch")
        self.assertIn("next free ARCH-005 <- use this", out)
        _, out, _ = self.run_it("ARCH")
        self.assertIn("next free ARCH-008 <- use this", out)

    def test_an_unknown_prefix_fails_naming_the_closest(self) -> None:
        code, out, err = self.run_it("ARCJ", "--no-fetch")
        self.assertEqual(2, code)
        self.assertEqual("", out)
        self.assertIn("no id carries the prefix ARCJ; closest: ARCH", err)


if __name__ == "__main__":
    unittest.main()
