#!/usr/bin/env python3
"""Which WebDriver server `wasm_driver.py` hands the wasm tier, case by case.

Each test passes an environment to the pure `plan` function and asserts the
environment of the command and the capabilities file. Writing the file and the
`exec` are left to the run of `just test-wasm`.

Run: `just test-scripts`, or `python3 -m unittest discover -s scripts`.
"""

from __future__ import annotations

import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import wasm_driver  # noqa: E402  -- the module under test

FILE = Path("/work/target/wasm-webdriver.json")
CHROMEDRIVER = "/opt/cft/chromedriver-linux64/chromedriver"
CHROME = "/opt/cft/chrome-linux64/chrome"


def planned(**environ: str) -> wasm_driver.Plan:
    return wasm_driver.plan({"PATH": "/usr/bin", **environ}, FILE)


def file_of(decided: wasm_driver.Plan) -> str:
    return str(wasm_driver.file_for(FILE, decided.capabilities or ""))


class TheDriver(unittest.TestCase):
    def test_a_geckodriver_set_is_removed(self) -> None:
        decided = planned(GECKODRIVER="/usr/local/bin/geckodriver", CHROMEDRIVER=CHROMEDRIVER)
        self.assertNotIn("GECKODRIVER", decided.env)
        self.assertEqual(decided.env["CHROMEDRIVER"], CHROMEDRIVER)
        self.assertEqual(decided.env["PATH"], "/usr/bin")

    def test_a_belt_chrome_set_names_its_binary_in_the_capabilities(self) -> None:
        decided = planned(BELT_CHROME=CHROME, CHROMEDRIVER=CHROMEDRIVER)
        self.assertEqual(decided.env[wasm_driver.JSON_VAR], file_of(decided))
        self.assertIsNotNone(decided.capabilities)
        self.assertEqual(
            json.loads(decided.capabilities or ""),
            {"goog:chromeOptions": {"args": list(wasm_driver.CHROME_ARGS), "binary": CHROME}},
        )

    def test_a_runner_chrome_takes_the_gpu_arguments(self) -> None:
        decided = planned()
        self.assertEqual(
            decided.env,
            {"PATH": "/usr/bin", "CHROMEDRIVER": "chromedriver", wasm_driver.JSON_VAR: file_of(decided)},
        )
        self.assertEqual(
            json.loads(decided.capabilities or ""),
            {"goog:chromeOptions": {"args": list(wasm_driver.CHROME_ARGS)}},
        )

    def test_the_cloud_environment_drives_its_own_chrome(self) -> None:
        decided = planned(
            GECKODRIVER="/usr/local/bin/geckodriver",
            CHROMEDRIVER=CHROMEDRIVER,
            BELT_CHROME=CHROME,
            BELT_FIREFOX="/opt/firefox/firefox",
        )
        self.assertNotIn("GECKODRIVER", decided.env)
        self.assertEqual(decided.env["CHROMEDRIVER"], CHROMEDRIVER)
        self.assertEqual(decided.env[wasm_driver.JSON_VAR], file_of(decided))

    def test_a_capabilities_file_set_by_hand_wins(self) -> None:
        decided = planned(BELT_CHROME=CHROME, WASM_BINDGEN_TEST_WEBDRIVER_JSON="/mine.json")
        self.assertEqual(decided.env[wasm_driver.JSON_VAR], "/mine.json")
        self.assertIsNone(decided.capabilities)

    def test_a_window_asked_for_is_the_one_opened(self) -> None:
        decided = planned(WASM_TEST_WINDOW="390x844")
        emulated = json.loads(decided.capabilities or "")["goog:chromeOptions"]["mobileEmulation"]
        self.assertEqual((emulated["deviceMetrics"]["width"], emulated["deviceMetrics"]["height"]), (390, 844))

    def test_two_runs_at_once_in_two_windows_write_two_files(self) -> None:
        # One file for both opened a desktop walk in the window of a phone. It
        # read no look there, and passed.
        desktop = planned(WASM_TEST_WINDOW="1280x800").env[wasm_driver.JSON_VAR]
        phone = planned(WASM_TEST_WINDOW="390x844").env[wasm_driver.JSON_VAR]
        self.assertNotEqual(desktop, phone)
        self.assertEqual(Path(phone).parent, FILE.parent)
        self.assertEqual(planned(WASM_TEST_WINDOW="390x844").env[wasm_driver.JSON_VAR], phone)

    def test_the_controls_asked_for_reach_the_page(self) -> None:
        decided = planned(WASM_TEST_PRESS="format > axis")
        args = json.loads(decided.capabilities or "")["goog:chromeOptions"]["args"]
        self.assertTrue(args[-1].startswith("user-agent=Mozilla/5.0 "))
        self.assertTrue(args[-1].endswith(" ambre-press/format%20%3E%20axis"))
        self.assertEqual(args[:-1], list(wasm_driver.CHROME_ARGS))

    def test_an_empty_belt_chrome_names_no_chrome(self) -> None:
        decided = planned(BELT_CHROME="", CHROMEDRIVER="")
        options = json.loads(decided.capabilities or "")["goog:chromeOptions"]
        self.assertNotIn("binary", options)
        self.assertEqual(decided.env["CHROMEDRIVER"], "chromedriver")


if __name__ == "__main__":
    unittest.main()
