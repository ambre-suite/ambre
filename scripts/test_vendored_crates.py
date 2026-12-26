#!/usr/bin/env python3
"""What `vendored_crates.py` refuses, and what it lets through.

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
from dataclasses import replace
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import vendored_crates as vc  # noqa: E402  -- the module under test

RELEASE = "naga-28.0.0"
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
            info = tarfile.TarInfo(f"{RELEASE}/{name}")
            info.size = len(data)
            archive.addfile(info, io.BytesIO(data))
    return out.getvalue()


class VendoredCrateTest(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        root = Path(self.tmp.name)
        self.crate = root / f"{RELEASE}.crate"
        self.crate.write_bytes(tarball(PUBLISHED))
        self.vendor = root / "naga"
        for name, data in vc.crate_files(self.crate.read_bytes()).items():
            target = self.vendor / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
        (self.vendor / "src/proc/mod.rs").write_bytes(b"fn one() {}\nfn patched() {}\nfn three() {}\n")
        (self.vendor / "PATCH.md").write_text("# Patched copy\n")
        (self.vendor / vc.PATCH).write_text(vc.write_patch(self.vendor, self.crate))
        data = self.crate.read_bytes()
        self.pins = vc.Crate(
            name="naga",
            version="28.0.0",
            sha256=hashlib.sha256(data).hexdigest(),
            pristine=vc.tree_digest(vc.crate_files(data)),
        )

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def faults(self, tarball_path: Path | None = None) -> list[str]:
        return vc.check(self.vendor, self.pins, tarball_path)

    def test_the_copy_with_its_patch_passes(self) -> None:
        self.assertEqual(self.faults(), [])
        self.assertEqual(self.faults(self.crate), [])

    def test_the_patch_holds_the_change_alone(self) -> None:
        patch = (self.vendor / vc.PATCH).read_text()
        self.assertIn("-fn two() {}", patch)
        self.assertIn("+fn patched() {}", patch)
        self.assertNotIn("CHANGELOG", patch)

    def test_a_byte_outside_the_patch_fails(self) -> None:
        (self.vendor / "src/lib.rs").write_bytes(b"pub mod proc;\npub mod extra;\n")
        self.assertTrue(any("not naga-28.0.0 as published" in f for f in self.faults()))

    def test_an_added_file_fails(self) -> None:
        (self.vendor / "src/extra.rs").write_bytes(b"fn extra() {}\n")
        self.assertTrue(any("as published" in f for f in self.faults()))

    def test_a_file_the_patch_creates_passes(self) -> None:
        (self.vendor / "LICENSE").write_bytes(b"MIT License\n")
        (self.vendor / vc.PATCH).write_text(vc.write_patch(self.vendor, self.crate))
        self.assertIn("--- /dev/null", (self.vendor / vc.PATCH).read_text())
        self.assertEqual(self.faults(self.crate), [])

    def test_a_missing_file_fails(self) -> None:
        (self.vendor / "Cargo.toml").unlink()
        self.assertTrue(any("as published" in f for f in self.faults()))

    def test_a_dropped_file_fails(self) -> None:
        (self.vendor / "CHANGELOG.md").write_bytes(PUBLISHED["CHANGELOG.md"])
        self.assertTrue(any("a file the copy leaves out" in f for f in self.faults()))

    def test_a_missing_patch_fails(self) -> None:
        (self.vendor / vc.PATCH).unlink()
        self.assertTrue(any("is missing" in f for f in self.faults()))

    def test_a_patch_that_does_not_reverse_fails(self) -> None:
        (self.vendor / "src/proc/mod.rs").write_bytes(b"fn one() {}\nfn other() {}\nfn three() {}\n")
        self.assertTrue(any("does not reverse" in f for f in self.faults()))

    def test_a_tarball_off_its_checksum_fails(self) -> None:
        forged = replace(self.pins, sha256="00" * 32)
        self.assertTrue(any("its checksum" in f for f in vc.check(self.vendor, forged, self.crate)))

    def test_a_forged_digest_fails_against_the_tarball(self) -> None:
        forged = replace(self.pins, pristine="11" * 32)
        faults = vc.check(self.vendor, forged, self.crate)
        self.assertTrue(any("do not hash to" in f for f in faults))

    def test_a_patched_copy_outside_the_table_fails(self) -> None:
        root = self.vendor.parent
        self.assertEqual(vc.unlisted(root, (self.pins,)), [])
        self.assertTrue(any("does not name" in f for f in vc.unlisted(root, ())))


class RepositoryTest(unittest.TestCase):
    def test_each_vendored_crate_matches_its_pins(self) -> None:
        self.assertEqual(vc.unlisted(vc.VENDOR, vc.CRATES), [])
        for crate in vc.CRATES:
            self.assertEqual(vc.check(vc.VENDOR / crate.name, crate, None), [], crate.name)


if __name__ == "__main__":
    unittest.main()
