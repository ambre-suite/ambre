#!/usr/bin/env python3
"""Print the module tree of one crate, each module with its purpose line.

A session that needs one function opens `lib.rs`, then a `mod.rs`, then
another, to find the file that holds it. Each of those reads costs the whole
index file. `ARCH-135` makes every `lib.rs` and `mod.rs` a table of contents,
with one `///` line on each `mod`, so the tree and its purposes can be printed
whole for less than the reads cost.

This prints one line per module: indented by depth, the name, the file relative
to the crate, then the purpose line. It reads each file through the parser of
`module_layout.py`, so the map and the layout gate never disagree on what a
declaration is. It follows `#[path = "..."]`, and leaves out the modules
behind `#[cfg(test)]` unless `--tests` is given.

It writes to standard output and never to a file: a map on disk is a second
copy of every purpose line, free to go stale.

Run: `just map <crate> [path]`, as in `just map prose logic::document`.
"""

from __future__ import annotations

import argparse
import re
import sys
from dataclasses import dataclass, field
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import module_layout  # noqa: E402  -- the one parser of a declaration file

ROOT = module_layout.ROOT

# The prefix every workspace crate carries, which a caller may leave out.
PREFIX = "ambre-"

# A leading attribute of a statement that `statements` joined to the `mod`
# it decorates, as in `#[cfg(test)] #[path = "x_tests.rs"] mod tests;`.
LEADING_ATTR = re.compile(r"^#\[[^\]]*\]\s*")
PATH_ATTR = re.compile(r'^#\[path\s*=\s*"([^"]+)"\]$')
# A `cfg` that compiles the module under test alone.
TEST_CFG = re.compile(r"^#\[cfg\((?:test|all\(\s*test\b.*)\)\]$")
MOD_NAME = re.compile(r"\bmod\s+(\w+)\s*;$")


@dataclass
class Module:
    """One module: its name, its file, its purpose line and its children."""

    name: str
    path: Path
    purpose: str
    children: list[Module] = field(default_factory=list)


def crates() -> dict[str, Path]:
    """Every crate of the workspace by the name `module_layout` gives it, with
    its folder."""
    found: dict[str, Path] = {}
    for path in module_layout.sources():
        if path.name in ("lib.rs", "main.rs") and path.parent.name == "src":
            found.setdefault(module_layout.crate_of(path), path.parent.parent)
    return found


def resolve_crate(name: str, known: dict[str, Path]) -> str | None:
    """The crate `name` names, with or without its `ambre-` prefix."""
    for candidate in (name, PREFIX + name):
        if candidate in known:
            return candidate
    return None


def crate_root(folder: Path) -> Path | None:
    """The root file of a crate: `src/lib.rs`, else `src/main.rs`."""
    for name in ("lib.rs", "main.rs"):
        if (folder / "src" / name).is_file():
            return folder / "src" / name
    return None


def child_dir(parent: Path) -> Path:
    """The folder a file's `mod` declarations resolve in, without `#[path]`."""
    if parent.name in ("lib.rs", "main.rs", "mod.rs"):
        return parent.parent
    return parent.parent / parent.stem


def child_file(parent: Path, name: str, path_attr: str | None) -> Path | None:
    """The file of module `name` declared in `parent`, if it exists.

    A `#[path]` on a declaration outside an inline block resolves against the
    folder of the declaring file, whatever that file is.
    """
    if path_attr is not None:
        target = parent.parent / path_attr
        return target if target.is_file() else None
    folder = child_dir(parent)
    for target in (folder / f"{name}.rs", folder / name / "mod.rs"):
        if target.is_file():
            return target
    return None


def declarations(path: Path) -> list[tuple[str, str | None, bool, str]]:
    """Each `mod` that `path` declares: its name, its `#[path]`, whether it is
    a test module, and its purpose line."""
    out = []
    attrs: list[str] = []
    for _, text, docs in module_layout.statements(path.read_text(encoding="utf-8")):
        if text.startswith("#!["):
            continue
        while (head := LEADING_ATTR.match(text)) and text.startswith("#["):
            attrs.append(head.group(0).strip())
            text = text[head.end():]
        if not text:
            continue
        found = MOD_NAME.search(text)
        if module_layout.MOD_DECL.match(text) and found:
            path_attr = next((m.group(1) for a in attrs if (m := PATH_ATTR.match(a))), None)
            test = any(TEST_CFG.match(a) for a in attrs)
            purpose = next((d[3:].strip() for d in docs if d.startswith("///")), "")
            out.append((found.group(1), path_attr, test, purpose))
        attrs = []
    return out


def tree(path: Path, name: str, purpose: str, tests: bool, seen: set[Path]) -> Module:
    """The module of file `path` and every module below it."""
    node = Module(name, path, purpose)
    seen.add(path)
    for child, path_attr, test, line in declarations(path):
        if test and not tests:
            continue
        target = child_file(path, child, path_attr)
        if target is None or target in seen:
            continue
        node.children.append(tree(target, child, line, tests, seen))
    return node


def subtree(node: Module, dotted: str) -> Module | None:
    """The module that `dotted`, as in `logic::document`, names below `node`."""
    for part in (p for p in dotted.split("::") if p):
        node = next((c for c in node.children if c.name == part), None)
        if node is None:
            return None
    return node


def lines(node: Module, folder: Path, depth: int = 0) -> list[str]:
    """One line per module of `node`, its own first, indented by depth."""
    rel = node.path.relative_to(folder)
    purpose = f"  {node.purpose}" if node.purpose else ""
    out = [f"{'  ' * depth}{node.name}  {rel}{purpose}"]
    for child in node.children:
        out += lines(child, folder, depth + 1)
    return out


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("crate", help="a crate, as `ambre-prose` or `prose`")
    parser.add_argument("path", nargs="?", default="", help="a module path, as `logic::document`")
    parser.add_argument("--tests", action="store_true", help="keep the test modules")
    args = parser.parse_args(argv)

    known = crates()
    name = resolve_crate(args.crate, known)
    if name is None:
        print(f"ERROR no crate named `{args.crate}`; the crates are:", file=sys.stderr)
        print("\n".join(sorted(known)), file=sys.stderr)
        return 1
    folder = known[name]
    root_file = crate_root(folder)
    if root_file is None:
        print(f"ERROR `{name}` has no src/lib.rs and no src/main.rs", file=sys.stderr)
        return 1

    root = tree(root_file, name, "", args.tests, set())
    node = subtree(root, args.path)
    if node is None:
        print(f"ERROR `{name}` has no module `{args.path}`", file=sys.stderr)
        return 1
    print("\n".join(lines(node, folder)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
