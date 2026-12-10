#!/usr/bin/env python3
"""What `vendor_naga.py` refuses, and what it lets through.

Each test builds a small crate tarball and a vendored copy of it with one
patch, plants one breach, and asserts the fault, so a gate that reads
nothing fails here.

Run: `just test-scripts`, or `python3 -m unittest discover -s scripts`.
"""

from __future__ import annotations

import hashlib
import io
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import vendor_naga as vn  # noqa: E402  -- the module under test

PUBLISHED = {
    "Cargo.toml": b'[package]\nname = "naga"\n',
    "src/lib.rs": b"pub mod proc;\n",
    "src/proc/mod.rs": b"fn one() {}\nfn two() {}\nfn three() {}\n",
    "CHANGELOG.md": b"# Change log\n",
    ".cargo_vcs_info.json": b"{}\n",
}


def tarball(files: dict[str, bytes]) -> bytes:
    """A `.crate` tarball whose files sit under `naga-28.0.0/`."""
    out = io.BytesIO()
    with tarfile.open(fileobj=out, mode="w:gz") as archive:
        for name, data in files.items():
            info = tarfile.TarInfo(f"{vn.CRATE}/{name}")
            info.size = len(data)
            archive.addfile(info, io.BytesIO(data))
    return out.getvalue()


class VendorNagaTest(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        root = Path(self.tmp.name)
        self.crate = root / f"{vn.CRATE}.crate"
        self.crate.write_bytes(tarball(PUBLISHED))
        self.vendor = root / "naga"
        for name, data in vn.crate_files(self.crate.read_bytes()).items():
            target = self.vendor / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
        (self.vendor / "src/proc/mod.rs").write_bytes(b"fn one() {}\nfn patched() {}\nfn three() {}\n")
        (self.vendor / "PATCH.md").write_text("# Patched copy\n")
        (self.vendor / vn.PATCH).write_text(vn.write_patch(self.vendor, self.crate))
        self.digest = vn.tree_digest(vn.crate_files(self.crate.read_bytes()))
        sha = hashlib.sha256(self.crate.read_bytes()).hexdigest()
        self.pin = mock.patch.object(vn, "CRATE_SHA256", sha)
        self.pin.start()

    def tearDown(self) -> None:
        self.pin.stop()
        self.tmp.cleanup()

    def faults(self, tarball_path: Path | None = None) -> list[str]:
        return vn.check(self.vendor, self.digest, tarball_path)

    def test_the_copy_with_its_patch_passes(self) -> None:
        self.assertEqual(self.faults(), [])
        self.assertEqual(self.faults(self.crate), [])

    def test_the_patch_holds_the_change_alone(self) -> None:
        patch = (self.vendor / vn.PATCH).read_text()
        self.assertIn("-fn two() {}", patch)
        self.assertIn("+fn patched() {}", patch)
        self.assertNotIn("CHANGELOG", patch)

    def test_a_byte_outside_the_patch_fails(self) -> None:
        (self.vendor / "src/lib.rs").write_bytes(b"pub mod proc;\npub mod extra;\n")
        self.assertTrue(any("not naga-28.0.0 as published" in f for f in self.faults()))

    def test_an_added_file_fails(self) -> None:
        (self.vendor / "src/extra.rs").write_bytes(b"fn extra() {}\n")
        self.assertTrue(any("as published" in f for f in self.faults()))

    def test_a_missing_file_fails(self) -> None:
        (self.vendor / "Cargo.toml").unlink()
        self.assertTrue(any("as published" in f for f in self.faults()))

    def test_a_dropped_file_fails(self) -> None:
        (self.vendor / "CHANGELOG.md").write_bytes(PUBLISHED["CHANGELOG.md"])
        self.assertTrue(any("a file the copy leaves out" in f for f in self.faults()))

    def test_a_missing_patch_fails(self) -> None:
        (self.vendor / vn.PATCH).unlink()
        self.assertTrue(any("is missing" in f for f in self.faults()))

    def test_a_patch_that_does_not_reverse_fails(self) -> None:
        (self.vendor / "src/proc/mod.rs").write_bytes(b"fn one() {}\nfn other() {}\nfn three() {}\n")
        self.assertTrue(any("does not reverse" in f for f in self.faults()))

    def test_a_tarball_off_its_checksum_fails(self) -> None:
        with mock.patch.object(vn, "CRATE_SHA256", "00" * 32):
            self.assertTrue(any("its checksum" in f for f in self.faults(self.crate)))

    def test_a_forged_digest_fails_against_the_tarball(self) -> None:
        faults = vn.check(self.vendor, "11" * 32, self.crate)
        self.assertTrue(any("do not hash to" in f for f in faults))


class RepositoryTest(unittest.TestCase):
    def test_the_vendored_naga_matches_its_pins(self) -> None:
        self.assertEqual(vn.check(vn.VENDOR, vn.PRISTINE_DIGEST, None), [])


if __name__ == "__main__":
    unittest.main()
