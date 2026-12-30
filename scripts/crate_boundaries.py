#!/usr/bin/env python3
"""The boundaries that neither rustc nor cargo reads, held by a scan of the text.

Each is true of the tree today, and each was held by nothing: the rule read
as a fact about the current source rather than as a check the next commit has
to pass. Read them as one question -- what is reachable from where.

The crate boundaries that a manifest or a resolved name settles moved to
`just primitives`. The judge reads the manifests from `cargo metadata`, and
its rustc driver reads each path once it resolves, so an alias, a re-export
and the code a macro writes name what they reach (`ambre-spec-testing.md`
section 2). The driver also reads the types and the bodies a rule needs: a
generator's reads, a request id, a passphrase field, a payload in a relay log,
the switchboard's reach, the launcher's wiring, and the code rules of the UI
thread, the renderer, the kinetic model, a Trame line order, the bus, the JSON
wire, a fixture benchmark, and the chrome rules: a crypto crate a manifest
declares, an invitation, a named create, a window read, a media read, a
modal, a drag control, a two-state attribute, a menu's keyboard and an
unsandboxed frame. What stays here is a stylesheet, a page, a
shader, and a string a check reads as text.

**Two instances, one client per tab** (`ARCH-001`, `ARCH-011`, `SYNC-056`). The
page loads three artefacts: the launcher, the Sync worker and the call worker,
and names no worker two tabs would share. The manifests, the spawn and the
sandbox of a frame are `just primitives`.

**One composed name** (`CHROME-080`). The placeholder of an unnamed document
is spelled in `composed.rs` alone, whose type converts to no `String`. So no
Rust line outside that file spells it above its tests.

**A form decides on the host** (`CHROME-693`). A `*_form_state.rs` holds the
`State`, the `Msg` and the `update` of one form. It names no toolkit and no
browser type, and no declaration above it asks for the browser, so its tests
run on the host. An `enum Msg` sits in such a file alone.

**A button names its type** (`CHROME-745`). The browser takes a `<button>` with
no `type` for the submit button of the form around it, and an Enter in a
field presses the first one."""

from __future__ import annotations

import argparse
import functools
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# The crates, and the one file that reads the display density.
CRATES = "crates"
DENSITY = "crates/ambre-canvas/src/density.rs"


TESTS_START = re.compile(r"^\s*#\[cfg\(test\)\]")
INLINE_MODULE = re.compile(r"^\s*(?:pub(?:\([a-z]+\))?\s+)?mod\s+\w+\s*\{")


# The code that runs on the UI thread: the page's own crates, and the view,
# render and chrome modules of each application.
UI_THREAD = (
    "crates/ambre-app/src",
    "crates/ambre-chrome/src",
    "crates/ambre-canvas/src",
    "crates/ambre-trame/src/ui",
    "crates/ambre-trame/src/render",
    "crates/ambre-trame/src/chrome",
    "crates/ambre-toile/src/ui",
    "crates/ambre-toile/src/chrome",
    "crates/ambre-prose/src/ui",
    "crates/ambre-prose/src/chrome",
)
# A two-state ARIA attribute written so that its false state vanishes, a
# panel claiming to be a modal, a rendered menu, and what drives one from the
# keyboard (`ambre-spec-accessibility.md`).
PANEL_MODAL = re.compile(r'role\s*=\s*"(?:alert)?dialog"|\baria-modal\b')
# The one file whose dialog may claim a modal role (`CHROME-028`).
MODAL_OWNER = "crates/ambre-chrome/src/dialog.rs"
# The content's keyboard pipe, the order it must sit in, and what would take
# it out of the order or out of the accessibility tree.
PIPE = "crates/ambre-canvas/src/text_input.rs"
PIPE_ORDER = '("tabindex", "0")'
PIPE_HIDDEN = re.compile(r"\baria-hidden\b|\binert\b|\"tabindex\",\s*\"-")
# What leaves the subset both graphics back ends share in a shader. The Rust
# side is `just primitives` (`UI-THREAD-005`).
COMPUTE = re.compile(r"var<storage|@compute|\btexture_storage_\w+")

# The shell stylesheet, the three width queries it may hold, and what hiding
# looks like inside one.
STYLESHEET = "crates/ambre-app/styles.css"
WIDTH_QUERIES = ("(max-width: 599px)", "(min-width: 600px)", "(min-width: 1025px)")
WIDTH_MEDIA = re.compile(r"@media[^{]*\((?:min|max)-width:[^)]*\)[^{]*\{")
HIDING = re.compile(r"\bdisplay:\s*none\b|\bvisibility:\s*hidden\b")
# A width threshold spelled anywhere else: a width query, or a media read in
# a page or a script. The media read of Rust is `just primitives` (`CHROME-056`).
THRESHOLD = re.compile(r"\((?:min|max)-width:\s*\d+(?:px|em|rem)\s*\)|\bmatchMedia\b")
# A media read that asks for the user's motion setting, which no width rides.
MOTION_QUERY = re.compile(r"\(prefers-reduced-motion:\s*reduce\)")

# The page, its three artefacts, and what would serve two tabs or merge them.
PAGE = "crates/ambre-app/index.html"
RUST_LINK = re.compile(r'<link\s+data-trunk\s+rel="rust"[^>]*>', re.DOTALL)
WORKER_LINK = re.compile(r'href="\.\./ambre-sync/Cargo\.toml"[^>]*data-type="worker"')
# The call worker: a third instance the page spawns for a call alone (`ARCH-001`).
CALL_WORKER_LINK = re.compile(r'href="\.\./ambre-call/Cargo\.toml"[^>]*data-type="worker"')
SHARED_WORKER = re.compile(r"\bSharedWorker\b|\bServiceWorker\w*|\bserviceWorker\b|\bservice_worker\b")

# The one service worker: a script the page copies beside itself, which a push
# wakes to raise one notification (`ARCH-145`, `ARCH-146`). It holds no key,
# reads no data, loads no wasm and answers no request of the page.
SERVICE_WORKER = "crates/ambre-app/sw.js"
WORKER_COPY = re.compile(r'<link\s+data-trunk\s+rel="copy-file"\s+href="sw\.js"\s*/?>')
# What the worker may not do: answer a fetch, load a script or a module, run
# wasm, open a store, reach a key, talk with a page, or read a pushed payload.
WORKER_BANS = re.compile(
    r'["\']fetch["\']|\bfetch\s*\(|\bimportScripts\b|\bimport\b|\bWebAssembly\b|\.wasm\b'
    r"|\bindexedDB\b|\bcaches\b|\bcrypto\b|\blocalStorage\b|\bpostMessage\b|\bonmessage\b"
    r"|[\"']message[\"']|\.data\b|\beval\b|\bFunction\s*\(|\bXMLHttpRequest\b|\bWebSocket\b"
)
# A script that would register or act as a second service worker.
SECOND_WORKER = re.compile(r"\bserviceWorker\b|addEventListener\(\s*[\"']push[\"']")
# Every push raises a visible notification (`PUSH-028`): the worker shows one
# on each push, and the page subscribes under the browser's visible-only rule.
WORKER_SHOWS = (re.compile(r"addEventListener\(\s*[\"']push[\"']"), re.compile(r"\.showNotification\("))
PUSH_PAGE = "crates/ambre-app/src/push.rs"
VISIBLE_ONLY = re.compile(r"\.set_user_visible_only\(\s*true\s*\)")
# The worker stays a shim a reviewer reads at a glance.
WORKER_LINES = 60

# The one file that composes a document's name for display, and the placeholder
# a composition outside it would spell again.
COMPOSED_NAME = "crates/ambre-chrome/src/composed.rs"
PLACEHOLDER = re.compile(r'"Untitled(?:"| - )')

# The file of a form's decisions, the three items it declares, and what it may
# not name: the toolkit, its reactive types and the browser bindings. A glob of
# `super` brings such a type in under its bare name, so the types are listed.
FORM_FILE = re.compile(r"_form_state\.rs$")
FORM_MESSAGE = re.compile(r"\benum\s+Msg\b")
FORM_ITEMS = {
    "struct State": re.compile(r"\bstruct\s+State\b"),
    "enum Msg": FORM_MESSAGE,
    "fn update": re.compile(r"\bfn\s+update\s*\(\s*&mut\s+self\b"),
}
FORM_BANS = re.compile(
    r"\b(?:leptos\w*|reactive_graph|reactive_stores|tachys|web_sys|js_sys|wasm_bindgen\w*|ambre_chrome"
    r"|(?:Rw|Arc|ArcRw|Read|Write)?Signal|(?:Arc)?Memo|(?:Render)?Effect|StoredValue|Callback|NodeRef)\b"
)
WASM_CFG = re.compile(r'#\[cfg\(target_arch\s*=\s*"wasm32"\)\]')



def read(rel: str) -> str:
    """The file's text, or an empty string when it is gone."""
    path = ROOT / rel
    return path.read_text() if path.exists() else ""


def code(line: str) -> str:
    """The line without its comment, so a rule a comment cites is not a breach."""
    return line.split("//", 1)[0]


def rust_files() -> list[Path]:
    """Every Rust file of the crates, build output left out."""
    return [p for p in sorted((ROOT / CRATES).rglob("*.rs")) if "/target/" not in p.as_posix()]


def sources(prefixes: tuple[str, ...]) -> list[Path]:
    """Every Rust file under each prefix, a prefix naming a file or a directory."""
    found: list[Path] = []
    for prefix in prefixes:
        path = ROOT / prefix
        if path.is_file():
            found.append(path)
        elif path.is_dir():
            found.extend(sorted(path.rglob("*.rs")))
    return found


# A module declaration under its attributes, the file its `#[path]` names
# captured: `#[cfg(test)] #[path = "x_tests.rs"] mod tests;`.
PATH_DECL = re.compile(r"((?:#\[[^\]]*\]\s*)+)(?:pub(?:\([a-z]+\))?\s+)?mod\s+\w+\s*;")
PATH_ATTR = re.compile(r'#\[path\s*=\s*"([^"]+)"\]')
TEST_CFG = re.compile(r"#\[cfg\((?:test|all\(test\b[^\]]*)\)\]")


@functools.lru_cache(maxsize=None)
def path_declarations(stamp: tuple[tuple[Path, int], ...]) -> dict[str, tuple[Path, str]]:
    """Each file a `#[path]` declaration of a directory names: the file that
    declares it, and the attributes above the declaration. The
    stamp lists the `.rs` files of the directory with their mtime, so an edit
    reads the directory again."""
    declared: dict[str, tuple[Path, str]] = {}
    for sibling, _ in stamp:
        for found in PATH_DECL.finditer(sibling.read_text()):
            attrs = found.group(1)
            named = PATH_ATTR.search(attrs)
            if named:
                declared.setdefault(named.group(1), (sibling, attrs))
    return declared


def path_declaring(path: Path) -> tuple[Path, str] | None:
    """The sibling file whose `#[path]` declaration names this file, and
    the attributes above that declaration. A `#[path]` in a file
    outside an inline module is read from the directory of that file."""
    stamp = tuple((f, f.stat().st_mtime_ns) for f in sorted(path.parent.glob("*.rs")))
    found = path_declarations(stamp).get(path.name)
    return found if found is not None and found[0] != path else None


def declared_for_tests(path: Path) -> bool:
    """Whether the module this file holds, or a module above it, is declared
    under `#[cfg(test)]` or `#[cfg(all(test, ...))]`. Such a file is test code
    from its first line. A declaration through `#[path]` counts, so a sibling
    `x_tests.rs` of `x.rs` is test code."""
    return declared_under(path, TEST_CFG)


def declared_under(path: Path, cfg: re.Pattern[str]) -> bool:
    """Whether an attribute that `cfg` matches sits above the declaration of
    the module this file holds, or of a module above it."""
    while True:
        if path.name in ("lib.rs", "main.rs"):
            return False
        by_path = path_declaring(path)
        if by_path is not None:
            declaring, attrs = by_path
            if cfg.search(attrs):
                return True
            path = declaring
            continue
        if path.name == "mod.rs":
            name, parent = path.parent.name, path.parent.parent
            outer = [parent / "mod.rs", parent.with_suffix(".rs"), parent / "lib.rs"]
        else:
            name, parent = path.stem, path.parent
            outer = [parent / "mod.rs", parent.with_suffix(".rs"), parent / "lib.rs"]
        declaring = next((f for f in outer if f.is_file()), None)
        if declaring is None:
            return False
        decl = re.compile(
            cfg.pattern + r"\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([a-z]+\))?\s+)?mod\s+"
            + re.escape(name)
            + r"\s*;"
        )
        if decl.search(declaring.read_text()):
            return True
        path = declaring


def opens_test_module(lines: list[str], index: int) -> bool:
    """Whether line `index` is a `#[cfg(test)]` on an inline module. The same
    attribute on a statement, a function or a module declared elsewhere opens
    nothing, and the code after it is still the file's own."""
    if not TESTS_START.match(lines[index]):
        return False
    for line in lines[index + 1 :]:
        stripped = line.strip()
        if not stripped or stripped.startswith(("#[", "//")):
            continue
        return bool(INLINE_MODULE.match(line))
    return False


def above_tests(path: Path) -> list[tuple[int, str]]:
    """Each numbered line of the file above its test module, comments removed.
    A file whose module is declared for the tests has no such line."""
    if declared_for_tests(path):
        return []
    text = path.read_text().splitlines()
    lines: list[tuple[int, str]] = []
    for index, line in enumerate(text):
        if opens_test_module(text, index):
            break
        lines.append((index + 1, code(line)))
    return lines


def check_gpu_subset(errors: list[str]) -> int:
    """`UI-THREAD-005`: no compute stage and no storage binding in a shader.

    A shader is text no compile reads. The Rust side of the subset is `just
    primitives`, whose driver reads each wgpu name once it resolves.
    """
    files = sorted(p for p in (ROOT / CRATES).rglob("*.wgsl") if "/target/" not in p.as_posix())
    for path in files:
        rel = path.relative_to(ROOT).as_posix()
        for number, line in enumerate(path.read_text().splitlines(), 1):
            found = COMPUTE.search(code(line))
            if found:
                errors.append(f"{rel}:{number}: outside the shared graphics subset: `{found.group(0)}`")
    if not files:
        errors.append(f"{CRATES}: no shader read, so the graphics subset holds nothing")
    return len(files)


def check_widths(errors: list[str]) -> int:
    """`CHROME-030`, `-031`, `-056`: the widths live in one sheet.

    The sheet queries three widths and hides nothing inside one. No other file
    spells a width query. A content view that reads the window (`CHROME-034`)
    is `just primitives`.
    """
    sheet = read(STYLESHEET)
    if not sheet:
        errors.append(f"{STYLESHEET}: gone from the tree, so the widths read nothing")
        return 0
    depth, inside = 0, False
    for number, line in enumerate(sheet.splitlines(), 1):
        found = WIDTH_MEDIA.search(line)
        if found and depth == 0:
            query = re.search(r"\((?:min|max)-width:[^)]*\)", found.group(0))
            if query and query.group(0) not in WIDTH_QUERIES:
                errors.append(f"{STYLESHEET}:{number}: a width the chrome does not declare: `{query.group(0)}`")
            inside = True
        elif inside and HIDING.search(line):
            errors.append(f"{STYLESHEET}:{number}: a width query hides, so the narrow layout is not the base")
        depth += line.count("{") - line.count("}")
        if depth == 0:
            inside = False
    held = 1
    others = [
        p
        for p in (ROOT / CRATES).rglob("*")
        if p.suffix in (".rs", ".css", ".html") and "/target/" not in p.as_posix()
    ]
    for path in sorted(others):
        rel = path.relative_to(ROOT).as_posix()
        if rel in (STYLESHEET, DENSITY):
            continue
        for number, line in enumerate(path.read_text().splitlines(), 1):
            found = THRESHOLD.search(code(line) if path.suffix == ".rs" else line)
            if found and not MOTION_QUERY.search(line):
                errors.append(f"{rel}:{number}: a width spelled outside the stylesheet: `{found.group(0)}`")
        held += 1
    return held


def check_accessibility(errors: list[str]) -> int:
    """`CHROME-025`, `-028`, `-067`, `-068`, `-070`: what a control may spell.

    Only the shared dialog claims a modal role, so every modal is the
    platform's own. The pipe stays in the tab order and in the accessibility
    tree. A two-state attribute and a menu's keyboard (`CHROME-066`,
    `CHROME-026`) are `just primitives`.
    """
    files = sources(UI_THREAD)
    for path in files:
        rel = path.relative_to(ROOT).as_posix()
        lines = above_tests(path)
        for number, line in lines:
            found = PANEL_MODAL.search(line)
            if found and rel != MODAL_OWNER:
                errors.append(f"{rel}:{number}: a panel claiming a modal role: `{found.group(0)}`")
    pipe = ROOT / PIPE
    if not pipe.exists():
        errors.append(f"{PIPE}: gone from the tree, so the pipe's order and visibility are unread")
        return len(files)
    lines = above_tests(pipe)
    if not any(PIPE_ORDER in line for _, line in lines):
        errors.append(f"{PIPE}: the pipe no longer sets `{PIPE_ORDER}`, so it may leave the tab order")
    for number, line in lines:
        found = PIPE_HIDDEN.search(line)
        if found:
            errors.append(f"{PIPE}:{number}: the pipe is hidden or taken out of the order: `{found.group(0)}`")
    return len(files) + 1


def check_instances(errors: list[str]) -> int:
    """`ARCH-001`, `ARCH-011`, `SYNC-056`: the page loads three artefacts -- the
    launcher, the Sync worker and the call worker -- and names no shared worker.

    The manifests, the spawn of a worker and the sandbox of a frame are read by
    `just primitives`, from `cargo metadata` and through the rustc driver. An
    HTML page is text neither reads.
    """
    page = read(PAGE)
    if not page:
        errors.append(f"{PAGE}: gone from the tree, so the artefacts the page loads are unread")
        return 0
    links = RUST_LINK.findall(page)
    workers = [link for link in links if WORKER_LINK.search(link)]
    calls = [link for link in links if CALL_WORKER_LINK.search(link)]
    launchers = [link for link in links if "href=" not in link]
    if len(links) != 3 or len(workers) != 1 or len(calls) != 1 or len(launchers) != 1:
        errors.append(
            f"{PAGE}: the page loads {len(links)} wasm artefacts, not the launcher, the Sync worker "
            "and the call worker"
        )
    if SHARED_WORKER.search(page):
        errors.append(f"{PAGE}: the page names a worker that two tabs would share")
    return 1


def check_service_worker(errors: list[str]) -> int:
    """`ARCH-145`, `ARCH-146`: the page copies one service worker, and that
    worker answers no fetch, loads no code, holds no key and reads no data.
    `PUSH-028`: each push it receives raises a notification.

    A comment may cite a ban: only the code of a line is read.
    """
    worker = read(SERVICE_WORKER)
    if not worker:
        errors.append(f"{SERVICE_WORKER}: gone from the tree, so the push of a closed tab raises nothing")
        return 0
    if len(WORKER_COPY.findall(read(PAGE))) != 1:
        errors.append(f"{PAGE}: the page does not copy `sw.js` once beside itself")
    lines = worker.splitlines()
    body = "\n".join(code(line) for line in lines)
    if not all(needed.search(body) for needed in WORKER_SHOWS):
        errors.append(f"{SERVICE_WORKER}: a push raises no notification")
    if not VISIBLE_ONLY.search(read(PUSH_PAGE)):
        errors.append(f"{PUSH_PAGE}: the page subscribes without the visible-only rule")
    if len(lines) > WORKER_LINES:
        errors.append(f"{SERVICE_WORKER}: {len(lines)} lines, above the {WORKER_LINES} of a shim")
    for number, line in enumerate(lines, 1):
        found = WORKER_BANS.search(code(line))
        if found:
            errors.append(f"{SERVICE_WORKER}:{number}: the service worker reaches `{found.group(0)}`")
    for path in sorted((ROOT / CRATES).rglob("*.js")):
        rel = path.relative_to(ROOT).as_posix()
        if rel != SERVICE_WORKER and "/target/" not in rel and SECOND_WORKER.search(path.read_text(errors="replace")):
            errors.append(f"{rel}: a second script acts as a service worker")
    return 1


def check_composed_names(errors: list[str]) -> int:
    """`CHROME-080`: no Rust line outside `composed.rs` spells the placeholder.

    A composition there returns a `ComposedName`, which converts to no
    `String`. One spelled elsewhere would be a `String` a rename takes.
    """
    if not PLACEHOLDER.search(read(COMPOSED_NAME)):
        errors.append(f"{COMPOSED_NAME}: spells no placeholder, so the composed-name boundary holds nothing")
        return 0
    files = rust_files()
    for path in files:
        rel = path.relative_to(ROOT).as_posix()
        if rel == COMPOSED_NAME:
            continue
        for number, line in above_tests(path):
            found = PLACEHOLDER.search(line)
            if found:
                errors.append(f"{rel}:{number}: a name composed outside `composed.rs`: `{found.group(0)}`")
    return len(files)


def check_forms(errors: list[str]) -> int:
    """`CHROME-693`: the decisions of a form are plain Rust the host compiles."""
    held = 0
    for path in rust_files():
        lines = above_tests(path)
        text = "\n".join(line for _, line in lines)
        rel = path.relative_to(ROOT).as_posix()
        if not FORM_FILE.search(path.name):
            if FORM_MESSAGE.search(text):
                errors.append(f"{rel}: an `enum Msg` outside a `*_form_state.rs`, the file of a form's decisions")
            continue
        if not lines:
            continue
        held += 1
        for item, shape in FORM_ITEMS.items():
            if not shape.search(text):
                errors.append(f"{rel}: a form file with no `{item}`")
        if declared_under(path, WASM_CFG):
            errors.append(f"{rel}: a form file declared for the browser alone, so no host test reads it")
        for number, line in lines:
            found = FORM_BANS.search(line)
            if found:
                errors.append(f"{rel}:{number}: a form's decisions name `{found.group(0)}`")
    return held


# A button of a view, and the attribute that says what its press does.
STRING = re.compile(r'"(?:\\.|[^"\\])*"', re.DOTALL)
BUTTON = re.compile(r"<button(?=[\s>])")
BUTTON_TYPE = re.compile(r"(?<![\w:-])(?:r#)?type\s*=")


def tag_end(text: str, start: int) -> int:
    """Where the tag opened at `start` ends: the first `>` outside a string, a
    block and an arrow."""
    depth, quoted = 0, False
    for at in range(start, len(text)):
        char = text[at]
        if char == '"' and text[at - 1] != "\\":
            quoted = not quoted
        elif quoted:
            continue
        elif char in "{([":
            depth += 1
        elif char in "})]":
            depth -= 1
        elif char == ">" and depth == 0 and text[at - 1] not in "=-":
            return at
    return len(text)


def untyped_buttons(text: str) -> list[int]:
    """The offset of each `<button` of `text` whose tag gives no `type`."""
    found = []
    for tag in BUTTON.finditer(text):
        body = STRING.sub('""', text[tag.end() : tag_end(text, tag.end())])
        if not BUTTON_TYPE.search(body):
            found.append(tag.start())
    return found


def check_buttons(errors: list[str]) -> int:
    """`CHROME-745`: each button of a view gives its type."""
    held = 0
    for path in rust_files():
        lines = above_tests(path)
        text = "\n".join(code(line) for _, line in lines)
        held += len(BUTTON.findall(text))
        rel = path.relative_to(ROOT).as_posix()
        for at in untyped_buttons(text):
            number = lines[text.count("\n", 0, at)][0]
            errors.append(f"{rel}:{number}: a `<button` with no `type`, which submits the form around it")
    return held


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    args = parser.parse_args()

    errors: list[str] = []
    subset = check_gpu_subset(errors)
    widths = check_widths(errors)
    access = check_accessibility(errors)
    composed = check_composed_names(errors)
    forms = check_forms(errors)
    buttons = check_buttons(errors)
    instances = check_instances(errors)
    worker = check_service_worker(errors)
    print(
        f"{subset} shaders read for a compute stage or a storage binding, "
        f"{widths} files read for a width spelled twice, "
        f"{access} UI files read for a panel modal or a hidden pipe, "
        f"{composed} Rust files read for a name composed outside its type, "
        f"{forms} forms read for a toolkit type, "
        f"{buttons} buttons read for their type, "
        f"{instances} page read for a fourth artefact or a shared worker, "
        f"{worker} service worker read for a fetch, a key or a wasm"
    )
    for line in errors:
        print(f"  {line}")

    if errors:
        print(
            "\nERROR: a boundary was crossed. No shader leaves the shared "
            "subset, the chrome's widths live in one stylesheet, only the "
            "shared dialog is a modal, the pipe stays reachable, one file composes a document's name, a form "
            "decides on the host, each button gives its type, the page loads its "
            "instances and shares no worker, and the service worker stays a shim. The crate boundaries and the code "
            "rules rustc and cargo read are `just primitives`.",
            file=sys.stderr,
        )
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
