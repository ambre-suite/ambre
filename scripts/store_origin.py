#!/usr/bin/env python3
"""The origin of the object store of an install: its gate and its probe.

A presigned link names the public endpoint of the object store. Served under
the origin of the page, an object a writer put as a page would run there, with
the keys of the client in reach (audit `W601`). So each install serves the
store under a site of its own (`SRV-392`): a name, or a `host:port` of a LAN
with no DNS, since another port is another origin. That site answers each
object as bytes to save (`SRV-393`).

`lint` reads the web server of the compose stack, `deploy/compose/Caddyfile`,
and the relay of `deploy/compose/compose.yml`. It fails on each of these:

* a site of the page that forwards a request to the S3 port of the store;
* no site of the store, or a site of the store under the name of the page;
* a site of the store that lacks one of the headers of `FORCED`, or admits
  another origin than the page;
* a relay whose public endpoint of the store is not the site of the store.

`scripts/chart.py check` holds the web server of each render of the chart to
the same rules, through `check_caddyfile`.

`served PAGE STORE [--insecure]` runs against a running install: an answer
of the store carries the headers of `FORCED`, a preflight from the page gets
its answer, and the page origin answers a path of the store with its own page.
It verifies each certificate, unless `--insecure` names a stack under test
(`SRV-401`).

Usage: store_origin.py lint | served <page origin> <store origin> [--insecure].
"""

from __future__ import annotations

import http.client
import os
import socket
import ssl
import sys
import urllib.parse
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CADDYFILE = ROOT / "deploy/compose/Caddyfile"
COMPOSE = ROOT / "deploy/compose/compose.yml"

# The names the compose web server reads from its environment.
PAGE = "{$AMBRE_DOMAIN}"
STORE = "{$AMBRE_STORE_DOMAIN}"
# The S3 port of Garage, which a site of the page never reaches.
STORE_PORT = ":3900"
# The headers each answer of the store site carries, as the Caddyfile sets
# them and as a browser reads them (`SRV-393`). The value is a prefix.
FORCED = {
    "Content-Type": "application/octet-stream",
    "Content-Disposition": "attachment",
    "X-Content-Type-Options": "nosniff",
    "Content-Security-Policy": "default-src 'none'; sandbox",
}
# The headers of a put through a link, which a preflight admits.
PUT_HEADERS = "content-type, x-amz-checksum-sha256"


class StoreOriginError(Exception):
    """A served answer that breaks a rule of this script."""


def sites(text: str) -> list[tuple[list[str], list[str]]]:
    """Each top-level block of a Caddyfile that names sites: its addresses, then its lines.

    The global options block names no address, and is left out.
    """
    blocks: list[tuple[list[str], list[str]]] = []
    depth = 0
    for raw in text.splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if depth == 0 and line.endswith("{"):
            head = line[:-1].strip()
            if head:
                blocks.append(([a.strip() for a in head.split(",") if a.strip()], []))
            else:
                blocks.append(([], []))
        elif blocks:
            blocks[-1][1].append(line)
        depth += line.count("{") - line.count("}")
    return [block for block in blocks if block[0]]


def secure(address: str) -> bool:
    """Whether a site address serves HTTPS: one with no `http://` scheme."""
    return not address.startswith("http://")


def forwards_to_store(lines: list[str]) -> bool:
    """Whether a site forwards any request to the S3 port of the store."""
    return any(line.startswith("reverse_proxy") and STORE_PORT in line for line in lines)


def check_caddyfile(text: str, page: str, store: str | None) -> list[str]:
    """Every fault of a web server whose page answers under `page` and store under `store`.

    `store` is None when the install keeps its store outside: then no site
    forwards to a store at all.
    """
    faults: list[str] = []
    found = sites(text)
    page_sites = [lines for addresses, lines in found if page in [a for a in addresses if secure(a)]]
    if not page_sites:
        faults.append(f"no site serves the page under {page}")
    if any(forwards_to_store(lines) for lines in page_sites):
        faults.append(f"the site of the page {page} forwards a request to the store")
    if store is None:
        return faults
    if store == page:
        return [*faults, f"the store answers under the name of the page, {page}"]
    store_sites = [lines for addresses, lines in found if store in [a for a in addresses if secure(a)]]
    if len(store_sites) != 1:
        return [*faults, f"{len(store_sites)} sites serve the store under {store}, not one"]
    lines = store_sites[0]
    if not forwards_to_store(lines):
        faults.append(f"the site of the store {store} forwards nothing to the store")
    if "defer" not in lines:
        faults.append("the site of the store sets its headers before the store answers, not after")
    for name, value in FORCED.items():
        spelled = f'"{value}"' if " " in value else value
        if f"{name} {spelled}" not in lines:
            faults.append(f"the site of the store does not set {name}: {value}")
    allowed = [line for line in lines if line.startswith("Access-Control-Allow-Origin ")]
    if allowed != [f"Access-Control-Allow-Origin https://{page}"]:
        faults.append(f"the site of the store admits {allowed or 'no origin'}, not https://{page} alone")
    for addresses, other in found:
        if store not in addresses and page not in addresses and forwards_to_store(other):
            faults.append(f"the site {', '.join(addresses)} forwards a request to the store")
    return faults


def check_compose(compose: dict) -> list[str]:
    """The faults of the relay of the compose file: its links lead to the site of the store."""
    relay = compose.get("services", {}).get("relay", {})
    public = str(relay.get("environment", {}).get("S3_PUBLIC_ENDPOINT", ""))
    if not public.startswith("https://${AMBRE_STORE_DOMAIN"):
        return [f"the relay presigns links under {public or 'no endpoint'}, not the site of the store"]
    return []


def lint() -> list[str]:
    """Every fault of the compose stack against the rules of this script."""
    try:
        import yaml
    except ImportError:  # pragma: no cover - the message is the whole behaviour
        sys.exit("store_origin.py lint needs PyYAML: install python3-yaml")
    return check_caddyfile(CADDYFILE.read_text(encoding="utf-8"), PAGE, STORE) + check_compose(
        yaml.safe_load(COMPOSE.read_text(encoding="utf-8"))
    )


class _Pinned(http.client.HTTPSConnection):
    """A connection that names `host` in TLS and HTTP and dials `address`.

    A name under `localhost` reaches the loopback in a browser, and not
    always through the resolver of the runner.
    """

    def __init__(self, host: str, port: int, address: str, context: ssl.SSLContext) -> None:
        super().__init__(host, port, context=context, timeout=30)
        self._address = address
        self._tls = context

    def connect(self) -> None:
        sock = socket.create_connection((self._address, self.port), self.timeout)
        self.sock = self._tls.wrap_socket(sock, server_hostname=self.host)


# Whether a served check verifies the certificate of the install (`SRV-401`).
VERIFY = {"tls": True}


def ask(origin: str, path: str, method: str = "GET", headers: dict[str, str] | None = None) -> tuple[int, dict[str, str], bytes]:
    """One request to `origin`: its status, its headers in lower case and its body."""
    url = urllib.parse.urlsplit(origin)
    host = url.hostname or ""
    address = "127.0.0.1" if host == "localhost" or host.endswith(".localhost") else host
    context = ssl.create_default_context()
    if not VERIFY["tls"]:
        # A stack under test holds a certificate of Caddy's own authority.
        context.check_hostname = False
        context.verify_mode = ssl.CERT_NONE
    connection = _Pinned(host, url.port or 443, address, context)
    try:
        connection.request(method, path, headers={"Accept-Encoding": "identity", **(headers or {})})
        answer = connection.getresponse()
        return answer.status, {k.lower(): v for k, v in answer.getheaders()}, answer.read()
    except OSError as error:
        raise StoreOriginError(f"{origin}{path}: {error}") from None
    finally:
        connection.close()


def served_faults(page: str, store: str) -> list[str]:
    """The faults of a running install whose page answers at `page` and store at `store`."""
    faults: list[str] = []
    probe = f"/ambre/probe-{os.urandom(8).hex()}"
    _, got, _ = ask(store, probe)
    for name, value in FORCED.items():
        if not got.get(name.lower(), "").startswith(value):
            faults.append(f"an answer of the store carries {name}: {got.get(name.lower())}, not {value}")
    if got.get("access-control-allow-origin") != page:
        faults.append(f"an answer of the store admits {got.get('access-control-allow-origin')}, not {page}")
    status, pre, _ = ask(
        store,
        probe,
        "OPTIONS",
        {"Origin": page, "Access-Control-Request-Method": "PUT", "Access-Control-Request-Headers": PUT_HEADERS},
    )
    if status // 100 != 2 or pre.get("access-control-allow-origin") != page:
        faults.append(f"the store refuses a preflight from the page: HTTP {status}")
    _, _, index = ask(page, "/")
    _, _, under = ask(page, f"/s3{probe}")
    if under != index:
        faults.append("the page origin answers a path of the store with another answer than its page")
    return faults


def main(argv: list[str]) -> int:
    if argv == ["lint"]:
        faults = lint()
    elif len(argv) in (3, 4) and argv[0] == "served" and argv[3:] in ([], ["--insecure"]):
        VERIFY["tls"] = argv[3:] != ["--insecure"]
        try:
            faults = served_faults(argv[1].rstrip("/"), argv[2].rstrip("/"))
        except StoreOriginError as error:
            faults = [str(error)]
    else:
        print("usage: store_origin.py lint | served <page origin> <store origin> [--insecure]", file=sys.stderr)
        return 2
    for fault in faults:
        print(f"store_origin: {fault}", file=sys.stderr)
    if faults:
        return 1
    print("store_origin: the store answers under an origin of its own")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
