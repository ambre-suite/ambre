#!/usr/bin/env python3
"""Fail when a surface row is not proved from the event a user sends (`ARCH-149`).

A rule reads `verified` on a test that builds the command by hand. The key or
the menu entry of that command can then do nothing, and no test goes red. So
this gate joins each row of a SURFACE section to the tests of the rules it
cites, and reads where those tests start.

**The rows.** The gate reads each table row of a SURFACE section of the four
applications and of the shared surface: the documents of the foundations that
`SHARED` names. It holds a row the merge base with `origin/main` does not hold.
It also holds every row of the shared surface and of an application of
`CAUGHT_UP`. Each held row cites a rule that the corpus declares.

**The two kinds of table.** The first header cell of a table names its kind.
A header of `REFERENCE` opens a table that states no act of the user: a
drawing, a value, an answer of the engine. Every other header opens an entry
table, an unknown one included, so a new header is held strictly. A reference
row whose first cell names a key, a press or a menu is refused: an act of the
user cannot hide there. Under `Event` the verb of an act is refused too, "a
channel is renamed", unless the cell names who does it: "a peer renames a
channel".

**The proof.** A row of an entry table is proved by one test of one `verified`
rule it cites. The gate walks the body of that test, and each helper it calls
in the test code of its crate. The walk must reach an event root: an input
handed to a view, an event dispatched in the page, or an action of WebDriver.
In the browser tier only WebDriver counts: a click by script also presses an
element that is hidden or covered. A call of `window.wasmBindings` after the last press breaks
the proof: the end of the test then follows from the call.
It never enters production code, where every handler reaches the view. A row
whose rules are all short of `verified` claims no proof, and passes.

**What fails closed.** A rule or a test that does not resolve, a test the
runner ignores, a name two tests share unless both reach a root, and a test of
another application: a Prose test proves no Trame row through a shared rule. A
row of the shared surface takes the test of any application.

**What it warns of.** A held row that one rule proves can cite another `verified`
rule that no test proves from an event. The gate names that rule and passes.

What this still cannot see: a shared row that one application proves and another
breaks, a test that sends one event and then builds the
command by hand, an event after the last assertion, and a key that is not the
one the row names.

Run: `just entry-proof`. `--report` prints the answer of every row instead.
"""

from __future__ import annotations

import argparse
import hashlib
import re
import subprocess
import sys
from collections import Counter, defaultdict
from collections.abc import Iterable, Iterator
from dataclasses import dataclass
from functools import cached_property
from pathlib import Path
from typing import NamedTuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
import corpus  # noqa: E402  -- the one reader of the Markdown
from contracts import CITED, SOURCE_ID, specs_at  # noqa: E402  -- one grammar of a citation
from schema_freeze import base_not_found, resolve  # noqa: E402  -- one definition of the base revision

ROOT = Path(__file__).resolve().parent.parent
BASE = "origin/main"

# The layer of each application, with the word its crate and its belt modules hold.
APPLICATIONS = {
    "2-Trame": "trame",
    "3-Toile": "toile",
    "4-Prose": "prose",
    "5-Murmure": "murmure",
}
# The applications whose every row is held, and not the changed rows alone.
CAUGHT_UP: tuple[str, ...] = ("2-Trame",)

# The documents of the foundations whose every row is held: the shared surface a
# user meets. The other documents state the relay, the workers and the renderer.
SHARED = frozenset({
    f"1-Foundations/ambre-spec-{name}.md"
    for name in ("call-media", "call-proofs", "find", "key-verification", "launcher",
                 "membership", "shell", "user-settings")
})

# The rows edited between the last landing and this gate, by the digest of their
# text. Each belongs to an application another change was writing that day. An
# edit moves the digest, so the row is then held. A digest that names no row
# fails, so the list only shrinks.
AWAITED = frozenset({
    "a00441a3c59a",  # ambre-spec-toile-clipboard: the browser cut event
    "766578357e1b",  # ambre-spec-toile-clipboard: the browser paste event
    "d3a2766dc9e2",  # ambre-spec-toile-clipboard: 1
    "04e1d02bc8bc",  # ambre-spec-toile-clipboard: 2
    "60f0d5341372",  # ambre-spec-toile-clipboard: 3
    "cebd3ea142fd",  # ambre-spec-toile-connectors: `Delete` with an arrow selected
    "ae7dfa38be2a",  # ambre-spec-toile-connectors: a z-order entry with an arrow selected
})

# The first header cell of a table that states no act of the user.
REFERENCE = frozenset({
    "`TrameEvent`", "Drawn", "Element", "Event", "Family", "Figure of the line",
    "Form", "Kind", "Option", "Preset", "Property", "Question", "Setting",
    "State", "The cell", "Value", "What",
})
# The words of a first cell that name an act of the user.
ACT = re.compile(
    r"`[^`]*\b(?:Ctrl|Cmd|Shift|Alt|Enter|Tab|Escape|Delete|Backspace|Home|End|F\d{1,2})\b[^`]*`"
    r"|\b(?:press|click|drag|tap|hover|wheel|typ(?:e|ing)|pinch|swipe|menu|button|palette)\w*\b"
    r"|\bdouble-click\w*",
    re.IGNORECASE,
)

# Under `Event`, the verb of an act, and who else than the user can do it.
EVENT = "Event"
VERB = re.compile(
    r"\b(?:chang(?:e[sd]?|ing)|sign(?:s|ed|ing)?[ -](?:in|out)|join(?:s|ed|ing)?"
    r"|lea(?:ves?|ving)|left|open(?:s|ed|ing)|clos(?:es|ing)|invit(?:e[sd]?|ing)"
    r"|(?:delet|remov|renam|resiz)(?:e[sd]?|ing)|(?:insert|reorder|edit|select)(?:s|ed|ing)?)\b",
    re.IGNORECASE,
)
ORIGIN = re.compile(
    r"\b(?:browser|engine|peer|participant|relay|sender|server|worker"
    r"|another (?:device|member|tab|user))s?\b",
    re.IGNORECASE,
)

SURFACE = re.compile(r"^\d+\.\s+SURFACE\b")

# A test the runner collects, and one it skips on every run. A gate on a Cargo
# feature a CI job turns on is no skip.
TEST_ATTRIBUTE = re.compile(r"#\[(?:\w+::)*(?:test|wasm_bindgen_test)\b")
WASM_TEST = re.compile(r"\bwasm_bindgen_test\b")
IGNORED = re.compile(r"#\[ignore\b")

FN = re.compile(r"\bfn\s+([a-z_]\w*)")
# The end of a signature: its body, or the `;` of a declaration. The `;` of an
# array type stands inside its brackets.
SIGNATURE_END = re.compile(r"\{|;(?![^\[\]{}]*\])")
# A call, with the dot of a method call: `lines.join(",")` calls no `fn join(page)`.
CALL = re.compile(r"((?:(?<!\.)\.|(?<![\w!.])|(?<=\.\.))[a-z_]\w*)\s*(?:::<[^()]*?>\s*)?\(")
RECEIVER = re.compile(r"\s*(?:<[^()]*>\s*)?\(\s*(?:&\s*)?(?:'\w+\s+)?(?:mut\s+)?self\b")

# The event roots. The native root is two tokens: a view is handed an input,
# and the input is one a host sends. A helper often holds only one of them.
# A finger reaches the view through a call of its own, which names it whole.
VIEW_CALL = "view call"
VIEW_INPUT = "view input"
VIEW_TOUCH = "view touch"
PAGE_EVENT = "page event"
DRIVER_EVENT = "driver event"
# What is no root: the page acts, and no user does.
BINDING_CALL = "binding call"
ROOTS = (
    (VIEW_CALL, re.compile(r"\.handle_input\(")),
    (VIEW_INPUT, re.compile(r"\b(?:InputEvent|ProseInput)::[A-Z]")),
    (VIEW_TOUCH, re.compile(r"\.touch_down\(")),
    (PAGE_EVENT, re.compile(r"\.dispatch_event\(|\.click\(\)")),
)
# An action of WebDriver, or a file of the disk Chrome drags over the page.
DRIVER = re.compile(r"\.perform\(|\"Input\.dispatchDragEvent\"")
BINDING = re.compile(r"\bwasmBindings\b")
BELT = "ambre_belt"

# Comments, literals and code of a Rust source: what a brace count skips.
SKIPPED = re.compile(
    r"//[^\n]*|/\*.*?\*/"
    r'|\bb?r(#*)".*?"\1'
    r'|b?"(?:\\.|[^"\\])*"'
    r"|'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F_]+\}|.)|[^'\\\n])'",
    re.DOTALL,
)
COMMENT = re.compile(r'//[^\n]*|/\*.*?\*/|(b?"(?:\\.|[^"\\])*")', re.DOTALL)


def blanked(source: str) -> str:
    """The source with each comment and literal blanked, every offset kept."""
    return SKIPPED.sub(lambda m: re.sub(r"[^\n]", " ", m[0]), source)


def in_order(source: str, code: str) -> tuple[str, ...]:
    """The presses, the calls of a binding and the calls of a function, in their order.

    `source` and `code` are one body with the same offsets, as written and blanked.
    """
    text = COMMENT.sub(lambda m: m[1] or " " * len(m[0]), source)
    found = [(m.start(), DRIVER_EVENT) for m in DRIVER.finditer(text)]
    found += [(m.start(), BINDING_CALL) for m in BINDING.finditer(text)]
    found += [(m.start(), m[1]) for m in CALL.finditer(code)]
    return tuple(step for _, step in sorted(found))


def uncommented(source: str) -> str:
    """The source with its comments dropped."""
    return COMMENT.sub(lambda m: m[1] or " ", source)


@dataclass(frozen=True, eq=False)
class Function:
    """One `fn` of the test code: where it stands, its attributes and what it reaches."""

    path: str
    name: str
    attributes: str
    calls: frozenset[str]
    roots: frozenset[str]
    # In the browser tier alone, what the body does in its order.
    steps: tuple[str, ...] = ()
    method: bool = False

    @cached_property
    def is_test(self) -> bool:
        return bool(TEST_ATTRIBUTE.search(self.attributes))

    def answers(self, call: str) -> bool:
        """Whether a call as written can reach this function."""
        return not self.is_test and (self.method or not call.startswith("."))


def in_reach(helper: str, caller: str) -> bool:
    """Whether the test code of one file can name a helper of another.

    Cargo builds each file at the top of `tests/` as a crate of its own.
    """
    parts = Path(helper).parts
    if parts[1] != "tests":
        return True
    return Path(caller).parts[1] == "tests" and len(parts) > 3


def functions_of(path: str, source: str, belt: bool) -> Iterator[Function]:
    """Each `fn` of one file that holds a body."""
    code = blanked(source)
    closed: dict[int, int] = {}
    stack: list[int] = []
    for brace in re.finditer(r"[{}]", code):
        if brace[0] == "{":
            stack.append(brace.start())
        elif stack:
            closed[stack.pop()] = brace.end()
    for found in FN.finditer(code):
        # A `;` before the body ends a declaration, the one of an array type apart.
        opened = SIGNATURE_END.search(code, found.end())
        if opened is None or opened[0] == ";" or opened.start() not in closed:
            continue
        opened, at = opened.start(), closed[opened.start()]
        # The attributes and doc lines run up to the end of the item before.
        head = max(code.rfind("}", 0, found.start()), code.rfind(";", 0, found.start())) + 1
        body = uncommented(source[opened:at])
        roots = {name for name, root in ROOTS if root.search(body)}
        if belt:
            # A click by script presses an element that is hidden or covered.
            roots = {DRIVER_EVENT} if DRIVER.search(body) else set()
        yield Function(
            path, found[1], uncommented(source[head:found.start()]),
            frozenset(CALL.findall(code[opened:at])), frozenset(roots),
            in_order(source[opened:at], code[opened:at]) if belt else (),
            bool(RECEIVER.match(code, found.end())),
        )


def is_test_code(relative: Path) -> bool:
    """Whether a file of `crates/` holds test code alone, by the module layout."""
    parts = relative.parts
    return (
        parts[0] == "ambre-belt"
        or "tests" in parts[1:-1]
        or relative.name.endswith("tests.rs")
        or relative.stem == "test_support"
    )


class TestCode:
    """The test code of the workspace, read one crate at a time."""

    __test__ = False

    def __init__(self, crates: Path):
        self.crates = crates
        self.read: dict[str, dict[str, list[Function]]] = {}
        self.reached: dict[str, dict[Function, frozenset[str]]] = {}
        self.ends: dict[Function, str | None] = {}

    def crate(self, name: str) -> dict[str, list[Function]]:
        """Each function of the test code of a crate, by name."""
        if name not in self.read:
            found: dict[str, list[Function]] = defaultdict(list)
            folder = self.crates / name.replace("_", "-")
            for path in sorted(folder.rglob("*.rs")):
                relative = path.relative_to(self.crates)
                if is_test_code(relative):
                    source = path.read_text(encoding="utf-8")
                    for function in functions_of(str(relative), source, name == BELT):
                        found[function.name].append(function)
            self.read[name] = dict(found)
        return self.read[name]

    def called(self, crate: str, caller: Function, call: str) -> list[Function]:
        """The helpers a call can mean: those of the file of the caller first."""
        found = [
            f for f in self.crate(crate).get(call.lstrip("."), ())
            if f is not caller and f.answers(call)
        ]
        return ([f for f in found if f.path == caller.path]
                or [f for f in found if in_reach(f.path, caller.path)])

    def reach(self, crate: str) -> dict[Function, frozenset[str]]:
        """Every root token each function of a crate reaches through test helpers.

        A call resolves in the file of the caller first, then in the crate. A
        name several helpers share gives the tokens all of them reach. The walk
        runs to a fixed point, so a helper that calls itself needs no order.
        """
        if crate in self.reached:
            return self.reached[crate]
        known = self.crate(crate)
        steps = {
            function: [
                near for call in function.calls if (near := self.called(crate, function, call))
            ]
            for function in (f for fs in known.values() for f in fs)
        }
        tokens = {function: function.roots for function in steps}
        moved = True
        while moved:
            moved = False
            for function, called in steps.items():
                grown = tokens[function].union(
                    *(frozenset.intersection(*(tokens[h] for h in near)) for near in called)
                )
                if grown != tokens[function]:
                    tokens[function], moved = grown, True
        self.reached[crate] = tokens
        return tokens

    def end(self, function: Function) -> str | None:
        """The last press or binding call of a belt function, its helpers walked.

        Of several helpers of one name, a binding call wins: the gate fails closed.
        """
        if function in self.ends:
            return self.ends[function]
        self.ends[function] = None  # A helper that calls itself adds nothing.
        for step in reversed(function.steps):
            if step in (DRIVER_EVENT, BINDING_CALL):
                self.ends[function] = step
                break
            ends = {self.end(helper) for helper in self.called(BELT, function, step)} - {None}
            if ends:
                self.ends[function] = BINDING_CALL if BINDING_CALL in ends else DRIVER_EVENT
                break
        return self.ends[function]

    def defect(self, cited: str) -> str | None:
        """Why the test at a full path does not start from an event, or `None`."""
        crate, *_, name = cited.split("::")
        tests = [f for f in self.crate(crate).get(name, ()) if f.is_test]
        if not tests:
            return "resolves to no test"
        if any(IGNORED.search(f.attributes) for f in tests):
            return "is ignored by the runner"
        if not all(starts_from_event(f, self.reach(crate)[f]) for f in tests):
            return "sends no event"
        if any(self.end(f) == BINDING_CALL for f in tests):
            return "calls `window.wasmBindings` after its last press"
        return None


def starts_from_event(test: Function, tokens: frozenset[str]) -> bool:
    """Whether a test reaches a root. A native test has no page to send an event to."""
    if PAGE_EVENT in tokens and WASM_TEST.search(test.attributes):
        return True
    return bool({VIEW_TOUCH, DRIVER_EVENT} & tokens) or {VIEW_CALL, VIEW_INPUT} <= tokens


class Row:
    """A surface row, with the rules it cites."""

    def __init__(self, where: str, layer: str, header: str, trigger: str, text: str):
        self.where, self.layer, self.header = where, layer, header
        self.trigger, self.text = trigger, text
        self.rules = tuple(dict.fromkeys(SOURCE_ID.findall(text)))
        # What the base is asked: a row moved to a table of another kind is new.
        self.key = (header, text)


def surface_rows(relative: str, text: str) -> Iterator[Row]:
    """The rows of each SURFACE section of one document under `specs/`."""
    layer = relative.split("/", 1)[0]
    if (layer not in APPLICATIONS and relative not in SHARED) or "SURFACE" not in text:
        return
    document = corpus.parse(text)
    spans = []
    for heading in document.headings:
        if heading.level == 2:
            spans.append((heading.no, bool(SURFACE.match(heading.title))))
    for table in document.tables:
        held = [surface for no, surface in spans if no < table.rows[0].no] if table.rows else []
        if not held or not held[-1]:
            continue
        header = table.header[0] if table.header else ""
        for row in table.rows:
            cells = corpus.cells_of(row.text)
            yield Row(f"{relative}:{row.no}", layer, header,
                      cells[0] if cells else "", row.text.strip())


class Rule(NamedTuple):
    status: str
    tests: tuple[str, ...]


def cited_tests(mechanism: str) -> tuple[str, ...]:
    """The full path of each test a `Mechanism` cell cites.

    `::name` continues the path before it. A path that names no crate resolves
    to nothing, and proves nothing.
    """
    out: list[str] = []
    module = ""
    for token in CITED.findall(mechanism):
        path = f"{module}{token}" if token.startswith("::") else token
        if path.startswith("ambre_") and path.rsplit("::", 1)[-1][:1].islower():
            module = path.rsplit("::", 1)[0]
            out.append(path)
    return tuple(out)


def rules_of(texts: Iterable[str]) -> dict[str, Rule]:
    """Each rule the corpus declares, with its status and its tests."""
    rules = {}
    for text in texts:
        for row in corpus.parse(text).contract_rows:
            rules[row.id] = Rule(row.status, cited_tests(row.cells.get("Mechanism", "")))
    return rules


def foreign(cited: str, layer: str) -> bool:
    """Whether a test belongs to another application than the one of the row."""
    if layer not in APPLICATIONS:
        return False
    words = {word for part in cited.split("::")[:-1] for word in part.split("_")}
    return bool(words & (set(APPLICATIONS.values()) - {APPLICATIONS[layer]}))


PROVED = "proved from the entry"
COMMAND_ONLY = "proved from the command only"
UNCITED = "cites no rule"
UNRESOLVED = "cites a rule no document declares"
NOT_CLAIMED = "claims no proof"
REFERS = "states no act of the user"
HIDDEN = "names an act of the user in a reference table"
PASSES = frozenset({PROVED, NOT_CLAIMED, REFERS})


def answer(row: Row, rules: dict[str, Rule], code: TestCode) -> tuple[str, str]:
    """What the gate reads of one row: its answer, and the reason of a refusal."""
    reference = row.header in REFERENCE
    if reference and (act := ACT.search(row.trigger)):
        return HIDDEN, f"{act[0]!r} under the header {row.header!r}"
    if row.header == EVENT and (verb := VERB.search(row.trigger)) and not ORIGIN.search(row.trigger):
        return HIDDEN, (f"{verb[0]!r} under the header {EVENT!r}. Name who does it, as in 'a peer"
                        " joins', or move the row under an entry header if the user does")
    if not row.rules:
        return UNCITED, "cite the rule that states the row"
    gone = [rule for rule in row.rules if rule not in rules]
    if gone:
        return UNRESOLVED, ", ".join(gone)
    if reference:
        return REFERS, ""
    verified = [rule for rule in row.rules if rules[rule].status == "verified"]
    if not verified:
        return NOT_CLAIMED, ""
    reasons = []
    for rule in verified:
        cited, defects = proof(rule, row.layer, rules, code)
        if cited:
            return PROVED, f"{rule}: {cited}"
        reasons += defects
    return COMMAND_ONLY, "; ".join(reasons)


def proof(
    rule: str, layer: str, rules: dict[str, Rule], code: TestCode
) -> tuple[str | None, list[str]]:
    """The first test that proves a rule from an event, or why each one does not."""
    if not rules[rule].tests:
        return None, [f"{rule} names no test"]
    defects = []
    for cited in rules[rule].tests:
        if foreign(cited, layer):
            defects.append(f"{rule}: `{cited}` proves another application")
        elif (defect := code.defect(cited)) is None:
            return cited, []
        else:
            defects.append(f"{rule}: `{cited}` {defect}")
    return None, defects


def unproved(row: Row, rules: dict[str, Rule], code: TestCode) -> list[str]:
    """The `verified` rules of a proved row that no test proves from an event."""
    if answer(row, rules, code)[0] != PROVED:
        return []
    return [
        rule for rule in row.rules
        if rules[rule].status == "verified" and proof(rule, row.layer, rules, code)[0] is None
    ]


def digest(row: Row) -> str:
    return hashlib.sha256(row.text.encode()).hexdigest()[:12]


def held_rows(rows: Iterable[Row], base: set[tuple[str, str]]) -> list[Row]:
    """The rows the gate holds: each row the base lacks, and each caught-up application."""
    return [
        row for row in rows
        if row.layer in CAUGHT_UP or row.layer not in APPLICATIONS
        or (row.key not in base and digest(row) not in AWAITED)
    ]


def base_rows() -> set[tuple[str, str]]:
    """The surface rows of the merge base with `BASE`.

    A push of the base itself is read against its parent, as `resolve` states.
    """
    revision = resolve(BASE)
    found = subprocess.run(
        ["git", "merge-base", "HEAD", revision], cwd=ROOT, capture_output=True, text=True
    )
    if found.returncode != 0:
        raise LookupError(BASE)
    return {
        row.key
        for relative, text in specs_at(ROOT, found.stdout.strip())
        for row in surface_rows(relative, text)
    }


def documents() -> dict[str, str]:
    """Each document of the corpus, the template apart: its rows are examples."""
    specs = ROOT / "specs"
    return {
        str(path.relative_to(specs)): path.read_text(encoding="utf-8")
        for path in corpus.markdown(specs)
        if path.name != "ambre-spec-template.md"
    }


def report(rows: list[Row], rules: dict[str, Rule], code: TestCode) -> int:
    """Print the answer of every row, then the count per application."""
    counts: dict[str, Counter] = defaultdict(Counter)
    for row in rows:
        read, reason = answer(row, rules, code)
        counts[row.layer][read] += 1
        print(f"{row.where}\t{read}\t{row.header}\t{row.trigger}\t{reason}")
    for layer, count in counts.items():
        print(f"{layer}: " + ", ".join(f"{n} {read}" for read, n in count.most_common()))
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="surface rows proved from a real event")
    parser.add_argument("--report", metavar="LAYER", nargs="?", const="",
                        help="print the answer of every row, of one layer when named")
    args = parser.parse_args()
    texts = documents()
    rows = [row for relative, text in texts.items() for row in surface_rows(relative, text)]
    rules = rules_of(texts.values())
    code = TestCode(ROOT / "crates")
    if args.report is not None:
        return report([r for r in rows if args.report in r.layer], rules, code)
    if not rows:
        print("entry-proof: no SURFACE row found, so the gate read nothing", file=sys.stderr)
        return 1
    try:
        held = held_rows(rows, base_rows())
    except LookupError as missing:
        print(f"entry-proof: {base_not_found(missing.args[0])}", file=sys.stderr)
        return 1
    gone = AWAITED - {digest(row) for row in rows}
    if gone:
        print(f"entry-proof: drop {sorted(gone)} from AWAITED, no row reads so", file=sys.stderr)
        return 1
    failed = 0
    for row in held:
        read, reason = answer(row, rules, code)
        if short := unproved(row, rules, code):
            print(f"warning: specs/{row.where}: {row.trigger} -- proved by another rule,"
                  f" no entry proves {', '.join(short)}")
        if read not in PASSES:
            failed += 1
            print(f"specs/{row.where}: {row.trigger} -- {read}: {reason}", file=sys.stderr)
    if failed:
        print(f"entry-proof: {failed} of {len(held)} rows held are not proved from a real event"
              " (`ambre-spec-testing.md section 2`)", file=sys.stderr)
        return 1
    print(f"entry-proof: {len(held)} of {len(rows)} surface rows held, each proved from its"
          " entry or claiming no proof")
    return 0


if __name__ == "__main__":
    sys.exit(main())
