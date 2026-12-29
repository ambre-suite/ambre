//! The controls of a text over a group and over a frame, from the press of a
//! user to the letters of the board.

use super::*;
use crate::message::TextEdit;
use crate::ui::menu;
use crate::ui::panel::{self, PanelKind};
use crate::ui::text_press::{Held, held};
use ambre_commands::Reach;
use ambre_core::Weight;

/// A point on the first note, one on the second and one no element holds.
const FIRST: (f64, f64) = (0.0, 40.0);
const SECOND: (f64, f64) = (200.0, 90.0);
const NOWHERE: (f64, f64) = (-150.0, 260.0);

const BOLD: TextEdit = TextEdit::Weight(Weight::Bold);

/// Three notes, the first two in a group that a press selected.
fn a_group_of_notes() -> Wired {
    let mut wired = Wired::selecting_kind(0, ElementKind::Sticky);
    wired.rig.click(FIRST.0, FIRST.1);
    wired.rig.shift_click(SECOND.0, SECOND.1);
    wired.settle();
    wired.rig.view.apply_menu_command(menu::GROUP);
    wired.settle();
    wired.rig.click(NOWHERE.0, NOWHERE.1);
    wired.settle();
    assert!(wired.rig.view.selection.is_empty());
    wired.rig.click(FIRST.0, FIRST.1);
    wired.settle();
    let [group] = wired.rig.view.selection.as_slice() else {
        panic!("{:?}", wired.rig.view.selection)
    };
    let groups: Vec<_> = wired
        .elements()
        .into_iter()
        .filter_map(|e| e.group)
        .collect();
    assert_eq!(groups, [group.clone(), group.clone()]);
    wired
}

impl Wired {
    /// How the Bold button reads.
    fn bold(&self) -> Held {
        held(&self.rig.view.panel_model().expect("a selection"), &BOLD)
    }

    /// Press the Bold button of the panel.
    fn press_bold(&mut self) {
        let model = self.rig.view.panel_model().expect("a selection");
        let edit = model.text_switch(BOLD);
        self.rig.view.apply_panel_edit(edit);
        self.settle();
    }

    /// Whether each note of the group has bold letters. The third note lies past
    /// the edge of the view.
    fn bold_notes(&self) -> Vec<bool> {
        let bold = ambre_core::Bounded::<ambre_core::FontWeight>::BOLD;
        self.elements()
            .iter()
            .filter(|e| e.kind == ElementKind::Sticky)
            .map(|e| e.style.font.weight == bold)
            .collect()
    }
}

/// `TOILE-UI-589`: Bold over a selected group reaches each text inside, as one
/// undo item. The button then reads pressed, and a second press takes it back.
#[test]
fn bold_over_a_group_reaches_each_text_inside() {
    let mut wired = a_group_of_notes();
    let sections = PanelKind::sections_for(wired.rig.view.panel_model().as_ref());
    assert!(sections.contains(&panel::TEXT), "{sections:?}");
    assert_eq!(wired.bold(), Held::Nowhere);
    wired.press_bold();
    assert_eq!(wired.bold_notes(), [true, true]);
    assert_eq!(wired.bold(), Held::All);
    wired.press_bold();
    assert_eq!(wired.bold_notes(), [false; 2]);
    assert_eq!(wired.bold(), Held::Nowhere);

    wired.press_bold();
    wired.state.handle_command(ToileCommand::Undo);
    assert_eq!(wired.state.element_count().get(), 4, "the group stands");
    wired.rig.answer(ToileEvent::BoardChanged);
    wired.settle();
    assert_eq!(wired.bold(), Held::Nowhere, "one undo takes both back");
}

/// `TOILE-UI-608`: two presses on Bold before the board answers the first give
/// back what was there, and a third turns it on.
#[test]
fn two_presses_before_an_answer_undo_each_other() {
    let mut wired = a_group_of_notes();
    let press = |wired: &mut Wired| {
        let model = wired.rig.view.panel_model().expect("a selection");
        wired.rig.view.apply_panel_edit(model.text_switch(BOLD));
    };
    press(&mut wired);
    press(&mut wired);
    wired.settle();
    assert_eq!(wired.bold_notes(), [false; 2]);
    for _ in 0..3 {
        press(&mut wired);
    }
    wired.settle();
    assert_eq!(wired.bold_notes(), [true; 2]);
}

/// `TOILE-UI-589`: one note in bold beside a plain one in a group reads mixed,
/// and a press turns both on.
#[test]
fn a_group_of_two_looks_reads_mixed() {
    let mut wired = a_group_of_notes();
    let first = wired
        .elements()
        .into_iter()
        .find(|e| e.kind == ElementKind::Sticky)
        .expect("a note");
    wired.state.handle_command(ToileCommand::FormatText {
        ids: vec![first.id],
        edit: BOLD,
    });
    wired.rig.answer(ToileEvent::BoardChanged);
    wired.settle();
    assert_eq!(wired.bold(), Held::Part);
    wired.press_bold();
    assert_eq!(wired.bold(), Held::All);
}

/// `TOILE-UI-590`: a group and a frame open no text, and a frame shows no
/// control of a text. A note offers both.
#[test]
fn a_frame_offers_no_control_of_a_text() {
    let offers = |wired: &Wired| {
        let model = wired.rig.view.panel_model();
        let model = model.as_ref();
        let locks = model.expect("a selection").locks;
        let opens = PanelKind::bar_of(model, locks).contains(&Reach::Command(menu::EDIT_TEXT));
        assert_eq!(opens, PanelKind::edits_text(model));
        (PanelKind::sections_for(model).contains(&panel::TEXT), opens)
    };
    assert_eq!(offers(&a_group_of_notes()), (true, false));
    let mut note = Wired::selecting_kind(0, ElementKind::Sticky);
    note.rig.click(FIRST.0, FIRST.1);
    note.settle();
    assert_eq!(offers(&note), (true, true));
    let frame = Wired::selecting_kind(1, ElementKind::Frame);
    assert_eq!(offers(&frame), (false, false));
}
