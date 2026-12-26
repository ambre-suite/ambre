//! What a view shows of the lines, and what the state keeps until the view
//! confirms a change.

use super::order::LineOrder;
use super::{commands, runs};
use crate::logic::{TrameOutcome, TrameState};
use crate::message::{LineLayout, SelectionKind, TrameCommand, TrameEvent, TrameRefusal};
use ambre_bus::{CellPos, CellRect, Col, Row};
use ambre_core::Seq;
use ambre_core::id::{Id, Sheet};
use ambre_core::index::{Len, Pos};

/// How many past orders one view keeps: the one it shows, and the two before
/// the current one. A tab that sleeps under a stream of changes then holds
/// three, whatever the stream.
const KEPT_ORDERS: Len<KeptOrder> = Len::<KeptOrder>::new(3);

/// The axis of the past orders a view keeps.
#[derive(PartialEq, Eq)]
enum KeptOrder {}

impl ambre_core::index::Axis for KeptOrder {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("KeptOrder");
}

/// A selection as the view reported it, on the lines the view showed.
#[derive(Debug, Clone)]
struct Reported {
    active: CellPos,
    corner: CellPos,
    extra: Vec<CellRect>,
}

/// Whether the tracked selection still covers the lines the user selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Held {
    Whole,
    /// A peer deleted one of its lines, or put another between two of them.
    Broken,
}

/// Whether the selection that follows a confirmed layout arrived.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Confirmed {
    Read,
    Awaited,
}

/// What a view shows of the lines, and what it did not confirm yet.
#[derive(Debug)]
pub(in crate::logic) struct ShownLines {
    /// The sheet the orders are of.
    pub(super) sheet: Id<Sheet>,
    /// The layout the document has now.
    pub(super) current: Seq<LineLayout>,
    /// The layout the view last confirmed.
    pub(super) shown: Seq<LineLayout>,
    /// The order of each layout from `shown` on that a change ended. `None` is
    /// one an own edit made unreadable. Empty when the view
    /// shows the document.
    pub(super) kept: Vec<(Seq<LineLayout>, Option<LineOrder>)>,
    reported: Reported,
    pub(super) held: Held,
    /// The view confirmed a layout, and its selection is still to come.
    confirmed: Confirmed,
    /// The order before the merge under way.
    before: Option<LineOrder>,
    /// The event the merge under way owes the view.
    owed: Option<TrameEvent>,
}

/// The lines a command names.
#[derive(Clone, Copy)]
pub(super) enum Named<'a> {
    /// The ones the document has now.
    Now,
    /// The ones of an earlier order.
    Then(&'a LineOrder),
    /// Ones nobody can tell any more.
    Lost,
}

impl ShownLines {
    fn new(sheet: Id<Sheet>, reported: Reported) -> Self {
        let first = Seq::<LineLayout>::ZERO.next();
        Self {
            sheet,
            current: first,
            shown: first,
            kept: Vec::new(),
            reported,
            held: Held::Whole,
            confirmed: Confirmed::Read,
            before: None,
            owed: None,
        }
    }

    /// The view shows the document as it is now, on `sheet`.
    fn catch_up(&mut self, sheet: Id<Sheet>) {
        self.sheet = sheet;
        self.shown = self.current;
        self.kept.clear();
        self.held = Held::Whole;
    }

    /// The lines a command that arrives now names.
    pub(super) fn named(&self) -> Named<'_> {
        if self.shown == self.current {
            return Named::Now;
        }
        match self.kept.first() {
            Some((layout, Some(order))) if *layout == self.shown => Named::Then(order),
            _ => Named::Lost,
        }
    }

    /// Keep `order`, which a change just ended.
    fn end_layout(&mut self, order: Option<LineOrder>) {
        self.kept.push((self.current, order));
        self.current = self.current.next();
        if Len::<KeptOrder>::of(self.kept.len()) > KEPT_ORDERS {
            // The first is the one on screen. The view confirms the newest
            // when it wakes, and goes through the others without stopping.
            self.kept.remove(1);
        }
    }
}

impl TrameState {
    /// Take the layout the view says it shows. Answers nothing: the view
    /// reports its selection right after.
    pub(in crate::logic) fn take_shown(&mut self, layout: Option<Seq<LineLayout>>) -> TrameOutcome {
        let sheet = self.active_sheet.clone();
        match (&mut self.shown_lines, layout) {
            (Some(shown), Some(layout)) => {
                if layout > shown.shown && layout <= shown.current {
                    shown.shown = layout;
                    shown.confirmed = Confirmed::Awaited;
                    shown.kept.retain(|(kept, _)| *kept >= layout);
                }
            }
            (Some(shown), None) => shown.catch_up(sheet),
            (none @ None, _) => {
                let reported = Reported {
                    active: self.active,
                    corner: self.selection.corner,
                    extra: self.selection.extra.clone(),
                };
                *none = Some(ShownLines::new(sheet, reported));
            }
        }
        self.place_selection();
        TrameOutcome::display_only(Vec::new())
    }

    /// Note the lines before a merge. A state no view follows notes nothing.
    pub(in crate::logic) fn before_merge(&mut self) {
        let order = LineOrder::of(&self.index);
        if let Some(shown) = &mut self.shown_lines
            && shown.sheet == self.active_sheet
        {
            shown.before = Some(order);
        }
    }

    /// Compare the lines with those before the merge, once the position cache
    /// follows it. When a line moved, the order the view shows is kept, and
    /// the view is owed the runs (`TRAME-UI-282`).
    pub(in crate::logic) fn after_merge(&mut self) {
        let Some(shown) = &mut self.shown_lines else {
            return;
        };
        if shown.sheet != self.active_sheet {
            shown.before = None;
            shown.catch_up(self.active_sheet.clone());
            return;
        }
        let Some(before) = shown.before.take() else {
            return;
        };
        let reported = &shown.reported;
        let near = std::iter::once(CellRect::spanning(reported.active, reported.corner))
            .chain(reported.extra.iter().copied());
        let (rows, cols): (Vec<_>, Vec<_>) = near.map(|r| (r.rows(), r.cols())).unzip();
        let rows = runs::moves::<Row>(&before.rows, &self.index, &rows);
        let cols = runs::moves::<Col>(&before.cols, &self.index, &cols);
        if runs::holds_still(&rows) && runs::holds_still(&cols) {
            return;
        }
        let from = shown.current;
        shown.end_layout(Some(before));
        shown.owed = Some(TrameEvent::LinesMoved {
            from,
            to: shown.current,
            rows,
            cols,
        });
        self.place_selection();
    }

    /// Put what the merge owes the view ahead of `events`.
    pub(in crate::logic) fn tell_lines_moved(&mut self, events: &mut Vec<TrameEvent>) {
        if let Some(owed) = self.shown_lines.as_mut().and_then(|s| s.owed.take()) {
            events.insert(0, owed);
        }
    }

    /// The event a view that lost one takes before the rest of the state. It
    /// tells no line, so the view drops the cells it holds.
    pub(in crate::logic) fn lines_now(&self) -> Option<TrameEvent> {
        let shown = self.shown_lines.as_ref()?;
        (shown.shown != shown.current).then(|| TrameEvent::LinesMoved {
            from: shown.current,
            to: shown.current,
            rows: crate::message::LineMoves::untold(),
            cols: crate::message::LineMoves::untold(),
        })
    }

    /// The lines before an own command, when the view shows an earlier order.
    pub(in crate::logic) fn before_own_edit(&self) -> Option<LineOrder> {
        self.shown_lines
            .as_ref()
            .is_some_and(|s| !s.kept.is_empty() && s.sheet == self.active_sheet)
            .then(|| LineOrder::of(&self.index))
    }

    /// Compare the lines with those before an own command.
    ///
    /// The author of an own edit counts its lines in from the moment it
    /// leaves. When a peer's change was on its way to them too, a position
    /// they send next reads two ways. So each one is refused until the view
    /// confirms a layout that holds both changes.
    pub(in crate::logic) fn after_own_edit(
        &mut self,
        before: Option<LineOrder>,
        told: &mut Vec<TrameEvent>,
    ) {
        let Some(shown) = &mut self.shown_lines else {
            return;
        };
        if shown.sheet != self.active_sheet {
            shown.catch_up(self.active_sheet.clone());
            self.place_selection();
            return;
        }
        let Some(before) = before else { return };
        let after = LineOrder::of(&self.index);
        let outlives = |order: &LineOrder| order.outlives(&before, &after);
        let holds = |(_, order): &(_, Option<LineOrder>)| order.as_ref().is_some_and(outlives);
        if before == after || shown.kept.iter().all(holds) {
            return;
        }
        if let Some(event) = self.lose_shown_lines() {
            told.insert(0, event);
        }
    }

    /// Hold no order any more, and tell the view a new layout. Each position is
    /// refused until the view confirms it.
    fn lose_shown_lines(&mut self) -> Option<TrameEvent> {
        let shown = self.shown_lines.as_mut()?;
        let from = shown.current;
        for (_, order) in &mut shown.kept {
            *order = None;
        }
        shown.end_layout(None);
        let to = shown.current;
        self.place_selection();
        Some(TrameEvent::LinesMoved {
            from,
            to,
            rows: crate::message::LineMoves::untold(),
            cols: crate::message::LineMoves::untold(),
        })
    }

    /// The answer to a command that names a line a peer moved or deleted.
    ///
    /// The author of a refused insert, delete or paste counts it in all the
    /// same. So the positions they sent after it are refused too.
    pub(super) fn refuse(&mut self, cmd: &TrameCommand) -> TrameOutcome {
        let mut told: Vec<TrameEvent> = Vec::new();
        if commands::others_count_on(cmd) {
            told.extend(self.lose_shown_lines());
        }
        told.push(TrameEvent::DataReset);
        told.push(TrameEvent::Error {
            refusal: TrameRefusal::LinesMoved,
        });
        TrameOutcome::display_only(told)
    }

    /// Note the selection `cmd` reports, on the lines the view shows, then
    /// track the cells it covers now.
    ///
    /// The first selection on a new layout answers the data rules too: the
    /// merge described them over the lines it guessed the view would select.
    pub(in crate::logic) fn report_view_selection(&mut self) -> Option<TrameEvent> {
        let shown = self.shown_lines.as_mut()?;
        let awaited = std::mem::replace(&mut shown.confirmed, Confirmed::Read);
        shown.reported = Reported {
            active: self.active,
            corner: self.selection.corner,
            extra: self.selection.extra.clone(),
        };
        self.place_selection();
        (awaited == Confirmed::Awaited).then(|| self.data_rules_event())
    }

    /// Put the tracked selection on the lines the view reported it on. A part
    /// that is gone stays at its position, and the selection reads broken.
    fn place_selection(&mut self) {
        let Some(shown) = &mut self.shown_lines else {
            return;
        };
        let reported = &shown.reported;
        let live = CellRect::spanning(reported.active, reported.corner);
        let (cell, rect): (Box<Place<CellPos>>, Box<Place<CellRect>>) = match shown.named() {
            Named::Now => (Box::new(Some), Box::new(Some)),
            Named::Then(order) => {
                let now = order.on(&self.index);
                (
                    Box::new(move |at| now.cell(at)),
                    Box::new(move |r| now.rect(r)),
                )
            }
            Named::Lost => (Box::new(|_| None), Box::new(|_| None)),
        };
        // A band covers the whole of the other axis, whatever lines it holds.
        let band = match self.selection.kind {
            SelectionKind::Cells => live,
            SelectionKind::Cols => CellRect::spanning(
                CellPos::new(Pos::ZERO, live.top_left.col),
                CellPos::new(crate::LAST_ROW, live.bottom_right.col),
            ),
            SelectionKind::Rows => CellRect::spanning(
                CellPos::new(live.top_left.row, Pos::ZERO),
                CellPos::new(live.bottom_right.row, crate::LAST_COL),
            ),
        };
        let whole = rect(band).is_some() && reported.extra.iter().all(|r| rect(*r).is_some());
        self.active = cell(reported.active).unwrap_or(reported.active);
        self.selection.corner = cell(reported.corner).unwrap_or(reported.corner);
        self.selection.extra = reported
            .extra
            .iter()
            .map(|r| rect(*r).unwrap_or(*r))
            .collect();
        drop((cell, rect));
        shown.held = if whole { Held::Whole } else { Held::Broken };
    }

    /// The order of the sheet the reader leaves, as the view shows it. An edit
    /// session keeps it for the fill it may still send.
    pub(in crate::logic) fn order_on_screen(&self) -> Option<LineOrder> {
        let shown = self.shown_lines.as_ref()?;
        match shown.named() {
            Named::Now => Some(LineOrder::of(&self.index)),
            Named::Then(order) => Some(order.clone()),
            Named::Lost => None,
        }
    }
}

/// A position or a rectangle of the view, read on the lines of the document.
type Place<'a, T> = dyn Fn(T) -> Option<T> + 'a;
