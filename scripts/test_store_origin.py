"""Tests of `scripts/store_origin.py`: the site of the object store of an install."""

from __future__ import annotations

import sys
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import store_origin  # noqa: E402

GOOD = """{
	http_port 80
}

http://page.test, http://store.page.test {
	redir https://{host}{uri} permanent
}

page.test {
	handle /api/* {
		reverse_proxy 127.0.0.1:3000
	}
	handle {
		file_server
	}
}

store.page.test {
	header {
		defer
		Content-Type application/octet-stream
		Content-Disposition attachment
		X-Content-Type-Options nosniff
		Content-Security-Policy "default-src 'none'; sandbox"
		Access-Control-Allow-Origin https://page.test
		Vary Origin
	}
	handle {
		reverse_proxy 127.0.0.1:3900 {
			header_up Host garage:3900
		}
	}
}
"""

# The page origin of the stack before the fix: the store under `/s3/`.
UNDER_PAGE = GOOD.replace(
    "\thandle /api/* {",
    "\thandle_path /s3/* {\n\t\treverse_proxy 127.0.0.1:3900\n\t}\n\thandle /api/* {",
)


def faults(text: str, store: str | None = "store.page.test") -> list[str]:
    return store_origin.check_caddyfile(text, "page.test", store)


class Caddyfile(unittest.TestCase):
    def test_a_store_on_a_site_of_its_own_holds(self) -> None:
        self.assertEqual(faults(GOOD), [])

    def test_the_global_options_and_each_site_are_read_apart(self) -> None:
        self.assertEqual(
            [addresses for addresses, _ in store_origin.sites(GOOD)],
            [["http://page.test", "http://store.page.test"], ["page.test"], ["store.page.test"]],
        )

    def test_a_page_that_forwards_to_the_store_is_refused(self) -> None:
        self.assertIn("the site of the page page.test forwards a request to the store", faults(UNDER_PAGE))

    def test_a_store_under_the_name_of_the_page_is_refused(self) -> None:
        self.assertIn("the store answers under the name of the page, page.test", faults(GOOD, "page.test"))

    def test_no_site_of_the_store_is_refused(self) -> None:
        self.assertIn("0 sites serve the store under elsewhere.test, not one", faults(GOOD, "elsewhere.test"))

    def test_each_forced_header_left_out_is_refused(self) -> None:
        for name, value in store_origin.FORCED.items():
            spelled = f'"{value}"' if " " in value else value
            with self.subTest(name=name):
                self.assertIn(
                    f"the site of the store does not set {name}: {value}",
                    faults(GOOD.replace(f"\t\t{name} {spelled}\n", "")),
                )

    def test_headers_set_before_the_store_answers_are_refused(self) -> None:
        self.assertIn(
            "the site of the store sets its headers before the store answers, not after",
            faults(GOOD.replace("\t\tdefer\n", "")),
        )

    def test_another_origin_admitted_is_refused(self) -> None:
        got = faults(GOOD.replace("Allow-Origin https://page.test", "Allow-Origin *"))
        self.assertTrue(any("not https://page.test alone" in f for f in got), got)

    def test_a_store_on_a_port_of_a_lan_holds(self) -> None:
        # A LAN with no DNS: the store takes a port of the host, another origin.
        lan = GOOD.replace("store.page.test {", "192.168.1.10:8444 {").replace(
            ", http://store.page.test", ""
        )
        self.assertEqual(store_origin.check_caddyfile(lan, "page.test", "192.168.1.10:8444"), [])
        self.assertIn(
            "0 sites serve the store under 192.168.1.10:8445, not one",
            store_origin.check_caddyfile(lan, "page.test", "192.168.1.10:8445"),
        )

    def test_an_outside_store_needs_no_site_and_no_page_route(self) -> None:
        self.assertEqual(faults(GOOD, None), [])
        self.assertIn("the site of the page page.test forwards a request to the store", faults(UNDER_PAGE, None))

    def test_the_compose_stack_holds(self) -> None:
        self.assertEqual(store_origin.lint(), [])


class Compose(unittest.TestCase):
    def test_links_under_the_page_are_refused(self) -> None:
        compose = {"services": {"relay": {"environment": {"S3_PUBLIC_ENDPOINT": "https://${AMBRE_DOMAIN}/s3"}}}}
        self.assertEqual(len(store_origin.check_compose(compose)), 1)

    def test_links_under_the_store_site_hold(self) -> None:
        compose = {"services": {"relay": {"environment": {"S3_PUBLIC_ENDPOINT": "https://${AMBRE_STORE_DOMAIN}"}}}}
        self.assertEqual(store_origin.check_compose(compose), [])


PAGE = "https://page.test"
STORE = "https://store.page.test"
INDEX = b"<!doctype html>"


def answers(store_headers: dict[str, str], preflight: int = 204, under_page: bytes = INDEX):
    """A fake `ask` that answers as an install would."""

    def ask(origin: str, path: str, method: str = "GET", headers: dict[str, str] | None = None):
        if origin == STORE and method == "OPTIONS":
            return preflight, {"access-control-allow-origin": PAGE}, b""
        if origin == STORE:
            return 403, store_headers, b"<Error/>"
        if path == "/":
            return 200, {}, INDEX
        return 200, {}, under_page

    return ask


SERVED = {
    "content-type": "application/octet-stream",
    "content-disposition": "attachment",
    "x-content-type-options": "nosniff",
    "content-security-policy": "default-src 'none'; sandbox",
    "access-control-allow-origin": PAGE,
}


class Served(unittest.TestCase):
    def test_an_install_that_holds_has_no_fault(self) -> None:
        with mock.patch.object(store_origin, "ask", answers(SERVED)):
            self.assertEqual(store_origin.served_faults(PAGE, STORE), [])

    def test_a_store_answer_as_a_page_is_refused(self) -> None:
        with mock.patch.object(store_origin, "ask", answers({**SERVED, "content-type": "text/html"})):
            got = store_origin.served_faults(PAGE, STORE)
        self.assertTrue(any("Content-Type" in f for f in got), got)

    def test_a_refused_preflight_is_a_fault(self) -> None:
        with mock.patch.object(store_origin, "ask", answers(SERVED, preflight=403)):
            got = store_origin.served_faults(PAGE, STORE)
        self.assertIn("the store refuses a preflight from the page: HTTP 403", got)

    def test_a_store_path_the_page_origin_forwards_is_a_fault(self) -> None:
        with mock.patch.object(store_origin, "ask", answers(SERVED, under_page=b"<html>planted</html>")):
            got = store_origin.served_faults(PAGE, STORE)
        self.assertIn("the page origin answers a path of the store with another answer than its page", got)


if __name__ == "__main__":
    unittest.main()
