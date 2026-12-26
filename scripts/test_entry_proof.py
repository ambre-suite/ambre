"""Each refusal of `entry_proof.py`, on a corpus and a crate written here.

The green run proves nothing on its own: a gate that reads nothing and a gate
that is satisfied look alike.
"""

from __future__ import annotations

import tempfile
import unittest
from pathlib import Path
from unittest import mock

import entry_proof as ep

CONTRACT = """# A document

## 1. CONTRACT

| ID | Kind | Statement (RFC 2119) | Sources | Mechanism | Gap | Status |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
{rows}
"""


def rule(rid: str, mechanism: str, status: str = "verified") -> str:
    return f"| `{rid}` | `POST` | It MUST act. | this spec section 4 | {mechanism} | none | {status} |"


def surface(header: str, *rows: str) -> str:
    body = "\n".join(f"| {row} |" for row in rows)
    return f"## 4. SURFACE\n\n| {header} | Effect |\n| :--- | :--- |\n{body}\n\n## 5. REST\n\n| Key | b |\n|---|---|\n| x | y |\n"


# A rig whose helpers split the root between them, as the real ones do.
RIG = """
impl Rig {
    fn input(&mut self, ev: InputEvent) { self.view.handle_input(&ev); }
    fn chord(&mut self, key: Key) { self.input(InputEvent::Key { key }); }
    fn hand(&mut self) { self.view.handle_input(&self.kept); }
}
#[test]
fn a_chord_acts() { let mut rig = Rig::new(); rig.chord(Key::Enter); }
#[test]
fn a_command_acts() { state.apply(TrameCommand::Undo); // rig.chord(Key::Enter)
}
#[test]
fn an_input_never_named_acts() { rig.hand(); }
#[test]
#[ignore = "by hand"]
fn an_ignored_chord_acts() { rig.chord(Key::Enter); }
#[cfg_attr(not(feature = "db"), ignore = "needs a service")]
#[test]
fn a_gated_chord_acts() { rig.chord(Key::Enter); }
fn no_test_acts() { rig.chord(Key::Enter); }
#[test]
fn a_finger_acts() { view.touch_down(at); }
#[test]
fn a_shared_name_acts() { rig.chord(Key::Enter); }
#[test]
fn a_page_helper_named_alike_acts() { Channel::create(at); }
#[test]
fn a_native_click_acts() { button.click(); }
"""
OTHER = """
#[test]
fn a_shared_name_acts() { state.apply(TrameCommand::Undo); }
#[wasm_bindgen_test]
fn a_click_acts() { let bytes: [u8; 2] = [0; 2]; button.click(); }
#[test]
fn production_acts() { view.replay_event(); }
#[wasm_bindgen_test]
fn a_page_helper_acts() { create(root); }
fn create(root: &Element) { root.dispatch_event(&event); }
"""
PRODUCTION = "fn replay_event() { self.handle_input(&InputEvent::Key { key }); node.click(); }\n"


class Case(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.write("crates/ambre-trame/src/view_tests.rs", RIG)
        self.write("crates/ambre-trame/tests/chrome_ui.rs", OTHER)
        self.write("crates/ambre-trame/src/view.rs", PRODUCTION)
        self.write("crates/ambre-toile/src/view_tests.rs", RIG)
        self.write(
            "crates/ambre-belt/src/trame_tests.rs",
            '#[test]\nfn a_script_acts() { page.script("b.click()"); }\n'
            "#[test]\nfn a_driver_acts() { press(page); }\n"
            "fn press(page: &Page) { page.browser.perform(json!([])); }\n"
            '#[test]\nfn a_dropped_file_acts() { page.browser.cdp("Input.dispatchDragEvent", at); }\n',
        )
        self.code = ep.TestCode(self.root / "crates")

    def write(self, relative: str, text: str) -> None:
        path = self.root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def read(self, row: str, *rules: str, header: str = "Trigger") -> str:
        text = CONTRACT.format(rows="\n".join(rules)) + surface(header, row)
        (one,) = ep.surface_rows("2-Trame/features/a.md", text)
        return ep.answer(one, ep.rules_of([text]), self.code)[0]

    def proof(self, mechanism: str, status: str = "verified") -> str:
        return self.read("`Enter` | acts (`TRAME-001`)", rule("TRAME-001", mechanism, status))


class Proofs(Case):
    def test_a_helper_chain_to_an_input_proves(self) -> None:
        self.assertEqual(self.proof("`ambre_trame::view::tests::a_chord_acts`"), ep.PROVED)

    def test_a_click_a_finger_and_a_driver_prove(self) -> None:
        for cited in ("ambre_trame::chrome_ui::a_click_acts",
                      "ambre_trame::chrome_ui::a_page_helper_acts",
                      "ambre_belt::trame::tests::a_driver_acts",
                      "ambre_belt::trame::tests::a_dropped_file_acts",
                      "ambre_trame::chrome_ui::a_finger_acts",
                      "ambre_trame::view::tests::a_gated_chord_acts"):
            with self.subTest(cited):
                self.assertEqual(self.proof(f"`{cited}`"), ep.PROVED)

    def test_a_binding_called_after_the_last_press_proves_nothing(self) -> None:
        self.write("crates/ambre-belt/src/trame_calls_tests.rs", """
#[test]
fn a_join_by_binding() { press(page); join(page); wait(page); }
#[test]
fn a_press_after_a_binding() { join(page); press(page); // window.wasmBindings.leave()
}
fn press(page: &Page) { page.browser.perform(json!([])); }
fn join(page: &Page) { page.script("window.wasmBindings.join_call()"); }
fn wait(page: &Page) { if again { wait(page); } }
""")
        for test, wanted in (
            ("a_join_by_binding", ep.COMMAND_ONLY), ("a_press_after_a_binding", ep.PROVED),
        ):
            with self.subTest(test):
                self.assertEqual(self.proof(f"`ambre_belt::trame_calls_tests::{test}`"), wanted)

    def test_a_method_reaches_no_function_of_its_name(self) -> None:
        self.write("crates/ambre-belt/src/trame_names_tests.rs", """
#[test]
fn a_joined_line_acts() { lines.join(","); }
#[test]
fn a_method_acts() { page.tap(at); }
fn join(page: &Page) { page.browser.perform(json!([])); }
impl Page { fn tap(&self, at: Point) { self.browser.perform(json!([])); } }
""")
        for test, wanted in (("a_joined_line_acts", ep.COMMAND_ONLY), ("a_method_acts", ep.PROVED)):
            with self.subTest(test):
                self.assertEqual(self.proof(f"`ambre_belt::trame_names_tests::{test}`"), wanted)

    def test_an_elided_path_continues_the_one_before(self) -> None:
        cell = "`ambre_trame::view::tests::a_command_acts`; `::a_chord_acts`"
        self.assertEqual(self.proof(cell), ep.PROVED)

    def test_what_proves_nothing(self) -> None:
        for cited in ("ambre_trame::view::tests::a_command_acts",
                      "ambre_trame::view::tests::an_input_never_named_acts",
                      "ambre_trame::view::tests::an_ignored_chord_acts",
                      "ambre_trame::view::tests::no_test_acts",
                      "ambre_trame::view::tests::a_shared_name_acts",
                      "ambre_trame::view::tests::a_gone_test",
                      "ambre_trame::chrome_ui::production_acts",
                      "ambre_trame::view::tests::a_page_helper_named_alike_acts",
                      "ambre_trame::view::tests::a_native_click_acts",
                      "ambre_belt::trame::tests::a_script_acts",
                      "ambre_toile::view::tests::a_chord_acts",
                      "ambre_app::host::prose::tests::a_chord_acts"):
            with self.subTest(cited):
                self.assertEqual(self.proof(f"`{cited}`"), ep.COMMAND_ONLY)

    def test_a_proved_row_names_the_rules_no_entry_proves(self) -> None:
        rules = [rule("TRAME-001", "`ambre_trame::view::tests::a_chord_acts`", "verified"),
                 rule("TRAME-002", "`ambre_trame::view::tests::a_command_acts`", "verified"),
                 rule("TRAME-003", "not built", "unimplemented")]
        cells = "`Enter` | acts (`TRAME-001`, `TRAME-002`, `TRAME-003`)"
        text = CONTRACT.format(rows="\n".join(rules)) + surface("Trigger", cells)
        (row,) = ep.surface_rows("2-Trame/features/a.md", text)
        self.assertEqual(ep.unproved(row, ep.rules_of([text]), self.code), ["TRAME-002"])

    def test_a_type_level_rule_proves_no_entry(self) -> None:
        self.assertEqual(self.proof("type-level -- the type holds it"), ep.COMMAND_ONLY)

    def test_a_rule_short_of_verified_claims_nothing(self) -> None:
        self.assertEqual(self.proof("not built", "unimplemented"), ep.NOT_CLAIMED)

    def test_an_unverified_rule_hides_no_verified_one(self) -> None:
        read = self.read(
            "`Enter` | acts (`TRAME-001`, `TRAME-002`)",
            rule("TRAME-001", "not built", "unimplemented"),
            rule("TRAME-002", "`ambre_trame::view::tests::a_command_acts`"),
        )
        self.assertEqual(read, ep.COMMAND_ONLY)


class Rows(Case):
    def test_a_row_cites_a_rule_that_exists(self) -> None:
        self.assertEqual(self.read("`Enter` | acts"), ep.UNCITED)
        self.assertEqual(self.read("`Enter` | acts (`TRAME-999`)"), ep.UNRESOLVED)

    def test_a_reference_row_cites_a_rule_and_needs_no_entry(self) -> None:
        by_hand = rule("TRAME-001", "`ambre_trame::view::tests::a_command_acts`")
        self.assertEqual(self.read("a peer writes | (`TRAME-001`)", by_hand, header="Event"), ep.REFERS)
        self.assertEqual(self.read("a peer writes | redraws", header="Event"), ep.UNCITED)

    def test_an_act_does_not_hide_in_a_reference_table(self) -> None:
        by_hand = rule("TRAME-001", "`ambre_trame::view::tests::a_command_acts`")
        for act in ("`Ctrl+Z`", "`F2`", "a press on a cell", "the context menu", "a double-click"):
            with self.subTest(act):
                self.assertEqual(self.read(f"{act} | (`TRAME-001`)", by_hand, header="Event"), ep.HIDDEN)

    def test_a_verb_of_an_event_names_who_does_it(self) -> None:
        by_hand = rule("TRAME-001", "`ambre_trame::view::tests::a_command_acts`")
        for event, wanted in (
            ("a sheet is renamed", ep.HIDDEN),
            ("a sign-out", ep.HIDDEN),
            ("a peer renames a sheet", ep.REFERS),
            ("a sign-out on another device", ep.REFERS),
            ("a panel that is open", ep.REFERS),
        ):
            with self.subTest(event):
                row = f"{event} | (`TRAME-001`)"
                self.assertEqual(self.read(row, by_hand, header="Event"), wanted)
                self.assertEqual(self.read(row, by_hand, header="State"), ep.REFERS)

    def test_an_unknown_header_opens_an_entry_table(self) -> None:
        by_hand = rule("TRAME-001", "`ambre_trame::view::tests::a_command_acts`")
        self.assertEqual(self.read("a | (`TRAME-001`)", by_hand, header="Novelty"), ep.COMMAND_ONLY)

    def test_a_shared_row_takes_the_test_of_any_application(self) -> None:
        for test, wanted in (("a_chord_acts", ep.PROVED), ("a_command_acts", ep.COMMAND_ONLY)):
            text = CONTRACT.format(rows=rule("CHROME-001", f"`ambre_toile::view::tests::{test}`"))
            text += surface("Trigger", "`Enter` | acts (`CHROME-001`)")
            (row,) = ep.surface_rows("1-Foundations/ambre-spec-shell.md", text)
            self.assertEqual(ep.answer(row, ep.rules_of([text]), self.code)[0], wanted)

    def test_only_the_surface_a_user_meets_is_read(self) -> None:
        text = surface("Trigger", "a | b")
        self.assertEqual(len(list(ep.surface_rows("2-Trame/a.md", text))), 1)
        self.assertEqual(list(ep.surface_rows("1-Foundations/a.md", text)), [])


class Held(Case):
    def test_a_changed_row_is_held_and_a_kept_one_is_not(self) -> None:
        kept, new = ep.surface_rows("2-Trame/a.md", surface("Trigger", "a | b", "c | d"))
        with mock.patch.object(ep, "CAUGHT_UP", ()):
            self.assertEqual(ep.held_rows([kept, new], {kept.key}), [new])

    def test_a_row_moved_under_another_header_is_held(self) -> None:
        (was,) = ep.surface_rows("2-Trame/a.md", surface("Trigger", "a | b"))
        (now,) = ep.surface_rows("2-Trame/a.md", surface("Event", "a | b"))
        with mock.patch.object(ep, "CAUGHT_UP", ()):
            self.assertEqual(ep.held_rows([now], {was.key}), [now])

    def test_every_row_of_a_caught_up_application_is_held(self) -> None:
        (row,) = ep.surface_rows("2-Trame/a.md", surface("Trigger", "a | b"))
        with mock.patch.object(ep, "CAUGHT_UP", ("2-Trame",)):
            self.assertEqual(ep.held_rows([row], {row.key}), [row])

    def test_every_row_of_the_shared_surface_is_held(self) -> None:
        (row,) = ep.surface_rows("1-Foundations/ambre-spec-shell.md", surface("Trigger", "a | b"))
        self.assertEqual(ep.held_rows([row], {row.key}), [row])

    def test_each_shared_document_exists_with_a_surface(self) -> None:
        read = {at for at, text in ep.documents().items() if "SURFACE\n" in text}
        self.assertEqual(ep.SHARED - read, set())

    def test_an_awaited_row_is_held_once_edited(self) -> None:
        (was,) = ep.surface_rows("3-Toile/a.md", surface("Trigger", "a | b"))
        (now,) = ep.surface_rows("3-Toile/a.md", surface("Trigger", "a | c"))
        with mock.patch.object(ep, "AWAITED", frozenset({ep.digest(was)})):
            self.assertEqual(ep.held_rows([was, now], set()), [now])

    def test_each_awaited_digest_names_a_row(self) -> None:
        rows = [r for at, text in ep.documents().items() for r in ep.surface_rows(at, text)]
        self.assertEqual(ep.AWAITED - {ep.digest(r) for r in rows}, set())


if __name__ == "__main__":
    unittest.main()
