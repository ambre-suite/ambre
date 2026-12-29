#!/usr/bin/env python3
"""The catalogue of words, `crates/ambre-commands/locales/fr.po` (`SETTINGS-074`, `SETTINGS-076`).

English is written in the code and keys each word. The French lives in the
catalogue, which the build script of `ambre-commands` reads at compile time.

Two modes:

* With no flag, the gate fails on a word that still carries its French in the code (the
  two-language form `tr!("Close", "Fermer")`, `words!`, `trf!` or a
  `TitleWords { en, fr }` literal), and on an entry of the catalogue that no
  word reads, or that the catalogue holds twice. It fails too on a constant of the interface that holds words as
  plain text (`SETTINGS-084`). A word with no French fails the build, not
  this gate.
* `--migrate` moves the French of each two-language form into the catalogue
  and rewrites the form with its English alone. A branch written before the
  catalogue lands passes through it once after its merge.

Run: `just po-check`, or `python3 scripts/po_catalogue.py --migrate`.
"""

from __future__ import annotations

import argparse
import re
import sys
from collections.abc import Iterator
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CATALOGUE = ROOT / "crates/ambre-commands/locales/fr.po"
HEADER = (
    "# The French words of the Ambre interface (SETTINGS-074).\n"
    "# The English words are the key. scripts/po_catalogue.py checks this file.\n"
    'msgid ""\n'
    'msgstr ""\n'
    '"Content-Type: text/plain; charset=UTF-8\\n"\n'
    '"Language: fr\\n"\n'
    '"Plural-Forms: nplurals=2; plural=(n > 1);\\n"\n'
)
MACRO = re.compile(r"(?<![\w$])(tr|trf|trn|words)!\s*\(")
STRUCT = re.compile(r"TitleWords\s*\{\s*en\s*:\s*")
CONTEXT_SEPARATOR = "\x04"


# ----------------------------------------------------------------------------
# Rust literals


def read_literal(text: str, at: int) -> tuple[str, int] | None:
    """The cooked value of the Rust string literal at `at`, and the index past it."""
    raw = re.match(r'r(#*)"', text[at:])
    if raw:
        hashes = raw.group(1)
        start = at + len(raw.group(0))
        end = text.find('"' + hashes, start)
        if end < 0:
            return None
        return text[start:end], end + 1 + len(hashes)
    if at >= len(text) or text[at] != '"':
        return None
    out: list[str] = []
    i = at + 1
    while i < len(text):
        c = text[i]
        if c == '"':
            return "".join(out), i + 1
        if c != "\\":
            out.append(c)
            i += 1
            continue
        nxt = text[i + 1]
        if nxt == "\n":
            i += 2
            while i < len(text) and text[i] in " \t\n\r":
                i += 1
            continue
        if nxt == "u":
            close = text.index("}", i)
            out.append(chr(int(text[i + 3 : close], 16)))
            i = close + 1
            continue
        if nxt == "x":
            out.append(chr(int(text[i + 2 : i + 4], 16)))
            i += 4
            continue
        out.append({"n": "\n", "t": "\t", "r": "\r", "0": "\0", "\\": "\\", '"': '"', "'": "'"}[nxt])
        i += 2
    return None


def skip_blank(text: str, at: int) -> int:
    """The index past the whitespace and the comments at `at`."""
    while at < len(text):
        if text[at] in " \t\r\n":
            at += 1
        elif text.startswith("//", at):
            at = text.find("\n", at)
            at = len(text) if at < 0 else at
        elif text.startswith("/*", at):
            at = text.index("*/", at) + 2
        else:
            break
    return at


def matching_paren(text: str, at: int) -> int:
    """The index of the `)` that closes the `(` before `at`."""
    depth = 1
    i = at
    while i < len(text):
        lit = read_literal(text, i) if text[i] == '"' or text.startswith('r"', i) or text.startswith("r#", i) else None
        if lit and (text[i] == '"' or not (i and (text[i - 1].isalnum() or text[i - 1] == "_"))):
            i = lit[1]
            continue
        if text.startswith("//", i):
            i = text.find("\n", i)
            continue
        if text[i] == "'" and re.match(r"'(\\.|[^\\'])'|'\\u\{[0-9a-fA-F]+\}'", text[i:]):
            i += len(re.match(r"'(\\.|[^\\'])'|'\\u\{[0-9a-fA-F]+\}'", text[i:]).group(0))
            continue
        if text[i] in "([{":
            depth += 1
        elif text[i] in ")]}":
            depth -= 1
            if depth == 0:
                return i
        i += 1
    raise ValueError("unclosed macro call")


# ----------------------------------------------------------------------------
# The words of the code


@dataclass
class Form:
    """One word of the code: where it sits and what it holds."""

    path: Path
    line: int
    macro: str
    context: str | None
    english: str
    plural: str | None
    french: str | None
    span: tuple[int, int]  # the source text the migration rewrites
    tail: str  # the arguments after the literals, for `trf!`

    @property
    def key(self) -> str:
        return self.english if self.context is None else f"{self.context}{CONTEXT_SEPARATOR}{self.english}"


def forms_of(path: Path, text: str) -> list[Form]:
    """Every word of `text`: the macro calls and the `TitleWords` literals."""
    found: list[Form] = []
    for m in MACRO.finditer(text):
        if in_comment(text, m.start()):
            continue
        macro = m.group(1)
        inner = m.end()
        try:
            close = matching_paren(text, inner)
        except ValueError:
            continue
        at = skip_blank(text, inner)
        context = None
        ctx = re.match(r"ctxt\s*=\s*", text[at:])
        if ctx:
            lit = read_literal(text, at + len(ctx.group(0)))
            if lit is None:
                continue
            context = lit[0]
            at = skip_blank(text, lit[1])
            at = skip_blank(text, at + 1) if text[at] == "," else at
        first = read_literal(text, at)
        if first is None:
            continue
        english, after = first
        after_first = after
        second = None
        nxt = skip_blank(text, after)
        if nxt < close and text[nxt] == ",":
            second_at = skip_blank(text, nxt + 1)
            second = read_literal(text, second_at)
        line = text.count("\n", 0, m.start()) + 1
        if macro == "trn":
            plural = second[0] if second else None
            found.append(Form(path, line, macro, context, english, plural, None, (at, at), ""))
            continue
        if second is not None:
            french, end = second
            tail = text[end:close]
            found.append(Form(path, line, macro, context, english, None, french, (after_first, end), tail))
        else:
            found.append(Form(path, line, macro, context, english, None, None, (at, at), text[after_first:close]))
    for m in STRUCT.finditer(text):
        if in_comment(text, m.start()):
            continue
        en = read_literal(text, m.end())
        if en is None:
            continue
        rest = re.match(r"\s*,\s*fr\s*:\s*", text[en[1] :])
        if not rest:
            continue
        fr_at = en[1] + len(rest.group(0))
        fr = read_literal(text, fr_at)
        if fr is None:
            continue
        end = re.match(r"\s*,?\s*\}", text[fr[1] :])
        if not end:
            continue
        line = text.count("\n", 0, m.start()) + 1
        found.append(
            Form(path, line, "struct", None, en[0], None, fr[0], (m.start(), fr[1] + len(end.group(0))), "")
        )
    return found


def in_comment(text: str, at: int) -> bool:
    """Whether `at` sits after `//` on its line."""
    start = text.rfind("\n", 0, at) + 1
    return "//" in text[start:at] and '"' not in text[start : text.index("//", start)]


def sources() -> list[Path]:
    """Every Rust file of the crates, tests included."""
    return sorted(p for p in (ROOT / "crates").rglob("*.rs") if "/target/" not in str(p))


def is_test(path: Path) -> bool:
    """Whether `path` holds tests or the test page alone: its French is a
    fixture, never a word of the interface."""
    rel = path.relative_to(ROOT).parts
    return (
        "tests" in rel
        or "benches" in rel
        or path.stem.endswith("_tests")
        or path.stem in ("tests", "gallery", "fixtures", "testing")
    )


# ----------------------------------------------------------------------------
# The catalogue


@dataclass
class Entry:
    """One entry of the catalogue, as this script writes it."""

    context: str | None
    english: str
    plural: str | None
    french: list[str]
    references: list[str] = field(default_factory=list)
    fuzzy: bool = False

    @property
    def key(self) -> str:
        return self.english if self.context is None else f"{self.context}{CONTEXT_SEPARATOR}{self.english}"


def unquote(value: str) -> str:
    """The text of a quoted string of the gettext format."""
    inner = value.strip()[1:-1]
    return re.sub(r'\\(.)', lambda m: {"n": "\n", "t": "\t", '"': '"', "\\": "\\"}[m.group(1)], inner)


def read_catalogue(text: str) -> list[Entry]:
    """The entries of a catalogue, the header left out."""
    entries: list[Entry] = []
    for block in re.split(r"\n\s*\n", text):
        fields: dict[str, str] = {}
        refs: list[str] = []
        fuzzy = False
        current = None
        for line in block.splitlines():
            line = line.strip()
            if line.startswith("#:"):
                refs.extend(line[2:].split())
            elif line.startswith("#,"):
                fuzzy = "fuzzy" in line
            elif line.startswith("#") or not line:
                continue
            elif line.startswith('"'):
                if current:
                    fields[current] += unquote(line)
            else:
                keyword, _, rest = line.partition(" ")
                current = keyword
                fields[keyword] = unquote(rest)
        if "msgid" not in fields or (fields["msgid"] == "" and "msgctxt" not in fields):
            continue
        french = [fields["msgstr"]] if "msgstr" in fields else [fields.get("msgstr[0]", ""), fields.get("msgstr[1]", "")]
        entries.append(Entry(fields.get("msgctxt"), fields["msgid"], fields.get("msgid_plural"), french, refs, fuzzy))
    return entries


def quote(text: str) -> str:
    """`text` as one or more quoted strings of the gettext format."""
    escaped = text.replace("\\", "\\\\").replace('"', '\\"').replace("\t", "\\t")
    lines = escaped.split("\n")
    if len(lines) == 1:
        return f'"{lines[0]}"'
    parts = [p + "\\n" for p in lines[:-1]] + ([lines[-1]] if lines[-1] else [])
    return '""\n' + "\n".join(f'"{p}"' for p in parts)


def write_catalogue(entries: list[Entry]) -> str:
    """The text of a catalogue: the header, then each entry in key order."""
    out = [HEADER]
    for entry in sorted(entries, key=lambda e: (e.english.lower(), e.key)):
        block = []
        refs = sorted(set(entry.references))
        if refs:
            block.append("#: " + " ".join(refs))
        if entry.fuzzy:
            block.append("#, fuzzy")
        if entry.context is not None:
            block.append(f"msgctxt {quote(entry.context)}")
        block.append(f"msgid {quote(entry.english)}")
        if entry.plural is not None:
            block.append(f"msgid_plural {quote(entry.plural)}")
            block.extend(f"msgstr[{i}] {quote(f)}" for i, f in enumerate(entry.french))
        else:
            block.append(f"msgstr {quote(entry.french[0])}")
        out.append("\n".join(block) + "\n")
    return "\n".join(out)


# ----------------------------------------------------------------------------
# The migration


HOLE = re.compile(r"\{\{|\}\}|\{([^{}]*)\}")


def holes(text: str) -> list[str]:
    """The holes of a format string, `{{` and `}}` left out."""
    return [m.group(1) for m in HOLE.finditer(text) if m.group(1) is not None]


def trf_tail(form: Form) -> str | None:
    """The arguments of a migrated `trf!`, or None when a person must write them."""
    named = holes(form.english)
    if any(":" in h for h in named) or any(h.isdigit() for h in named):
        return None
    args = [a.strip() for a in split_args(form.tail.lstrip().lstrip(",")) if a.strip()]
    positional = [h for h in named if h == ""]
    implicit = sorted({h for h in named if h})
    if positional and implicit:
        return None
    if positional:
        if len(args) != len(positional):
            return None
        return "".join(f", {a}" for a in args)
    if args:
        if all(re.match(r"\w+\s*=", a) for a in args):
            return "".join(f", {a}" for a in args)
        return None
    return "".join(f", {h} = {h}" for h in implicit)


def split_args(text: str) -> list[str]:
    """`text` split on its top-level commas."""
    parts, depth, start, i = [], 0, 0, 0
    while i < len(text):
        c = text[i]
        if c == '"':
            lit = read_literal(text, i)
            i = lit[1] if lit else i + 1
            continue
        if c in "([{":
            depth += 1
        elif c in ")]}":
            depth -= 1
        elif c == "," and depth == 0:
            parts.append(text[start:i])
            start = i + 1
        i += 1
    parts.append(text[start:])
    return parts


def migrate() -> int:
    """Move each two-language form into the catalogue, and rewrite it."""
    entries = {e.key: e for e in read_catalogue(CATALOGUE.read_text(encoding="utf-8"))}
    per_file: dict[Path, list[Form]] = {}
    for path in sources():
        text = path.read_text(encoding="utf-8")
        found = [
            f for f in forms_of(path, text) if f.french is not None and not (f.macro == "struct" and is_test(path))
        ]
        if found:
            per_file[path] = found
    # Two French for one English take a context each: the stem of their file.
    french_of: dict[str, set[str]] = {}
    for path, found in per_file.items():
        for form in found:
            if not is_test(path):
                french_of.setdefault(form.key, set()).add(form.french)
    clashes = {k for k, v in french_of.items() if len(v) > 1 or (k in entries and entries[k].french != [next(iter(v))])}
    for key in sorted(clashes):
        print(f"clash: {key!r} -> {sorted(french_of[key])}")
    manual: list[str] = []
    # Production first: a fixture takes the French of the interface, once
    # the catalogue holds it, and keeps its own otherwise.
    for path, found in sorted(per_file.items(), key=lambda item: is_test(item[0])):
        text = path.read_text(encoding="utf-8")
        rel = str(path.relative_to(ROOT))
        for form in sorted(found, key=lambda f: f.span[0], reverse=True):
            context = form.context
            if is_test(path):
                # A fixture reads the French of the interface; it votes for none.
                if form.key not in entries:
                    continue
                start, end = form.span
                if form.macro == "trf":
                    tail = trf_tail(form)
                    if tail is None:
                        manual.append(f"{rel}:{form.line}: trf! {form.english!r} needs its values named by hand")
                        continue
                    close = matching_paren(text, end)
                    text = text[:start] + tail + text[close:]
                else:
                    text = text[:start] + text[end:]
                continue
            if form.key in clashes:
                context = path.stem.removesuffix("_tests")
            key = form.english if context is None else f"{context}{CONTEXT_SEPARATOR}{form.english}"
            existing = entries.get(key)
            if existing is not None and existing.french != [form.french]:
                manual.append(f"{rel}:{form.line}: {form.english!r} has two French in one file")
                continue
            start, end = form.span
            if form.macro == "trf":
                tail = trf_tail(form)
                if tail is None:
                    manual.append(f"{rel}:{form.line}: trf! {form.english!r} needs its values named by hand")
                    continue
                close = matching_paren(text, end)
                prefix = f"ctxt = {rust_literal(context)}, " if context is not None and form.context is None else ""
                lit_start = text.rfind('"', 0, start)
                lit_start = literal_start(text, start)
                text = text[:lit_start] + prefix + text[lit_start:start] + tail + text[close:]
            elif form.macro == "struct":
                path_prefix = struct_path(text, start)
                ctx = f"ctxt = {rust_literal(context)}, " if context is not None else ""
                text = text[: start - len(path_prefix)] + f"{macro_path(path_prefix)}words!({ctx}{rust_literal_like(text, start)})" + text[end:]
            else:
                prefix = f"ctxt = {rust_literal(context)}, " if context is not None and form.context is None else ""
                lit_start = literal_start(text, start)
                text = text[:lit_start] + prefix + text[lit_start:start] + text[end:]
            entry = entries.setdefault(key, Entry(context, form.english, None, [form.french]))
            entry.references.append(rel)
        path.write_text(text, encoding="utf-8")
    CATALOGUE.write_text(write_catalogue(list(entries.values())), encoding="utf-8")
    for line in manual:
        print(line)
    return 0


def literal_start(text: str, end: int) -> int:
    """The start of the literal that ends at `end`."""
    i = end - 1
    while i >= 0:
        if text[i] == '"' and (i == 0 or text[i - 1] in "(, \n\t=r#"):
            lit = read_literal(text, i)
            if lit and lit[1] == end:
                return i
            if i > 0 and text[i - 1] in "r#":
                j = i - 1
                while j >= 0 and text[j] == "#":
                    j -= 1
                lit = read_literal(text, j)
                if lit and lit[1] == end:
                    return j
        i -= 1
    raise ValueError("no literal")


def struct_path(text: str, start: int) -> str:
    """The path before a `TitleWords` literal, as `ambre_commands::`."""
    m = re.search(r"((?:\w+::)*)$", text[:start])
    return m.group(1) if m else ""


def macro_path(prefix: str) -> str:
    """The path of the `words!` macro beside a `TitleWords` named by `prefix`."""
    return prefix if prefix else "ambre_commands::"


def rust_literal_like(text: str, start: int) -> str:
    """The English literal of a `TitleWords` literal, as written."""
    m = STRUCT.match(text, start)
    lit = read_literal(text, m.end())
    return text[m.end() : lit[1]]


def rust_literal(value: str) -> str:
    """`value` as a Rust string literal in printable ASCII."""
    out = []
    for c in value:
        if c in '"\\':
            out.append("\\" + c)
        elif c == "\n":
            out.append("\\n")
        elif 32 <= ord(c) < 127:
            out.append(c)
        else:
            out.append("\\u{%x}" % ord(c))
    return '"' + "".join(out) + '"'


# ----------------------------------------------------------------------------
# The gate


# A constant of plain text: its name, and what it holds.
LABELS = re.compile(
    r"\b(?:const|static)\s+(\w+)\s*:((?:[^=;\[]|\[[^\]]*\])*)=(.*?);[ \t]*\n",
    re.S,
)
PLAIN = re.compile(r"&\s*(?:'static\s+)?str\b")
# A capitalised word, or two words and more. A class, a key and a path are neither.
WORDS = re.compile(r"[A-Z][a-z]+|[A-Za-z][a-z',]*(?: [A-Za-z][a-z',]*)+[.:]?")
# The names no language translates.
NAMES = {"Ambre", "Noto Sans"}
# The crates and the folders whose text a user reads. The engines write data.
VIEWS = re.compile(r"crates/(?:ambre-(?:chrome|commands)/src/|ambre-app/src/shell/|[^/]+/src/(?:chrome|ui)/)")


def bare_labels(rel: str, text: str) -> Iterator[str]:
    """Each constant of the interface that holds words the catalogue does not see."""
    if not VIEWS.match(rel):
        return
    for m in LABELS.finditer(text):
        if not PLAIN.search(m[2]):
            continue
        words = [w for w in re.findall(r'"((?:[^"\\]|\\.)*)"', m[3]) if WORDS.fullmatch(w) and w not in NAMES]
        if words:
            line = text.count("\n", 0, m.start()) + 1
            yield f"{rel}:{line}: the constant {m[1]} holds {words[0]!r}: write `words!` and `TitleWords`"


def check() -> list[str]:
    """Every defect the gate holds, one line each."""
    defects: list[str] = []
    read: set[str] = set()
    for path in sources():
        text = path.read_text(encoding="utf-8")
        rel = path.relative_to(ROOT)
        if is_test(path):
            # A fixture may name words of its own, in both languages.
            continue
        defects.extend(bare_labels(rel.as_posix(), text))
        for form in forms_of(path, text):
            read.add(form.key)
            if form.french is not None:
                defects.append(f"{rel}:{form.line}: {form.english!r} carries its French in the code")
    held: set[str] = set()
    for entry in read_catalogue(CATALOGUE.read_text(encoding="utf-8")):
        if entry.key in held:
            defects.append(f"fr.po: {entry.english!r} stands twice")
        held.add(entry.key)
        if entry.key not in read:
            defects.append(f"fr.po: {entry.english!r} is read by no word")
        if entry.fuzzy or not all(entry.french):
            defects.append(f"fr.po: {entry.english!r} has no reviewed French")
    return defects


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--migrate", action="store_true", help="move the French of the code into the catalogue")
    args = parser.parse_args(argv)
    if args.migrate:
        return migrate()
    defects = check()
    for defect in defects:
        print(defect)
    return 1 if defects else 0


if __name__ == "__main__":
    sys.exit(main())
