#!/usr/bin/env python3
"""What the TURN server and the web server of the self-hosted stack reach.

The TURN server runs on the network of the host. A peer of its choice puts a
caller in the private networks of the host: the relay off its proxy, the
stores, the metadata service of a cloud (audit `W602`). The web server keeps
an admin interface that loads any configuration a local process posts (audit
`W611`).

`lint` reads `deploy/compose/compose.yml`, `deploy/compose/Caddyfile`,
`deploy/compose/nginx.conf` and the web server of `deploy/chart/`, and fails on each of these:

* a TURN server that relays over TCP, or leaves out one range of `DENIED`
  (`SRV-396`);
* a TURN server that admits a peer other than the public address of the host;
* a TURN image older than `MIN_COTURN`, whose loopback refusal an IPv4-mapped
  IPv6 peer passes (CVE-2026-27624, CVE-2026-53450);
* a web server whose global options keep the admin interface (`SRV-397`);
* a TLS front that sends a hello with no server name to TURN, or plain TCP to
  the page, or a web server that holds no certificate for such a hello
  (`SRV-416`).

`probe HOST:PORT SECRET ALLOWED` runs against the TURN server of a running
stack. It allocates a relay under a credential of `SECRET`, as the SFU issues
one. It then asks a permission for each peer of `PROBED`, and fails on one the
server grants. It fails too when the server refuses `ALLOWED`, the media
address of the SFU, so a server that refuses everything is no pass.

`front HOST:PORT` runs against the TLS front of a running stack. It opens a
TLS session that names no server, as a browser does toward an address, and
fails unless the handshake completes (`SRV-416`).

Usage: host_reach.py lint | probe <host:port> <secret> <allowed peer> | front <host:port>.
"""

from __future__ import annotations

import base64
import hashlib
import hmac
import ipaddress
import os
import re
import socket
import ssl
import struct
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
COMPOSE = ROOT / "deploy/compose/compose.yml"
CADDYFILE = ROOT / "deploy/compose/Caddyfile"
FRONT = ROOT / "deploy/compose/nginx.conf"
CHART_WEB = ROOT / "deploy/chart/ambre/templates/web.yaml"

# Each range the TURN server refuses as a peer: the private, shared,
# loopback, link-local, reserved and multicast blocks, and the IPv6 forms
# that reach them, mapped and translated ones included (`SRV-396`).
DENIED = (
    "0.0.0.0-0.255.255.255",
    "10.0.0.0-10.255.255.255",
    "100.64.0.0-100.127.255.255",
    "127.0.0.0-127.255.255.255",
    "169.254.0.0-169.254.255.255",
    "172.16.0.0-172.31.255.255",
    "192.0.0.0-192.0.0.255",
    "192.168.0.0-192.168.255.255",
    "198.18.0.0-198.19.255.255",
    "224.0.0.0-255.255.255.255",
    "::-::1",
    "::ffff:0.0.0.0-::ffff:255.255.255.255",
    "64:ff9b::-64:ff9b::ffff:ffff",
    "fc00::-fdff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
    "fe80::-febf:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
)
# The first coturn release whose refusal holds against a mapped peer.
MIN_COTURN = (4, 13, 0)
# The one peer the TURN server admits: the media address of the SFU.
ALLOWED = "--allowed-peer-ip=${AMBRE_PUBLIC_IP}"
# What the probe asks, and must find refused: the metadata service of a
# cloud, a bridge of Docker, two private networks and a mapped private one.
PROBED = ("169.254.169.254", "172.17.0.1", "10.0.0.1", "192.168.1.1", "::ffff:10.0.0.1")

# The variable the front routes on: the protocol a TLS hello offers, empty for
# any other first bytes. The server name would be empty both for TURN and for
# a hello to an address, which names no server (RFC 6066, section 3).
ROUTED_ON = "$ssl_preread_protocol"
# The inner listeners of the front: the page, and TURN.
PAGE_LISTENER, TURN_LISTENER = "127.0.0.1:8444", "127.0.0.1:8445"

# STUN (RFC 8489) and TURN (RFC 8656), as the probe speaks them.
MAGIC = 0x2112A442
ALLOCATE, CREATE_PERMISSION = 0x0003, 0x0008
SUCCESS, ERROR = 0x0100, 0x0110
USERNAME, INTEGRITY, ERROR_CODE, REALM, NONCE = 0x0006, 0x0008, 0x0009, 0x0014, 0x0015
PEER, TRANSPORT = 0x0012, 0x0019
UDP = 17


class ReachError(Exception):
    """A TURN exchange that ended before an answer."""


def coturn_faults(compose: dict) -> list[str]:
    """The faults of the TURN server of a compose file."""
    service = compose.get("services", {}).get("coturn")
    if service is None:
        return ["the compose file runs no coturn"]
    faults: list[str] = []
    command = [str(arg) for arg in service.get("command", [])]
    if "--no-tcp-relay" not in command:
        faults.append("coturn relays over TCP: --no-tcp-relay is missing")
    denied = {arg.removeprefix("--denied-peer-ip=") for arg in command if arg.startswith("--denied-peer-ip=")}
    faults += [f"coturn admits the range {r}" for r in DENIED if r not in denied]
    allowed = [arg for arg in command if arg.startswith("--allowed-peer-ip=")]
    if allowed != [ALLOWED]:
        faults.append(f"coturn admits {allowed or 'no peer'}, not the public address alone")
    match = re.match(r"coturn/coturn:(\d+)\.(\d+)\.(\d+)", str(service.get("image", "")))
    if match is None or tuple(int(n) for n in match.groups()) < MIN_COTURN:
        faults.append(f"coturn image {service.get('image')} is older than {'.'.join(map(str, MIN_COTURN))}")
    return faults


def global_options(text: str) -> list[str]:
    """The lines of the global options block of a Caddyfile: the first block with no address."""
    lines = [line.strip() for line in text.splitlines()]
    body: list[str] = []
    depth = 0
    for line in lines:
        if not line or line.startswith("#"):
            continue
        if depth == 0:
            if line != "{":
                return []
        elif depth == 1 and line == "}":
            return body
        else:
            body.append(line)
        depth += line.count("{") - line.count("}")
    return body


def admin_faults(name: str, text: str) -> list[str]:
    """The fault of a web server that keeps its admin interface."""
    return [] if "admin off" in global_options(text) else [f"{name} keeps the admin interface of Caddy"]


def front_faults(text: str) -> list[str]:
    """The faults of the routing map of the TLS front (`SRV-416`)."""
    match = re.search(r"map\s+(\S+)\s+\$ambre_inner\s*\{([^}]*)\}", text)
    if match is None:
        return ["the front routes on no map of $ambre_inner"]
    key, body = match.groups()
    if key != ROUTED_ON:
        return [f"the front routes on {key}, not {ROUTED_ON}: a hello with no server name reaches TURN"]
    lines = (raw.strip().rstrip(";") for raw in body.splitlines())
    routes = dict(line.split(None, 1) for line in lines if line and not line.startswith("#"))
    faults: list[str] = []
    turn = routes.get('""')
    if turn != TURN_LISTENER:
        faults.append(f"the front sends plain TCP to {turn}, not to TURN")
    if routes.get("default") != PAGE_LISTENER:
        faults.append(f"the front sends a TLS hello to {routes.get('default')}, not to the page")
    return faults


def sni_faults(name: str, text: str) -> list[str]:
    """The fault of a web server that holds no certificate for a hello with no server name."""
    options = global_options(text)
    return [] if any(line.startswith("default_sni ") for line in options) else [f"{name} names no default_sni"]


def chart_caddyfile(template: str) -> str:
    """The Caddyfile of the chart template, unindented, as the ConfigMap holds it."""
    _, _, after = template.partition("Caddyfile: |\n")
    return "\n".join(line[4:] for line in after.splitlines())


def lint() -> list[str]:
    """Every fault of the stack against the rules of this script."""
    try:
        import yaml
    except ImportError:  # pragma: no cover - the message is the whole behaviour
        sys.exit("host_reach.py lint needs PyYAML: install python3-yaml")
    return (
        coturn_faults(yaml.safe_load(COMPOSE.read_text(encoding="utf-8")))
        + admin_faults("deploy/compose/Caddyfile", CADDYFILE.read_text(encoding="utf-8"))
        + front_faults(FRONT.read_text(encoding="utf-8"))
        + sni_faults("deploy/compose/Caddyfile", CADDYFILE.read_text(encoding="utf-8"))
        + admin_faults("the chart web server", chart_caddyfile(CHART_WEB.read_text(encoding="utf-8")))
    )


def attribute(kind: int, value: bytes) -> bytes:
    """One STUN attribute, padded to four bytes."""
    return struct.pack("!HH", kind, len(value)) + value + bytes(-len(value) % 4)


def message(kind: int, txid: bytes, attributes: list[bytes], key: bytes | None = None) -> bytes:
    """A STUN message, closed by a MESSAGE-INTEGRITY under `key` when one is given."""
    body = b"".join(attributes)
    if key is None:
        return struct.pack("!HHI", kind, len(body), MAGIC) + txid + body
    head = struct.pack("!HHI", kind, len(body) + 24, MAGIC) + txid
    digest = hmac.new(key, head + body, hashlib.sha1).digest()
    return head + body + attribute(INTEGRITY, digest)


def parse(data: bytes) -> tuple[int, bytes, dict[int, bytes]]:
    """The type, the transaction id and the attributes of one STUN message."""
    kind, length, magic = struct.unpack("!HHI", data[:8])
    if magic != MAGIC:
        raise ReachError("an answer that is no STUN message")
    attrs: dict[int, bytes] = {}
    at = 20
    while at < 20 + length:
        a_kind, a_len = struct.unpack("!HH", data[at : at + 4])
        attrs.setdefault(a_kind, data[at + 4 : at + 4 + a_len])
        at += 4 + a_len + (-a_len % 4)
    return kind, data[8:20], attrs


def error_code(attrs: dict[int, bytes]) -> int:
    """The code an ERROR-CODE attribute carries, or 0 with none."""
    value = attrs.get(ERROR_CODE, b"")
    return (value[2] & 0x07) * 100 + value[3] if len(value) >= 4 else 0


def xor_peer(address: str, txid: bytes) -> bytes:
    """The value of an XOR-PEER-ADDRESS for `address`, on port 3481."""
    ip = ipaddress.ip_address(address)
    port = 3481 ^ (MAGIC >> 16)
    mask = struct.pack("!I", MAGIC) + (txid if ip.version == 6 else b"")
    packed = bytes(b ^ m for b, m in zip(ip.packed, mask))
    return struct.pack("!BBH", 0, 1 if ip.version == 4 else 2, port) + packed


def credential(secret: str, now: float) -> tuple[str, str]:
    """A TURN user and password under the shared secret, as the SFU issues one."""
    user = f"{int(now) + 600}:probe"
    password = base64.b64encode(hmac.new(secret.encode(), user.encode(), hashlib.sha1).digest()).decode()
    return user, password


class Turn:
    """One TCP connection to a TURN server, with the long-term credential it asks."""

    def __init__(self, sock: socket.socket) -> None:
        self.sock = sock
        self.key: bytes | None = None
        self.auth: list[bytes] = []

    def exchange(
        self, kind: int, attributes: list[bytes], txid: bytes | None = None
    ) -> tuple[int, dict[int, bytes]]:
        """Sends one request, and reads its answer: its class bits and its attributes."""
        txid = txid or os.urandom(12)
        self.sock.sendall(message(kind, txid, [*attributes, *self.auth], self.key))
        head = self.read(20)
        _, length = struct.unpack("!HH", head[:4])
        answer_kind, answer_txid, attrs = parse(head + self.read(length))
        if answer_txid != txid:
            raise ReachError("an answer to another request")
        return answer_kind & 0x0110, attrs

    def read(self, count: int) -> bytes:
        data = b""
        while len(data) < count:
            chunk = self.sock.recv(count - len(data))
            if not chunk:
                raise ReachError("the TURN server closed the connection")
            data += chunk
        return data

    def allocate(self, user: str, password: str) -> None:
        """Allocates a UDP relay: one refusal names the realm, the second ask signs."""
        transport = attribute(TRANSPORT, bytes([UDP, 0, 0, 0]))
        kind, attrs = self.exchange(ALLOCATE, [transport])
        if kind == ERROR and error_code(attrs) == 401:
            realm, nonce = attrs.get(REALM, b""), attrs.get(NONCE, b"")
            self.key = hashlib.md5(user.encode() + b":" + realm + b":" + password.encode()).digest()
            self.auth = [attribute(USERNAME, user.encode()), attribute(REALM, realm), attribute(NONCE, nonce)]
            kind, attrs = self.exchange(ALLOCATE, [transport])
        if kind != SUCCESS:
            raise ReachError(f"the TURN server refused the allocation: {error_code(attrs)}")

    def permits(self, peer: str) -> bool:
        """Whether the server grants a permission toward `peer`."""
        # An IPv6 peer is masked with the id of its own request.
        txid = os.urandom(12)
        kind, _ = self.exchange(CREATE_PERMISSION, [attribute(PEER, xor_peer(peer, txid))], txid)
        return kind == SUCCESS


def probe_faults(turn: Turn, secret: str, allowed: str, now: float) -> list[str]:
    """The faults of a TURN server: a probed peer it grants, or the allowed one it refuses."""
    turn.allocate(*credential(secret, now))
    faults = [f"the TURN server grants a permission toward {peer}" for peer in PROBED if turn.permits(peer)]
    if not turn.permits(allowed):
        faults.append(f"the TURN server refuses {allowed}, the media address of the SFU")
    return faults


def front_probe_faults(host: str, port: int) -> list[str]:
    """The fault of a front that completes no TLS handshake for a hello with no server name."""
    context = ssl.create_default_context()
    # The stack under test holds a certificate of its own authority: the
    # probe asks that a handshake completes, and trusts nothing it reads.
    context.check_hostname = False
    context.verify_mode = ssl.CERT_NONE
    try:
        with socket.create_connection((host, port), timeout=10) as sock:
            with context.wrap_socket(sock, server_hostname=None):
                return []
    except (OSError, ssl.SSLError) as error:
        return [f"a TLS hello with no server name to {host}:{port} ends in {error}"]


def main(argv: list[str]) -> int:
    if argv == ["lint"]:
        faults = lint()
    elif len(argv) == 4 and argv[0] == "probe":
        host, _, port = argv[1].rpartition(":")
        try:
            with socket.create_connection((host, int(port)), timeout=10) as sock:
                faults = probe_faults(Turn(sock), argv[2], argv[3], time.time())
        except (OSError, ReachError) as error:
            faults = [f"{argv[1]}: {error}"]
    elif len(argv) == 2 and argv[0] == "front":
        host, _, port = argv[1].rpartition(":")
        faults = front_probe_faults(host, int(port))
    else:
        print("usage: host_reach.py lint | probe <host:port> <secret> <allowed peer> | front <host:port>", file=sys.stderr)
        return 2
    for fault in faults:
        print(f"host_reach: {fault}", file=sys.stderr)
    if faults:
        return 1
    print("host_reach: the TURN server and the web server reach no private address")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
