#!/usr/bin/env python3
"""What `ci_cache.py` keeps of `target/`, and what it dates.

`prune` must keep each dependency and each crate of `std`, which `rust-cache`
would delete, and must drop the workspace's own artifacts at any depth. `pin`
must date the whole tree it is given. Both run on a temporary tree. `purge` runs
against records in the shape the REST API of GitHub documents, and against a
recorded sequence of calls: no test reaches the network.

Run: `just test-scripts`, or `python3 -m unittest discover -s scripts`.
"""

from __future__ import annotations

import contextlib
import io
import os
import subprocess
import sys
import tempfile
import unittest
import unittest.mock
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import ci_cache  # noqa: E402  -- the module under test

HASH = "0123456789abcdef"

METADATA = {
    "packages": [
        {
            "name": "ambre-core",
            "targets": [{"name": "ambre_core"}, {"name": "model_props"}],
        }
    ]
}


def touch(path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("")


class Prune(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.target = Path(self.tmp.name)
        self.names = ci_cache.workspace_names(METADATA)

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def tree(self, profile: str) -> Path:
        base = self.target / profile
        touch(base / "deps" / f"libstd-{HASH}.rlib")
        touch(base / "deps" / f"libcore-{HASH}.rmeta")
        touch(base / "deps" / f"libserde-{HASH}.rlib")
        touch(base / "deps" / f"libambre_core-{HASH}.rlib")
        touch(base / "deps" / f"ambre_core-{HASH}.d")
        touch(base / "deps" / f"model_props-{HASH}")
        touch(base / ".fingerprint" / f"std-{HASH}" / "lib-std")
        touch(base / ".fingerprint" / f"ambre-core-{HASH}" / "lib-ambre_core")
        touch(base / "build" / f"serde-{HASH}" / "output")
        touch(base / "build" / f"ambre-core-{HASH}" / "output")
        touch(base / "incremental" / "x" / "y")
        touch(base / "ambre-server")
        return base

    def test_std_and_the_dependencies_stay(self) -> None:
        base = self.tree("debug")
        ci_cache.prune(self.target, self.names)
        for kept in (
            f"deps/libstd-{HASH}.rlib",
            f"deps/libcore-{HASH}.rmeta",
            f"deps/libserde-{HASH}.rlib",
            f".fingerprint/std-{HASH}",
            f"build/serde-{HASH}",
        ):
            with self.subTest(kept=kept):
                self.assertTrue((base / kept).exists())

    def test_the_workspace_artifacts_go(self) -> None:
        base = self.tree("debug")
        ci_cache.prune(self.target, self.names)
        for gone in (
            f"deps/libambre_core-{HASH}.rlib",
            f"deps/ambre_core-{HASH}.d",
            f"deps/model_props-{HASH}",
            f".fingerprint/ambre-core-{HASH}",
            f"build/ambre-core-{HASH}",
            "incremental",
            "ambre-server",
        ):
            with self.subTest(gone=gone):
                self.assertFalse((base / gone).exists())

    def test_a_target_triple_is_pruned_as_the_host(self) -> None:
        base = self.tree("wasm32-unknown-unknown/debug")
        ci_cache.prune(self.target, self.names)
        self.assertTrue((base / "deps" / f"libstd-{HASH}.rlib").exists())
        self.assertFalse((base / "deps" / f"libambre_core-{HASH}.rlib").exists())

    def test_the_build_directory_layout_is_read_by_package(self) -> None:
        base = self.target / "debug"
        touch(base / "build" / "std" / HASH / "out" / f"libstd-{HASH}.rlib")
        touch(base / "build" / "serde" / HASH / "fingerprint" / "lib-serde")
        touch(base / "build" / "ambre-core" / HASH / "out" / f"model_props-{HASH}")
        ci_cache.prune(self.target, self.names)
        self.assertTrue((base / "build" / "std" / HASH).exists())
        self.assertTrue((base / "build" / "serde" / HASH).exists())
        self.assertFalse((base / "build" / "ambre-core").exists())

    def test_loose_files_go_and_the_tag_stays(self) -> None:
        touch(self.target / "CACHEDIR.TAG")
        touch(self.target / "specs" / "ambre-contract-index.json")
        ci_cache.prune(self.target, self.names)
        self.assertTrue((self.target / "CACHEDIR.TAG").exists())
        self.assertFalse((self.target / "specs" / "ambre-contract-index.json").exists())

    def test_a_name_without_a_hash_is_read_whole(self) -> None:
        self.assertEqual(ci_cache.crate_of("ambre-core"), "ambre-core")
        self.assertEqual(ci_cache.crate_of(f"libambre_core-{HASH}.rlib"), "libambre_core")

    def test_a_dependency_named_like_a_prefix_stays(self) -> None:
        base = self.target / "debug"
        touch(base / "deps" / f"libambre-{HASH}.rlib")
        ci_cache.prune(self.target, self.names)
        self.assertTrue((base / "deps" / f"libambre-{HASH}.rlib").exists())


class Pin(unittest.TestCase):
    def test_every_entry_is_dated(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tree = Path(tmp)
            touch(tree / "core" / "src" / "lib.rs")
            touch(tree / "std" / "Cargo.toml")
            count = ci_cache.pin(tree, 1000)
            self.assertEqual(count, 5)
            for path in tree.rglob("*"):
                with self.subTest(path=path):
                    self.assertEqual(int(os.stat(path).st_mtime), 1000)

    def test_a_missing_tree_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp, self.assertRaises(SystemExit):
            ci_cache.pin(Path(tmp) / "absent")


WORKFLOW = """\
env:
  CACHE_WRITE: x
  CARGO_PROFILE_DEV_DEBUG: '0'

jobs:
  test-native:
    runs-on: ubuntu-latest
    steps:
      - name: Keep the pinned toolchain alone
        run: just ci-cache keep-pinned
      - uses: Swatinem/rust-cache@0123 # v2
        with:
          shared-key: host-test
          save-if: ${{ env.CACHE_WRITE == 'true' }}
  test-sim:
    steps:
      - name: Keep the pinned toolchain alone
        run: just ci-cache keep-pinned
      - uses: Swatinem/rust-cache@0123 # v2
        with:
          shared-key: host-test
          save-if: false
  mutants-diff:
    if: github.event_name == 'pull_request'
    steps:
      - name: Keep the pinned toolchain alone
        run: just ci-cache keep-pinned
      - uses: Swatinem/rust-cache@0123 # v2
        with:
          shared-key: host-test
          save-if: false
"""


class Check(unittest.TestCase):
    def test_the_shared_workflow_passes(self) -> None:
        self.assertEqual(ci_cache.breaches(WORKFLOW), [])

    def test_the_workflow_of_the_repository_passes(self) -> None:
        self.assertEqual(ci_cache.breaches(ci_cache.WORKFLOW.read_text(encoding="utf-8")), [])

    def test_a_job_key_is_refused(self) -> None:
        text = WORKFLOW.replace("shared-key: host-test\n          save-if: false",
                                "key: test-sim\n          save-if: false", 1)
        self.assertTrue(any("`key` adds the job id" in b for b in ci_cache.breaches(text)))

    def test_two_writers_of_one_family_are_refused(self) -> None:
        text = WORKFLOW.replace("save-if: false", "save-if: true", 1)
        self.assertTrue(any("2 writing steps" in b for b in ci_cache.breaches(text)))

    def test_a_family_with_no_writer_is_refused(self) -> None:
        text = WORKFLOW.replace("save-if: ${{ env.CACHE_WRITE == 'true' }}", "save-if: false")
        self.assertTrue(any("0 writing steps" in b for b in ci_cache.breaches(text)))

    def test_a_family_no_nightly_job_reads_is_refused(self) -> None:
        text = WORKFLOW.replace("  test-native:\n", "  test-native:\n    if: github.event_name == 'pull_request'\n")
        text = text.replace("  test-sim:\n", "  test-sim:\n    if: github.event_name == 'pull_request'\n")
        self.assertTrue(any("no job of the nightly schedule" in b for b in ci_cache.breaches(text)))

    def test_a_folded_condition_that_admits_the_schedule_passes(self) -> None:
        self.assertTrue(ci_cache.runs_on_schedule(
            "always() && (github.event_name != 'push' || github.ref == 'refs/heads/main')"))
        self.assertTrue(ci_cache.runs_on_schedule("github.event_name == 'schedule'"))
        self.assertFalse(ci_cache.runs_on_schedule("github.event_name == 'pull_request'"))

    def test_a_cache_before_keep_pinned_is_refused(self) -> None:
        text = WORKFLOW.replace("        run: just ci-cache keep-pinned\n", "        run: true\n", 1)
        self.assertTrue(any("keep-pinned" in b for b in ci_cache.breaches(text)))

    def test_debug_info_left_on_is_refused(self) -> None:
        text = WORKFLOW.replace("  CARGO_PROFILE_DEV_DEBUG: '0'\n", "")
        self.assertTrue(any("CARGO_PROFILE_DEV_DEBUG" in b for b in ci_cache.breaches(text)))

    def test_a_workflow_with_no_cache_is_refused(self) -> None:
        self.assertEqual(ci_cache.breaches("jobs:\n  a:\n    steps: []\n")[0],
                         "no `rust-cache` step read")


PURGE_JOB = """\
  purge-caches:
    if: always() && github.ref == 'refs/heads/main'
    needs: [test-native, test-sim]
    continue-on-error: true
    permissions:
      contents: read
      actions: write
    steps:
      - uses: actions/checkout@0123 # v7
      - run: python3 scripts/ci_cache.py purge
"""


class CheckPurge(unittest.TestCase):
    """`ARCH-147`: the shape of the one job that deletes entries."""

    def refused(self, old: str, new: str, expected: str) -> None:
        self.assertIn(old, PURGE_JOB)
        found = ci_cache.purge_breaches(WORKFLOW + PURGE_JOB.replace(old, new))
        self.assertEqual(len(found), 1, found)
        self.assertIn(expected, found[0])

    def test_the_planned_job_passes(self) -> None:
        self.assertEqual(ci_cache.purge_breaches(WORKFLOW + PURGE_JOB), [])

    def test_the_workflow_of_the_repository_passes(self) -> None:
        text = ci_cache.WORKFLOW.read_text(encoding="utf-8")
        self.assertEqual(ci_cache.purge_breaches(text), [])

    def test_a_block_list_of_needs_reads_as_a_flow_list(self) -> None:
        listed = "needs:\n      - test-native\n      # The simulation.\n      - test-sim # last"
        text = PURGE_JOB.replace("needs: [test-native, test-sim]", listed)
        self.assertEqual(ci_cache.purge_breaches(WORKFLOW + text), [])

    def test_a_workflow_with_no_purge_or_with_two_is_refused(self) -> None:
        self.assertIn("0 jobs run", ci_cache.purge_breaches(WORKFLOW)[0])
        twice = WORKFLOW + PURGE_JOB + PURGE_JOB.replace("purge-caches", "again")
        self.assertIn("2 jobs run", ci_cache.purge_breaches(twice)[0])

    def test_a_purge_on_another_ref_is_refused(self) -> None:
        self.refused("always() && github.ref == 'refs/heads/main'", "always()", "must run under")

    def test_a_purge_that_skips_a_reader_is_refused(self) -> None:
        self.refused("[test-native, test-sim]", "test-native", "test-sim missing")

    def test_a_purge_that_can_fail_the_run_is_refused(self) -> None:
        self.refused("continue-on-error: true", "timeout-minutes: 5", "continue-on-error")

    def test_a_third_party_action_beside_the_write_token_is_refused(self) -> None:
        self.refused("- uses: actions/checkout@0123", "- uses: taiki-e/install-action@0123",
                     "taiki-e/install-action@0123")

    def test_a_purge_with_no_write_permission_is_refused(self) -> None:
        self.refused("      actions: write\n", "", "0 grants")

    def test_the_write_permission_of_another_job_is_refused(self) -> None:
        text = WORKFLOW.replace("  test-sim:\n",
                                "  test-sim:\n    permissions:\n      actions: write\n")
        self.assertIn("2 grants", ci_cache.purge_breaches(text + PURGE_JOB)[0])
        whole = "permissions: write-all\n" + WORKFLOW + PURGE_JOB
        self.assertIn("write-all", ci_cache.purge_breaches(whole)[0])


def record(id: int, key: str, created: str, ref: str = "refs/heads/main") -> dict:
    """One record of `GET /repos/{repo}/actions/caches`, in the documented shape."""
    return {"id": id, "ref": ref, "key": key, "version": "73885106f58cc52a7df9ec4d4a5622a5",
            "last_accessed_at": created, "created_at": created, "size_in_bytes": 5 << 20}


def run_of(id: int, status: str = "in_progress", event: str = "push") -> dict:
    return {"id": id, "status": status, "event": event, "head_branch": "main"}


OLD, NEW = "2026-12-22T08:16:51.123456700Z", "2026-12-23T08:16:51Z"
MUTANTS = "v1-rust-mutants-Linux-x64-2dea2ce4-"


class Superseded(unittest.TestCase):
    def ids(self, *records: dict) -> list[int]:
        return [e.id for e in ci_cache.superseded([ci_cache.entry_of(r) for r in records])]

    def test_the_older_entries_of_a_family_go_and_the_newest_stays(self) -> None:
        self.assertEqual(self.ids(
            record(3, MUTANTS + "8637ab0d", NEW),
            record(2, MUTANTS + "00000002", OLD),
            record(1, MUTANTS + "00000001", "2026-12-21T01:00:00Z"),
        ), [1, 2])

    def test_a_new_toolchain_stays_in_the_family(self) -> None:
        self.assertEqual(self.ids(
            record(1, "v1-rust-lint-Linux-x64-aaaaaaaa-00000001", OLD),
            record(2, "v1-rust-lint-Linux-x64-bbbbbbbb-00000001", NEW),
        ), [1])

    def test_a_lone_entry_stays_whatever_the_age_of_the_others(self) -> None:
        self.assertEqual(self.ids(
            record(1, "v1-rust-fuzz-Linux-x64-2dea2ce4-11111111", OLD),
            record(2, "v1-rust-test-Linux-x64-2dea2ce4-22222222", OLD),
            record(3, "v1-rust-test-db-Linux-x64-2dea2ce4-22222222", NEW),
            record(4, "v1-rust-fuzz-macOS-arm64-2dea2ce4-11111111", NEW),
        ), [])

    def test_another_ref_neither_goes_nor_replaces_an_entry_of_main(self) -> None:
        self.assertEqual(self.ids(
            record(1, MUTANTS + "00000001", OLD),
            record(2, MUTANTS + "00000002", NEW, ref="refs/pull/7/merge"),
            record(3, MUTANTS + "00000003", "2026-12-01T00:00:00Z", ref="refs/heads/other"),
        ), [])

    def test_a_cache_of_another_kind_stays(self) -> None:
        keys = ("buildkit-blob-1-sha256:ab", "index-devcontainer-1", "wasm-size-1", "wasm-size-2",
                "v0-rust-lint-Linux-x64-2dea2ce4-00000001", "v1-rust-lint",
                "v1-rust-lint-Linux-x64-2dea2ce4")
        records = [record(n, key, when) for n, (key, when) in enumerate(
            (key, when) for key in keys for when in (OLD, NEW))]
        self.assertEqual(self.ids(*records), [])

    def test_a_fraction_of_a_second_orders_two_entries(self) -> None:
        self.assertEqual(self.ids(
            record(1, MUTANTS + "00000001", "2026-12-23T08:16:51.5Z"),
            record(2, MUTANTS + "00000002", "2026-12-23T08:16:51Z"),
        ), [2])


class Purge(unittest.TestCase):
    """The calls of one purge, against a scripted API."""

    def setUp(self) -> None:
        self.runs: list[dict] = [run_of(9)]
        self.caches = [record(1, MUTANTS + "00000001", OLD), record(2, MUTANTS + "00000002", NEW)]
        self.gone: set[int] = set()
        self.deleted: list[int] = []

    def api(self, method: str, path: str) -> dict:
        if method == "DELETE":
            entry = int(path.removeprefix("actions/caches/"))
            if entry in self.gone:
                raise ci_cache.Gone(path)
            self.deleted.append(entry)
            return {}
        self.assertEqual(method, "GET")
        page = int(path.rsplit("page=", 1)[1]) - 1
        if path.startswith("actions/workflows/ci.yml/runs?branch=main&status="):
            status = path.split("status=")[1].split("&")[0]
            held = [r for r in self.runs if r["status"] == status]
            return {"workflow_runs": held[page * 100:(page + 1) * 100]}
        self.assertTrue(path.startswith("actions/caches?ref=refs/heads/main&key=v1-rust-&"), path)
        return {"actions_caches": self.caches[page * 100:(page + 1) * 100]}

    def purge(self) -> int:
        with contextlib.redirect_stdout(io.StringIO()):
            return ci_cache.purge(self.api, 9)

    def test_the_superseded_entry_is_deleted(self) -> None:
        self.assertEqual(self.purge(), 1)
        self.assertEqual(self.deleted, [1])

    def test_an_active_run_of_main_holds_the_purge_back(self) -> None:
        for status in ("in_progress", "queued"):
            self.runs = [run_of(9), run_of(8, status, "schedule")]
            self.assertEqual(self.purge(), 0)
        self.assertEqual(self.deleted, [])

    def test_a_pending_run_and_a_pull_request_hold_nothing_back(self) -> None:
        self.runs = [run_of(9), run_of(10, "pending"), run_of(11, event="pull_request")]
        self.assertEqual(self.purge(), 1)

    def test_an_entry_already_gone_is_passed_over(self) -> None:
        self.caches.insert(0, record(0, MUTANTS + "00000000", "2026-12-20T00:00:00Z"))
        self.gone = {0}
        self.assertEqual(self.purge(), 1)
        self.assertEqual(self.deleted, [1])

    def test_an_entry_of_the_second_page_is_read(self) -> None:
        filler = [record(100 + n, f"v1-rust-f{n}-Linux-x64-2dea2ce4-00000001", OLD)
                  for n in range(100)]
        self.caches = filler + self.caches
        self.assertEqual(self.purge(), 1)
        self.assertEqual(self.deleted, [1])

    def test_off_main_nothing_is_called(self) -> None:
        for env in ({"GITHUB_ACTIONS": "true", "GITHUB_REF": "refs/pull/7/merge"},
                    {"GITHUB_ACTIONS": "", "GITHUB_REF": "refs/heads/main"}):
            with unittest.mock.patch.dict(os.environ, env), \
                    unittest.mock.patch.object(ci_cache, "github") as called, \
                    self.assertRaises(SystemExit):
                ci_cache.main(["purge"])
            called.assert_not_called()

    def test_a_refused_call_stops_the_purge_and_a_404_reads_as_gone(self) -> None:
        for stderr, raised in (("gh: Not Found (HTTP 404)", ci_cache.Gone),
                               ("gh: Resource not accessible (HTTP 403)", SystemExit)):
            answer = subprocess.CompletedProcess([], 1, stdout="", stderr=stderr)
            with unittest.mock.patch.dict(os.environ, {"GITHUB_REPOSITORY": "o/r"}), \
                    unittest.mock.patch.object(ci_cache.subprocess, "run", return_value=answer), \
                    self.assertRaises(raised):
                ci_cache.github("DELETE", "actions/caches/1")


class KeepPinned(unittest.TestCase):
    def test_every_toolchain_but_the_pinned_one_is_a_stray(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in ("nightly-2026-11-11-x86_64-unknown-linux-gnu",
                         "stable-x86_64-unknown-linux-gnu",
                         "nightly-2026-11-110-x86_64-unknown-linux-gnu"):
                (root / name).mkdir()
            strays = [p.name for p in ci_cache.strays(root, "nightly-2026-11-11")]
            self.assertEqual(strays, ["nightly-2026-11-110-x86_64-unknown-linux-gnu",
                                      "stable-x86_64-unknown-linux-gnu"])

    def test_no_toolchain_directory_reads_no_stray(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(ci_cache.strays(Path(tmp) / "absent", "nightly"), [])

    def test_off_a_runner_nothing_is_removed(self) -> None:
        env = {k: v for k, v in os.environ.items() if k != "GITHUB_ACTIONS"}
        with unittest.mock.patch.dict(os.environ, env, clear=True), \
                self.assertRaises(SystemExit):
            ci_cache.main(["keep-pinned"])


class Size(unittest.TestCase):
    def test_the_bytes_of_every_file_are_summed(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "a").write_bytes(b"123")
            (root / "d").mkdir()
            (root / "d" / "b").write_bytes(b"45")
            self.assertEqual(ci_cache.size_of(root), 5)


if __name__ == "__main__":
    unittest.main()
