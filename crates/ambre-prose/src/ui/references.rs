//! The picker of a cross reference, and the line under each reference
//! (`features/ambre-spec-prose-cross-references.md section 4`).
//!
//! The picker hangs under the caret and holds no place of its own. The caret
//! follows the edits of the others, and the reference lands where it stands.

use ambre_core::index::{Len, Pos};
use ambre_core::{Byte, Point, Px, Surface, View};
use ambre_draw::{Consumed, DrawSurface, Line, Rect};

use crate::logic::layout::ref_texts::BROKEN;
use crate::logic::layout::run::{ParleyRunData, RunChar};
use crate::message::{
    CrossRefKind, CrossRefTarget, ProseCommand, ProseEvent, RefTarget, ResolvedCrossRef,
};
use crate::ui::highlight::{Highlight, HighlightKind};
use crate::ui::paint::PagePalette;
use crate::ui::state::{ProseUiState, SendResult};

/// The dash and the gap of the line under a broken reference.
const DASH: Px<Surface> = Px::<Surface>::new(3.0);

/// The picker of a cross reference.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Picker {
    #[default]
    Closed,
    /// Open, and the document has yet to say what a reference can name.
    Asked,
    Open(Vec<RefTarget>),
}

/// The references of the document as last resolved, and the picker of a new
/// one.
#[derive(Clone, Debug, Default)]
pub struct References {
    pub list: Vec<ResolvedCrossRef>,
    picker: Picker,
}

/// What a press of the picker hands the view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefPick {
    /// A reference to this target, which shows this.
    Insert(CrossRefTarget, CrossRefKind),
    /// The picker closes and writes nothing.
    Close,
}

impl References {
    /// Keep what the Logic thread said of the references. A list that comes
    /// after the picker closed is late, and opens nothing.
    pub(crate) fn take(&mut self, event: &ProseEvent) {
        match event {
            ProseEvent::CrossRefsUpdated { refs } => self.list.clone_from(refs),
            ProseEvent::RefTargets { targets } if self.picker != Picker::Closed => {
                self.picker = Picker::Open(targets.clone());
            }
            _ => {}
        }
    }

    /// What the open picker lists, `None` while it is closed or waits.
    #[must_use]
    pub fn offered(&self) -> Option<&Vec<RefTarget>> {
        match &self.picker {
            Picker::Open(targets) => Some(targets),
            Picker::Closed | Picker::Asked => None,
        }
    }
}

impl ProseUiState {
    /// Open the picker under the caret, and ask what a reference can name
    /// (`PROSE-UI-583`). A reader opens none.
    pub(crate) fn open_ref_picker(&mut self, send: &mut dyn FnMut(ProseCommand) -> SendResult) {
        if self.cursor.is_none() || self.band.access == crate::ui::band::ReadsOnly::Reads {
            return;
        }
        if send(ProseCommand::ListRefTargets).accepted() {
            self.cross_refs.picker = Picker::Asked;
        }
    }

    /// Where the open picker hangs on the canvas, `None` while it is closed.
    #[must_use]
    pub fn ref_picker_at(&self) -> Option<Point<Px<View>>> {
        if self.cross_refs.picker == Picker::Closed {
            return None;
        }
        let cursor = self.cursor?;
        self.under((cursor.block_id, cursor.offset))
    }

    /// Act on a press of the picker, which closes it: one reference at the
    /// caret, or after the selected text, which stays.
    pub(crate) fn pick_reference(&mut self, pick: &RefPick) -> Option<ProseCommand> {
        self.cross_refs.picker = Picker::Closed;
        let RefPick::Insert(target, kind) = pick else {
            return None;
        };
        let caret = self.cursor.map(|cursor| (cursor.block_id, cursor.offset));
        let (block_id, pos) = self.selection().map(|(_, end)| end).or(caret)?;
        Some(ProseCommand::InsertCrossRef {
            block_id,
            pos,
            target: *target,
            kind: kind.clone(),
        })
    }
}

/// Add a mark over each reference of a run, read off the run itself, so the
/// line follows the text at every key (`PROSE-UI-695`).
pub(crate) fn mark(run: &ParleyRunData, marks: &mut Vec<Highlight>) {
    if run.marks().iter().all(|span| span.reference.is_none()) {
        return;
    }
    for (index, (byte, letter)) in run.text().char_indices().enumerate() {
        if letter != crate::logic::document::CARRIER {
            continue;
        }
        let byte = Pos::<Byte>::from_usize(byte);
        let shown = run.marks().iter().find_map(|span| {
            let shown = span.reference.as_ref()?;
            (span.start <= byte && byte < span.end).then_some(shown)
        });
        let Some(shown) = shown else {
            continue;
        };
        let at = Pos::<RunChar>::from_usize(index);
        marks.push(Highlight {
            kind: if shown.as_str() == BROKEN {
                HighlightKind::BrokenReference
            } else {
                HighlightKind::Reference
            },
            span: ambre_core::index::Span::<RunChar>::new(at, at + Len::<RunChar>::ONE),
        });
    }
}

/// Draw the line under one box of a reference: whole, or dashed when its
/// target is gone. `No` for a highlight of another kind.
pub(crate) fn underline(
    surface: &mut dyn DrawSurface,
    palette: &PagePalette,
    kind: HighlightKind,
    rect: &Rect,
) -> Consumed {
    let base = rect.y1 - 1.0;
    let mut line = |from: f64, to: f64| {
        let line = Line::new((from, base), (to, base));
        surface.stroke_line(line, palette.highlight(kind), Px::<Surface>::new(1.0));
    };
    match kind {
        HighlightKind::Reference => line(rect.x0, rect.x1),
        HighlightKind::BrokenReference => {
            let mut x = rect.x0;
            while x < rect.x1 {
                line(x, (x + DASH.get()).min(rect.x1));
                x += DASH.get() * 2.0;
            }
        }
        _ => return Consumed::No,
    }
    Consumed::Yes
}
