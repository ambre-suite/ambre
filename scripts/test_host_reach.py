"""Tests of `scripts/host_reach.py`: what the TURN server and the web server reach."""

from __future__ import annotations

import hashlib
import hmac
import ipaddress
import socket
import struct
import sys
import threading
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import host_reach as hr  # noqa: E402

COTURN = {
    "image": "coturn/coturn:4.19.2-alpine@sha256:" + "0" * 64,
    "command": ["-n", "--no-tcp-relay", hr.ALLOWED, *(f"--denied-peer-ip={r}" for r in hr.DENIED)],
}


def compose(service: dict) -> dict:
    return {"services": {"coturn": service}}


class Coturn(unittest.TestCase):
    def test_a_server_that_refuses_each_range_holds(self) -> None:
        self.assertEqual(hr.coturn_faults(compose(COTURN)), [])

    def test_the_stack_holds(self) -> None:
        self.assertEqual(hr.lint(), [])

    def test_each_range_left_out_is_a_fault(self) -> None:
        for denied in hr.DENIED:
            with self.subTest(range=denied):
                command = [a for a in COTURN["command"] if a != f"--denied-peer-ip={denied}"]
                self.assertEqual(
                    hr.coturn_faults(compose({**COTURN, "command": command})),
                    [f"coturn admits the range {denied}"],
                )

    def test_a_tcp_relay_is_a_fault(self) -> None:
        command = [a for a in COTURN["command"] if a != "--no-tcp-relay"]
        self.assertEqual(len(hr.coturn_faults(compose({**COTURN, "command": command}))), 1)

    def test_a_second_allowed_peer_is_a_fault(self) -> None:
        command = [*COTURN["command"], "--allowed-peer-ip=10.0.0.5"]
        self.assertEqual(len(hr.coturn_faults(compose({**COTURN, "command": command}))), 1)

    def test_a_release_before_the_mapped_fix_is_a_fault(self) -> None:
        old = {**COTURN, "image": "coturn/coturn:4.7.0-alpine@sha256:" + "0" * 64}
        self.assertEqual(len(hr.coturn_faults(compose(old))), 1)


class Admin(unittest.TestCase):
    def test_admin_off_in_the_global_options_holds(self) -> None:
        self.assertEqual(hr.admin_faults("x", "{\n\tadmin off\n\thttp_port 80\n}\nsite {\n}\n"), [])

    def test_admin_off_inside_a_site_is_a_fault(self) -> None:
        self.assertEqual(len(hr.admin_faults("x", "{\n\thttp_port 80\n}\nsite {\n\tadmin off\n}\n")), 1)

    def test_no_global_options_is_a_fault(self) -> None:
        self.assertEqual(len(hr.admin_faults("x", "site {\n}\n")), 1)


def peer_of(value: bytes, txid: bytes) -> str:
    """The address an XOR-PEER-ADDRESS names."""
    family = value[1]
    mask = struct.pack("!I", hr.MAGIC) + (txid if family == 2 else b"")
    return str(ipaddress.ip_address(bytes(b ^ m for b, m in zip(value[4:], mask))))


def serve(sock: socket.socket, secret: str, granted: set[str]) -> None:
    """A TURN server of one connection: it asks a credential, then grants `granted` alone."""
    realm, nonce = b"page.test", b"n0nce"
    while True:
        head = sock.recv(20, socket.MSG_WAITALL)
        if len(head) < 20:
            return
        kind, length = struct.unpack("!HH", head[:4])
        body = sock.recv(length, socket.MSG_WAITALL)
        _, txid, attrs = hr.parse(head + body)
        reply = []
        if hr.INTEGRITY not in attrs:
            code = 401
            reply = [hr.attribute(hr.REALM, realm), hr.attribute(hr.NONCE, nonce)]
        else:
            user = attrs[hr.USERNAME]
            password = __import__("base64").b64encode(hmac.new(secret.encode(), user, hashlib.sha1).digest())
            key = hashlib.md5(user + b":" + realm + b":" + password).digest()
            signed = head[:2] + struct.pack("!H", length) + head[4:] + body[: length - 24]
            ok = hmac.new(key, signed, hashlib.sha1).digest() == attrs[hr.INTEGRITY]
            if not ok:
                code = 401
            elif kind == hr.CREATE_PERMISSION:
                code = 0 if peer_of(attrs[hr.PEER], txid) in granted else 403
            else:
                code = 0
        if code:
            value = struct.pack("!HBB", 0, code // 100, code % 100) + b"no"
            sock.sendall(hr.message(kind | hr.ERROR, txid, [hr.attribute(hr.ERROR_CODE, value), *reply]))
        else:
            sock.sendall(hr.message(kind | hr.SUCCESS, txid, []))


def run(granted: set[str], secret: str = "s3cret") -> list[str]:
    client, server = socket.socketpair()
    thread = threading.Thread(target=serve, args=(server, "s3cret", granted), daemon=True)
    thread.start()
    with client:
        try:
            return hr.probe_faults(hr.Turn(client), secret, "203.0.113.7", 1_800_000_000)
        finally:
            client.shutdown(socket.SHUT_RDWR)
            server.close()


class Probe(unittest.TestCase):
    def test_a_server_that_grants_the_sfu_alone_holds(self) -> None:
        self.assertEqual(run({"203.0.113.7"}), [])

    def test_each_private_peer_granted_is_a_fault(self) -> None:
        for peer in hr.PROBED:
            with self.subTest(peer=peer):
                self.assertEqual(
                    run({"203.0.113.7", peer}), [f"the TURN server grants a permission toward {peer}"]
                )

    def test_a_server_that_refuses_everything_is_a_fault(self) -> None:
        self.assertEqual(run(set()), ["the TURN server refuses 203.0.113.7, the media address of the SFU"])

    def test_a_wrong_secret_ends_in_a_refused_allocation(self) -> None:
        with self.assertRaises(hr.ReachError):
            run({"203.0.113.7"}, secret="other")


if __name__ == "__main__":
    unittest.main()
