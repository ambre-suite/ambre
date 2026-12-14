#!/usr/bin/env python3
"""What `story.py` prints for a story name, and for a name no row holds.

The script is read by a session before its first line of work, and nothing in
CI reads its output. A row it drops, or an excerpt it cuts, looks like a short
roadmap and not like a bug, so each case is frozen here.

Run: `just test-scripts`, or `python3 -m unittest discover -s scripts`.
"""

from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import story  # noqa: E402  -- the module under test

ROADMAP = """# AMBRE -- ROADMAP

## 1. THE MODEL

**Rules.**

* **A story is one row.** It says what, never how.
* **Finishing a story is ticking its box, then cutting the row into the journal,
  verbatim.** No note added.
* **A milestone tags a story.** Never a feature.

---

## 3. MVP -- THE RELEASE

### Trame

| Story | Milestone | Touches |
| :--- | :--- | :--- |
| `[ ]` Sort a column | MVP | the sort. Done when `TRAME-001` reads `verified` |

### Toile

| Story | Milestone | Touches |
| :--- | :--- | :--- |
| `[ ]` Sort the layers | MVP | the layers. Done when `TOILE-001` reads `verified` |
| `[ ]` Draw an arrow | MVP | the arrow. Done when `TOILE-002` reads `verified` |
"""


class Story(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.path = Path(directory.name) / "ambre-roadmap.md"
        self.path.write_text(ROADMAP)

    def test_a_name_matches_in_any_case_and_by_part(self):
        found = story.matches(self.path, "SORT")
        self.assertEqual(
            ["`[ ]` Sort a column", "`[ ]` Sort the layers"],
            [row.cells[0] for _, _, _, row in found],
        )

    def test_a_row_carries_its_section_its_area_and_its_header(self):
        [(section, area, header, row)] = story.matches(self.path, "arrow")
        self.assertEqual("## 3. MVP -- THE RELEASE", section)
        self.assertEqual("### Toile", area)
        self.assertEqual("| Story | Milestone | Touches |", header)
        self.assertIn("Draw an arrow", row.text)

    def test_the_excerpt_is_the_item_on_ticking_read_whole(self):
        """The bold label wraps over two lines, and the item is kept whole."""
        self.assertEqual(
            [
                "* **Finishing a story is ticking its box, then cutting the row into the journal,",
                "  verbatim.** No note added.",
            ],
            story.convention(self.path),
        )

    def test_a_match_prints_the_row_then_the_excerpt(self):
        lines, code = story.report(self.path, "column")
        self.assertEqual(0, code)
        text = "\n".join(lines)
        self.assertIn("Sort a column", text)
        self.assertNotIn("Sort the layers", text)
        self.assertLess(text.index("Sort a column"), text.index("Finishing a story"))

    def test_a_miss_says_so_and_lists_the_closest_names(self):
        lines, code = story.report(self.path, "draw arrows")
        self.assertEqual(1, code)
        self.assertIn("holds no story", lines[0])
        self.assertEqual("  Draw an arrow", lines[1])

    def test_the_closest_name_shares_the_most_words(self):
        """A ratio of spelling alone would rank the shortest name first."""
        names = ["Draw", "Sort the layers of the board", "Sort a column"]
        self.assertEqual("Sort the layers of the board",
                         story.closest("layers board", names, 1)[0])

    def test_the_real_roadmap_answers_its_own_first_story(self):
        """The excerpt and a row are read from the file the recipe reads."""
        first = story.names(story.ROADMAP)[0]
        lines, code = story.report(story.ROADMAP, first)
        self.assertEqual(0, code)
        self.assertTrue(any(story.TICK.search(line) for line in lines))


if __name__ == "__main__":
    unittest.main()
