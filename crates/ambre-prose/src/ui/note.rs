//! The caret in a footnote, the two ways between a note and its call, and the
//! text of a note over its call (`features/ambre-spec-prose-footnotes.md
//! section 4`).
//!
//! The text of a note is a block the ordinary commands edit
//! (`PROSE-FEAT-305`). The layout in force says where each call and each note
//! sits, so a letter typed before a call moves neither jump.

use ambre_core::Flag as _;
use ambre_core::id::{Footnote, Id};
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Commands, Doc, Ordinal, Point, Px, StaticKey, View};
use ambre_draw::HitTest as _;

use crate::logic::layout::place::{CallSpot, FootnoteLayout};
use crate::logic::layout::run::RunChar;
use crate::logic::outcome::{block_id, tree_id};
use crate::message::{BlockId, DocChar, FootnoteCall, FootnoteEntry, Page, ProseCommand};
use crate::ui::annotate::ScreenRect;
use crate::ui::band::ReadsOnly;
use crate::ui::caret::Spot;
use crate::ui::column::DocPos;
use crate::ui::hit::cell_frame;
use crate::ui::provisional::{Piece, PieceRuns};
use crate::ui::state::{ProseUiState, SendResult};

/// How far beside a call the pointer still is on it.
const POINTER_ROOM: Px<View> = Px::<View>::new(2.0);
/// How far beside a call a finger still is on it. A call is a small number.
const FINGER_ROOM: Px<View> = Px::<View>::new(10.0);

/// The note that holds the caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteFocus {
    /// Its identity.
    pub footnote_id: Id<Footnote>,
    /// Its number.
    pub ordinal: Ordinal<FootnoteCall>,
}

/// The text of a note, shown over its call (`PROSE-UI-626`).
#[derive(Clone, Debug, PartialEq)]
pub struct NoteTip {
    /// The note.
    pub footnote_id: Id<Footnote>,
    /// Where the call is drawn.
    pub call: ScreenRect,
    /// The text of the note.
    pub text: String,
}

/// The room the creation bar takes at the foot of the window, where a note
/// stands. It is the height of the bar and the gap on both sides of it.
const BAR_ROOM: Px<View> = Px::<View>::new(76.0);

/// The hint of an empty note or an empty band, set as the text it stands
/// for (`PROSE-UI-629`, `PROSE-UI-606`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineHint {
    /// The top left corner of the line.
    pub at: Point<Px<View>>,
    /// The height of the line.
    pub tall: Px<View>,
    /// The size of the text typed there.
    pub size: Px<View>,
}

ambre_core::define_flag! {
    /// Whether a press on a call or on a number was taken.
    pub enum FootnoteJump {
        /// It was on neither.
        Nowhere,
        /// The caret moved, or the text of the note shows.
        Went,
    }
}

impl FootnoteJump {
    /// Whether the press was taken.
    #[must_use]
    pub fn went(self) -> bool {
        self == Self::Went
    }
}

/// What the view keeps of the footnotes.
#[derive(Clone, Debug, Default)]
pub(crate) struct NoteView {
    /// The text of a note over its call (`PROSE-UI-626`).
    pub tip: Option<NoteTip>,
    /// The next layout that holds the note just added shows its caret.
    awaited: NoteAwaited,
}

ambre_core::define_flag! {
    /// Whether a note just added waits for the layout that places it.
    pub(crate) enum NoteAwaited {
        /// No note waits.
        None,
        /// The caret of a new note is not in view yet.
        Added,
    }
}

/// What the chrome shows of the footnotes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NotesShown {
    /// The note that holds the caret.
    pub focus: Option<NoteFocus>,
    /// The text of a note over its call.
    pub tip: Option<NoteTip>,
    /// The hint of an empty note.
    pub hint: Option<LineHint>,
    /// The notes no call reaches.
    pub lost: Vec<FootnoteEntry>,
    /// The width of the column a drag moves (`PROSE-UI-670`).
    pub column: Option<crate::ui::column_edge::ColumnTip>,
    /// The width and the height of the canvas, which clips the tip and the
    /// hint.
    pub canvas: (Px<View>, Px<View>),
}

impl ProseUiState {
    /// The note whose text `block` holds, as the layout placed it.
    fn note_of(&self, block: BlockId) -> Option<&FootnoteLayout> {
        let id = tree_id(block);
        let blocks = self.shaped.layout.blocks.iter();
        blocks
            .flat_map(|placed| placed.notes.iter())
            .find(|note| note.block_id == id)
    }

    /// The note that holds the caret.
    #[must_use]
    pub fn note_focus(&self) -> Option<NoteFocus> {
        let note = self.note_of(self.cursor?.block_id)?;
        Some(NoteFocus {
            footnote_id: note.footnote_id,
            ordinal: note.ordinal,
        })
    }

    /// What the chrome shows of the footnotes.
    #[must_use]
    pub fn notes_shown(&self) -> NotesShown {
        NotesShown {
            focus: self.note_focus(),
            tip: self.note.tip.clone(),
            hint: self.note_hint(),
            lost: self.lost_notes(),
            column: self.column_tip(),
            canvas: (self.viewport.width, self.viewport.height),
        }
    }

    /// The notes no call reaches, for a user who writes (`PROSE-UI-633`).
    fn lost_notes(&self) -> Vec<FootnoteEntry> {
        if self.band.access == ReadsOnly::Reads {
            return Vec::new();
        }
        let notes = self.footnotes.iter();
        notes.filter(|n| n.ordinal.is_none()).cloned().collect()
    }

    /// The box of the call at `spot`, in the piece of `page` that draws it.
    fn call_box(&self, page: Pos<Page>, piece: &Piece, spot: CallSpot) -> Option<ScreenRect> {
        let block = block_id(spot.0);
        let (run, x, y, provisional) = match &piece.table {
            Some(table) => table.cells.iter().find_map(|cell| {
                let frame = cell_frame(table, cell)?;
                let (_, top, run) = cell.blocks.iter().find(|held| held.0 == spot.0)?;
                let drawn = self.drawn_provisional_run(block).is_some();
                Some((run, frame.text_x, frame.text_y + *top, drawn))
            })?,
            None => (piece.run.as_ref()?, Px::ZERO, Px::ZERO, true),
        };
        let laid = spot.1.as_axis::<RunChar>();
        let at = if provisional && piece.provisional == PieceRuns::Provisional {
            self.to_doc(block, laid).as_axis::<RunChar>()
        } else {
            laid
        };
        let run = run.data();
        let span = Span::<RunChar>::new(at, at + Len::<RunChar>::new(1));
        let bounds = *run.range_boxes(span).first()?;
        let part = self.part(page);
        let corner = |part_x: f64, part_y: f64| {
            let into = y + Px::<Doc>::new(part_y as f32) - piece.fragment.run_top;
            self.column.doc_to_screen(
                &self.viewport,
                page,
                part.sheet.margin_left + x + run.indent() + Px::<Doc>::new(part_x as f32),
                part.body_top() + piece.fragment.top + into,
            )
        };
        let (from, to) = (corner(bounds.x0, bounds.y0), corner(bounds.x1, bounds.y1));
        Some(ScreenRect {
            x0: from.x,
            y0: from.y,
            x1: to.x,
            y1: to.y,
        })
    }

    /// The note called under a canvas point, and where its call is drawn.
    fn call_at(&self, at: Point<Px<View>>, room: Px<View>) -> Option<(Id<Footnote>, ScreenRect)> {
        let page = self.page_under(at)?;
        let blocks = self.blocks_on(page).iter();
        let calls = |index| {
            self.shaped
                .block(index)
                .is_some_and(|b| !b.notes.is_empty())
        };
        if !blocks.copied().any(calls) {
            return None;
        }
        self.pieces(page).0.iter().find_map(|piece| {
            let block = self.shaped.block(piece.index)?;
            block.notes.iter().find_map(|note| {
                let call = self.call_box(page, piece, note.at)?;
                let near = at.x >= call.x0 - room
                    && at.x < call.x1 + room
                    && at.y >= call.y0 - room
                    && at.y < call.y1 + room;
                near.then_some((note.footnote_id, call))
            })
        })
    }

    /// The note whose number is drawn under a canvas point: the room before
    /// the text of the note.
    fn number_at(&self, at: Point<Px<View>>) -> Option<BlockId> {
        let DocPos::OnPage {
            page,
            x_in_page,
            y_in_page,
        } = self.column.screen_to_doc(&self.viewport, at)
        else {
            return None;
        };
        let mut slots = self.note_slots(page).into_iter();
        let slot = slots.find(|slot| y_in_page >= slot.top && y_in_page < slot.bottom)?;
        let x = x_in_page - self.part(page).sheet.margin_left;
        let block = block_id(slot.block);
        let run = self.run_of(block)?;
        let line = run.caret_box(Pos::<RunChar>::ZERO);
        let text = run.indent() + Px::<Doc>::new(line.x0 as f32);
        let on_line = y_in_page - slot.top < Px::<Doc>::new(line.y1 as f32);
        (on_line && x >= Px::<Doc>::ZERO && x < text).then_some(block)
    }

    /// The place after the call of the note whose text `block` holds.
    fn after_call(&self, block: BlockId) -> Option<Spot> {
        let (holder, laid) = self.note_of(block)?.at;
        let holder = block_id(holder);
        let call = self.to_doc(holder, laid.as_axis::<RunChar>());
        Some((holder, call + Len::<DocChar>::new(1)))
    }

    /// The end of the text of a note.
    fn note_end(&self, id: Id<Footnote>) -> Option<Spot> {
        let blocks = self.shaped.layout.blocks.iter();
        let note = blocks
            .flat_map(|placed| placed.notes.iter())
            .find(|note| note.footnote_id == id)?;
        let block = block_id(note.block_id);
        Some((block, self.block_len(block).as_end()))
    }

    /// Put the caret at `spot` and show it.
    fn jump(&mut self, spot: Spot) {
        self.set_caret(spot);
        self.held = crate::ui::held::HeldStyle::default();
        self.last_press = None;
        self.object_selected = None;
        self.reveal_caret();
    }

    /// A press on a call goes to its note, and one on the number of a note
    /// goes back to its call (`PROSE-UI-623`, `PROSE-UI-624`).
    pub(crate) fn press_note(&mut self, at: Point<Px<View>>) -> FootnoteJump {
        let spot = match self.number_at(at) {
            Some(note) => self.after_call(note),
            None => self
                .call_at(at, POINTER_ROOM)
                .and_then(|(id, _)| self.note_end(id)),
        };
        self.jump_if(spot)
    }

    fn jump_if(&mut self, spot: Option<Spot>) -> FootnoteJump {
        let Some(spot) = spot else {
            return FootnoteJump::Nowhere;
        };
        self.jump(spot);
        FootnoteJump::Went
    }

    /// A tap on a call shows the text of its note. One on the call whose
    /// text shows goes to the note (`PROSE-UI-627`).
    pub(crate) fn tap_note(
        &mut self,
        at: Point<Px<View>>,
        shown: Option<Id<Footnote>>,
    ) -> FootnoteJump {
        if let Some(note) = self.number_at(at) {
            return self.jump_if(self.after_call(note));
        }
        let Some((id, call)) = self.call_at(at, FINGER_ROOM) else {
            return FootnoteJump::Nowhere;
        };
        if shown == Some(id) {
            return self.jump_if(self.note_end(id));
        }
        self.note.tip = self.tip_of(id, call);
        FootnoteJump::Went
    }

    /// Escape in a note goes back to its call, and answers `true`. Over a
    /// selection, the first Escape dismisses its bar as in the body.
    pub(crate) fn escape_note(&mut self) -> bool {
        let bar = self.selection().is_some() && self.selection() != self.bar_dismissed;
        let back = self
            .cursor
            .and_then(|cursor| self.after_call(cursor.block_id));
        !bar && self.jump_if(back) == FootnoteJump::Went
    }

    fn tip_of(&self, id: Id<Footnote>, call: ScreenRect) -> Option<NoteTip> {
        let entry = self.footnotes.iter().find(|n| n.footnote_id == id)?;
        (!entry.text.trim().is_empty()).then(|| NoteTip {
            footnote_id: id,
            call,
            text: entry.text.clone(),
        })
    }

    /// The text of the note whose call the pointer is on. None during a drag.
    pub(crate) fn hovered_note(&self, at: Point<Px<View>>) -> Option<NoteTip> {
        if self.dragging.is_some() {
            return None;
        }
        let (id, call) = self.call_at(at, POINTER_ROOM)?;
        self.tip_of(id, call)
    }

    /// The pointer left what it was on, or the text moved from under it.
    pub fn leave_hover(&mut self) {
        self.hovered = None;
        self.note.tip = None;
    }

    /// A secondary press in the text of a note puts the caret there, so the
    /// page menu acts on that note (`PROSE-UI-630`). One inside the selected
    /// text keeps the selection.
    pub fn secondary_press_note(&mut self, at: Point<Px<View>>) -> FootnoteJump {
        let Some(spot) = self.hit_test(at) else {
            return FootnoteJump::Nowhere;
        };
        let held = self.selection().is_some_and(|(from, _)| from.0 == spot.0);
        if held || self.note_page(spot.0).is_none() {
            return FootnoteJump::Nowhere;
        }
        self.set_caret(spot);
        FootnoteJump::Went
    }

    /// Add a note at the caret, or after the selected text, which stays
    /// (`PROSE-UI-621`). The answer puts the caret in it (`PROSE-FEAT-499`).
    pub(crate) fn add_note(&mut self, send: &mut dyn FnMut(ProseCommand) -> SendResult) {
        if self.band.access == ReadsOnly::Reads {
            return;
        }
        let caret = self.cursor.map(|cursor| (cursor.block_id, cursor.offset));
        let Some((block_id, pos)) = self.selection().map(|(_, end)| end).or(caret) else {
            return;
        };
        let command = ProseCommand::InsertFootnote {
            block_id,
            pos,
            note_text: String::new(),
        };
        self.note.awaited = NoteAwaited::from_bool(send(command).accepted());
    }

    /// Show the caret of the note just added, once a layout places it.
    pub(crate) fn settle_note(&mut self) {
        if self.note.awaited == NoteAwaited::Added && self.note_focus().is_some() {
            self.note.awaited = NoteAwaited::None;
            self.reveal_caret();
        }
    }

    /// Run a command of the menu of a note, on the note that holds the caret
    /// (`PROSE-UI-631`, `PROSE-UI-632`). The caret of a deleted note goes
    /// where its call was (`PROSE-UI-635`).
    pub(crate) fn note_command(
        &mut self,
        id: StaticKey<Commands>,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) {
        let Some(NoteFocus { footnote_id, .. }) = self.note_focus() else {
            return;
        };
        let back = self.cursor.and_then(|c| self.after_call(c.block_id));
        // The deletion takes the call, and moves this place back over it.
        if id != crate::ui::commands::DELETE_FOOTNOTE
            || send(ProseCommand::DeleteFootnote { footnote_id }).accepted()
        {
            let _ = self.jump_if(back);
        }
    }

    /// The call of the note that holds the caret, on the laid run of its
    /// block, which the page shows brighter (`PROSE-UI-628`).
    pub(crate) fn lit_call(&self) -> Option<(BlockId, Span<RunChar>)> {
        let (holder, laid) = self.note_of(self.cursor?.block_id)?.at;
        let at = laid.as_axis::<RunChar>();
        let span = Span::<RunChar>::new(at, at + Len::<RunChar>::new(1));
        Some((block_id(holder), span))
    }

    /// Where an empty note that holds the caret of a writer shows its hint
    /// (`PROSE-UI-629`).
    fn note_hint(&self) -> Option<LineHint> {
        let block = self.cursor?.block_id;
        let page = self.note_page(block)?;
        let empty = self.block_len(block).is_zero() && self.composing.is_empty();
        if !empty || self.band.access == ReadsOnly::Reads {
            return None;
        }
        let mut slots = self.note_slots(page).into_iter();
        let slot = slots.find(|slot| slot.block == tree_id(block))?;
        let run = self.run_of(block)?;
        let caret = run.caret_box_at(Pos::<RunChar>::ZERO, self.caret_affinity);
        let at = self.column.doc_to_screen(
            &self.viewport,
            page,
            self.part(page).sheet.margin_left + run.indent() + Px::<Doc>::new(caret.x0 as f32),
            slot.top + Px::<Doc>::new(caret.y0 as f32),
        );
        Some(self.line_hint(run, at))
    }

    /// The hint an empty `run` shows, its line starting at `at`.
    pub(super) fn line_hint(
        &self,
        run: &crate::logic::layout::run::ParleyRunData,
        at: Point<Px<View>>,
    ) -> LineHint {
        let caret = run.caret_box_at(Pos::<RunChar>::ZERO, self.caret_affinity);
        let tall = (caret.y1 - caret.y0) as f32;
        let size = run.style().map_or(tall, |style| style.font_size.get());
        let scaled = |length: f32| Px::<View>::new(length * self.viewport.scale());
        LineHint {
            at,
            tall: scaled(tall),
            size: scaled(size),
        }
    }

    /// What the window shows of a note the caret enters: the line of the
    /// caret, over the creation bar (`PROSE-UI-650`).
    pub(super) fn note_reveal_span(&self) -> Option<(Px<Doc>, Px<Doc>)> {
        self.note_focus()?;
        let (top, bottom) = self.caret_span()?;
        let room = Px::<Doc>::new(BAR_ROOM.get() / self.viewport.scale());
        Some((
            top,
            (bottom + room).min(top + self.viewport.visible_height()),
        ))
    }
}
