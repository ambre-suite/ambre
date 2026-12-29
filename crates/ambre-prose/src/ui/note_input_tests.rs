//! The way into a footnote, the way back, and what its caret may do there
//! (`features/ambre-spec-prose-footnotes.md section 4`).

use super::*;
use crate::message::FootnoteEntry;
use crate::ui::annotate::AnnotationIntent;
use crate::ui::band::ReadsOnly;
use crate::ui::commands::{DELETE_FOOTNOTE, FOOTNOTE, FOOTNOTE_CALL};
use crate::ui::highlight::HighlightKind;
use ambre_core::Authored;

const BODY: &str = "the body of the page";

impl Rig {
    /// The caret at `offset` of `block`, then a footnote holding `text`.
    fn add_note(&mut self, block: BlockId, offset: u32, text: &str) -> BlockId {
        self.ui.set_caret((block, Pos::<DocChar>::new(offset)));
        self.input(ProseInput::Format(FOOTNOTE));
        self.settle();
        self.type_text(text);
        self.settle();
        self.pause();
        self.caret().block_id
    }

    /// The pause in typing, which refreshes the list of the notes.
    fn pause(&mut self) {
        self.outbox.push(ProseCommand::CountWords);
        self.settle();
    }

    /// The middle of the call at `spot`.
    fn call_point(&self, block: BlockId, offset: u32) -> (f32, f32) {
        let from = self.point_of(block, offset);
        let to = self.point_of(block, offset + 1);
        ((from.0 + to.0) / 2.0, from.1)
    }

    /// The middle of the number drawn before the note of `block`.
    fn number_point(&self, block: BlockId) -> (f32, f32) {
        let ui = &self.ui;
        let page = ui.note_page(block).expect("the note is on a page");
        let id = crate::logic::outcome::tree_id(block);
        let slot = ui.note_slots(page).into_iter().find(|s| s.block == id);
        let slot = slot.expect("the note is placed");
        let x = ui.shaped.layout.first_part.sheet.margin_left + Px::<Doc>::new(2.0);
        let y = slot.top + Px::<Doc>::new(4.0);
        let at = ui.column.doc_to_screen(&ui.viewport, page, x, y);
        (at.x.get(), at.y.get())
    }

    fn click(&mut self, at: (f32, f32)) {
        self.ui.last_press = None;
        self.press(at, false, Instant::<PageLoad>::new(0.0));
        self.input(ProseInput::Release);
    }

    fn tap(&mut self, (x, y): (f32, f32)) {
        self.input(ProseInput::Tap {
            at: view_at(x, y),
            now: Instant::<PageLoad>::new(0.0),
        });
        self.input(ProseInput::Release);
    }

    fn spot(&self) -> (BlockId, u32) {
        (self.caret().block_id, self.caret().offset.get())
    }

    fn undo(&mut self) {
        self.key(ProseKey::Undo, false, true);
        self.settle();
    }

    fn body_text(&self) -> Option<String> {
        self.logic.text_of(&self.blocks()[0])
    }
}

fn number(rig: &Rig) -> Option<u32> {
    rig.ui.note_focus().map(|focus| focus.ordinal.get())
}

/// `PROSE-UI-621`: the command puts a call at the caret and the caret in the
/// new note. What the user types before the answer lands in the note too.
#[test]
fn the_command_adds_a_note_and_the_text_typed_next_goes_in_it() {
    let mut rig = Rig::new(&[BODY]);
    let body = rig.blocks()[0];
    rig.ui.set_caret((body, Pos::<DocChar>::new(3)));
    rig.input(ProseInput::Format(FOOTNOTE));
    rig.type_text("early");
    rig.settle();
    rig.settle();
    assert_eq!(
        rig.body_text().as_deref(),
        Some("the\u{fffc} body of the page")
    );
    let note = rig.caret().block_id;
    assert_ne!(note, body);
    assert_eq!(rig.logic.text_of(&note).as_deref(), Some("early"));
    assert_eq!(number(&rig), Some(1));
    assert!(rig.caret_on_screen());
}

/// `PROSE-UI-650`: the page scrolls until the note that takes the caret
/// stands above the creation bar, and not at the edge of the window.
#[test]
fn a_new_note_stands_above_the_creation_bar() {
    let mut rig = Rig::new(&[BODY]);
    let body = rig.blocks()[0];
    rig.ui.set_caret((body, Pos::<DocChar>::new(3)));
    rig.input(ProseInput::Format(FOOTNOTE));
    rig.settle();
    rig.settle();
    let hint = rig.ui.notes_shown().hint.expect("the hint of the note");
    let bar = Px::<View>::new(14.0 + 48.0);
    assert!(
        hint.at.y + hint.tall < rig.ui.viewport.height - bar,
        "the line ends at {:?} of {:?}",
        hint.at.y + hint.tall,
        rig.ui.viewport.height
    );
    assert!(hint.at.y > Px::<View>::ZERO);
}

/// `PROSE-UI-621`: over a selection the call follows the selected text, and
/// the command deletes none of it.
#[test]
fn over_a_selection_the_call_follows_the_text() {
    let mut rig = Rig::new(&[BODY]);
    let body = rig.blocks()[0];
    rig.select(body, 4, 8);
    rig.input(ProseInput::Format(FOOTNOTE));
    rig.settle();
    assert_eq!(
        rig.body_text().as_deref(),
        Some("the body\u{fffc} of the page")
    );
}

/// `PROSE-UI-621`: one undo takes the note and its call away.
#[test]
fn one_undo_takes_an_added_note_away() {
    let mut rig = Rig::new(&[BODY]);
    let body = rig.blocks()[0];
    rig.ui.set_caret((body, Pos::<DocChar>::new(3)));
    rig.input(ProseInput::Format(FOOTNOTE));
    rig.settle();
    rig.undo();
    assert_eq!(rig.body_text().as_deref(), Some(BODY));
    assert!(rig.logic.footnotes().is_empty());
    assert_eq!(
        rig.caret().block_id,
        body,
        "the caret is not left in a lost block"
    );
}

/// `PROSE-UI-623`, `PROSE-UI-624`: a press on the call puts the caret at the
/// end of the note. One on the number of the note puts it after the call.
#[test]
fn a_press_goes_from_the_call_to_the_note_and_back() {
    let mut rig = Rig::new(&[BODY, "another"]);
    let body = rig.blocks()[0];
    let note = rig.add_note(body, 3, "why");
    rig.click(rig.point_of(rig.blocks()[1], 2));
    rig.click(rig.call_point(body, 3));
    assert_eq!(rig.spot(), (note, 3));
    rig.click(rig.number_point(note));
    assert_eq!(rig.spot(), (body, 4));
}

/// `PROSE-UI-624`: letters typed before the call, which no layout shows yet,
/// move the place Escape goes back to.
#[test]
fn escape_goes_back_after_the_call_through_a_draft() {
    let mut rig = Rig::new(&[BODY]);
    let body = rig.blocks()[0];
    let note = rig.add_note(body, 3, "why");
    rig.ui.set_caret((body, Pos::<DocChar>::ZERO));
    rig.type_text("ab");
    rig.ui.set_caret((note, Pos::<DocChar>::new(1)));
    rig.key(ProseKey::Escape, false, false);
    assert_eq!(rig.spot(), (body, 6));
}

/// `PROSE-UI-626`: the pointer over a call shows the text of its note, and
/// away from it shows none. An empty note shows none.
#[test]
fn the_pointer_over_a_call_shows_its_note() {
    let mut rig = Rig::new(&[BODY]);
    let body = rig.blocks()[0];
    rig.add_note(body, 3, "why");
    let at = rig.call_point(body, 3);
    assert!(rig.ui.hover(view_at(at.0, at.1)));
    let tip = rig.ui.notes_shown().tip.expect("the note shows");
    assert_eq!(tip.text, "why");
    let away = rig.point_of(body, 12);
    assert!(rig.ui.hover(view_at(away.0, away.1)));
    assert_eq!(rig.ui.notes_shown().tip, None);
}

/// `PROSE-UI-627`: the first tap on a call shows its note and leaves the
/// caret. The second one goes there.
#[test]
fn a_tap_shows_the_note_and_a_second_goes_to_it() {
    let mut rig = Rig::new(&[BODY]);
    let body = rig.blocks()[0];
    let note = rig.add_note(body, 3, "why");
    rig.tap(rig.point_of(body, 12));
    let caret = rig.spot();
    let call = rig.call_point(body, 3);
    rig.tap(call);
    assert_eq!(rig.spot(), caret);
    assert_eq!(
        rig.ui.notes_shown().tip.map(|t| t.text).as_deref(),
        Some("why")
    );
    rig.tap(call);
    assert_eq!(rig.spot(), (note, 3));
    assert_eq!(rig.ui.notes_shown().tip, None);
}

/// `PROSE-UI-627`: a tap elsewhere hides the text a tap showed.
#[test]
fn a_tap_elsewhere_hides_the_note() {
    let mut rig = Rig::new(&[BODY]);
    let body = rig.blocks()[0];
    rig.add_note(body, 3, "why");
    rig.tap(rig.call_point(body, 3));
    rig.tap(rig.point_of(body, 12));
    assert_eq!(rig.ui.notes_shown().tip, None);
}

/// `PROSE-UI-629`: an empty note with the caret shows its hint, until its
/// first letter. A reader sees none.
#[test]
fn an_empty_note_shows_its_hint_until_a_letter() {
    let mut rig = Rig::new(&[BODY]);
    let body = rig.blocks()[0];
    rig.add_note(body, 3, "");
    let hint = rig.ui.notes_shown().hint.expect("the hint");
    let run = rig.ui.run_of(rig.caret().block_id).expect("a run");
    let size = run.style().expect("a style").font_size.get();
    let scale = rig.ui.viewport.scale();
    assert!((hint.size.get() - size * scale).abs() < 0.01, "{hint:?}");
    rig.ui.set_access(ReadsOnly::Reads);
    assert_eq!(rig.ui.notes_shown().hint, None);
    rig.ui.set_access(ReadsOnly::Writes);
    rig.type_text("w");
    assert_eq!(rig.ui.notes_shown().hint, None);
}

/// `PROSE-UI-630`, `PROSE-UI-631`: a secondary press in a note puts the
/// caret in it, and its menu entry goes back to the call.
#[test]
fn the_menu_of_a_note_goes_back_to_its_number() {
    let mut rig = Rig::new(&[BODY]);
    let body = rig.blocks()[0];
    let note = rig.add_note(body, 3, "why");
    rig.ui.set_caret((body, Pos::<DocChar>::new(12)));
    let (x, y) = rig.number_point(note);
    rig.ui.secondary_press_note(view_at(x + 40.0, y));
    assert_eq!(rig.caret().block_id, note);
    rig.input(ProseInput::Format(FOOTNOTE_CALL));
    assert_eq!(rig.spot(), (body, 4));
}

/// `PROSE-UI-630`: a finger held in a note opens the page menu there. A
/// short tap opens none.
#[test]
fn a_long_press_in_a_note_opens_the_menu() {
    let mut rig = Rig::new(&[BODY]);
    let body = rig.blocks()[0];
    let note = rig.add_note(body, 3, "why");
    let (x, y) = rig.number_point(note);
    let at = view_at(x + 20.0, y);
    for (held, opens) in [(50.0, false), (900.0, true)] {
        rig.ui.touch_down(at, Instant::<PageLoad>::new(0.0));
        assert_eq!(rig.ui.touch_up(Instant::<PageLoad>::new(held)), Some(at));
        assert_eq!(rig.ui.menu_at.take().is_some(), opens);
    }
}

/// `PROSE-UI-637`: the jumps move the caret and send no edit.
#[test]
fn the_jumps_write_nothing() {
    let mut rig = Rig::new(&[BODY]);
    let body = rig.blocks()[0];
    let note = rig.add_note(body, 3, "why");
    let sent = rig.sent.len();
    rig.key(ProseKey::Escape, false, false);
    rig.click(rig.call_point(body, 3));
    rig.click(rig.number_point(note));
    rig.tap(rig.call_point(body, 3));
    assert_eq!(rig.sent.len(), sent);
}

/// `PROSE-UI-632`, `PROSE-UI-635`: the delete entry takes the note and its
/// call, and the caret goes where the call was. One undo brings both back.
#[test]
fn deleting_a_note_puts_the_caret_where_its_number_was() {
    let mut rig = Rig::new(&[BODY]);
    let body = rig.blocks()[0];
    rig.add_note(body, 3, "why");
    rig.input(ProseInput::Format(DELETE_FOOTNOTE));
    rig.settle();
    assert_eq!(rig.body_text().as_deref(), Some(BODY));
    assert_eq!(rig.spot(), (body, 3));
    rig.type_text("!");
    rig.settle();
    assert_eq!(rig.body_text().as_deref(), Some("the! body of the page"));
    rig.undo();
    rig.undo();
    assert_eq!(rig.logic.footnotes().len(), 1);
    assert_eq!(number(&rig), None);
}

/// `PROSE-UI-633`: the words that hold a call are deleted: the note stays,
/// the panel lists it, and its Delete removes it. A reader gets no list.
#[test]
fn a_note_whose_number_is_deleted_is_listed() {
    let mut rig = Rig::new(&[BODY]);
    let body = rig.blocks()[0];
    rig.add_note(body, 3, "why");
    rig.select(body, 0, 5);
    rig.key(ProseKey::Backspace, false, false);
    rig.settle();
    rig.pause();
    let lost: Vec<FootnoteEntry> = rig.ui.notes_shown().lost;
    assert_eq!(lost.iter().map(|n| &*n.text).collect::<Vec<_>>(), ["why"]);
    rig.ui.set_access(ReadsOnly::Reads);
    assert!(rig.ui.notes_shown().lost.is_empty());
    rig.ui.set_access(ReadsOnly::Writes);
    let ask = AnnotationIntent::DeleteNote {
        footnote_id: lost[0].footnote_id,
    };
    let now = Instant::<Authored>::new(0);
    let command = rig.ui.take_intent(ask, now).expect("a command");
    rig.input(ProseInput::Command(Box::new(command)));
    rig.settle();
    assert!(rig.ui.notes_shown().lost.is_empty());
    assert!(rig.logic.footnotes().is_empty());
}

/// `PROSE-UI-628`: the call of the note that holds the caret is the one the
/// page shows brighter.
#[test]
fn the_call_of_the_note_in_hand_is_lit() {
    let mut rig = Rig::new(&[BODY]);
    let body = rig.blocks()[0];
    let note = rig.add_note(body, 3, "why");
    rig.add_note(body, 9, "how");
    let at = |rig: &Rig| rig.ui.lit_call().map(|(b, span)| (b, span.start.get()));
    assert_eq!(at(&rig), Some((body, 9)));
    rig.ui.set_caret((note, Pos::<DocChar>::ZERO));
    assert_eq!(at(&rig), Some((body, 3)));
    rig.ui.set_caret((body, Pos::<DocChar>::ZERO));
    assert_eq!(at(&rig), None);
    assert_ne!(HighlightKind::NoteCall, HighlightKind::Find);
}
