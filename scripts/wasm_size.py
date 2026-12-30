#!/usr/bin/env python3
"""The wasm artefacts, against the product budgets, and their change against main.

The gate fails on three figures alone, the budgets of `ambre-spec-budgets.md
section 5` (`ARCH-096`):

* the first download, Main plus Sync, under `BUDGET` in brotli: one wasm for
  the whole suite;
* each lazy artefact, a converter module or the call worker, under its own
  brotli figure of `MODULE_BUDGETS`;
* the raw wasm of Main and of Sync, each under its ceiling of `CEILINGS`: the
  net against growth on the first download.

No other figure fails. A brotli budget holds a wide margin, so the noise of
brotli at quality 11, about 850 bytes between two builds of one source on
Main until 2026-11-14, cannot move its verdict. The two ceilings hold raw
bytes, which moved by about 63 bytes between two such builds. The build is
reproducible since that day (`ZK-038`).

Every other figure is a report (`ARCH-115`): the raw and brotli bytes of each
artefact, and their change against a measure of `main` that `--baseline`
names. `--record` writes the measure of this build, so a run of `main` leaves
the measure the next branch reads. CI keeps it in its cache.

A converter module is fetched on the first conversion of its family, not at
load, so it never counts against the first download (`ambre-spec-architecture.md
section 2`, the converter modules).

The brotli figure is the size of the `.br` copy the post-build hook writes
beside each wasm (`scripts/trunk_post_build.py`), which a static server sends
as it is. The JavaScript glue is left out: a few kilobytes beside megabytes.

Run: `just size`, which builds the release first. Needs `trunk` and `brotli`.
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# The first download, Main plus Sync, under 4 MB brotli: one wasm for the
# whole suite (`ambre-spec-budgets.md section 5`). It rises only through a
# story row (`ARCH-095`). It held 4,000,000 until the owner's ruling of
# 2026-12-25, which covers the last stories of the MVP. It held 4,080,000 until
# the owner's ruling of 2026-12-26: a ceiling stops no story of the MVP. It
# held 4,130,000 until the notes of a page passed it by 2,040 bytes that day,
# then 4,200,000 until the pictures of a text left 22,338 bytes of it, then
# 4,350,000 until the charts of a sheet left 12,837 bytes of it, then 4,500,000
# until the text beside a picture and the functions of a formula left 43,478,
# then 4,620,000 until the pivot tables and the spaces of Murmure passed it.
BUDGET = 4_800_000

# The raw wasm bytes of the first download, the two raw ceilings that fail a
# build. Main sits at least 2 % above the measure of `main`, rounded up to
# 10,000 bytes. Sync sat over its ceiling for two days with no gate to say so,
# since the brotli budget holds a wide margin. A figure rises only through a
# story row that names the new figure and the cut tried first (`ARCH-095`).
# Sync read 1,325,809 under `just size` on 2026-11-25, after six cuts, and
# 1,339,608 with the phantom thread merged (`ambre-spec-budgets.md` section 5).
# It held 1,350,000, the figure of the W10 raise, until the sort of the kept
# writers put it at 1,350,244 on 2026-12-03. It held 1,400,000, the figure
# the owner set for that fix, until the post-quantum keys of an account put it
# at 1,431,104 on 2026-12-16. It held 1,460,000, 2 % above that measure, until
# the commitments to each copy of a key put it at 1,469,171 the same day. It
# held 1,500,000, 2 % above that measure rounded up to 10,000, until the call
# join under X-Wing and ML-DSA-65 put it at 1,518,771 the same day. It now
# held 1,550,000: 2 % above that measure, rounded up to 10,000. The wrap of
# version 2 at every site links the same encapsulation, and the two merged
# measure 1,522,316. It held 1,575,000 by the owner's ruling of
# 2026-12-22, for the avatars and the push notifications: two MVP features of
# the network worker, the one worker that runs browser promises, so the
# picture encoder of the avatars lives there too. Main held 11,330,000 by the owner's
# ruling of 2026-12-11, for the limits of an instance and the MVP product
# choices merged together. It held 11,360,000 by the owner's ruling of
# 2026-12-15, for the tab stops and the ruler, after a cut of the ruler's
# views. Two cuts then took Main to 11,331,847 on 2026-12-15. It held
# 11,560,000 by the owner's ruling of that day: the rule of section 5, 2 %
# above that measure, rounded up to 10,000. The Word layout of Prose took
# Main to 11,719,856, and it held 11,960,000 by the owner's ruling of
# 2026-12-21, by the same rule. It held 12,450,000 by the owner's ruling
# of 2026-12-22, for the MVP batch of that day, with a story to bring it back
# under 11,960,000 (`ambre-spec-budgets.md` section 5). The lanes of that batch
# measured 12,628,006, and the end of the presentation of Toile 12,703,253. It
# held 12,750,000 by the owner's ruling of 2026-12-23. By the owner's ruling of
# 2026-12-25, Main now holds 13,050,000 and Sync 1,600,000, once for every
# story left in the MVP. It rose to 13,200,000 on 2026-12-26, when the bands of
# a page and the shapes of a board took it over. Sync rose to 1,650,000 the same
# day, for the member who leaves a space. Main then rose to 13,600,000, when the
# contents, the pictures and the code of a text took it to 13,245,970, with room
# for the charts and the rules of a sheet. The charts took it to 13,938,818, so
# it held 14,400,000. The text beside a picture, the functions of a formula and
# the refusal of a newer document took it to 14,387,796 on 2026-12-29, so
# it held 14,800,000. The pivot tables took it to 14,790,012 that day, and the
# spaces of Murmure to 14,836,802 without them. It held 15,600,000, with room
# for the two together, the sections of a text, the versions and the tables of
# a board. The pictures of a sheet, the ring of Murmure and the charts of a
# board took it to 15,602,100 on 2026-12-30, so it holds 15,700,000. A trim at the end of the MVP follows.
CEILINGS = {
    "Main": 15_700_000,
    "Sync": 1_650_000,
}

# The brotli budget of each lazy artefact, its row of `ambre-spec-budgets.md
# section 5`. It rises only through a story row (`ARCH-095`).
MODULE_BUDGETS = {
    "Tables module": 100_000,
    "PDF module": 600_000,
    "Markup module": 300_000,
    "Images module": 300_000,
    "Office module": 900_000,
    "Boards module": 100_000,
    # One module per dictionary: the spell checker and the dictionary of its
    # language, fetched on the first check of that language.
    "English spelling module": 300_000,
    "French spelling module": 450_000,
    # The CRDT engine alone, fetched on the first earlier version opened.
    "Versions module": 700_000,
    # The call worker waits for a call as a module waits for a conversion, so it
    # holds a budget of its own and stays out of the first download.
    "Call worker": 100_000,
}

# The artefacts the page loads before its first interaction: the first
# download the budget holds. The converter modules wait for a conversion.
FIRST_DOWNLOAD = ("Main", "Sync")

# The brotli copy of each artefact in `dist/`, hashed by `filehash` or named
# by its digest (`scripts/trunk_post_build.py`). The raw wasm sits beside it,
# under the same name without `.br` (`raw_glob`).
GLOBS = {
    "Main": "ambre-app*_bg.wasm.br",
    "Sync": "ambre-sync*_bg.wasm.br",
    "Tables module": "ambre-convert-tables-*.wasm.br",
    "PDF module": "ambre-convert-pdf-*.wasm.br",
    "Markup module": "ambre-convert-markup-*.wasm.br",
    "Images module": "ambre-convert-images-*.wasm.br",
    "Office module": "ambre-convert-office-*.wasm.br",
    "Boards module": "ambre-convert-boards-*.wasm.br",
    "English spelling module": "ambre-convert-spell_en-*.wasm.br",
    "French spelling module": "ambre-convert-spell_fr-*.wasm.br",
    "Versions module": "ambre-convert-versions-*.wasm.br",
    "Call worker": "ambre-call*_bg.wasm.br",
}

# The brotli noise of Main between two builds of one source
# (`ambre-spec-budgets.md section 5`, the noise band). A brotli change under
# it says nothing, and the report says so.
BROTLI_NOISE = 1_000


@dataclass(frozen=True)
class Measure:
    """The raw and brotli bytes of each artefact of one build, and the commit built."""

    commit: str
    raw: dict[str, int]
    brotli: dict[str, int]

    def to_json(self) -> str:
        return json.dumps({"commit": self.commit, "raw": self.raw, "brotli": self.brotli}, indent=2)

    @staticmethod
    def from_json(text: str) -> Measure:
        """A measure `to_json` wrote. Raises `ValueError` on any other text."""
        data = json.loads(text)
        if not isinstance(data, dict):
            raise ValueError("a measure is a JSON object")
        commit, raw, brotli = data.get("commit"), data.get("raw"), data.get("brotli")
        if not isinstance(commit, str) or not all(
            isinstance(table, dict)
            and all(isinstance(k, str) and type(v) is int for k, v in table.items())
            for table in (raw, brotli)
        ):
            raise ValueError("a measure holds a commit, then raw and brotli bytes per artefact")
        return Measure(commit, raw, brotli)


def find(dist: Path, pattern: str) -> Path:
    """The one file of `dist` that `pattern` names."""
    found = sorted(dist.glob(pattern))
    if len(found) != 1:
        raise FileNotFoundError(f"{len(found)} files match {pattern} in {dist}, not one")
    return found[0]


def raw_glob(pattern: str) -> str:
    """The glob of the raw wasm beside the brotli copy that `pattern` names."""
    return pattern.removesuffix(".br")


def verdict(
    sizes: dict[str, int],
    ceilings: dict[str, int],
    budget: int,
    module_budgets: dict[str, int] | None = None,
    compressed: dict[str, int] | None = None,
) -> tuple[bool, list[str]]:
    """Whether the budgets hold, and the lines that say so.

    `sizes` holds the raw wasm bytes, which `ceilings` holds for the artefacts
    it names. `compressed` holds the brotli bytes, which the budgets hold; a
    test that omits it reads the raw figures as brotli too. An artefact that no
    ceiling and no budget names fails nothing.
    """
    module_budgets = MODULE_BUDGETS if module_budgets is None else module_budgets
    compressed = sizes if compressed is None else compressed
    ok = True
    lines = []
    for name, size in sizes.items():
        br = compressed[name]
        line = f"{name}: {size:,} bytes raw"
        if name in ceilings:
            line += f", ceiling {ceilings[name]:,}"
        line += f"; {br:,} brotli"
        if name in module_budgets:
            line += f", budget {module_budgets[name]:,}"
        if name in ceilings and size > ceilings[name]:
            ok = False
            line += f": {size - ceilings[name]:,} over the ceiling"
        if name in module_budgets and br > module_budgets[name]:
            ok = False
            line += f": {br - module_budgets[name]:,} over the budget"
        lines.append(line)
    total = sum(br for name, br in compressed.items() if name in FIRST_DOWNLOAD)
    line = f"First download: {total:,} bytes brotli, budget {budget:,}"
    if total > budget:
        ok = False
        line += f": {total - budget:,} over the budget"
    else:
        line += ": within the budget"
    lines.append(line)
    return ok, lines


def signed(change: int) -> str:
    """A change in bytes with its sign: `+12`, `-3`, `0`."""
    return f"{change:+,}" if change else "0"


def delta(head: Measure, base: Measure | None) -> list[str]:
    """One Markdown row per artefact: its figures and their change against `base`.

    A change fails nothing (`ARCH-115`). An artefact the base lacks reads `new`.
    """
    rows = [
        "| Artefact | Raw | Raw change | Brotli | Brotli change |",
        "| :--- | ---: | ---: | ---: | ---: |",
    ]
    for name, raw in head.raw.items():
        br = head.brotli[name]
        if base is None or name not in base.raw or name not in base.brotli:
            changes = ("--", "--") if base is None else ("new", "new")
        else:
            changes = (signed(raw - base.raw[name]), signed(br - base.brotli[name]))
        rows.append(f"| {name} | {raw:,} | {changes[0]} | {br:,} | {changes[1]} |")
    return rows


def report(head: Measure, base: Measure | None) -> list[str]:
    """The delta table under a line that names the base it reads against."""
    if base is None:
        title = "No measure of `main` to compare with: the changes read `--`."
    else:
        title = f"Change against the measure of `main` at `{base.commit[:12]}`."
    note = (
        f"Brotli moves by up to {BROTLI_NOISE:,} bytes between two builds of one source; "
        "a smaller brotli change is noise. No change fails the build."
    )
    return [title, "", *delta(head, base), "", note]


def commit() -> str:
    """The commit of the work tree, or `unknown` outside a git checkout."""
    done = subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT, capture_output=True, text=True)
    return done.stdout.strip() if done.returncode == 0 else "unknown"


def read_base(path: Path | None) -> tuple[Measure | None, str | None]:
    """The measure at `path`, or None with the reason it reads none."""
    if path is None:
        return None, None
    if not path.is_file():
        return None, f"no measure of main at {path}"
    try:
        return Measure.from_json(path.read_text(encoding="utf-8")), None
    except ValueError as err:
        return None, f"the measure at {path} is not one: {err}"


def summary(lines: list[str]) -> None:
    """Append `lines` to the step summary of a GitHub Actions run, when there is one."""
    target = os.environ.get("GITHUB_STEP_SUMMARY")
    if target:
        with open(target, "a", encoding="utf-8") as out:
            out.write("\n".join(["## Wasm size", "", *lines, ""]) + "\n")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--baseline", type=Path, help="a measure of main that --record wrote, read for the change"
    )
    parser.add_argument("--record", type=Path, help="write the measure of this build there")
    args = parser.parse_args()
    dist = ROOT / "dist"
    try:
        compressed = {name: find(dist, pattern).stat().st_size for name, pattern in GLOBS.items()}
        sizes = {name: find(dist, raw_glob(pattern)).stat().st_size for name, pattern in GLOBS.items()}
    except FileNotFoundError as err:
        print(f"{err}: run `trunk build --release` first", file=sys.stderr)
        return 1
    base, why = read_base(args.baseline)
    if why:
        print(f"note: {why}", file=sys.stderr)
    head = Measure(commit(), sizes, compressed)
    ok, lines = verdict(sizes, CEILINGS, BUDGET, compressed=compressed)
    table = report(head, base)
    print("\n".join([*lines, "", *table]))
    summary([*(f"* {line}" for line in lines), "", *table])
    if args.record:
        args.record.parent.mkdir(parents=True, exist_ok=True)
        args.record.write_text(head.to_json() + "\n", encoding="utf-8")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
