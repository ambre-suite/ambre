#!/usr/bin/env python3
"""Print the roadmap rows of one story, and how a story is ticked.

A session that starts on a story reads `ambre-roadmap.md` for two things: the
row of that story, and the rule that says what finishing it means. The file is
long, so a session reads its first screens or greps it, and pays for both.

This prints the two things and nothing else:

* every story row whose name holds `NAME`, case folded, under the `##` and the
  `###` headings that hold it, with the header of its table;
* the items of section 1 that say how a story is ticked, read from the file.

The rows come from `contracts.stories`, the reader the contract gate uses, so a
row this misses is a row the gate misses too. The excerpt is read, never
written here: the rule lives in the roadmap, and a copy would go stale.

A name no row holds prints the closest names and exits 1.

Run: `just story "<NAME>"`.
"""

from __future__ import annotations

import argparse
import difflib
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import contracts  # noqa: E402  -- the one reader of the roadmap rows
import corpus  # noqa: E402  -- the one reader of the Markdown

ROOT = contracts.ROOT
ROADMAP = contracts.SPECS / contracts.ROADMAP

# The section of the roadmap that states its rules, and the word that marks the
# items of it on finishing a story: ticking its box, being ticked, not ticked.
RULES_SECTION = "1"
TICK = re.compile(r"\btick", re.IGNORECASE)

# How many names a miss proposes.
CLOSEST = 5


def matches(path: Path, name: str) -> list[tuple[str, str, str, corpus.TableRow]]:
    """`(section, area, header, row)` for each story whose name holds `name`.

    `section` is the `##` heading above the row and `area` the `###` heading,
    empty when the row sits under none.
    """
    doc = corpus.read(path)
    wanted = name.casefold().strip()
    out = []
    for _, row, found in contracts.stories(path):
        if wanted not in found["name"].casefold():
            continue
        section = doc.heading_above(row.no, (2,))
        area = doc.heading_above(row.no, (3,))
        if area is not None and section is not None and area.no < section.no:
            area = None
        table = doc.table_at(row.no)
        header = "| " + " | ".join(table.header) + " |" if table else ""
        out.append((
            section.text if section else "",
            area.text if area else "",
            header,
            row,
        ))
    return out


def names(path: Path) -> list[str]:
    """Every story name of the roadmap, in file order."""
    return [found["name"].strip() for _, _, found in contracts.stories(path)]


def closest(name: str, candidates: list[str], count: int = CLOSEST) -> list[str]:
    """The names nearest `name`: most shared words first, then the nearest spelling.

    A query is a few words and a name is a sentence, so a ratio of spelling
    alone ranks the shortest names first. Shared words rank first for that reason.
    """
    wanted = name.casefold()
    words = set(re.findall(r"\w+", wanted))

    def score(candidate: str) -> tuple[int, float]:
        folded = candidate.casefold()
        shared = len(words & set(re.findall(r"\w+", folded)))
        return shared, difflib.SequenceMatcher(None, wanted, folded).ratio()

    return sorted(candidates, key=score, reverse=True)[:count]


def convention(path: Path) -> list[str]:
    """The list items of section 1 that say how a story is ticked, verbatim.

    An item is a list line and the indented lines under it. The bold label of
    an item may wrap, so the item is read by its lines and not by its label.
    """
    doc = corpus.read(path)
    rules = doc.section(RULES_SECTION)
    if rules is None:
        return []
    items: list[list[str]] = []
    current: list[str] | None = None
    for line in doc.lines[rules.start - 1:rules.end]:
        if line.kind != corpus.TEXT:
            current = None
        elif corpus.LIST_ITEM.match(line.text.strip()):
            current = [line.text]
            items.append(current)
        elif current is not None and corpus.indented(line.text):
            current.append(line.text)
        else:
            current = None
    return [text for item in items if TICK.search(" ".join(item)) for text in item]


def report(path: Path, name: str) -> tuple[list[str], int]:
    """The lines to print for `name`, and the exit code."""
    rel = path.relative_to(ROOT) if ROOT in path.parents else path
    found = matches(path, name)
    if not found:
        out = [f"{rel} holds no story whose name holds `{name}`. The closest names:"]
        out += [f"  {candidate}" for candidate in closest(name, names(path))]
        return out, 1
    out = []
    for section, area, header, row in found:
        out.append(f"{rel}:{row.no}  {section}" + (f" > {area}" if area else ""))
        if header:
            out.append(header)
        out.append(row.text)
        out.append("")
    excerpt = convention(path)
    if excerpt:
        out.append(f"How a story is ticked ({rel} section {RULES_SECTION}):")
        out += excerpt
    return out, 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("name", help="part of a story name, in any case")
    args = parser.parse_args()
    lines, code = report(ROADMAP, args.name)
    print("\n".join(lines))
    return code


if __name__ == "__main__":
    sys.exit(main())
