#!/usr/bin/env python3
"""The module layout of every crate, read as text (`ARCH-135`).

A reader, a person or a model, descends the module tree from `lib.rs` and
opens only the file it needs. So each `lib.rs` and `mod.rs` is a table of
contents and nothing else, and no production file grows past what one read
takes in. Five rules:

* a `lib.rs` or a `mod.rs` declares and holds nothing: a `mod`, a `use`, an
  `extern crate`, an attribute and a comment, and no other item;
* a `use` there names what it brings in: no glob, outside a `#[cfg(test)]`
  item, but a private `use super::*` and a glob of a `prelude` module;
* each `mod` it declares carries one `///` line, its purpose;
* a production file holds at most `BUDGET` lines outside its test modules,
  unless a line `// layout-exception: <reason>` in it states why the unit
  stays whole;
* a module with children is a `foo/mod.rs`, never a `foo.rs` beside a `foo/`
  folder, so a module has one shape and its index sits inside its folder.

A crate listed in `HELD` fails the run on a breach. Every other crate is
reported and passes, until its conversion lands and the change adds it."""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# The lines a production file may hold outside its test modules.
BUDGET = 800

# The crates whose breaches fail the run: every crate of the workspace, each
# named as `crate_of` reads it. So the driver of the primitive gate, under
# `crates/ambre-primitives/driver/src`, reads as `driver`.
HELD: set[str] = {
    "ambre-app",
    "ambre-belt",
    "ambre-bus",
    "ambre-call",
    "ambre-canvas",
    "ambre-chart",
    "ambre-chart-codec",
    "ambre-chart-panel",
    "ambre-chrome",
    "ambre-client-core",
    "ambre-commands",
    "ambre-convert",
    "ambre-core",
    "ambre-crdt",
    "ambre-crypto",
    "ambre-docx",
    "ambre-draw",
    "ambre-logic",
    "ambre-metrics",
    "ambre-murmure",
    "ambre-odt",
    "ambre-opc",
    "ambre-pdf",
    "ambre-pptx",
    "ambre-primitives",
    "ambre-prose",
    "ambre-prose-form",
    "ambre-protocol",
    "ambre-server",
    "ambre-sfu",
    "ambre-sync",
    "ambre-toile",
    "ambre-trame",
    "ambre-xlsx",
    "driver",
}

EXCEPTION = re.compile(r"^\s*//\s*layout-exception:\s*\S")
TEST_ATTR = re.compile(r"^\s*#\[cfg\(test\)\]\s*$")
MOD_DECL = re.compile(r"^(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*;$")
USE_DECL = re.compile(r"^(?:pub(?:\([^)]*\))?\s+)?use\s")
EXTERN = re.compile(r"^extern\s+crate\s")
# A glob anywhere in a use tree: `a::*`, or `*` inside a brace group.
GLOB = re.compile(r"(?:::|\{|,)\s*\*")
# The two globs a declaration file keeps: the private pool of the parent, and
# a crate's prelude, a list its authors curate for a glob.
POOL = re.compile(r"^use\s+(?:super::)+\*\s*;$")
PRELUDE = re.compile(r"^(?:pub(?:\([^)]*\))?\s+)?use\s+[\w:]*\bprelude::\*\s*;$")
TEST_FILE = re.compile(r"(?:^|_)tests?\.rs$")

# The macros a crate calls once at its root, which declare and hold no code
# of the crate's own.
ROOT_MACROS = re.compile(r"^wasm_bindgen_test::wasm_bindgen_test_configure!")


def crate_of(path: Path) -> str:
    """The crate a source file belongs to: the folder that holds its `src`."""
    parts = path.relative_to(ROOT).parts
    if "src" in parts:
        return parts[parts.index("src") - 1]
    return parts[0]


def sources() -> list[Path]:
    """Every `.rs` file under a `src` folder of `crates`, outside `target`."""
    found = []
    for path in sorted((ROOT / "crates").rglob("*.rs")):
        rel = path.relative_to(ROOT).parts
        if "target" in rel or "src" not in rel:
            continue
        found.append(path)
    return found


def strip_comment(line: str) -> str:
    """The line without a trailing `//` comment. A `//` inside a string is
    rare in a declaration, and a declaration file holds no string."""
    at = line.find("//")
    return line if at < 0 else line[:at]


def statements(text: str) -> list[tuple[int, str, list[str]]]:
    """The top-level statements of a declaration file: the line each starts on,
    its text joined, and the comment lines right above it."""
    out: list[tuple[int, str, list[str]]] = []
    docs: list[str] = []
    current: list[str] = []
    start = 0
    depth = 0
    block_comment = False
    for number, raw in enumerate(text.splitlines(), start=1):
        line = raw.strip()
        if block_comment:
            block_comment = "*/" not in line
            continue
        if not current:
            if not line:
                docs = []
                continue
            if line.startswith("/*"):
                block_comment = "*/" not in line
                continue
            if line.startswith("//"):
                docs.append(line)
                continue
            start = number
        code = strip_comment(line).strip()
        current.append(code)
        depth += code.count("[") + code.count("{") + code.count("(")
        depth -= code.count("]") + code.count("}") + code.count(")")
        joined = " ".join(current).strip()
        done = depth <= 0 and (
            joined.endswith(";") or joined.endswith("]") or joined.endswith("}")
        )
        if done:
            out.append((start, joined, docs))
            if not (joined.startswith("#[") or joined.startswith("#![")):
                docs = []
            current = []
            depth = 0
    if current:
        out.append((start, " ".join(current), docs))
    return out


def declaration_breaches(path: Path) -> list[str]:
    """Each item a `lib.rs` or `mod.rs` holds, and each `mod` with no purpose."""
    rel = path.relative_to(ROOT)
    found = []
    attrs: list[str] = []
    for number, text, docs in statements(path.read_text()):
        if text.startswith("#!["):
            continue
        if text.startswith("#["):
            attrs.append(text)
            continue
        gated = any(TEST_ATTR.match(attr) for attr in attrs)
        attrs = []
        if MOD_DECL.match(text):
            purpose = [d for d in docs if d.startswith("///")]
            if len(purpose) != 1:
                found.append(
                    f"{rel}:{number}: `{text}` takes one `///` line, its purpose, "
                    f"and has {len(purpose)}"
                )
            continue
        if USE_DECL.match(text):
            if GLOB.search(text) and not (gated or POOL.match(text) or PRELUDE.match(text)):
                found.append(
                    f"{rel}:{number}: `{text}` hides the names it brings in; list them"
                )
            continue
        if EXTERN.match(text) or ROOT_MACROS.match(text):
            continue
        head = text if len(text) <= 60 else text[:57] + "..."
        found.append(f"{rel}:{number}: a declaration file holds `{head}`; move it to a module")
    return found


def hybrid_breach(path: Path) -> str | None:
    """The breach of a `foo.rs` that sits beside a `foo/` folder of modules."""
    if path.name in ("lib.rs", "main.rs", "mod.rs"):
        return None
    folder = path.with_suffix("")
    if not folder.is_dir() or not any(folder.glob("*.rs")):
        return None
    rel = path.relative_to(ROOT)
    return f"{rel}: sits beside the folder {folder.name}/; move it to {folder.name}/mod.rs"


def production_lines(text: str) -> int:
    """The lines of `text` outside its `#[cfg(test)]` modules."""
    lines = text.splitlines()
    skipped = 0
    at = 0
    while at < len(lines):
        if TEST_ATTR.match(lines[at]):
            start = at
            depth = 0
            opened = False
            at += 1
            while at < len(lines):
                code = strip_comment(lines[at])
                depth += code.count("{") - code.count("}")
                opened = opened or "{" in code
                if code.strip().endswith(";") and not opened:
                    break
                if opened and depth <= 0:
                    break
                at += 1
            skipped += at - start + 1
        at += 1
    return len(lines) - skipped


def budget_breach(path: Path) -> str | None:
    """The breach of the line budget, if the file is production and over it."""
    rel = path.relative_to(ROOT)
    if TEST_FILE.search(path.name) or "tests" in rel.parts or "benches" in rel.parts:
        return None
    text = path.read_text()
    if any(EXCEPTION.match(line) for line in text.splitlines()):
        return None
    count = production_lines(text)
    if count <= BUDGET:
        return None
    return f"{rel}: {count} production lines, over the budget of {BUDGET}"


def breaches() -> dict[str, list[str]]:
    """Every breach of the tree, by crate."""
    found: dict[str, list[str]] = {}
    for path in sources():
        crate = crate_of(path)
        if path.name in ("lib.rs", "mod.rs"):
            found.setdefault(crate, []).extend(declaration_breaches(path))
        for breach in (budget_breach(path), hybrid_breach(path)):
            if breach:
                found.setdefault(crate, []).append(breach)
    return {crate: items for crate, items in found.items() if items}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--crate", action="append", help="report these crates alone")
    args = parser.parse_args()
    failed = False
    for crate, items in sorted(breaches().items()):
        if args.crate and crate not in args.crate:
            continue
        held = crate in HELD
        failed = failed or held
        word = "refused" if held else "reported"
        for item in items:
            print(f"module-layout: {word}: {item}")
    if not args.crate:
        print(f"module-layout: {len(HELD)} crates held")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
