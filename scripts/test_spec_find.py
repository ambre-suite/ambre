#!/usr/bin/env python3
"""What `spec_find.py` prints, and what it leaves out.

A search is read and never checked, so nothing in CI notices when it prints a
row whole again, loses the heading of a prose hit, or stops counting past the
cap. Each case below freezes one of those, on a fixture document parsed through
`corpus.py`, the way the script reads the corpus.

Run: `just test-scripts`, or `python3 -m unittest discover -s scripts`.
"""

from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import corpus  # noqa: E402
import spec_find  # noqa: E402  -- the module under test

HEAD = "| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |"
RULE = "|---|---|---|---|---|---|---|"

DOC = "\n".join(
    [
        "# AMBRE -- FEATURE: SPELLING",
        "",
        "## 2. MODEL",
        "",
        "The spell checker runs on the converter thread.",
        "",
        "### 2.1 Lookups",
        "",
        HEAD,
        RULE,
        "| `SPELL-001` | `INV` | The checker MUST answer 200 words in 10 ms. | the budgets"
        " | `spell::tests::fast` | none | verified |",
        "| `SPELL-002` | `POST` | A miss MUST mark the word. | `SPELL-001` | none | none"
        " | verified |",
        "",
        "Long " + "x" * 200 + " Spell",
    ]
)


def printed(term: str, regex: bool = False) -> list[str]:
    return [h.text for h in spec_find.hits(corpus.parse(DOC), spec_find.matcher(term, regex))]


class Hits(unittest.TestCase):
    def test_a_row_prints_its_id_its_kind_and_its_statement_alone(self) -> None:
        self.assertEqual(
            printed("200 words"),
            ["SPELL-001 [INV] The checker MUST answer 200 words in 10 ms."],
        )

    def test_a_row_is_found_by_any_cell(self) -> None:
        self.assertEqual(
            printed("SPELL-001"),
            [
                "SPELL-001 [INV] The checker MUST answer 200 words in 10 ms.",
                "SPELL-002 [POST] A miss MUST mark the word.",
            ],
        )

    def test_a_prose_hit_prints_its_line_its_heading_and_itself(self) -> None:
        self.assertEqual(
            printed("converter thread"),
            ["5 [## 2. MODEL] The spell checker runs on the converter thread."],
        )

    def test_a_long_prose_line_is_cut_at_the_width(self) -> None:
        (hit,) = printed("long x")
        line = hit.split("] ", 1)[1]
        self.assertEqual(len(line), spec_find.WIDTH)
        self.assertTrue(line.endswith("..."))

    def test_case_is_ignored_for_a_term_and_a_regex(self) -> None:
        self.assertEqual(len(printed("SPELL CHECKER")), 1)
        self.assertEqual(len(printed(r"spell-00[12]", regex=True)), 2)


class Report(unittest.TestCase):
    def test_the_output_stops_at_the_cap_and_counts_every_hit(self) -> None:
        many = [spec_find.Hit(n, f"hit {n}") for n in range(5)]
        found = [(corpus.ROOT / "specs/a.md", many), (corpus.ROOT / "specs/b.md", many)]
        lines = spec_find.report(found, cap=3)
        self.assertEqual(
            lines,
            [
                "specs/a.md",
                "  hit 0",
                "  hit 1",
                "  hit 2",
                "10 hits in 2 files, 3 shown: narrow with --file or a longer term",
            ],
        )


class Documents(unittest.TestCase):
    def test_a_glob_narrows_by_path_or_by_name(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            specs = Path(tmp)
            for rel in ("4-Prose/spell.md", "5-Call/call.md", "glossary.md"):
                (specs / rel).parent.mkdir(parents=True, exist_ok=True)
                (specs / rel).write_text("# T\n")
            with mock.patch.object(spec_find, "SPECS", specs):
                names = lambda globs: [p.name for p in spec_find.documents(globs)]  # noqa: E731
                self.assertEqual(names(None), ["spell.md", "call.md", "glossary.md"])
                self.assertEqual(names(["4-Prose/*"]), ["spell.md"])
                self.assertEqual(names(["*call*"]), ["call.md"])

    def test_the_audits_stay_out(self) -> None:
        self.assertTrue(all("audits" not in p.parts for p in spec_find.documents(None)))
        self.assertEqual(spec_find.SPECS, corpus.ROOT / "specs")


if __name__ == "__main__":
    unittest.main()
