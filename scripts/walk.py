#!/usr/bin/env python3
"""Walk over every control of a page and read the look of each screen.

A walk of `crates/ambre-app/src/shell/*_walk_tests.rs` opens a page about two
hundred times, and each page leaves some 2 MB in the memory of the module. The
walks of one application together would pass the 4 GB a module can address, so
no suite runs them: each is `#[ignore]`d, and this script starts one browser
for each, with a window of the width the walk is for.

A walk presses each control, and reads the look of each screen it opens. The
flaws known are the lines of `specs/1-Foundations/ambre-look.tsv`. A walk fails
on a flaw no line names. A run of all the walks of an application fails on a
line of that application no walk met, so the list only shrinks.

Run:

* `just screens`: the walks the files changed on this branch reach.
* `just screens trame/chart`: the walks of Trame whose name holds `chart`.
* `just screens trame/editor_with_a_chart --press format`: of that walk, the
  screens the control `format` opens. `--press "format > axis"` goes on in what
  it opened. This is the run for one screen at work.
* `just screens --list [filter]`: their names.
* `just walk <app>`: all the walks of one application.
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
import time
from pathlib import Path

import wasm_driver

ROOT = Path(__file__).resolve().parent.parent
KNOWN = ROOT / "specs/1-Foundations/ambre-look.tsv"
# No `-q`: cargo hands it on to the runner, which refuses it after `--list`.
CARGO = ("cargo", "test", "--target", "wasm32-unknown-unknown", "-p", "ambre-app", "--lib", "--")
APPS = ("murmure", "prose", "toile", "trame")
# One walk takes 20 to 140 s on a slow machine.
WALK_SECONDS = "300"
DESKTOP, PHONE = "1280x800", "390x844"
SHELL = "crates/ambre-app/src/shell/"
STYLES = "crates/ambre-app/styles.css"
# What draws every screen, or reads it.
SHARED = (
    "crates/ambre-chrome/src/",
    "crates/ambre-commands/src/",
    "crates/ambre-canvas/src/theme.css",
    "crates/ambre-canvas/tokens.ron",
    "crates/ambre-app/index.html",
    "crates/ambre-app/fonts/",
    SHELL,
    str(KNOWN.relative_to(ROOT)),
    "scripts/walk.py",
    "scripts/wasm_driver.py",
)


def names(listing: str) -> list[str]:
    """The tests a `--list` of the runner names, in order."""
    suffix = ": test"
    return [line.removesuffix(suffix) for line in listing.splitlines() if line.endswith(suffix)]


def screen(walk: str) -> str:
    """The short name of a walk: `trame/editor_with_a_chart`."""
    app = next(app for app in APPS if f"::{app}_walk::" in walk)
    return f"{app}/{walk.rsplit('::', 1)[1]}"


def holds(walk: str, part: str) -> bool:
    """Whether `part` names `walk`: a part of its full name, or an application
    and a part of its short one (`trame/chart`)."""
    app, slash, rest = part.partition("/")
    own, name = screen(walk).split("/")
    return part in walk or bool(slash and app == own and rest in name)


def app_of_style(css: str, line: int) -> str | None:
    """The one application the rule around `line` of the stylesheet styles."""
    lines = css.splitlines()
    top = min(line, len(lines)) - 1
    while top >= 0 and not (lines[top].endswith("{") and not lines[top].lstrip().startswith("@")):
        top -= 1
    first = top
    while first > 0 and lines[first - 1].endswith(","):
        first -= 1
    selectors = " ".join(lines[max(first, 0) : top + 1]).split(",")
    # Murmure names its classes `murmure-…`, the others `ambre-prose-…`.
    owners = {next((app for app in APPS if re.search(rf"[.-]{app}-", one)), None) for one in selectors}
    return owners.pop() if len(owners) == 1 else None


def reached(changed: dict[str, list[int]], css: str) -> set[str]:
    """The applications whose screens the changed files can draw otherwise."""
    apps: set[str] = set()
    for path, lines in changed.items():
        own = {app for app in APPS if path.startswith(f"crates/ambre-{app}/src/")}
        if path == STYLES:
            owners = {app_of_style(css, line) for line in lines}
            own = set(APPS) if None in owners else {app for app in owners if app}
        elif path.startswith(SHELL):
            own = {app for app in APPS if app in Path(path).name} or set(APPS)
        elif path.startswith(SHARED):
            own = set(APPS)
        apps |= own
    return apps


def git(*args: str) -> str:
    return subprocess.run(["git", *args], cwd=ROOT, stdout=subprocess.PIPE, text=True, check=True).stdout


def changed_lines(diff: str) -> dict[str, list[int]]:
    """Each file of a diff with no context, with the lines it changed."""
    files: dict[str, list[int]] = {}
    here: list[int] = []
    for line in diff.splitlines():
        if line.startswith("diff --git "):
            here = files.setdefault(line.rsplit(" b/", 1)[1], [])
        elif hunk := re.match(r"@@ -\S+ \+(\d+)(?:,(\d+))? @@", line):
            start, count = int(hunk[1]), int(hunk[2] or 1)
            here.extend(range(start, start + max(count, 1)))
    return files


def branch_changes(since: str | None) -> dict[str, list[int]]:
    """What changed since `since`, the work tree included. With none, since the
    last commit another branch of the remote holds too."""
    if since is None:
        branch = git("branch", "--show-current").strip()
        own = git(
            "rev-list", "--first-parent", "HEAD", "--not", f"--exclude=origin/{branch}", "--remotes"
        ).split()
        since = f"{own[-1]}~1" if own else "HEAD"
    changed = changed_lines(git("diff", "-U0", "--no-color", since))
    for path in git("ls-files", "--others", "--exclude-standard").splitlines():
        changed[path] = [1]
    return changed


def unmet(known: str, app: str, met: set[int]) -> list[str]:
    """The lines of the list for `app` that no walk met."""
    left = []
    for at, line in enumerate(known.splitlines(), start=1):
        if line and not line.startswith("#") and app in line.split("\t")[1].split(",") and at not in met:
            left.append(f"line {at}: {line}")
    return left


def walk(name: str, env: dict[str, str], reads: bool, press: str | None = None) -> tuple[bool, str]:
    """Run one walk in a browser of its own. The look is read in the window of
    the walk, and a walk that read none there fails."""
    driver: tuple[str, ...] = ()
    if reads:
        # The driver around this script opened no window of a size, so it
        # decides again for this walk.
        env = {key: value for key, value in env.items() if key != wasm_driver.JSON_VAR}
        env[wasm_driver.WINDOW_VAR] = PHONE if "::phone_" in name else DESKTOP
        if press:
            env[wasm_driver.PRESS_VAR] = press
        driver = (sys.executable, str(ROOT / "scripts/wasm_driver.py"))
    run = subprocess.run(
        [*driver, *CARGO, "--include-ignored", "--nocapture", "--exact", name],
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )
    # A filter that names no test passes with none run.
    read = not reads or re.search(r"look-read [1-9]", run.stdout) is not None
    return run.returncode == 0 and "1 passed" in run.stdout and read, run.stdout


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Walk the screens of the applications.")
    parser.add_argument("filter", nargs="?", help="trame/chart, or a part of the full name")
    parser.add_argument("--list", action="store_true", help="print the names alone")
    parser.add_argument("--press-only", action="store_true", help="press the controls, and read no look")
    parser.add_argument("--press", help="press the controls named so alone, one name a step: 'format > axis'")
    parser.add_argument("--since", help="with no filter, the commit the changes are read from")
    asked = parser.parse_args(argv)
    if asked.press and (asked.press_only or not asked.filter):
        parser.error("--press reads the look of the walks a filter names")
    env = {**os.environ, "WASM_BINDGEN_TEST_TIMEOUT": WALK_SECONDS}
    apps = set(APPS)
    if asked.filter is None and not asked.list:
        apps = reached(branch_changes(asked.since), (ROOT / STYLES).read_text(encoding="utf-8"))
        if not apps:
            print("no file changed on this branch draws a screen of Murmure, Prose, Toile or Trame")
            return 0
        print(f"the changed files reach {', '.join(sorted(apps))}")
    # A walk is an ignored test. The others of its module read no look, and run
    # with `just test-wasm`.
    listing = subprocess.run([*CARGO, "--ignored", "--list", "_walk::"], env=env, stdout=subprocess.PIPE, text=True, check=True)
    every = names(listing.stdout)
    part = asked.filter or ""
    walks = [name for name in every if screen(name).split("/")[0] in apps and holds(name, part)]
    if not walks:
        print(f"no walk holds {part!r} in its name", file=sys.stderr)
        return 1
    if asked.list:
        print("\n".join(screen(name) for name in walks))
        return 0
    failed, read, met = [], [0, 0.0], {app: set() for app in APPS}
    for name in walks:
        began = time.monotonic()
        passed, said = walk(name, env, not asked.press_only, asked.press)
        app = screen(name).split("/")[0]
        look = re.search(r"look-read (\d+) (\d+)", said)
        screens, reading = (int(look[1]), int(look[2]) / 1000) if look else (0, 0.0)
        read = [read[0] + screens, read[1] + reading]
        if lines := re.search(r"look-met \{(.*?)\}", said):
            met[app] |= {int(line) for line in lines[1].split(",") if line.strip()}
        cost = f"{time.monotonic() - began:6.0f} s, {reading:4.1f} s to read {screens:3} screens"
        print(f"{cost}  {'ok' if passed else 'FAIL'}  {screen(name)}", flush=True)
        if not passed:
            print(said)
            failed.append(name)
    print(f"{len(walks) - len(failed)} of {len(walks)} walks passed, {read[0]} screens read in {read[1]:.0f} s")
    stale = []
    known = KNOWN.read_text(encoding="utf-8")
    for app in sorted(apps):
        whole = {name for name in every if screen(name).startswith(f"{app}/")}
        if not failed and not asked.press_only and not asked.press and whole <= set(walks):
            stale += unmet(known, app, met[app])
    if stale:
        print("no walk met these lines of ambre-look.tsv any more, so take them off:", *stale, sep="\n")
    return 1 if failed or stale else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
