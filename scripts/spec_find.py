#!/usr/bin/env python3
"""Search the specs for a term, and print each hit reduced to what a reader asks.

A session looks a term up in `specs/` with `grep -r`, and each hit on a contract
row returns the row whole: seven columns, four of which answer a reviewer and
not a reader. A hit in prose returns a line with no section around it.

This prints, per hit on a contract row, the id, the Kind and the Statement,
under the file that declares it. Per hit in prose, it prints the line number,
the heading the line sits under, and the line, cut at `WIDTH` characters. It
reads every document through `corpus.py`, so a row here is a row for every
gate. It caps the output at `CAP` hits and prints the total.

It reads `specs/` alone: `audits/` holds dated records, not rules.

Run: `just find <term>`, `just find --regex '<pattern>'`, `just find --file '*call*' <term>`.
"""

from __future__ import annotations

import argparse
import fnmatch
import re
import sys
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import corpus  # noqa: E402  -- the corpus has one parser
from template_vocabulary import KIND, STATEMENT  # noqa: E402

ROOT = corpus.ROOT
SPECS = corpus.SPECS

# The hits printed at most; the total is printed whatever it is.
CAP = 40
# The characters of a prose line printed at most.
WIDTH = 160
# Every heading level counts as the section a prose line sits under.
LEVELS = (1, 2, 3, 4, 5, 6)


@dataclass(frozen=True)
class Hit:
    """One hit: the line it is on, and the text printed for it."""

    no: int
    text: str


def matcher(term: str, regex: bool):
    """A test of one line against `term`, ignoring case."""
    if regex:
        pattern = re.compile(term, re.IGNORECASE)
        return lambda line: pattern.search(line) is not None
    folded = term.casefold()
    return lambda line: folded in line.casefold()


def trim(text: str) -> str:
    """`text` stripped and cut to `WIDTH` characters, an ellipsis marking a cut."""
    text = text.strip()
    return text if len(text) <= WIDTH else text[: WIDTH - 3] + "..."


def hits(doc: corpus.Document, test) -> list[Hit]:
    """Every line of `doc` that `test` accepts, as it prints.

    A contract row prints as its id, its Kind and its Statement, whichever cell
    holds the term. Any other line prints as its number, its heading and itself.
    """
    rows = {row.no: row for row in doc.contract_rows}
    out = []
    for line in doc.lines:
        if not test(line.text):
            continue
        row = rows.get(line.no)
        if row is not None:
            kind = row.cells.get(KIND, "").strip("` ")
            statement = row.cells.get(STATEMENT, "")
            out.append(Hit(line.no, f"{row.id} [{kind}] {statement}"))
            continue
        above = doc.heading_above(line.no, LEVELS)
        heading = above.text.strip() if above else "(no heading)"
        out.append(Hit(line.no, f"{line.no} [{heading}] {trim(line.text)}"))
    return out


def documents(globs: list[str] | None) -> list[Path]:
    """The Markdown files of `specs/`, narrowed to those a glob names.

    A glob matches the path under `specs/` or the bare file name, so
    `*call*` and `4-Prose/*` both work.
    """
    found = []
    for path in corpus.markdown(SPECS):
        rel = path.relative_to(SPECS).as_posix()
        if globs and not any(
            fnmatch.fnmatch(rel, g) or fnmatch.fnmatch(path.name, g) for g in globs
        ):
            continue
        found.append(path)
    return found


def search(paths: list[Path], test) -> list[tuple[Path, list[Hit]]]:
    """The hits of each document that has any, in path order."""
    out = []
    for path in paths:
        found = hits(corpus.read(path), test)
        if found:
            out.append((path, found))
    return out


def report(found: list[tuple[Path, list[Hit]]], cap: int = CAP) -> list[str]:
    """The printed lines: each file once, its hits under it, then the total."""
    total = sum(len(h) for _, h in found)
    lines: list[str] = []
    shown = 0
    for path, file_hits in found:
        if shown >= cap:
            break
        lines.append(str(path.relative_to(ROOT)))
        for hit in file_hits[: cap - shown]:
            lines.append(f"  {hit.text}")
            shown += 1
    tail = f"{total} hits in {len(found)} files"
    if total > shown:
        tail += f", {shown} shown: narrow with --file or a longer term"
    lines.append(tail)
    return lines


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("term", help="a substring, or a pattern under --regex; case is ignored")
    parser.add_argument("--regex", action="store_true", help="read the term as a regex")
    parser.add_argument(
        "--file", action="append", metavar="GLOB", help="search the specs this glob names"
    )
    args = parser.parse_args(argv)

    try:
        test = matcher(args.term, args.regex)
    except re.error as refusal:
        print(f"ERROR `{args.term}` is no regex: {refusal}", file=sys.stderr)
        return 2

    found = search(documents(args.file), test)
    print("\n".join(report(found)))
    return 0 if found else 1


if __name__ == "__main__":
    sys.exit(main())
