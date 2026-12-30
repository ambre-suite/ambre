#!/usr/bin/env python3
"""Print the next free contract-row number of a prefix, across parallel branches.

`contracts.py` refuses, after the fact, a new id that `origin/main` gives to
another rule. It cannot see a sibling story branch: two sessions cut from one
integration branch both take `TOILE-UI-451`, each is green alone, and the
clash shows at merge, where one side renumbers a rule and its citations.

This script reads three sources for one prefix: the work tree, `origin/main`,
and every remote branch whose tip moved in the last `--days` days. It never
checks out a branch: each ref is read with `git grep` and `git cat-file`. The
tip dates are unknown before a fetch, so one `git fetch --prune origin` brings
every head, then the age filter applies. The upstream of the current branch is
skipped, since the work tree supersedes it. Ids are read by
`contracts.rules_of`, through `corpus.parse`, so there is one id grammar; the
`RETIRED` register counts as taken.

It prints the next free number on `main`, the next free number across every
source (the one to use), the branches holding each id above main's highest,
and a warning when two sources give one id to different rule text. An id
whose rule `main` already states under another id is ignored: a squash-landed
branch keeps the number it held before the landing renumbered it.

Known limits. Nothing is reserved: two sessions that ask in the same minute get
the same number, and `contracts.py` still catches that at merge. A number taken
above a sibling branch's ids leaves a hole on `main` if that branch is
abandoned; `contracts.py` then fails on the hole, and the late branch renumbers
before it merges.

Run: `just next-id PREFIX [COUNT] [--days N] [--no-fetch]`.
"""

from __future__ import annotations

import argparse
import difflib
import re
import subprocess
import sys
import time
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import contracts  # noqa: E402  -- the id grammar, the template name and `RETIRED`
import corpus  # noqa: E402  -- the one reader of the Markdown

MAIN = "origin/main"
REMOTE = "refs/remotes/origin/"
WORK_TREE = "work tree"
PREFIX = re.compile(r"^[A-Z][A-Z0-9]*(?:-[A-Z]+)*$")
# Above this many holders or groups, the report folds the rest into a count.
SHOWN = 6


def git(root: Path, *args: str, stdin: str | None = None) -> str:
    """One git call at `root`; a failure raises with git's own message."""
    done = subprocess.run(
        ["git", *args], cwd=root, input=stdin, capture_output=True, text=True
    )
    if done.returncode != 0:
        raise RuntimeError(f"git {args[0]}: {done.stderr.strip()}")
    return done.stdout


def split(rid: str) -> tuple[str, str]:
    prefix, num = rid.rsplit("-", 1)
    return prefix, num


def of_prefix(rules: dict[str, tuple[str, str]], prefix: str) -> dict[str, str]:
    """The ids of one prefix, each with the rule it states."""
    return {rid: rule for rid, (_, rule) in rules.items() if split(rid)[0] == prefix}


def row_head(prefix: str) -> str:
    """The opening of a contract row of the prefix, as an extended regex.

    A line test that every `corpus.CONTRACT_ROW` match passes, so a document
    that declares none of the prefix's ids is never parsed. `corpus` alone
    decides what an id is.
    """
    return rf"^\|[[:space:]]*`{prefix}-[0-9]+`"


def work_tree(root: Path, prefix: str) -> dict[str, str]:
    specs = root / "specs"
    head = re.compile(row_head(prefix).replace("[[:space:]]", r"\s"), re.MULTILINE)
    texts = (
        (str(p.relative_to(specs)), text)
        for p in corpus.markdown(specs)
        if head.search(text := p.read_text())
    )
    return of_prefix(contracts.rules_of(texts), prefix)


def known_prefixes(root: Path) -> set[str]:
    """Every prefix the work tree or `RETIRED` declares, to name the closest."""
    specs = root / "specs"
    rules = contracts.rules_of(
        (str(p.relative_to(specs)), p.read_text()) for p in corpus.markdown(specs)
    )
    return {split(rid)[0] for rid in (*rules, *contracts.RETIRED)}


def recent_branches(root: Path, days: float, now: float, skip: set[str]) -> list[str]:
    """Each remote branch whose tip is younger than `days`, `main` and `skip` left out."""
    listed = git(
        root, "for-each-ref", "--format=%(committerdate:unix) %(refname)", REMOTE
    )
    cutoff = now - days * 86400
    out = []
    for line in listed.splitlines():
        stamp, ref = line.split(" ", 1)
        name = ref.removeprefix("refs/remotes/")
        if name in {MAIN, "origin/HEAD", *skip} or int(stamp) < cutoff:
            continue
        out.append(name)
    return sorted(out)


def at_refs(root: Path, prefix: str, refs: list[str]) -> dict[str, dict[str, str]]:
    """Each ref's ids of the prefix, each blob parsed once across all refs."""
    found: dict[str, dict[str, str]] = {ref: {} for ref in refs}
    if not refs:
        return found
    grep = subprocess.run(
        ["git", "grep", "-l", "-E", row_head(prefix), *refs, "--", "specs"],
        cwd=root, capture_output=True, text=True,
    )
    # 1 means no match anywhere, which is an answer, not a failure.
    if grep.returncode not in (0, 1):
        raise RuntimeError(f"git grep: {grep.stderr.strip()}")
    hits = [
        h for h in grep.stdout.splitlines()
        if h.endswith(".md") and Path(h).name != contracts.TEMPLATE
    ]
    if not hits:
        return found
    shas = git(root, "cat-file", "--batch-check=%(objectname)", stdin="".join(f"{h}\n" for h in hits)).split()
    unique = sorted(set(shas))
    batch = subprocess.run(
        ["git", "cat-file", "--batch"], cwd=root, check=True, capture_output=True,
        input="".join(f"{s}\n" for s in unique).encode(),
    ).stdout
    parsed: dict[str, dict[str, str]] = {}
    at = 0
    for sha in unique:
        header_end = batch.index(b"\n", at)
        size = int(batch[at:header_end].split()[2])
        body = batch[header_end + 1 : header_end + 1 + size].decode("utf-8")
        at = header_end + 2 + size
        parsed[sha] = of_prefix(contracts.rules_of([("x.md", body)]), prefix)
    for hit, sha in zip(hits, shas):
        ref = hit.split(":", 1)[0]
        for rid, rule in parsed[sha].items():
            found[ref].setdefault(rid, rule)
    return found


def numbers(ids) -> set[int]:
    return {int(split(rid)[1]) for rid in ids}


def run(ids: str, first: int, count: int, width: int) -> str:
    last = first + count - 1
    head = f"{ids}-{first:0{width}d}"
    return head if count == 1 else f"{head}..{last:0{width}d}"


def names(holders: list[str]) -> str:
    shown = [h.removeprefix("origin/") for h in holders[:SHOWN]]
    more = len(holders) - SHOWN
    return ", ".join(shown) + (f" and {more} more" if more > 0 else "")


def report(
    prefix: str,
    count: int,
    main: dict[str, str],
    others: dict[str, dict[str, str]],
    retired=(),
    days: float = 14,
) -> list[str]:
    """The lines to print: the next free numbers, the ids above main, the clashes.

    `others` maps each source (the work tree, then branches) to its ids of the
    prefix and their rules. `retired` holds ids that are taken and never reused.
    """
    gone = {rid for rid in retired if split(rid)[0] == prefix}
    landed = set(main.values())
    main_max = max(numbers({*main, *gone}), default=0)
    # A squash-landed branch keeps the number it took before the landing
    # renumbered it. Its rule is on main under another id, so the number it
    # holds is free, and counting it would leave a hole on main.
    def renumbered(rid: str, rule: str) -> bool:
        return rule in landed and int(split(rid)[1]) > main_max

    stale = {rid for ids in others.values() for rid, rule in ids.items() if renumbered(rid, rule)}
    others = {
        source: {rid: rule for rid, rule in ids.items() if not renumbered(rid, rule)}
        for source, ids in others.items()
    }
    every = {*main, *gone, *(rid for ids in others.values() for rid in ids)}
    width = max((len(split(rid)[1]) for rid in every), default=3)
    all_max = max(numbers(every), default=0)
    branches = sum(1 for s in others if s != WORK_TREE)
    lines = [
        f"{prefix} on {MAIN}: highest {main_max:0{width}d}, next free "
        f"{run(prefix, main_max + 1, count, width)}",
        f"{prefix} across the work tree and {branches} branches of the last "
        f"{days:g} days: next free {run(prefix, all_max + 1, count, width)} <- use this",
    ]
    # Each id above main's highest, with who holds it and each rule given to it.
    holders: dict[int, list[str]] = defaultdict(list)
    rules: dict[int, dict[str, list[str]]] = defaultdict(lambda: defaultdict(list))
    for source, ids in others.items():
        for rid, rule in ids.items():
            num = int(split(rid)[1])
            if num > main_max:
                holders[num].append(source)
                rules[num][rule].append(source)
    groups: list[tuple[int, int, list[str]]] = []
    for num in sorted(holders):
        if groups and groups[-1][1] == num - 1 and groups[-1][2] == holders[num]:
            groups[-1] = (groups[-1][0], num, holders[num])
        else:
            groups.append((num, num, holders[num]))
    for first, last, who in groups[:SHOWN]:
        lines.append(f"  {run(prefix, first, last - first + 1, width)}  {names(who)}")
    if len(groups) > SHOWN:
        lines.append(f"  and {len(groups) - SHOWN} more runs")
    if stale:
        lines.append(
            f"  ignored {len(stale)} {'id' if len(stale) == 1 else 'ids'} of landed "
            f"branches, whose rule main states "
            f"under another id: {', '.join(sorted(stale)[:SHOWN])}"
        )
    for num in sorted(rules):
        if len(rules[num]) > 1:
            sides = " vs ".join(names(src) for src in rules[num].values())
            lines.append(
                f"warning: {prefix}-{num:0{width}d} carries different rules: {sides}"
            )
    return lines


def main(argv: list[str] | None = None, root: Path = contracts.ROOT, now: float | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("prefix", help="the id prefix, such as TOILE-UI or ZK")
    parser.add_argument("count", nargs="?", type=int, default=1, help="how many consecutive numbers")
    parser.add_argument("--days", type=float, default=14, help="branch tips younger than this are read")
    parser.add_argument("--no-fetch", action="store_true", help="read the remote refs as they are")
    args = parser.parse_args(argv)
    prefix = args.prefix.upper().rstrip("-")
    if not PREFIX.match(prefix) or args.count < 1:
        print(f"error: `{args.prefix}` is no id prefix, or COUNT is below 1", file=sys.stderr)
        return 2
    if not args.no_fetch:
        fetched = subprocess.run(
            ["git", "fetch", "--no-tags", "--prune", "--quiet", "origin"],
            cwd=root, capture_output=True, text=True,
        )
        if fetched.returncode != 0:
            print(f"warning: git fetch failed, reading the refs as they are: "
                  f"{fetched.stderr.strip()}", file=sys.stderr)
    try:
        git(root, "rev-parse", "--verify", "--quiet", MAIN)
    except RuntimeError:
        print(f"error: {MAIN} not found: run git fetch origin main", file=sys.stderr)
        return 2
    branch = git(root, "rev-parse", "--abbrev-ref", "HEAD").strip()
    branches = recent_branches(root, args.days, time.time() if now is None else now, {f"origin/{branch}"})
    found = at_refs(root, prefix, [MAIN, *branches])
    main_ids = found.pop(MAIN)
    others = {WORK_TREE: work_tree(root, prefix), **found}
    retired = [rid for rid in (*contracts.RETIRED, *contracts.UNUSED) if split(rid)[0] == prefix]
    if not main_ids and not retired and not any(others.values()):
        close = difflib.get_close_matches(prefix, sorted(known_prefixes(root)), n=3, cutoff=0.5)
        hint = f"; closest: {', '.join(close)}" if close else ""
        print(f"error: no id carries the prefix {prefix}{hint}", file=sys.stderr)
        return 2
    print("\n".join(report(prefix, args.count, main_ids, others, retired, args.days)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
