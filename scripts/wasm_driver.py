#!/usr/bin/env python3
"""The wasm tier drives Chrome, whatever the environment exports for the belt.

`just test-wasm` runs each module under `wasm-bindgen-test-runner`, which picks
its WebDriver server from the environment. `GECKODRIVER` wins over
`CHROMEDRIVER` when both are set, so an environment that exports both for the
browser tier makes the wasm tier drive Firefox. A Chrome for Testing
`chromedriver` also looks for Chrome on the default path, and opens no session
when the Chrome there is of another version or absent.

This wrapper runs one command in an environment the decision below sets:

* `GECKODRIVER` is removed: the wasm tier is Chrome-bound.
* `CHROMEDRIVER` keeps its value, or names `chromedriver` on the `PATH`.
* The wrapper writes a capabilities file under `target/`, named after what it
  holds, so two runs at once in two windows keep one each. It points
  `WASM_BINDGEN_TEST_WEBDRIVER_JSON` at it. Its Chrome arguments, `CHROME_ARGS`,
  give headless Chrome a WebGPU adapter in software where the machine has no
  GPU: a CI runner, a cloud session. A test that draws a frame needs one, and
  a runner image without a GPU path failed it. The last lets an audio context
  run with no gesture: a member joins a call by a press, a test by none. The
  runner appends its own arguments, such as `headless`, after these.
* When `BELT_CHROME` names a Chrome, the file also names that binary.
* When `WASM_TEST_WINDOW` holds a size such as `390x844`, the page is laid out
  in a window of that size. Headless Chrome opens none under 500 px wide by
  its own arguments.
* When `WASM_TEST_PRESS` names controls, the browser says them behind its own
  name, where a walk reads them (`scripts/walk.py --press`).
* A `WASM_BINDGEN_TEST_WEBDRIVER_JSON` set by hand wins: the wrapper writes no
  file and keeps the value, since the caller asked for those capabilities.

Run: `python3 scripts/wasm_driver.py <command> [args...]`, as `just test-wasm`
does.
"""

from __future__ import annotations

import hashlib
import json
import os
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path
from urllib.parse import quote

ROOT = Path(__file__).resolve().parent.parent
CAPABILITIES = ROOT / "target" / "wasm-webdriver.json"
JSON_VAR = "WASM_BINDGEN_TEST_WEBDRIVER_JSON"
WINDOW_VAR = "WASM_TEST_WINDOW"
PRESS_VAR = "WASM_TEST_PRESS"
AGENT = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome Safari/537.36"
# WebGPU on a machine with no GPU: Chrome offers its software adapter only
# under the first two. The second keeps the software path of WebGL too. The
# third runs an audio context with no gesture, as a joined call does.
CHROME_ARGS = (
    "enable-unsafe-webgpu",
    "enable-unsafe-swiftshader",
    "autoplay-policy=no-user-gesture-required",
)


@dataclass(frozen=True)
class Plan:
    """The environment of the command, and the capabilities file to write first."""

    env: dict[str, str]
    capabilities: str | None


def file_for(base: Path, capabilities: str) -> Path:
    """The file beside `base` that holds `capabilities`, and no other run's."""
    mark = hashlib.sha256(capabilities.encode()).hexdigest()[:12]
    return base.with_name(f"{base.stem}-{mark}{base.suffix}")


def write_whole(path: Path, text: str) -> None:
    """Write `path` in one step: a run that starts beside reads no half of it."""
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile("w", dir=path.parent, delete=False, encoding="utf-8") as held:
        held.write(text)
    os.replace(held.name, path)


def plan(environ: dict[str, str], capabilities_path: Path) -> Plan:
    """Decide the driver environment from `environ`. Pure: it writes nothing."""
    env = {key: value for key, value in environ.items() if key != "GECKODRIVER"}
    env["CHROMEDRIVER"] = environ.get("CHROMEDRIVER") or "chromedriver"
    if environ.get(JSON_VAR):
        return Plan(env, None)
    options: dict[str, object] = {"args": list(CHROME_ARGS)}
    window = environ.get(WINDOW_VAR)
    if window:
        width, height = map(int, window.split("x"))
        metrics = {"width": width, "height": height, "pixelRatio": 1, "touch": False, "mobile": False}
        options["mobileEmulation"] = {"deviceMetrics": metrics}
    press = environ.get(PRESS_VAR)
    if press:
        options["args"] = [*CHROME_ARGS, f"user-agent={AGENT} ambre-press/{quote(press)}"]
    chrome = environ.get("BELT_CHROME")
    if chrome:
        options["binary"] = chrome
    capabilities = json.dumps({"goog:chromeOptions": options})
    env[JSON_VAR] = str(file_for(capabilities_path, capabilities))
    return Plan(env, capabilities)


def main(argv: list[str]) -> int:
    if not argv:
        print("usage: wasm_driver.py <command> [args...]", file=sys.stderr)
        return 2
    decided = plan(dict(os.environ), CAPABILITIES)
    if decided.capabilities is not None:
        write_whole(Path(decided.env[JSON_VAR]), decided.capabilities + "\n")
    os.execvpe(argv[0], argv, decided.env)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
