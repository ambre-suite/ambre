#!/usr/bin/env python3
"""Generate the contract ledger from the spec tables, and check their rules.

`ambre-contract-ledger.md` is the roll-up of every per-spec contract table. A
hand-maintained roll-up is the same failure mode as a hand-maintained test list:
it is believed, and it is wrong. So the file is written by this script and by
nothing else, like each application's feature inventory. Nobody reads it; CI
reads it.

The rules it enforces, beyond generating the file:

  * a status must be one of the declared values;
  * **a row is held whole, or not at all.** Only a `verified` row names a
    mechanism. A rule held in part is two rows, so no status has to say "half"
    and the ledger never weighs a row whose loose part has no size;
  * a `failing` or `unimplemented` row must name the Story that closes its gap
    ("lands with");
  * **that Story must resolve to an open row of `ambre-roadmap.md`.** The template
    says "that story is not `[x]` until the row's status has moved". Reading the
    substring "lands with" and never the roadmap leaves a story free to be
    ticked or renamed while every row aimed at it points at nothing. The name is
    the only join key, hence three failures: a name no row carries, a name two
    rows carry, and a name on a row that is `[x]` or that closed into
    `ambre-roadmap-journal.md`. An epic key written in the citation is ignored:
    a story moves between milestone sections, and its name does not change;
  * **a story's `Milestone` cell equals the roadmap section that holds it**, so
    the column and the heading never give two answers;
  * **every mechanism a built row cites must resolve to a `fn` in the workspace.**
    The corpus demands it -- "a test name that resolves to a `fn` behind a Cargo
    feature no job enables is the same claim as a name that resolves to nothing".
    A batch cleaned by hand is free to come back, and a `verified` row citing a
    `fn` that never existed reads exactly like one citing a test that runs. An
    `unimplemented` row is exempt: its `Mechanism` cell reads `not built`, and
    the Story it lands with is in `Gap`;
  * **every audit finding a row cites must exist, and every finding must be
    cited.** The template makes the citation the join between a finding and the
    rule that closes it -- "the finding stops drifting from the code in silence".
    Both ends rot unheld: a row cites `audit #3`, which is not a finding id, and
    a finding a remediation wave closed carries no rule, so nothing goes red the
    day the fix is reverted. A finding with no rule to state is declared in
    `NO_RULE` below, with its reason;
  * **the grammar of a row's own cells**, which a review holds and nothing else
    does. A kind written bare where the template writes it in backticks splits
    one column into two spellings, and a check comparing stripped text passes on
    both. A `Statement` with no RFC 2119 keyword reads as description and binds
    nothing. A `Sources` cell citing a form the template does not declare --
    `pillar "Local-First"` for `README pillar "Local-First"` -- is a citation
    nobody can resolve. Those three are errors here. A `Statement` carrying two
    rules is the fourth, below: the line between a bundle the kind licenses and a
    conjunction that hides a second rule is drawn by the kind, not by a count;
  * **a `Statement` states one rule.** `FAIL` binds "the refusal, the notice,
    the rollback" and `FRAME` names everything an operation must not touch, so
    both legitimately carry a list; the other six kinds do not. A second MUST
    after an `and` is two rules under one status, and the half nothing tests
    breaks in green;
  * **a rule each application holds names a test in each one.** A row labelling
    its tests `Prose`, `Trame` or `Toile` sits in a document declaring
    `**Applications:**`, and is `verified` only once every declared application
    has its test. One test of the shared crate proved `KINETIC-002` while Toile
    broke it;
  * an id is never reused, and a prefix has no gap in its numbering;
  * **a new id is reserved against `main`.** Two branches cut from one `main`
    each take the next free id of a prefix, and each is green alone. The
    second to land then renumbers a rule and every citation of it by hand. An
    id the work tree declares, the merge base with `origin/main` does not, and
    `origin/main` gives to another rule is refused, and the error names the
    next free id. A branch that is the base itself is read against its parent,
    as `schema_freeze.py` does. A base the gate cannot read is an error;
  * **every gap that can close names its Story.** A `failing` or
    `unimplemented` row lands with a Story of the roadmap, and that Story must
    resolve to one open row of it. A per-document ceiling on `unverified` sums
    three states nobody can compare: a rule the code breaks today reads as a
    missing test, and the debt sits in a JSON file under `scripts/` rather than
    in the one place a schedule lives. A row whose
    gap cannot close carries `human-review`, which owes no Story: it is a
    decision, not debt;
  * **a gap that cannot close names its obstacle.** "Cannot" is a fact about
    the tooling on one day. The `Gap` of a `human-review` row
    names one obstacle of the testing document, and an obstacle a Story lifts
    fails every row still citing it, so the requalification is listed for the
    reader rather than remembered. An obstacle no row cites is refused, and so
    is a lifted one whose Story has shipped: the table holds only live reasons;
  * **the counts under a table are the table's own.** The `Verification` answer
    opens on counts `--write` derives from the table and writes over the head of
    the bullet, keeping the prose after it. A count by hand drifts: a document
    claiming one `verified` row fewer than it carries claims it in prose nobody
    recounts. Without `--write`, a count off the table is refused as stale. The
    `human-review` table of `CONTRIBUTING.md` is written from the rows the same
    way. The presence of the label stays `spec_shape.py`,
    which holds the three answers together.

What this still cannot see: a row citing a test that runs, passes, and does not
test the rule. That needs a probe or `cargo-mutants`, not a parser.

Run: `just contracts` (fail when the file on disk is not what this would
write), `just contracts-write` (rewrite it). The check compares the whole text,
so a spec edited without a regeneration turns CI red instead of leaving a stale
roll-up behind.
"""

import json
import re
import subprocess
import sys
import textwrap
from collections import Counter, defaultdict
from pathlib import Path
from typing import NamedTuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
import corpus  # noqa: E402  -- the one reader of the Markdown
from corpus import continues_bullet, row_cells  # noqa: E402,F401  -- re-exported
from schema_freeze import base_not_found, resolve  # noqa: E402  -- one definition of the base revision

# Every closed vocabulary this file checks against is the template's, read from
# it. What each one means is stated there, beside the table it is read from, and
# is not repeated here (`ambre-spec-template.md section 1`).
from template_vocabulary import (  # noqa: F401  -- re-exported to the other gates
    BARE_GAP_OPENERS,
    BARE_TOKENS,
    CARRIED_GAP_OPENERS,
    GAP,
    GAP_OPENERS,
    KIND,
    KINDS,
    LOCATED_TOKENS,
    MECHANISM,
    MECHANISM_TOKENS,
    NUMBERS,
    OPERATION_KINDS,
    SOURCES,
    STATE_KINDS,
    STATEMENT,
    STATUSES,
)

ROOT = Path(__file__).resolve().parent.parent
SPECS = ROOT / "specs"
CRATES = ROOT / "crates"
TEMPLATE = "ambre-spec-template.md"  # carries example rows, not real contracts
LEDGER = "1-Foundations/ambre-contract-ledger.md"  # generated here, nowhere else
ROADMAP = "ambre-roadmap.md"  # the one schedule: every Story is a row of it
JOURNAL = "ambre-roadmap-journal.md"  # closed epics, cut there verbatim
AUDIT = "audits/security-audit.md"  # numbered findings, cited by the rows that close them
LOOSE = ("failing", "human-review")  # built, nothing goes red
# The two that are debt: each owes an open Story of the roadmap.
OWES_STORY = ("failing", "unimplemented")
APPS = ("1-Foundations", "2-Trame", "3-Toile", "4-Prose", "5-Murmure")

# An id minted once, then withdrawn because the rule it carried left the
# application for a shared document. The id is **never reused** -- that is what
# this register buys -- and the gap check below reads it so a withdrawal is
# declared here rather than passing as a numbering hole. Each entry names the
# shared row that carries the rule today, so the trail from an old citation is
# one lookup. Nothing else may be entered: a row whose rule is still this
# application's is narrowed or split, never withdrawn -- unless another row of
# the same document already states it, or states its reverse, which are the
# only other entries this register takes.
RETIRED = {
    # An owner leaves too, once they named the next one.
    "SYNC-142": "SYNC-418",
    # Withdrawn to `ambre-spec-push.md`: the relay holds each rule, and a
    # crate of the relay cites the rules of the foundations alone.
    "MURMURE-267": "PUSH-001",
    "MURMURE-271": "PUSH-014",
    "MURMURE-272": "PUSH-015",
    "MURMURE-273": "PUSH-017",
    "MURMURE-270": "PUSH-019",
    "MURMURE-274": "PUSH-023",
    "MURMURE-268": "PUSH-025",
    "MURMURE-269": "PUSH-026",
    "MURMURE-265": "PUSH-028",
    "MURMURE-266": "PUSH-027",
    # Withdrawn into the shared row that states the same rule word for word,
    # found by `twin_defects`: each application held a copy of it.
    "TRAME-026": "SCHEMA-018",
    "TOILE-028": "SCHEMA-018",
    "PROSE-029": "SCHEMA-018",
    "TRAME-225": "SCHEMA-019",
    "TOILE-258": "SCHEMA-019",
    "PROSE-103": "SCHEMA-019",
    "TRAME-UI-003": "UI-THREAD-002",
    "TOILE-UI-311": "UI-THREAD-002",
    "PROSE-UI-003": "UI-THREAD-002",
    "TRAME-152": "UNDO-010",
    "TOILE-095": "UNDO-010",
    "TRAME-121": "UNDO-011",
    "TOILE-096": "UNDO-011",
    "TRAME-UI-060": "UI-THREAD-044",
    "TOILE-216": "SYNC-101",
    "PROSE-049": "SYNC-101",
    "PROSE-020": "PRESENCE-003",
    "PROSE-021": "PRESENCE-004",
    "PROSE-UI-011": "PRESENCE-001, PRESENCE-003, PRESENCE-005",
    "PROSE-UI-012": "UI-THREAD-001",
    "TRAME-UI-016": "PRESENCE-006",
    "TRAME-UI-017": "PRESENCE-005",
    "TRAME-UI-018": "PRESENCE-004",
    "TOILE-UI-072": "PRESENCE-006",
    "TRAME-UI-066": "UI-THREAD-009",
    "TRAME-122": "UI-THREAD-016",
    "TOILE-077": "UI-THREAD-016",
    # Withdrawn as a duplicate: each stated, as a precondition, a guard the
    # operation checks and refuses, which its `FAIL` row already stated. A
    # checked guard is one row. This is the second reason the register admits.
    "TRAME-129": "TRAME-019",
    "TRAME-134": "TRAME-137",
    "TRAME-139": "TRAME-143",
    "TRAME-018": "UNDO-001",
    "TRAME-116": "UNDO-002",
    "TRAME-117": "UNDO-005",
    "TRAME-118": "UNDO-003",
    "TRAME-119": "UNDO-004",
    "TRAME-120": "UNDO-006",
    "TOILE-015": "UNDO-001",
    "TOILE-072": "UNDO-005",
    "TOILE-073": "UNDO-002",
    "TOILE-074": "UNDO-003",
    "TOILE-075": "UNDO-006",
    "TOILE-076": "UNDO-004",
    "PROSE-022": "UNDO-001",
    "PROSE-FEAT-012": "UNDO-001",
    "PROSE-FEAT-032": "UNDO-002",
    "TRAME-IO-020": "CANVAS-028",
    "TRAME-IO-024": "PDF-004",
    "TRAME-UI-022": "CANVAS-028",
    "TRAME-UI-023": "PDF-006",
    "TOILE-IO-032": "PDF-016",
    "TOILE-IO-033": "PDF-005",
    "PROSE-IO-015": "PDF-009",
    "PROSE-IO-030": "PDF-005",
    "TRAME-UI-075": "FIND-002",
    "TRAME-UI-076": "FIND-003",
    "TRAME-UI-081": "FIND-011",
    "TRAME-UI-082": "FIND-013",
    "TRAME-UI-084": "FIND-001",
    "TOILE-019": "FIND-001",
    "TOILE-078": "FIND-002",
    "TOILE-081": "FIND-015",
    "PROSE-FEAT-015": "FIND-013",
    "PROSE-FEAT-016": "FIND-001",
    "PROSE-FEAT-037": "FIND-004",
    # Withdrawn to `ambre-spec-find.md`: each restated a rule the shared document
    # states for every application, which is the second reason this register
    # admits.
    "TRAME-UI-137": "FIND-012",
    "TOILE-141": "FIND-015",
    "TOILE-146": "FIND-005",
    "TOILE-147": "FIND-003",
    "TOILE-148": "FIND-003",
    "PROSE-FEAT-147": "FIND-001",
    "PROSE-FEAT-149": "UI-THREAD-020",
    "PROSE-FEAT-154": "FIND-011",
    "TOILE-IO-005": "PDF-010",
    "TRAME-IO-032": "PDF-001",
    "PROSE-IO-034": "PDF-013",
    "PROSE-IO-036": "CANVAS-028",
    "PROSE-102": "SCHEMA-017",
    "TRAME-224": "SCHEMA-017",
    "TOILE-257": "SCHEMA-017",
    # Withdrawn when two builds of one story met: each stated a rule of the
    # Prose context panel that a row of the other build states.
    "PROSE-UI-268": "PROSE-UI-188",
    "PROSE-UI-269": "PROSE-UI-258",
    "PROSE-UI-270": "PROSE-UI-258, PROSE-UI-265",
    # Withdrawn with the wrap of version 1: its batch held a pair key per
    # member. The named row states the batch of version 2, one encapsulation
    # per recipient.
    "SYNC-264": "SYNC-346",
    # Withdrawn when the wrap of version 2 made a wrapper a row names prove
    # nothing: a KEM authenticates no wrapper. The named row carries the
    # guarantee, the commitment of a signed entry or link to each copy.
    "SYNC-201": "SYNC-348",
    "SYNC-283": "SYNC-348",
    # Withdrawn as the reverse of a row of the same document: it let an
    # owner's invite replace a present member's exchange key, which the key
    # hierarchy rules out. The named row refuses that entry.
    "SYNC-285": "SYNC-217",
    # Withdrawn as the reverse of a row of the same document: it moved every
    # block whole that a page could hold. The named row keeps that for a
    # block kept together and breaks any other where the page ends, as Word.
    "PROSE-149": "PROSE-075",
    # Withheld the word of a readmitted author. No run showed the need, so the
    # author's own confirmation follows the general rule again.
    "AUTHOR-051": "AUTHOR-021",
    # Withdrawn to `ambre-spec-charts.md`: a sheet and a board share the panel
    # over a chart.
    "TRAME-UI-320": "CHART-063",
    "TRAME-UI-357": "CHART-064",
    "TRAME-UI-358": "CHART-065",
    # A removal of a catalogue entry was signed. A deleted channel now waits
    # in the trash: the catalogue holds the date of the delete, and an entry
    # goes on that date and the word of the relay together.
    "SRV-431": "SRV-453",
    "SRV-432": "SRV-502",
    "SYNC-373": "MURMURE-892",
    "MURMURE-466": "MURMURE-963",
    "MURMURE-893": "MURMURE-965",
    # No page says that a saved copy was dropped, so there is no line to open.
    "MURMURE-1003": "MURMURE-239",
    # Withdrawn when two builds of one story met, or when a branch numbered its
    # rules anew: the named row states the same rule.
    "CHROME-731": "CHROME-729",
    "CHROME-732": "TOILE-UI-588",
    "PROSE-197": "PROSE-199",
    "PROSE-UI-596": "CHROME-756",
    "TRAME-UI-349": "TRAME-UI-347",
    "TRAME-UI-368": "TRAME-UI-376",
    "TRAME-UI-369": "TRAME-UI-377",
}

# An id a branch reserved and gave to no rule. Like a withdrawn id it is never
# minted later, so the gap check reads it as declared.
UNUSED = frozenset({"CHROME-761", "CHROME-762", "TRAME-UI-370"})

# A finding that states no rule, and why. It is the `RETIRED` register applied to
# the audit: the coverage check below reads it, so a finding lands here by
# decision instead of passing as a hole. Nothing else belongs here -- a finding
# about behaviour is a row in the spec of the component it constrains.
NO_RULE = {
    "C3": "false positive: the comparison it reports is already constant-time",
    "M8": "a module declared and unreachable, which states no behaviour to hold",
}

# What a Sources cell writes to cite a finding: ``audit `H9` ``, or a list of
# them. The ids inside are read back and checked, so ``audit `#3` `` fails as a
# malformed citation rather than resolving to nothing in silence.
AUDIT_CITE = re.compile(r"audit\s+(`[^`]+`(?:\s*,\s*`[^`]+`)*)")
FINDING = re.compile(r"^[CHMN]\d{1,2}$")
# Where the audit declares one: a section heading, a row of a status table, or a
# story of a remediation wave. A finding named in running prose is a mention.
FINDING_ROW = re.compile(r"^\|\s*`?([CHMN]\d{1,2})`?\s*\|")
FINDING_STORY = re.compile(r"^-\s*\[[ x]\]\s*\*\*([CHMN]\d{1,2})\*\*")

# What a table, a contract row and its cells are is `corpus.py`'s to say: every
# gate reads the corpus through it, so no two of them read one table two ways.
# A table keyed by `ID` that declares `Kind` is a contract table, and it MUST
# declare `Gap` too: the mechanism and what the mechanism leaves open are two
# columns, and a header that merges them back into one is refused
# (`ambre-spec-template.md section 1.B`).
#
# `**Frame:** `UI-THREAD-044`` on the line that closes an operation table: the
# operation leaves alone what a shared `FRAME` row states, so it cites that row
# instead of copying its statement under a second id.
FRAME_LINE = re.compile(r"^\*\*Frame:\*\*\s*(?P<ids>.+)$")
FRAME_ID = re.compile(r"`([A-Z][A-Z0-9]*(?:-[A-Z0-9]+)*-\d+)`")


def header_cells(header: str) -> list[str]:
    """The column names one table header declares, in order.

    The names, not the template's order: pinning a column to its place makes a
    reordered header opt the document out of every check below in silence, which
    is the failure mode this whole file exists to refuse.
    """
    return list(corpus.cells_of(header))


# `STATE_KINDS` and `OPERATION_KINDS` come from the template's `Binds` column:
# a state kind holds at every instant, an operation kind at one point of one
# operation's run. The two families never share a table, which is what makes a
# missing row visible, and `table_defects` below is where that is refused.
#
# Both families carry a list by right: a `FAIL` binds the refusal, the notice and
# the rollback as one outcome, and a `FRAME` names everything one operation must
# not touch. The conjunction measure below leaves them alone.
BUNDLING_KINDS = ("FAIL", "FRAME")

# How the template writes a `Kind` cell: the word, in backticks, and nothing
# else. Comparing the word alone lets a row drop the backticks and pass -- a
# vocabulary check that forgives the spelling checks half a column.
KIND_CELL = re.compile(r"^`([A-Z]+)`$")

# What a `Statement` must carry to bind anything: one of the RFC 2119 keywords
# the template declares. A row without one describes, and a description cannot
# be falsified, so it cannot carry a status.
RFC2119 = re.compile(r"\bMUST(?:\s+NOT)?\b|\bSHOULD(?:\s+NOT)?\b|\bMAY\b")

# A second RFC 2119 keyword, behind an `and`, in a kind that does not license a
# list: "MUST paint above the content, and MUST follow the gesture" is two rules
# under one status, so the half nothing tests breaks in green. Refused: the
# corpus is split, and the row that comes back is split before it lands.
CONJUNCTION = re.compile(
    r"\b(?:MUST(?:\s+NOT)?|SHOULD(?:\s+NOT)?|MAY)\b[^.;:]*?"
    r",?\s+and\s+(?:it\s+)?(?:MUST|SHOULD|MAY)\b"
)

# The same shape, with a subject between the `and` and the second keyword: "MUST
# be dropped, and the others MUST be told" is the rule above with four words in
# it, and the rule above reads none of them. A report and not a refusal: whether
# a match is two obligations or one rule stated twice is a reading, and a gate
# that guesses it refuses rows that are right.
SPLIT_CANDIDATE = re.compile(
    r"\b(?:MUST(?:\s+NOT)?|SHOULD(?:\s+NOT)?|MAY)\b[^.;:]*?"
    r",?\s+and\s+[^.;:]{0,40}?\b(?:MUST|SHOULD|MAY)\b"
)

# The rule id a `Sources` cell cites, on its own or beside the document that
# declares it. An id is unique in the corpus, so one resolves to one row without
# a search, which is what the ledger's index exists for. A prefix carries its own
# dashes -- `PROSE-FEAT-030` -- so the number is the last segment and nothing
# else.
SOURCE_ID = re.compile(r"`([A-Z][A-Z0-9]*(?:-[A-Z]+)*-\d{1,4})`")

# The pieces a source is built from. A document is named or pathed, and a short
# name is a form of its own that `spec_refs.py` resolves against the corpus, so
# `architecture section 2` is a citation and not prose. A section number may
# carry a letter, which `spec_refs.py` reads the number of and no more.
_ID = r"[A-Z][A-Z0-9]*(?:-[A-Z]+)*-\d{1,4}"
_FINDING = r"[A-Z]\d{1,3}"
_NAME = r"[\w][\w./-]*"
_SECTION = r"\d{1,2}(?:\.[A-Z])?"
_IDS = rf"`{_ID}`(?:,\s+`{_ID}`)*"
_FINDINGS = rf"`{_FINDING}`(?:,\s+`{_FINDING}`)*"
# What a source may carry past its target: a parenthesis, a comma clause, or
# both. The parenthesis holds the rule ids a document citation points at; the
# clause holds the prose that locates the rule inside the section.
_TAIL = r"(?:\s*\((?P<paren>[^)]*)\))?(?:,\s+(?P<note>.+))?"
# A comma clause that is nothing but ids is the citation itself, not prose about
# it: `` `ambre-spec-zero-knowledge.md`, `ZK-002` `` is how a source names the
# rule it points at, and reading that clause as a note loses the ids in it.
CITED_CLAUSE = re.compile(rf"^{_IDS}$")

# The grammar of one source, and the whole of it. Six forms, each naming its
# kind, its target and, where it has one, its locator: what a reader opens, and
# where in it they land. What this replaces was five `search()` patterns over
# the cell taken whole, and a cell passed when **any** of its sources matched
# **any** pattern anywhere inside it. Three things hid in that gap. A bare
# `` `ZK-001` `` matched none of the five and rode 95 times on the section
# citation beside it, so the form the corpus writes most after a section was
# never declared. `` `ambre-spec-ui.md` (design tokens) `` passed on the
# document and the parenthesis was never read. And `architecture section 2.D`,
# a citation of another document, was typed as a section of this one, because
# the pattern that matched it looks for `section` and not for what precedes it.
#
# Order matters: `derived` and `audit` are keywords, so they are tried before
# the forms that would read them as a document name.
SOURCE_GRAMMAR = (
    ("derived", re.compile(rf"^derived{_TAIL}$")),
    ("pillar", re.compile(rf'^README pillar "(?P<target>[^"]+)"{_TAIL}$')),
    ("audit", re.compile(rf"^audit\s+(?P<target>{_FINDINGS}){_TAIL}$")),
    ("rule", re.compile(rf"^(?P<target>{_IDS}){_TAIL}$")),
    (
        "doc",
        re.compile(
            rf"^`(?P<target>{_NAME})(?:\s+section\s+(?P<loc>{_SECTION}))?`"
            rf"(?:\s+section\s+(?P<loc2>{_SECTION}))?{_TAIL}$"
        ),
    ),
    ("doc", re.compile(rf"^(?P<target>{_NAME})\s+section\s+(?P<loc>{_SECTION}){_TAIL}$")),
    ("own", re.compile(rf"^(?:this spec\s+)?section\s+(?P<loc>{_SECTION}){_TAIL}$")),
)

SOURCE_KINDS = tuple(dict.fromkeys(kind for kind, _ in SOURCE_GRAMMAR))


class Source(NamedTuple):
    """One entry of a `Sources` cell, taken apart.

    `target` is what a reader opens -- a document name, a pillar, a finding
    number -- and is empty for the two forms that name nothing outside the row:
    `own`, which locates a section of the citing document, and `derived`, which
    claims no source but the design. `rules` are the contract ids the source
    cites, whether it cites them bare or in the parenthesis after a document.
    """

    kind: str
    target: str
    locator: str
    rules: tuple[str, ...]
    note: str


def parse_source(source: str) -> Source | None:
    """One source read into its kind, its target and its locator, or `None`.

    `None` is a source no form of the grammar accepts, which is the whole of
    the refusal: a citation a reader cannot follow, and a compiler cannot
    resolve, whatever it means to the person who wrote it.
    """
    for kind, form in SOURCE_GRAMMAR:
        match = form.match(source.strip())
        if match is None:
            continue
        found = match.groupdict()
        target = found.get("target") or ""
        note = found.get("note") or ""
        rules = SOURCE_ID.findall(found.get("paren") or "")
        if kind == "rule":
            rules = SOURCE_ID.findall(target)
        elif CITED_CLAUSE.match(note):
            rules += SOURCE_ID.findall(note)
            note = ""
        return Source(
            kind=kind,
            target=target,
            locator=found.get("loc") or found.get("loc2") or "",
            rules=tuple(rules),
            note=note,
        )
    return None


def sources_cited(sources: str) -> list[tuple[str, list[str]]]:
    """One entry per id a `Sources` cell cites, with the documents beside it.

    The documents are the ones of that source alone. An empty list means the
    source cites the id bare, which resolves through the ledger index and is
    legitimate. The grammar is what splits them now: an id the note mentions in
    passing is prose, and pairing an id with the document of the source beside
    it reads five true citations as lies.
    """
    cited = []
    for source in sources.split(";"):
        parsed = parse_source(source)
        if parsed is None:
            continue  # the grammar refusal names it; one defect per source
        docs = [parsed.target] if parsed.kind == "doc" else []
        cited += [(rid, docs) for rid in parsed.rules]
    return cited


def grammar_defects(where: str, sources: str) -> list[str]:
    """Whether every source of one cell parses, source by source.

    The cell is a `;`-separated list and each entry is a citation on its own,
    so each one is read on its own. A cell that passed because the entry beside
    it matched is the looseness this replaced.
    """
    defects = []
    for source in sources.split(";"):
        if parse_source(source) is None:
            defects.append(
                f"{where}: `Sources` reads {source.strip()[:60]!r}, which no "
                f"form of the grammar accepts -- a source names its kind, its "
                f"target and, where it has one, its section: `this spec "
                f"section 3`, `` `ambre-spec-ui.md section 2` ``, `` `ZK-001` "
                f"``, ``audit `H9` ``, `README pillar \"E2EE\"`, or `derived`"
            )
    return defects


def source_defects(where: str, sources: str, declared: dict[str, str]) -> list[str]:
    """Whether every rule a `Sources` cell cites resolves to a row that exists.

    Two questions, one pass. The id must be declared somewhere in the corpus: a
    row deleted or renumbered leaves its citations pointing at nothing, and the
    join to the rule that produced the obligation breaks in silence. When the
    source names a document too, that document must be the one declaring the id,
    because a citation naming the wrong file sends a reader to a row that is not
    there.
    """
    defects = []
    for rid, docs in sources_cited(sources):
        home = declared.get(rid)
        if home is None:
            defects.append(
                f"{where}: `Sources` cites `{rid}`, and no document declares it "
                f"-- an id is a join key, so a citation of one that is gone "
                f"points at nothing and nothing said so"
            )
        elif docs and not any(
            home == doc or home.rsplit("/", 1)[-1] == doc.rsplit("/", 1)[-1]
            for doc in docs
        ):
            defects.append(
                f"{where}: `Sources` cites `{rid}` beside "
                f"{', '.join(f'`{doc}`' for doc in docs)}, and `{rid}` is "
                f"declared by `{home}` -- the document named is where the reader "
                f"goes, so it is the one that holds the row"
            )
    return defects


# `MECHANISM_TOKENS` is the template's mechanism table, and every token of it
# names a rung of the ladder `1-Foundations/ambre-spec-testing.md section 2`
# owns. The cell is read whole: one token off that list fails the row, whatever
# the prose around it says, because a cell a gate reads half of is a cell
# nothing holds. `BARE_TOKENS` name no mechanism, so no clause can locate one;
# `LOCATED_TOKENS` name a shape a reader cannot grep for, so each one must.
#
# The belt: a backticked Rust path, or the `::name` continuation of the path
# before it. An application name may precede it where one rule is held once per
# application -- `Toile `ambre_toile::...``.
MECHANISM_PATH = re.compile(
    r"^(?:(?:Trame|Toile|Prose|chrome)\s+)?"
    r"`(?:::)?[a-z_][A-Za-z0-9_]*(?:::[A-Za-z0-9_]+)*`$"
)

# The header field a shared document declares the applications it binds with:
# `**Applications:** Prose, Trame, Toile`. A row labelling its tests per
# application is a rule each of them must hold, so it names one test for each
# (`ambre-spec-template.md section 1.B`). One test of the shared crate proves
# the shared code, never that an application calls it: `KINETIC-002` read
# `verified` while Toile broke it.
APPLICATIONS = re.compile(r"^\*\*Applications:\*\*\s+(?P<apps>.+?)\s*$")
APPLICATION_NAMES = ("Prose", "Trame", "Toile", "Murmure")
APPLICATION_LABEL = re.compile(r"(?:^|;)\s*(Prose|Trame|Toile|Murmure)\s+`")


def declared_applications(line: str) -> tuple[list[str], list[str]] | None:
    """The applications a header line declares, and the names it gets wrong."""
    m = APPLICATIONS.match(line)
    if not m:
        return None
    names = [name.strip() for name in m["apps"].split(",")]
    return names, [name for name in names if name not in APPLICATION_NAMES]


# A statement may open on the applications it binds, `In Toile, ` or `In Prose
# and Trame, `: a rule one application holds and another does not yet is two
# rows, one per state.
SCOPE = re.compile(r"^In (?P<apps>[A-Z][a-z]+(?:(?:, | and )[A-Z][a-z]+)*), ")


def scoped_applications(where: str, statement: str, apps: list[str] | None) -> tuple[list[str] | None, list[str]]:
    """The applications a row binds: its statement's opening, else its document's."""
    m = SCOPE.match(statement)
    if not m:
        return apps, []
    names = re.split(r", | and ", m["apps"])
    stray = [name for name in names if apps is None or name not in apps]
    if stray:
        return apps, [
            f"{where}: the statement opens on {', '.join(stray)}, which the "
            f"`**Applications:**` field does not declare"
        ]
    return names, []


def per_application_defects(
    where: str, mechanism: str, status: str, apps: list[str] | None
) -> list[str]:
    """Whether a row held once per application names a test in each one.

    A row with no label is the shared code's own rule, and passes. A labelled
    row may be `verified` only once every application it binds has its test.
    """
    labels = set(APPLICATION_LABEL.findall(mechanism))
    if not labels:
        return []
    if apps is None:
        return [
            f"{where}: the `Mechanism` names a test per application, and the "
            f"document declares no `**Applications:**` field to hold it to"
        ]
    stray = sorted(labels - set(apps))
    if stray:
        return [
            f"{where}: the `Mechanism` labels {', '.join(stray)}, which the row "
            f"does not bind"
        ]
    missing = [app for app in apps if app not in labels]
    if status == "verified" and missing:
        return [
            f"{where}: `verified` with no test in {', '.join(missing)} -- a rule "
            f"each application must hold is proven in each. Bind the row to the "
            f"applications that hold it, and write the others a row of their own"
        ]
    return []


def status_defects(where: str, status: str) -> list[str]:
    """Whether a row's status is one of the four the template declares.

    `untested` and `qa-manual` were two more. Code ships with its mechanism or
    not at all, so a gap found after it ships reads `failing`, and a check by
    hand reads `human-review` on its obstacle. A retired word is refused like
    any other: it would hide a row from the debt the roadmap carries.
    """
    if status in STATUSES:
        return []
    return [
        f"{where}: unknown status {status!r} -- write one of "
        f"{', '.join(f'`{s}`' for s in STATUSES)}"
    ]


# What the `Mechanism` cell of each status other than `verified` reads, alone:
# a row is held whole or not at all, so only a `verified` row names a mechanism.
HELD_WHOLE = {
    "failing": "none",
    "unimplemented": "not built",
    "human-review": "human-review",
}
UNHELD_TOKENS = ("none", "not built", "human-review")

# `GAP_OPENERS` is the closed set a `Gap` cell opens on. The template writes the
# five carrying an argument with the dash and the space that argument follows,
# and `none` bare, so the two families are read off the spelling rather than
# named again here. That prose is the one place in the row where an argument
# belongs.


def mechanism_defects(where: str, cell: str) -> list[str]:
    """Whether a `Mechanism` cell is a mechanism, and nothing else.

    A total read. The cell is a `;`-separated list, and every item of it must be
    a token or a path. Prose fails here even when the prose is true: what it
    says belongs in `Gap`, where a reader and a script can both find it.
    """
    if not cell:
        return [f"{where}: the `Mechanism` cell is empty -- write `none`, which claims nothing"]
    defects = []
    for item in cell.split(";"):
        item = item.strip()
        token, _, clause = item.partition(" -- ")
        if MECHANISM_PATH.match(token):
            continue
        if token not in MECHANISM_TOKENS:
            defects.append(
                f"{where}: `Mechanism` carries {item[:60]!r}, which is no mechanism -- "
                f"the cell is a `;`-separated list of the closed set, and an argument "
                f"about what it does not hold belongs in `Gap`"
            )
        elif clause and token in BARE_TOKENS:
            defects.append(
                f"{where}: `Mechanism` reads {item[:60]!r} -- {token!r} names no "
                f"mechanism for a clause to locate, so what follows it is an "
                f"argument, and an argument belongs in `Gap`"
            )
        elif token in LOCATED_TOKENS and not clause:
            defects.append(
                f"{where}: `Mechanism` is {token!r} on its own -- a reader cannot "
                f"find what it names, so write `{token} -- ` and then the construction "
                f"that holds the rule"
            )
    return defects


def gap_defects(where: str, cell: str, mechanism: str, status: str) -> list[str]:
    """Whether a `Gap` cell states what the mechanism leaves open.

    The opener is read whole; what follows it is prose and is read by nobody.
    The two rules across the columns are here because neither can be asked of
    one cell: they compare `Gap` against `Mechanism` and against `Status`.
    """
    defects = []
    bare = cell in BARE_GAP_OPENERS
    if not bare and not any(cell.startswith(o) for o in CARRIED_GAP_OPENERS):
        defects.append(
            f"{where}: `Gap` opens on {cell[:60]!r} -- write "
            f"{', '.join(repr(o) for o in BARE_GAP_OPENERS)}, or one of "
            f"{', '.join(repr(o.strip()) for o in CARRIED_GAP_OPENERS)} "
            f"and then the argument"
        )
        return defects
    if mechanism in BARE_TOKENS and bare:
        defects.append(
            f"{where}: `Mechanism` is {mechanism!r} and `Gap` is {cell!r} -- a row "
            f"with no mechanism and no gap claims a coverage it does not have"
        )
    items = [i.partition(" -- ")[0].strip() for i in mechanism.split(";")]
    owed = HELD_WHOLE.get(status)
    if owed is not None and items != [owed]:
        defects.append(
            f"{where}: `{status}` beside the `Mechanism` {mechanism[:60]!r} -- only "
            f"a `verified` row names a mechanism, and this status writes `{owed}` "
            f"alone. A rule held in part is two rows: the half held is `verified`"
        )
    if status == "verified" and any(i in UNHELD_TOKENS for i in items):
        defects.append(
            f"{where}: `verified` beside {', '.join(i for i in items if i in UNHELD_TOKENS)} "
            f"-- each item of a `verified` row turns red. A half no mechanism "
            f"holds is a row of its own"
        )
    if status == "verified" and not bare:
        defects.append(
            f"{where}: status is `verified` beside a `Gap` that is not `none` -- a "
            f"status saying something turns red, next to a cell saying which half "
            f"is loose, is two answers to one question"
        )
    return defects


def row_defects(where: str, kind_cell: str, statement: str, sources: str) -> list[str]:
    """Whether one row's own cells obey the grammar of `ambre-spec-template.md`.

    Three cells, three rules, and each held a drift this script could not see
    (the docstring above names them). The conjunction is not here: it is
    measured, not refused.
    """
    defects = []
    match = KIND_CELL.match(kind_cell)
    if not match:
        defects.append(
            f"{where}: the `Kind` cell is {kind_cell!r} -- a kind is written in "
            f"backticks, `INV`, so one column has one spelling"
        )
    elif match.group(1) not in KINDS:
        defects.append(
            f"{where}: kind `{match.group(1)}` is none of the eight "
            f"({', '.join(KINDS)})"
        )
    if not RFC2119.search(statement):
        defects.append(
            f"{where}: the `Statement` carries no RFC 2119 keyword -- a rule "
            f"reads MUST, MUST NOT, SHOULD, SHOULD NOT or MAY, and a sentence "
            f"without one describes instead of binding"
        )
    defects += grammar_defects(where, sources)
    return defects


# A backticked Rust path in a `Mechanism` cell: `crate::module::name`, or the
# `::name` shorthand for "same module as the path just before it". A single
# segment is prose, and a CamelCase last segment is a type or an enum variant,
# not something `fn` declares.
CITED = re.compile(
    r"`(::[A-Za-z_]\w*|[A-Za-z_]\w*(?:::[A-Za-z_]\w*)+)`"
)
FN = re.compile(r"\bfn\s+([a-z_]\w*)")

# The schedule side. An epic heading is numbered in the roadmap and bare in the
# journal; a story is the first cell of a row, behind its checkbox.
EPIC_HEAD = re.compile(r"^##\s+(?:\d+\.\s+)?(?P<key>[A-Z][A-Z0-9-]*)\b")
STORY_ROW = re.compile(r"^\|\s*`\[(?P<done>[ x])\]`\s*(?P<name>[^|]+?)\s*\|")
# What a `Gap` cell says after "lands with": the story, then an optional
# parenthesis naming the roadmap and perhaps an epic, then whatever note the
# cell adds. The epic is read so it is never taken for part of the name, and is
# compared with nothing: the story name is the only join key. No story name
# carries a parenthesis or a sentence break, so the name ends at the first of
# either.
NOTE = re.compile(r";|\.\s|, and \*\*")
HINT = re.compile(r"\(([^)]*)\)")
EPIC_IN_HINT = re.compile(r"\b(post-V1|POST-V1|MVP|V1|E[0-9]|E[A-Z])\b")


def story_key(name: str) -> str:
    """The join key of a story name: what two spellings of it have in common.

    A citation delimits the name with quotes or backticks and the roadmap does
    not, so both sides are stripped of them, folded to lower case and collapsed on
    whitespace. Everything else is compared exactly: the name is a join key, and a
    key that forgives a word is a key that joins the wrong row.
    """
    return re.sub(r"\s+", " ", name.replace("`", "").replace('"', "")).strip(" .").lower()


def story_keys(name: str) -> list[str]:
    """The key of a story, plus its phase code when the name carries one.

    `ARCH P8 -- persisted schema versioning` is cited 13 times as `ARCH P8`:
    section 1 of the roadmap makes the phase code a citation key of its own. So a
    name shaped `<code> -- <words>` registers under both, and the alias is held to
    the same uniqueness as the name.
    """
    keys = [story_key(name)]
    if " -- " in name:
        keys.append(story_key(name.split(" -- ")[0]))
    return keys


def stories(path: Path):
    """Yield `(epic, row)` for every story row of one schedule file, in order.

    The epic is the last `##` heading above the row that names one: a heading
    that names no epic, `## 1. Rules`, leaves the epic above it in force.
    """
    doc = corpus.read(path)
    heads = [(h.no, m["key"]) for h in doc.headings
             if h.level == 2 and (m := EPIC_HEAD.match(h.text))]
    for table in doc.tables:
        for row in table.rows:
            found = STORY_ROW.match(row.text)
            if not found:
                continue
            epic = next((key for no, key in reversed(heads) if no < row.no), "?")
            yield epic, row, found


def read_schedule(path: Path) -> dict[str, tuple[str, bool, int, str]]:
    """Every story of one schedule file, per key: epic, ticked, line, name."""
    index: dict[str, tuple[str, bool, int, str]] = {}
    for epic, row, found in stories(path):
        for key in story_keys(found["name"]):
            index[key] = (epic, found["done"] == "x", row.no, found["name"].strip())
    return index


# The release scopes, in the order the work reaches them. `--` names none and
# is not on the line.
MILESTONE_ORDER = ("MVP", "V1", "post-V1")


def read_milestones(path: Path) -> dict[str, tuple[str, bool]]:
    """The milestone of every story of the roadmap, per key, and whether it is
    ticked.

    The `Milestone` cell is the row's second cell. The `POST-V1` section carries
    no such column, and a story there is `post-V1` by where it sits.
    """
    milestones: dict[str, tuple[str, bool]] = {}
    for epic, row, found in stories(path):
        milestone = "post-V1" if epic.upper() == "POST-V1" else row.cells[1]
        for key in story_keys(found["name"]):
            milestones[key] = (milestone, found["done"] == "x")
    return milestones


def section_defects(path: Path) -> list[str]:
    """Each story whose `Milestone` cell is not the section that holds it.

    A milestone section is the epic: `MVP` rows sit under `## 3. MVP`, `V1` rows
    under `## 4. V1`. The `POST-V1` section carries no such column. A section
    that names no milestone, or an epic of the journal, is not checked.
    """
    errors: list[str] = []
    for epic, row, found in stories(path):
        if epic.upper() not in ("MVP", "V1"):
            continue
        cell = row.cells[1].strip() if len(row.cells) > 1 else ""
        if cell != epic:
            errors.append(
                f"{path.name}:{row.no}: {found['name'].strip()!r} reads `{cell}` "
                f"under the `{epic}` section -- the `Milestone` cell equals the "
                f"section that holds the row"
            )
    return errors


def current_milestone(milestones: dict[str, tuple[str, bool]]) -> str | None:
    """The milestone in progress: the earliest one with a story still open."""
    open_ones = {m for m, done in milestones.values() if not done}
    return next((m for m in MILESTONE_ORDER if m in open_ones), None)


def milestone_defects(
    where: str,
    status: str,
    cell: str,
    milestones: dict[str, tuple[str, bool]],
    current: str | None,
) -> list[str]:
    """Whether a `failing` row lands with a story of the milestone in progress.

    A `failing` row is shipped code that breaks its rule, or that no mechanism
    holds. Either was found in the milestone in progress, and it is fixed there. A later milestone carries only what is not
    built, and `--` carries no release at all.
    """
    if status != "failing" or current is None:
        return []
    cite = cited_story(cell)
    if cite is None:
        return []  # `story_defects` already reports the missing citation
    name = cite[0].strip('`"')
    entry = milestones.get(story_key(name))
    if entry is None or entry[0] == current:
        return []  # an unknown story is `story_defects`' to report
    return [
        f"{where}: `{status}` and lands with {name!r}, a {entry[0]} story -- a "
        f"defect is fixed in the milestone that finds it, and {current} is in "
        f"progress"
    ]


# The statuses that claim a gap cannot close, and the obstacle each names. The
# table is the testing document's, not the template's: an obstacle is a fact
# about the tooling, and the method owns the tooling. A `Lifted by` cell names
# the Story bringing the mechanism, or `--`.
CANNOT_CLOSE = ("human-review",)
TESTING = "1-Foundations/ambre-spec-testing.md"
OBSTACLES_AT = re.compile(r"\*\*(?:The (?P<count>[a-z]+) obstacles?|No obstacle)\.\*\*")
OBSTACLE_GAP = re.compile(r"^unheld -- `(?P<name>[a-z][a-z-]*)`(?: -- |$)")
OBSTACLE_ROW = re.compile(r"^\|\s*`(?P<name>[a-z][a-z-]*)`\s*\|")


def read_obstacles(text: str) -> tuple[dict[str, str | None], list[str]]:
    """Each obstacle the testing document declares, and the Story lifting it.

    The heading counts the table, as a vocabulary heading of the template does:
    a parse that stops matching returns nothing, and an empty set would let a
    row cite any word. So a count off the table is an error, never a narrowing.
    """
    doc = corpus.parse(text)
    at = [line.no for line in doc.lines if OBSTACLES_AT.search(line.text)]
    if len(at) != 1:
        return {}, [f"{TESTING}: {len(at)} lines carry '**The <n> obstacles.**', want 1"]
    word = OBSTACLES_AT.search(doc.line(at[0]).text)["count"] or "no"
    obstacles: dict[str, str | None] = {}
    table = doc.table_after(at[0])
    for row in table.rows if table else ():
        found = OBSTACLE_ROW.match(row.text)
        if not found:
            continue  # the header and the separator
        cite = CITED_STORY.search(row.cells[-1])
        obstacles[found["name"]] = cite["name"].strip('`"') if cite else None
    if {"no": 0, "one": 1, **NUMBERS}.get(word) != len(obstacles):
        return obstacles, [
            f"{TESTING}: the obstacles heading counts {word}, its table carries "
            f"{len(obstacles)}"
        ]
    return obstacles, []


def lifting_defects(
    obstacles: dict[str, str | None],
    schedule: dict[str, tuple[str, bool, int, str]],
    closed: dict[str, tuple[str, bool, int, str]],
) -> list[str]:
    """Whether each `Lifted by` Story is a row of the roadmap or of the journal.

    The loose-citation check skips a backticked phrase no schedule carries,
    since most are not story names. Here the cell is a story name by
    declaration, so a rename would otherwise re-open the obstacle in silence.
    """
    return [
        f"{TESTING}: the obstacle `{name}` is lifted by {story!r}, which no row of "
        f"{ROADMAP} or {JOURNAL} carries"
        for name, story in obstacles.items()
        if story and story_key(story) not in schedule and story_key(story) not in closed
    ]


def obstacle_defects(
    where: str, status: str, gap: str, obstacles: dict[str, str | None]
) -> list[str]:
    """Whether a row claiming its gap cannot close names a standing obstacle.

    `human-review` owes no Story because nothing could hold the
    rule. That is true of the tooling on one day. Naming the obstacle is what
    lets the day a Story lifts it fail every row that still leans on it.
    """
    if status not in CANNOT_CLOSE:
        return []
    found = OBSTACLE_GAP.match(gap)
    if not found:
        return [
            f"{where}: `{status}` claims a gap that cannot close -- `Gap` opens on "
            f"'unheld -- `<obstacle>` -- ', with one obstacle of {TESTING} section 3"
        ]
    name = found["name"]
    if name not in obstacles:
        return [
            f"{where}: names the obstacle `{name}`, which {TESTING} section 3 does "
            f"not declare -- a new obstacle is a row of that table first"
        ]
    story = obstacles[name]
    if story:
        return [
            f"{where}: `{status}` on the obstacle `{name}`, which the {story!r} Story "
            f"lifts -- the gap can close, so the row is debt: `failing`, landing "
            f"with a Story"
        ]
    return []


def leaned_on(status: str, gap: str) -> str | None:
    """The obstacle a row claiming its gap cannot close names, if any."""
    found = OBSTACLE_GAP.match(gap) if status in CANNOT_CLOSE else None
    return found["name"] if found else None


def orphan_obstacles(
    obstacles: dict[str, str | None],
    cited: set[str],
    schedule: dict[str, tuple[str, bool, int, str]],
    closed: dict[str, tuple[str, bool, int, str]],
) -> list[str]:
    """Whether each obstacle of the table is still a live reason.

    A standing obstacle no row cites pre-approves a `human-review` no reader has
    weighed: the next row would lean on it without arguing it. A lifted one stays
    while its Story is scheduled, since it lists the requalification under way,
    and goes once the Story ships, when no row may cite it.
    """
    errors: list[str] = []
    for name, story in obstacles.items():
        if story is None and name not in cited:
            errors.append(
                f"{TESTING}: the obstacle `{name}` is cited by no "
                f"`human-review` row -- an obstacle is declared the day a row needs it"
            )
        elif story and story_key(story) not in schedule and story_key(story) in closed:
            errors.append(
                f"{TESTING}: the obstacle `{name}` is lifted by {story!r}, which has "
                f"shipped -- the reason is gone, so its row goes"
            )
    return errors


def duplicate_stories(path: Path) -> list[str]:
    """Each story name or phase code that two rows of one schedule carry.

    `read_schedule` keeps the last row per key, so a collision is invisible to a
    citation: it resolves, silently, to whichever row comes last. That is the
    defect this reports -- "PDF export" named a Prose story and a Trame one.
    """
    seen: dict[str, int] = {}
    errors: list[str] = []
    for _, row, found in stories(path):
        for key in story_keys(found["name"]):
            if key in seen:
                errors.append(
                    f"{path.name}:{row.no}: two stories share the name or code "
                    f"{key!r} (the other is line {seen[key]}) -- a story name is a "
                    f"join key, so an `unimplemented` row cannot name one of them"
                )
            seen[key] = row.no
    return errors


def cited_story(cell: str) -> tuple[str, str | None] | None:
    """The story a `Gap` cell lands with, and the epic it names, if any.

    The epic is returned for a reader and checked by no gate.
    """
    if "lands with" not in cell:
        return None
    text = NOTE.split(cell.split("lands with", 1)[1])[0].strip()
    epic = None
    hint = HINT.search(text)
    if hint:
        text = text[: hint.start()].strip()
        found = EPIC_IN_HINT.search(hint.group(1))
        epic = found.group(1) if found else None
    text = re.sub(r"\s+Story$", "", text).strip()
    text = re.sub(r'^the\s+(?=[`"])', "", text).strip()
    return text, epic


def story_defects(
    where: str,
    status: str,
    cell: str,
    schedule: dict[str, tuple[str, bool, int, str]],
    closed: dict[str, tuple[str, bool, int, str]],
) -> list[str]:
    """Whether one row that owes a Story lands with an open story of the roadmap."""
    cite = cited_story(cell)
    if cite is None:
        return [
            f"{where}: `{status}` without a Story -- the `Gap` cell must read "
            f"'... lands with the <Story> Story (`{ROADMAP}`)'"
        ]
    name, _ = cite
    name = name.strip('`"')  # the delimiters a citation puts around the name
    entry = schedule.get(story_key(name))
    if entry is None:
        gone = closed.get(story_key(name))
        if gone:
            return [
                f"{where}: lands with {name!r}, which closed under epic `{gone[0]}` "
                f"in {JOURNAL} -- a `{status}` row cannot wait on work that shipped"
            ]
        return [
            f"{where}: lands with {name!r}, and no row of {ROADMAP} carries that "
            f"name or phase code"
        ]
    _, done, lineno, real = entry
    if done:
        return [
            f"{where}: lands with {real!r}, which {ROADMAP}:{lineno} ticks `[x]` "
            f"-- a story stays open until every row bound to it is `verified`"
        ]
    return []


# A story cited anywhere else: a shipped row naming the Story that repairs it, or
# a section 5 bullet naming the one that will build the thing. The `lands with`
# form is the same citation with the parenthesis optional, and is read above.
CITED_STORY = re.compile(
    r"(?P<name>`[^`]+`|\"[^\"]+\")\s*(?:Story\s*)?"
    r"\(`ambre-roadmap\.md`"
)
# The same citation with the parenthesis left off. It reads as a citation and
# resolves to nothing: no gate holds a name it cannot join, so the story behind
# it is free to be renamed, or to close into the journal while the sentence
# still says "the roadmap's". The name is on the line the word `Story` is on, so
# a citation wrapped across two lines is this defect too, and is rewrapped rather
# than excused.
BARE_STORY = re.compile(r"(?P<name>`[^`]+`|\"[^\"]+\")\s*[Ss]tory\b")


def loose_citation_defects(
    line: str,
    where: str,
    handled: set[str],
    schedule: dict[str, tuple[str, bool, int, str]],
    closed: dict[str, tuple[str, bool, int, str]],
) -> list[str]:
    """Whether every other story this line cites resolves to an open story.

    A row that ships and fails its own rule names the Story that repairs it, and
    that citation rots exactly like an `unimplemented` one. An epic key written
    after the file name is ignored: the story name is the only join key.
    """
    defects = []
    resolved = {story_key(m["name"]) for m in CITED_STORY.finditer(line)} | handled
    for m in BARE_STORY.finditer(line):
        name = m["name"].strip('`"')
        if story_key(name) in resolved:
            continue
        if story_key(name) in schedule or story_key(name) in closed:
            defects.append(
                f"{where}: names the Story {name!r} and does not cite it -- a name "
                f"the gate cannot resolve rots in silence, so write it "
                f"{name} Story (`{ROADMAP}`)"
            )
    for m in CITED_STORY.finditer(line):
        name = m["name"].strip('`"')
        if story_key(name) in handled:
            continue
        entry = schedule.get(story_key(name))
        if entry is None:
            if story_key(name) in closed:
                gone = closed[story_key(name)]
                defects.append(
                    f"{where}: cites the Story {name!r} as {ROADMAP}, and it closed"
                    f" under epic `{gone[0]}` in {JOURNAL}"
                )
            continue  # a backticked phrase that is not a story name
        _, done, lineno, real = entry
        if done:
            defects.append(
                f"{where}: cites the Story {real!r}, which {ROADMAP}:{lineno} ticks"
                f" `[x]` -- the work it waits on has shipped"
            )
    return defects


def declared_fns() -> tuple[dict[str, set[str]], set[str]]:
    """Every `fn` name in the workspace, per crate and pooled.

    Names, not paths: resolving a module path to a file would mean reimplementing
    Rust's module system in a regex, and the claim being checked is only that the
    mechanism exists. A cell naming the wrong module but the right function is a
    citation defect this does not catch, and a far smaller one than a name that
    resolves to nothing.
    """
    per_crate: dict[str, set[str]] = {}
    for source in sorted(CRATES.glob("*/*/**/*.rs")):
        crate = source.relative_to(CRATES).parts[0].replace("-", "_")
        per_crate.setdefault(crate, set()).update(FN.findall(source.read_text()))
    pooled = set().union(*per_crate.values()) if per_crate else set()
    return per_crate, pooled


def unresolved_citations(cell: str, per_crate: dict[str, set[str]], pooled: set[str]):
    """Yield each cited mechanism in `cell` that no `fn` declares."""
    for token in CITED.findall(cell):
        segments = token.lstrip(":").split("::")
        name = segments[-1]
        if name[:1].isupper():
            continue
        crate = segments[0] if segments[0].startswith("ambre_") else None
        pool = per_crate.get(crate, set()) if crate else pooled
        if name not in pool:
            where = f" in `{crate}`" if crate else " anywhere in the workspace"
            yield f"cites `{token}`, and no `fn {name}` exists{where}"


def declared_findings() -> dict[str, int]:
    """Every finding the audit declares, per id, with the line declaring it.

    Three shapes declare one: the heading of its section, a row of a status
    table, and a story of a remediation wave. Only the part of a heading before
    the dash is read, so `### H4 / H5 -- ...` declares two findings and the title
    beside them declares none.
    """
    doc = corpus.read(ROOT / AUDIT)
    declaring: list[tuple[int, list[str]]] = []
    for heading in doc.headings:
        if heading.level == 3:
            title = heading.title.split(" -- ")[0]
            declaring.append(
                (heading.no, [t for t in re.split(r"[^A-Za-z0-9]+", title) if FINDING.match(t)])
            )
    declaring += [(row.no, [m.group(1)]) for table in doc.tables for row in table.rows
                  if (m := FINDING_ROW.match(row.text))]
    declaring += [(line.no, [m.group(1)]) for line in doc.lines
                  if line.kind == corpus.TEXT and (m := FINDING_STORY.match(line.text))]
    found: dict[str, int] = {}
    for lineno, ids in sorted(declaring, key=lambda item: item[0]):
        for fid in ids:
            found.setdefault(fid, lineno)
    return found


def cited_findings(line: str) -> list[str]:
    """Every token one row hands the word `audit`, whether or not it is an id."""
    tokens: list[str] = []
    for m in AUDIT_CITE.finditer(line):
        tokens += re.findall(r"`([^`]+)`", m.group(1))
    return tokens


def audit_coverage_defects(findings: dict[str, int], cited: set[str]) -> list[str]:
    """Whether every finding is held by a rule, or declared as holding none."""
    defects = []
    for fid, lineno in sorted(findings.items()):
        if fid in cited:
            if fid in NO_RULE:
                defects.append(
                    f"{AUDIT}:{lineno}: finding `{fid}` is cited by a contract "
                    f"row and declared in `NO_RULE` -- one or the other"
                )
            continue
        if fid in NO_RULE:
            continue
        defects.append(
            f"{AUDIT}:{lineno}: finding `{fid}` is cited by no contract row -- "
            f"state the rule that closes it in the spec of the component it "
            f"constrains, or declare it in `NO_RULE` with its reason"
        )
    for fid in sorted(NO_RULE):
        if fid not in findings:
            defects.append(
                f"`NO_RULE` carries `{fid}`, and {AUDIT} declares no such finding"
            )
    return defects


# The `Verification` answer under a contract table, and the counts it opens
# on: `7 `verified`, 1 `failing`, 1 `unimplemented`.` Both separators the
# corpus uses are read, the comma and the final "and".
VERIFICATION = "Verification"
COUNT = re.compile(r"(?P<n>\d+)\s+`(?P<status>[a-z-]+)`")
COUNT_SEP = re.compile(r",\s+(?:and\s+)?")


def stated_counts(text: str) -> dict[str, int]:
    """The counts one `Verification` answer opens on, empty when it opens on none.

    Only the head of the bullet is read. What follows the counts names the gaps
    in prose and carries figures of its own -- "two of the four are rules the
    code answers with the opposite" -- and those figures are a review act, not a
    parse.
    """
    counts: dict[str, int] = {}
    pos = 0
    while (m := COUNT.match(text, pos)) is not None:
        counts[m["status"]] = int(m["n"])
        pos = m.end()
        sep = COUNT_SEP.match(text, pos)
        if sep is None:
            break
        pos = sep.end()
    return counts


def table_defects(
    spec: str, table: list[tuple[int, str, str]], frame: list[str] | None = None
) -> list[str]:
    """Whether one table that declares `Kind` obeys the grammar of section 1.C.

    Two rules about the table as a whole; the cells of one row are
    `row_defects`. A table mixing a state kind with an operation kind
    is the layout collapsing back into one list, which is what hid the frame
    conditions. And the completeness rule is the reason for the column: a `POST`
    with no `FRAME` names what an operation writes and never what it leaves
    alone.

    What no rule here holds is the line between `PRE` and `FAIL`, because it is
    semantic: a `PRE` binds an obligation nothing checks, a `FAIL` states a
    refusal the operation performs. Writing both for one condition states one
    guard twice, and doubles one test into two `verified` rows. The template
    carries the test that separates them; a reader applies it.

    `frame` holds the ids a `**Frame:**` line under the table cites. A cited
    shared `FRAME` answers the completeness rule as a local one does; `main`
    checks, once the corpus is read, that each id is a `FRAME` row.
    """
    defects = []
    # An unknown kind is reported once, by `row_defects`, which reads the cell
    # whole. Here it is dropped: a typo must not also read as a family clash.
    kinds = {kind for _, _, kind in table if kind in KINDS}
    if not kinds:
        return defects
    operation = kinds & set(OPERATION_KINDS)
    state = kinds & set(STATE_KINDS)
    lineno = table[0][0]
    if operation and state:
        defects.append(
            f"{spec}:{lineno}: one table holds the state kinds "
            f"{sorted(state)} and the operation kinds {sorted(operation)} -- an "
            f"operation carries a table of its own, under its own heading"
        )
    if frame is not None and "POST" not in kinds:
        defects.append(
            f"{spec}:{lineno}: a `**Frame:**` line closes a table that declares "
            f"no `POST` -- the line answers an operation's frame, and this table "
            f"states none"
        )
    if "POST" in kinds and "FRAME" not in kinds and not frame:
        defects.append(
            f"{spec}:{lineno}: this operation declares a `POST` and no `FRAME` "
            f"-- state what it MUST NOT touch, and ship the test that "
            f"isolates it"
        )
    return defects


def render_counts(counts: Counter) -> str:
    """The count run a `Verification` answer opens on, in the order of `STATUSES`."""
    return ", ".join(f"{counts[s]} `{s}`" for s in STATUSES if counts[s])


def rewrite_answer(path: Path, lineno: int, counts: Counter) -> bool:
    """Writes the table's counts over the head of its `Verification` bullet.

    The counts are derived, so a writer never states them: the run the bullet
    opens on is replaced, the prose after it is kept, and the bullet is rewrapped
    to the column limit. Answers whether the file changed.
    """
    raw = path.read_text()
    lines = raw.split("\n")
    bullet = corpus.parse(raw).bullet_at(lineno)
    if bullet is None:
        return False
    start, end = lineno - 1, bullet.end
    text = bullet.joined
    pos, stated = 0, False
    while (m := COUNT.match(text, pos)) is not None:
        stated, pos = True, m.end()
        sep = COUNT_SEP.match(text, pos)
        if sep is None or COUNT.match(text, sep.end()) is None:
            break
        pos = sep.end()
    rest = text[pos:] if stated else f". {text}"
    body = f"* **Verification.** {render_counts(counts)}{rest}"
    wrapped = textwrap.wrap(
        body, width=100, subsequent_indent="  ",
        break_long_words=False, break_on_hyphens=False,
    )
    if wrapped == lines[start:end]:
        return False
    lines[start:end] = wrapped
    path.write_text("\n".join(lines))
    return True


# The list of `human-review` rows in `CONTRIBUTING.md`, written from the rows
# between two markers, as the ledger is: a list kept by hand drifts.
CONTRIBUTING = ROOT / "CONTRIBUTING.md"
REVIEW_OPEN = "<!-- human-review rows: generated by `just contracts-write`, never edit -->"
REVIEW_CLOSE = "<!-- end of the human-review rows -->"
# A row is held whole or not at all, so a reviewer never stands beside a
# mechanism: the list follows the status alone.


def held_by_a_reviewer(status: str) -> bool:
    """Whether a reviewer holds the row."""
    return status == "human-review"


def render_review_table(reviewed: list[tuple[str, str, str]]) -> str:
    """The table of `human-review` rows, one line each, sorted by spec then id."""
    lines = ["| Row | What the reviewer holds | Spec |", "| :--- | :--- | :--- |"]
    for rid, statement, spec in sorted(reviewed, key=lambda r: (r[2], r[0])):
        lines.append(f"| `{rid}` | {statement} | `{spec}` |")
    return "\n".join(lines)


def review_table_defects(reviewed: list[tuple[str, str, str]]) -> list[str]:
    """Whether `CONTRIBUTING.md` lists the `human-review` rows the corpus holds."""
    text = CONTRIBUTING.read_text()
    head, sep, tail = text.partition(REVIEW_OPEN + "\n")
    _, sep2, after = tail.partition(REVIEW_CLOSE)
    if not sep or not sep2:
        return [f"CONTRIBUTING.md: the `human-review` table has lost its markers"]
    fresh = f"{head}{REVIEW_OPEN}\n{render_review_table(reviewed)}\n{REVIEW_CLOSE}{after}"
    if fresh == text:
        return []
    if "--write" in sys.argv:
        CONTRIBUTING.write_text(fresh)
        return []
    return ["CONTRIBUTING.md: the `human-review` table is stale -- run `just contracts-write`"]


def answer_defects(spec: str, answer: tuple[int, str] | None, counts: Counter) -> list[str]:
    """Whether the answer's counts are the counts of the table above it."""
    if answer is None:
        return []  # a missing label is `spec_shape.py`: one rule, one home
    lineno, text = answer
    where = f"{spec}:{lineno}"
    stated = stated_counts(text)
    if not stated:
        return [
            f"{where}: the `Verification` answer states no count -- it opens on "
            f"the count per status, then names the rows that are the gaps"
        ]
    defects = []
    for status in sorted(set(stated) | set(counts)):
        if status not in STATUSES:
            defects.append(
                f"{where}: the `Verification` answer counts {status!r}, which is "
                f"no status the template declares"
            )
        elif stated.get(status, 0) != counts.get(status, 0):
            defects.append(
                f"{where}: the `Verification` answer says {stated.get(status, 0)} "
                f"`{status}` and the table holds {counts.get(status, 0)} -- the "
                f"counts are derived: run `just contracts-write`"
            )
    return defects


def leaning_report(leans: dict[str, list[str]]) -> list[str]:
    """The tests that back more than one `verified` row, worst first.

    Not a defect: a test carrying five assertions legitimately backs five rows.
    It is the number the ledger cannot show. Splitting one row into five raises
    `verified` by four without a new assertion, so a migration that only
    relabels reads exactly like one that adds coverage. This prints the
    difference and lets a reader judge it.
    """
    # One row citing a test twice in its cell is one row, not two.
    shared = {fn: sorted(set(rows)) for fn, rows in leans.items() if len(set(rows)) > 1}
    if not shared:
        return []
    lines = [
        "",
        f"one test, several rows: {len(shared)} tests back "
        f"{sum(len(r) for r in shared.values())} `verified` rows",
    ]
    for fn, rows in sorted(shared.items(), key=lambda kv: (-len(kv[1]), kv[0]))[:10]:
        lines.append(f"  {len(rows):>2}  {fn}  {', '.join(rows)}")
    return lines


def split_report(candidates: list[tuple[str, str]]) -> list[str]:
    """The rows a second keyword reaches that the refusal above does not.

    Not a defect, and for one reason: the measure is exact and the reading is
    not. "MUST mark it resolved, and resolving it again MUST change nothing" is
    two obligations. "MUST each get their own thread, and neither MUST lose
    theirs" is one convergence rule stated from both ends. A script cannot tell
    them apart, so it prints the list and a reader decides each one.
    """
    if not candidates:
        return []
    lines = ["", f"two keywords, one status: {len(candidates)} rows to read"]
    for where, statement in candidates:
        lines.append(f"  {where}  {statement[:96]}")
    return lines


def app_of(spec: str) -> str:
    """The application a spec belongs to, from the first component of its path."""
    head = spec.split("/", 1)[0]
    return head if head in APPS else "other"


def id_ranges(ids: list[str]) -> str:
    """The ids of one document, as runs: `TRAME-017,121,123..124,151..154`.

    A document declares ids from one prefix family and rarely in one block, so
    the list is folded into runs per prefix. Whole it would be a ledger of
    thousands of lines, which is a file nobody opens; folded it is one line per
    document, and a reader resolves `TRAME-088` by the run it falls in.
    """
    runs_by_prefix: dict[str, list[int]] = defaultdict(list)
    for rid in ids:
        prefix, number = rid.rsplit("-", 1)
        runs_by_prefix[prefix].append(int(number))
    cells = []
    for prefix, numbers in sorted(runs_by_prefix.items()):
        runs: list[tuple[int, int]] = []
        for number in sorted(set(numbers)):
            if runs and number == runs[-1][1] + 1:
                runs[-1] = (runs[-1][0], number)
            else:
                runs.append((number, number))
        spans = ",".join(f"{a:03d}" if a == b else f"{a:03d}..{b:03d}" for a, b in runs)
        cells.append(f"{prefix}-{spans}")
    return "; ".join(cells)


def render_ledger(per_spec: dict[str, Counter], total: Counter, declared: dict[str, str]) -> str:
    """The ledger file, whole. This is the only place its text is written."""
    shipped = sum(total[s] for s in STATUSES if s != "unimplemented")
    loose = sum(total[s] for s in LOOSE)
    by_app: dict[str, Counter] = {app: Counter() for app in APPS}
    for spec, counts in per_spec.items():
        by_app.setdefault(app_of(spec), Counter()).update(counts)

    lines = [
        "# AMBRE -- CONTRACT LEDGER",
        "",
        "**Type:** Inventory (generated)",
        "",
        "> The status of every contract row in the corpus, rolled up. The rows themselves live in",
        "> the spec of the component they constrain, and this file reports their state, never intent.",
        "> Generated by `scripts/contracts.py` from the tables themselves, so it carries no fact of",
        "> its own.",
        "",
        "**Do not edit this file.** Edit the contract row and run `just contracts-write`.",
        "",
        "* **Shipped** counts a row whose code exists. **Unbuilt** counts `unimplemented`, and the",
        "  split is the whole point: one number is a debt, the other is a plan.",
        "* **Loose** counts a shipped row that nothing would fail on: `failing`,",
        "  `human-review`. That number is the coverage debt of the product.",
        "* **A row is held whole, or not at all.** A rule a mechanism holds in part is two rows,",
        "  so no count weighs a row whose loose part has no size.",
        "* **Every gap that can close names its Story.** A `failing` or",
        "  `unimplemented` row lands with an open Story of `ambre-roadmap.md`, and",
        "  `contracts.py` fails when that Story does not resolve. The roadmap is the debt",
        "  register. `human-review` owes none: it is a decision, not debt.",
        "* How each layer is tested is `ambre-spec-testing.md`.",
        "",
        f"**{sum(total.values())} rows: {shipped} shipped, of which {loose} loose. "
        f"{total['unimplemented']} unbuilt.**",
        "",
        "| Status | " + " | ".join(a.split("-", 1)[-1] for a in APPS) + " | Total |",
        "| :--- | " + " | ".join(["---:"] * (len(APPS) + 1)) + " |",
    ]
    for status in STATUSES:
        cells = " | ".join(str(by_app[app][status] or "") for app in APPS)
        lines.append(f"| `{status}` | {cells} | {total[status]} |")

    lines += [
        "",
        "## THE SHIPPED SIDE, PER DOCUMENT",
        "",
        "> A document with no shipped row is omitted. `Loose` is the column to read.",
        "",
        "| Document | Rows | Shipped | `verified` | Loose | Unbuilt |",
        "| :--- | ---: | ---: | ---: | ---: | ---: |",
    ]
    for spec, counts in sorted(per_spec.items()):
        built = sum(counts[s] for s in STATUSES if s != "unimplemented")
        if not built:
            continue
        slack = sum(counts[s] for s in LOOSE)
        lines.append(
            f"| `{Path(spec).name}` | {sum(counts.values())} | {built} | "
            f"{counts['verified']} | {slack or ''} | "
            f"{counts['unimplemented'] or ''} |"
        )

    ids_by_spec: dict[str, list[str]] = defaultdict(list)
    for rid, spec in declared.items():
        ids_by_spec[Path(spec).name].append(rid)
    lines += [
        "",
        "## WHICH DOCUMENT DECLARES AN ID",
        "",
        "> A citation carries an id and never a path, and the corpus mints an id once. This is the",
        "> one place the two are joined: find the run the number falls in, and the row names the",
        "> file. Every document is here, including the ones with nothing shipped.",
        "",
        "| Document | Ids |",
        "| :--- | :--- |",
    ]
    for name, ids in sorted(ids_by_spec.items()):
        lines.append(f"| `{name}` | {id_ranges(ids)} |")
    lines.append("")
    return "\n".join(lines)


def twin_defects(rows: list[tuple[str, str, str, str]]) -> list[str]:
    """Every row stating a rule another row states word for word.

    `rows` holds (where, id, statement, sources). A rule copied into a second
    spec drifts: the copy is edited, the original is not, and two ids claim one
    rule with two statuses. A copy that cites its twin is a deliberate instance
    of it, which a reader can follow; a copy that cites nothing is the drift
    waiting. Only the exact statement is compared, so a near copy passes:
    similarity would flag rules that share a verb and nothing else.
    """
    by_text: dict[str, list[tuple[str, str, str]]] = defaultdict(list)
    for where, rid, statement, sources in rows:
        text = " ".join(statement.split()).lower()
        if text:
            by_text[text].append((where, rid, sources))
    defects = []
    for twins in by_text.values():
        if len(twins) < 2:
            continue
        ids = {rid for _, rid, _ in twins}
        for where, rid, _ in twins:
            others = ", ".join(sorted(ids - {rid}))
            defects.append(
                f"{where}: states word for word the rule of {others} -- keep one "
                f"row, retire the other, and cite the kept `FRAME` on a "
                f"`**Frame:**` line"
            )
    return defects


# The branch a new id is reserved against: the one every branch lands on.
RESERVE_BASE = "origin/main"


def statement_of(row) -> str:
    """The rule one row states, whitespace folded, to tell one rule from another.

    A row under a header that is no contract header has no named cells, so its
    text after the id stands for the statement.
    """
    return " ".join((row.cells.get(STATEMENT) or row.rest).split())


def rules_of(texts) -> dict[str, tuple[str, str]]:
    """Each id the documents declare, with the document and the rule it states.

    `texts` yields a path under `specs/` and the text of that document. The
    template carries example rows, so it declares no id, as in `main`.
    """
    rules: dict[str, tuple[str, str]] = {}
    for rel, text in texts:
        if Path(rel).name == TEMPLATE:
            continue
        for row in corpus.parse(text).contract_rows:
            rules.setdefault(row.id, (rel, statement_of(row)))
    return rules


def reserve_defects(
    head: dict[str, tuple[str, str]],
    fork: set[str],
    base: dict[str, tuple[str, str]],
    retired=(),
    base_name: str = RESERVE_BASE,
) -> list[str]:
    """Each id new since the fork point that the base gives to another rule.

    `head` maps each id of the work tree to where it stands and its rule,
    `fork` holds the ids of the merge base, and `base` maps each id of the base
    to its document and its rule. An id the base gives to the same rule word
    for word is one rule landed twice, and passes. The next free id of a prefix
    follows every number the base, the work tree and `retired` hold, so it
    stays free once the base is merged into the branch.
    """
    taken: dict[str, set[int]] = defaultdict(set)
    for rid in (*base, *head, *retired):
        prefix, num = rid.rsplit("-", 1)
        taken[prefix].add(int(num))
    out = []
    for rid in sorted(head.keys() - fork):
        if rid not in base or base[rid][1] == head[rid][1]:
            continue
        prefix, num = rid.rsplit("-", 1)
        free = max(taken[prefix]) + 1
        taken[prefix].add(free)
        where, doc = head[rid][0], base[rid][0]
        out.append(
            f"{where}: `{rid}` is new on this branch, and {base_name} already "
            f"gives it to another rule, in {doc}. Ids are a join key: merge "
            f"{base_name}, then renumber this row and its citations to "
            f"`{prefix}-{free:0{len(num)}d}`, the next free id"
        )
    return out


def git(root: Path, *args: str) -> subprocess.CompletedProcess:
    """One git call in the repository at `root`, its output decoded."""
    return subprocess.run(["git", *args], cwd=root, capture_output=True, text=True)


def specs_at(root: Path, revision: str):
    """Each Markdown document under `specs/` at a revision, with its text."""
    listed = git(root, "ls-tree", "-r", "--name-only", revision, "--", "specs")
    names = [n for n in listed.stdout.splitlines() if n.endswith(".md")]
    batch = subprocess.run(
        ["git", "cat-file", "--batch"],
        cwd=root,
        input="".join(f"{revision}:{n}\n" for n in names).encode(),
        capture_output=True,
        check=True,
    ).stdout
    at = 0
    for name in names:
        header_end = batch.index(b"\n", at)
        size = int(batch[at:header_end].split()[2])
        body = batch[header_end + 1 : header_end + 1 + size]
        at = header_end + 2 + size
        yield name.removeprefix("specs/"), body.decode("utf-8")


def branch_id_defects(
    head: dict[str, tuple[str, str]], root: Path = ROOT, base_name: str = RESERVE_BASE
) -> list[str]:
    """Each new id of the work tree that the base gives to another rule.

    The base is read through `resolve`, so a push of the base itself is read
    against its parent. A merge base equal to the base means the base did not
    move since the fork, so no new id can collide and nothing is parsed.
    """
    unread = (
        f"No new id is checked against {base_name} until the base and its merge "
        f"base are read; CI sets `fetch-depth` on the checkout step"
    )
    try:
        base = resolve(base_name)
    except LookupError as missing:
        return [f"{base_not_found(missing.args[0])}. {unread}"]
    found = git(root, "merge-base", "HEAD", base)
    if found.returncode != 0:
        return [
            f"no merge base between HEAD and {base_name}: a shallow clone needs "
            f"git fetch --unshallow. {unread}"
        ]
    fork = found.stdout.strip()
    if fork == base:
        return []
    return reserve_defects(
        head, set(rules_of(specs_at(root, fork))), rules_of(specs_at(root, base)),
        RETIRED, base_name,
    )


def main() -> int:
    per_spec: dict[str, Counter] = {}
    reviewed: list[tuple[str, str, str]] = []
    seen: dict[str, str] = {}
    errors: list[str] = []
    # Each id with where it stands and its rule, for `branch_id_defects`.
    rules: dict[str, tuple[str, str]] = {}
    per_crate, pooled = declared_fns()
    # Which `verified` rows lean on the same test, for the report below.
    leans: dict[str, list[str]] = defaultdict(list)
    schedule = read_schedule(SPECS / ROADMAP)
    closed_stories = read_schedule(SPECS / JOURNAL)
    milestones = read_milestones(SPECS / ROADMAP)
    in_progress = current_milestone(milestones)
    errors += duplicate_stories(SPECS / ROADMAP)
    errors += section_defects(SPECS / ROADMAP)
    obstacles, found = read_obstacles((SPECS / TESTING).read_text())
    errors += found + lifting_defects(obstacles, schedule, closed_stories)
    findings = declared_findings()
    cited_audit: set[str] = set()
    cited_obstacles: set[str] = set()
    # The `Sources` cells, held until every id is read. A citation may name a row
    # declared further down the corpus, so resolving one during the pass would
    # answer on the half read so far.
    cited_sources: list[tuple[str, str]] = []
    # Every row's statement, for `twin_defects` once the corpus is read.
    statements: list[tuple[str, str, str, str]] = []
    # Each id's kind, and the `**Frame:**` citations checked against it at the end.
    kind_of: dict[str, str] = {}
    frame_refs: list[tuple[str, str]] = []
    # The rows `split_report` prints: a second keyword the refusal does not reach.
    split_candidates: list[tuple[str, str]] = []

    for path in corpus.markdown(SPECS):
        if path.name == TEMPLATE:
            continue
        doc = corpus.read(path)
        counts: Counter = Counter()
        rel = str(path.relative_to(SPECS))
        # The tables are the corpus's. A table closes on the first line that is
        # not blank and carries on no table, and the rows it holds are checked
        # there as one operation: a `**Frame:**` line closing it answers for it.
        closing = {t.closer.no: t for t in doc.tables if t.closer is not None}
        rows_at = {row.no: row for row in doc.contract_rows}
        apps: list[str] | None = None

        def operation(table) -> list[tuple[int, str, str]]:
            if not table.contract:
                return []
            return [(r.no, r.id, r.cells.get(KIND, "").strip("`")) for r in doc.rows_of(table)]

        for line in doc.lines:
            lineno = line.no
            stripped = line.text.lstrip()
            declared = declared_applications(line.text) if line.kind == corpus.TEXT else None
            if declared:
                apps, unknown = declared
                for name in unknown:
                    errors.append(
                        f"{rel}:{lineno}: `**Applications:**` names {name!r} -- "
                        f"the field lists {', '.join(APPLICATION_NAMES)}"
                    )
            framed = FRAME_LINE.match(stripped) if line.kind == corpus.TEXT else None
            frame = FRAME_ID.findall(framed["ids"]) if framed else None
            closed = closing.get(lineno)
            if framed:
                for ref in frame:
                    frame_refs.append((f"{rel}:{lineno}", ref))
                if not frame:
                    errors.append(f"{rel}:{lineno}: a `**Frame:**` line cites no id")
                elif closed is None or not operation(closed):
                    errors.append(
                        f"{rel}:{lineno}: a `**Frame:**` line that closes no "
                        f"contract table -- it goes on the line under the "
                        f"operation it frames"
                    )
            if closed is not None and operation(closed):
                errors += table_defects(rel, operation(closed), frame)
            row = rows_at.get(lineno)
            # The row's cells by name. `Gap` is where an `unimplemented` row
            # names its Story, so it is the cell the citation check reads. A row
            # under a header that declares neither `Kind` nor `Gap` is refused
            # below; its last cell is read here so the citation check still runs.
            cell = row.cells if row else {}
            binding = cell.get(GAP, "")
            if row and not binding:
                binding = row.rest.rsplit("|", 1)[-1]
            # a story the row's own binding already answers for, checked below
            bound: set[str] = set()
            if row and row.status == "unimplemented":
                cite = cited_story(binding)
                if cite:
                    bound.add(story_key(cite[0].strip('`"')))
            errors += loose_citation_defects(
                line.text, f"{rel}:{lineno}", bound, schedule, closed_stories
            )
            if not row:
                continue
            rid, status, rest = row.id, row.status, row.rest
            where = f"{rel}:{lineno} {rid}"
            if not row.table.contract:
                errors.append(
                    f"{where}: a contract row under a header that declares no "
                    f"`Kind` column -- the column is what holds the row to the "
                    f"eight kinds, so a table without it checks nothing"
                )
            else:
                kind_cell = cell.get(KIND, "")
                statement = cell.get(STATEMENT, "")
                errors += row_defects(where, kind_cell, statement, cell.get(SOURCES, ""))
                cited_sources.append((where, cell.get(SOURCES, "")))
                statements.append((where, rid, statement, cell.get(SOURCES, "")))
                # Both grammars need the two cells apart. A header that declares
                # no `Gap` states the mechanism and the argument about it in one
                # cell, which is the shape neither grammar can read.
                if GAP not in row.table.header:
                    errors.append(
                        f"{where}: a contract row under a header that declares no "
                        f"`Gap` column -- the mechanism and what it leaves open "
                        f"are two cells, and one cell holding both is what the "
                        f"seventh column exists to take apart"
                    )
                else:
                    mechanism = cell.get(MECHANISM, "")
                    errors += mechanism_defects(where, mechanism)
                    errors += gap_defects(where, cell.get(GAP, ""), mechanism, status)
                    bound, stray = scoped_applications(where, statement, apps)
                    errors += stray
                    errors += per_application_defects(where, mechanism, status, bound)
                kind = kind_cell.strip("`")
                kind_of[rid] = kind
                if (
                    kind not in BUNDLING_KINDS
                    and not CONJUNCTION.search(statement)
                    and SPLIT_CANDIDATE.search(statement)
                ):
                    split_candidates.append((where, statement))
                if kind not in BUNDLING_KINDS and CONJUNCTION.search(statement):
                    errors.append(
                        f"{where}: the `Statement` states a second rule after an "
                        f"`and`. Two rules under one status means the half "
                        f"nothing tests breaks in green: split the row, giving "
                        f"the second rule an id and a status of its own"
                    )

            refused = status_defects(where, status)
            if refused:
                errors += refused
                continue
            if rid in seen:
                errors.append(f"{where}: duplicate id, already in {seen[rid]}")
            seen[rid] = rel
            rules.setdefault(rid, (where, statement_of(row)))

            for token in cited_findings(line.text):
                if not FINDING.match(token):
                    errors.append(
                        f"{where}: cites audit `{token}`, which is not a finding "
                        f"id -- a finding is cited by its number, `H9` or `N4`"
                    )
                elif token not in findings:
                    errors.append(
                        f"{where}: cites audit `{token}`, and {AUDIT} declares no "
                        f"finding of that number"
                    )
                else:
                    cited_audit.add(token)

            # The mechanism cell by name, never by position. `binding` is the cell
            # the story citation lives in, which the split moved into `Gap`.
            held_by = cell.get(MECHANISM, rest.rsplit("|", 1)[-1])
            if status in OWES_STORY:
                errors += story_defects(where, status, binding, schedule, closed_stories)
                errors += milestone_defects(where, status, binding, milestones, in_progress)
            errors += obstacle_defects(where, status, binding, obstacles)
            if named := leaned_on(status, binding):
                cited_obstacles.add(named)
            if status != "unimplemented" and "not built" in held_by:
                errors.append(f"{where}: says 'not built' but status is {status!r}")
            if status != "unimplemented":
                # A `Gap` names a test too -- "the half that is held is `::name`" --
                # so both cells are read for a path the workspace does not carry.
                cited_in = f"{held_by} | {cell.get(GAP, '')}"
                for defect in unresolved_citations(cited_in, per_crate, pooled):
                    errors.append(f"{where}: {defect}")
            if status == "verified":
                for token in CITED.findall(held_by):
                    name = token.lstrip(":").split("::")[-1]
                    if not name[:1].isupper():
                        leans[name].append(rid)

            counts[status] += 1
            if held_by_a_reviewer(status):
                reviewed.append((rid, cell.get(STATEMENT, "").strip(), path.name))
        last = [t for t in doc.tables if t.closer is None]
        if last and operation(last[-1]):
            errors += table_defects(rel, operation(last[-1]))
        if counts:
            per_spec[rel] = counts
            # The last `Verification` answer of the document, its wrapped lines
            # joined, so a count cut at the end of the first line still parses.
            verification = [b for b in doc.bullets if b.label == VERIFICATION]
            answer = (verification[-1].no, verification[-1].joined) if verification else None
            found = answer_defects(rel, answer, counts)
            if found and answer and "--write" in sys.argv:
                rewrite_answer(path, answer[0], counts)
                found = []
            errors += found

    errors += review_table_defects(reviewed)
    errors += audit_coverage_defects(findings, cited_audit)
    errors += orphan_obstacles(obstacles, cited_obstacles, schedule, closed_stories)
    for where, sources in cited_sources:
        errors += source_defects(where, sources, seen)
    errors += twin_defects(statements)
    for where, ref in frame_refs:
        if kind_of.get(ref) != "FRAME":
            what = f"a `{kind_of[ref]}` row" if ref in kind_of else "no row"
            errors.append(
                f"{where}: `**Frame:**` cites `{ref}`, which is {what} -- the "
                f"line cites a `FRAME` row"
            )

    errors += branch_id_defects(rules)

    # gaps in a prefix's numbering: an id that was renumbered or dropped
    by_prefix: dict[str, list[int]] = defaultdict(list)
    for rid in seen:
        prefix, num = rid.rsplit("-", 1)
        by_prefix[prefix].append(int(num))
    retired: dict[str, set[int]] = defaultdict(set)
    for rid in (*RETIRED, *UNUSED):
        if rid in seen:
            errors.append(
                f"{rid}: retired or unused in `contracts.py` and still declared by a spec"
                " -- a withdrawn id is never re-minted"
            )
        prefix, num = rid.rsplit("-", 1)
        retired[prefix].add(int(num))
    for prefix, nums in sorted(by_prefix.items()):
        nums.sort()
        missing = sorted(
            set(range(1, nums[-1] + 1)) - set(nums) - retired.get(prefix, set())
        )
        if missing:
            errors.append(
                f"{prefix}: gap in numbering, missing {missing} -- ids are a join "
                f"key and are never renumbered"
            )

    total: Counter = Counter()
    width = max(len(s) for s in per_spec)
    print(f"{'spec':<{width}}  " + "  ".join(f"{s:>13}" for s in STATUSES) + "   total")
    for spec, counts in per_spec.items():
        total += counts
        row = "  ".join(f"{counts[s] or '':>13}" for s in STATUSES)
        print(f"{spec:<{width}}  {row}   {sum(counts.values()):>5}")
    row = "  ".join(f"{total[s]:>13}" for s in STATUSES)
    print(f"{'TOTAL':<{width}}  {row}   {sum(total.values()):>5}")

    # Shipped is every row but the unbuilt one, and a `Counter` answers 0 for a
    # status nobody has: name the set through `LOOSE`, never one value at a time.
    shipped = total["verified"] + sum(total[s] for s in LOOSE)
    print(
        f"\nshipped surface: {shipped} contract rows ("
        + ", ".join(f"{total[s]} {s}" for s in LOOSE)
        + ")"
    )
    print(f"specified, not built: {total['unimplemented']}")
    for line in leaning_report(leans):
        print(line)
    for line in split_report(split_candidates):
        print(line)

    target = SPECS / LEDGER
    text = render_ledger(per_spec, total, seen)
    if "--write" in sys.argv:
        target.write_text(text)
        print(f"\nwritten {target.relative_to(ROOT)}: {sum(total.values())} rows")
    else:
        current = target.read_text() if target.exists() else None
        if current is None:
            errors.append(f"{LEDGER}: missing -- run `just contracts-write`")
        elif current != text:
            errors.append(
                f"{LEDGER}: stale -- a contract row changed and the ledger did not. "
                f"Run `just contracts-write`"
            )

    for e in errors:
        print(f"ERROR {e}", file=sys.stderr)
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
