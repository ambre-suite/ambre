//! The ruler's state, published to the chrome
//! (`features/ambre-spec-prose-ruler.md section 3`).
//!
//! The ruler is a DOM band above the page. This view knows where the page
//! column sits and which block holds the caret. It publishes a
//! [`RulerState`], and the element renders it. A drag lives in the element as
//! a [`RulerDrag`], which writes nothing. Its release comes back here as one
//! [`RulerRelease`] and leaves as one command (`PROSE-UI-063`,
//! `PROSE-UI-076`).

use ambre_client_core::MeasureSystem;
use ambre_core::{Mm, PrintLength, Pt};
use ambre_core::{Px, View};

use crate::logic::outcome::tree_id;
use crate::message::{ParagraphStyle, ProseCommand, TabAlignment, TabLeader, TabStop};
use crate::ui::state::ProseUiState;

/// One key or stop of the ruler.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RulerHandle {
    /// Where the first line starts, from the left indent: right of it, or
    /// left of it for a first line that hangs (`PROSE-UI-414`).
    IndentFirst,
    /// The block under the hanging key: the whole paragraph, the first line
    /// with it.
    IndentLeft,
    /// Where the lines after the first start, the first line left where it
    /// is, on either side of them (`PROSE-UI-384`).
    Hanging,
    /// Where every line of the paragraph ends.
    IndentRight,
    /// The stop the press found, at its position.
    Stop(TabStop),
    /// A press on the scale, away from every key: a new stop.
    NewStop,
}

ambre_core::define_flag! {
    /// Whether the ruler shows its handles.
    pub enum RulerHandles {
        /// The handles are hidden.
        Hidden,
        /// The handles show the caret block's indents.
        Visible,
    }
}

/// Whether a dragged stop is still over the ruler, or pulled off it, which
/// removes it on release (`PROSE-UI-388`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OnRuler {
    #[default]
    Over,
    PulledOff,
}

/// Whether this user shows the ruler: a setting of the account, hidden by
/// default (`PROSE-UI-307`). The toggle writes nothing into the document
/// (`PROSE-UI-284`).
pub use ambre_client_core::RulerShown;

/// One mark of the scale: a figure on each unit, a tick on each half
/// (`PROSE-UI-376`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tick {
    /// Where it sits on the canvas.
    pub x: Px<View>,
    /// The figure it shows, a count of units from the left margin, or none
    /// for a half tick and for the zero.
    pub figure: Option<ambre_core::Count<RulerUnits>>,
}

/// The units a figure of the scale counts.
pub enum RulerUnits {}

impl ambre_core::NarrowCount for RulerUnits {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("RulerUnits");
}

/// What the ruler shows, rebuilt on every frame from the caret and the column.
///
/// The positions are in pixels of the view, from the canvas's corner. The
/// chrome moves the band onto the page by the canvas origin, and moves a
/// pointer back by the same origin.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RulerState {
    /// Hidden with no caret, or with a caret in a block the page column
    /// does not measure.
    pub visible: RulerHandles,
    /// How wide the canvas is: the band spans it (`PROSE-UI-379`).
    pub canvas_width: Px<View>,
    /// Where the page's content column starts on the canvas.
    pub page_left: Px<View>,
    /// How wide the content column is on the canvas.
    pub content_width: Px<View>,
    /// Where the sheet starts on the canvas, and how wide it is: the margins
    /// show shaded on both sides of the column (`PROSE-UI-377`).
    pub sheet_left: Px<View>,
    pub sheet_width: Px<View>,
    /// How wide one point is on the canvas, at the zoom the column is drawn at.
    pub point_width: Px<View>,
    /// The unit the scale counts in, by the locale of the document
    /// (`PROSE-UI-375`).
    pub measure: MeasureSystem,
    /// The caret block's indents as the page lays it out (`PROSE-UI-075`).
    pub indent_first: PrintLength<Pt>,
    pub indent_left: PrintLength<Pt>,
    pub indent_right: PrintLength<Pt>,
    /// The caret block's stops, by position (`PROSE-UI-378`).
    pub tab_stops: Vec<TabStop>,
}

/// The narrowest text a drag may leave between the two side indents.
const MIN_TEXT: PrintLength<Pt> = PrintLength::<Pt>::new(36.0);

/// The points in one unit of a measure system: a centimetre, or an inch.
#[must_use]
pub fn unit_points(measure: MeasureSystem) -> PrintLength<Pt> {
    match measure {
        MeasureSystem::Metric => PrintLength::<Mm>::new(10.0).in_unit::<Pt>(),
        MeasureSystem::UsCustomary => PrintLength::<Pt>::new(72.0),
    }
}

/// A length to the nearest quarter of a unit (`PROSE-UI-381`).
#[must_use]
pub fn snapped(length: PrintLength<Pt>, measure: MeasureSystem) -> PrintLength<Pt> {
    let quarter = unit_points(measure) * 0.25;
    quarter * (length / quarter).round()
}

/// A length as the ruler names it: to 0.05 of its unit, the decimal mark of
/// the language, and the unit (`PROSE-UI-383`).
#[must_use]
pub fn length_text(length: PrintLength<Pt>, measure: MeasureSystem) -> String {
    let units = length / unit_points(measure);
    let twentieths = (units * 20.0).round();
    // A fraction of 0.05 reads in two digits, and its trailing zero goes.
    let hundredths = format!("{:.2}", twentieths / 20.0);
    let trimmed = hundredths.trim_end_matches('0').trim_end_matches('.');
    let unit = match measure {
        MeasureSystem::Metric => "cm",
        MeasureSystem::UsCustomary => ambre_commands::tr!("in", "po"),
    };
    format!(
        "{} {unit}",
        trimmed.replace('.', ambre_commands::tr!(".", ","))
    )
}

/// The alignment a press on the selector picks next: left, centred, right,
/// decimal, then left again (`PROSE-UI-389`).
#[must_use]
pub fn next_alignment(alignment: TabAlignment) -> TabAlignment {
    match alignment {
        TabAlignment::Left => TabAlignment::Center,
        TabAlignment::Center => TabAlignment::Right,
        TabAlignment::Right => TabAlignment::Decimal,
        TabAlignment::Decimal => TabAlignment::Left,
    }
}

impl RulerState {
    /// A length in points, on the canvas.
    fn on_canvas(&self, length: PrintLength<Pt>) -> Px<View> {
        self.point_width * length.get()
    }

    /// A length on the canvas, in points.
    fn in_points(&self, length: Px<View>) -> PrintLength<Pt> {
        PrintLength::<Pt>::new(length / self.point_width)
    }

    /// Where a handle sits on the canvas.
    #[must_use]
    pub fn handle_x(&self, handle: RulerHandle) -> Px<View> {
        match handle {
            RulerHandle::IndentFirst => {
                self.page_left + self.on_canvas(self.indent_left + self.indent_first)
            }
            RulerHandle::IndentLeft | RulerHandle::Hanging | RulerHandle::NewStop => {
                self.page_left + self.on_canvas(self.indent_left)
            }
            RulerHandle::IndentRight => {
                self.page_left + self.content_width - self.on_canvas(self.indent_right)
            }
            RulerHandle::Stop(stop) => self.page_left + self.on_canvas(stop.position),
        }
    }

    /// The marks of the scale across the sheet: zero on the left margin, a
    /// tick each half unit, a figure each unit counting outward
    /// (`PROSE-UI-376`).
    #[must_use]
    pub fn ticks(&self) -> Vec<Tick> {
        let half = self.on_canvas(unit_points(self.measure) * 0.5);
        if half <= Px::<View>::ZERO || !half.get().is_finite() {
            return Vec::new();
        }
        let from = ((self.sheet_left - self.page_left) / half).ceil();
        let to = ((self.sheet_left + self.sheet_width - self.page_left) / half).floor();
        if !from.is_finite() || !to.is_finite() || to - from > 400.0 {
            return Vec::new();
        }
        let mut ticks = Vec::new();
        let mut step = from;
        while step <= to {
            let whole = step % 2.0 == 0.0;
            let figure = (whole && step != 0.0).then(|| {
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a count of at most 200 whole units, made positive"
                )]
                let units = (step / 2.0).abs() as u32;
                ambre_core::Count::<RulerUnits>::new(units)
            });
            ticks.push(Tick {
                x: self.page_left + half * step,
                figure,
            });
            step += 1.0;
        }
        ticks
    }

    /// Whether a press at `x` may place a stop: over the content column, never
    /// over a margin, which takes no gesture (`PROSE-UI-377`).
    #[must_use]
    pub fn takes_new_stop(&self, x: Px<View>) -> bool {
        x >= self.page_left && x <= self.page_left + self.content_width
    }

    /// The value a handle dropped at `x` stands for, to the nearest quarter
    /// unit (`PROSE-UI-381`). An indent stays inside the content column and
    /// short of the other side. No drag so leaves a paragraph without room
    /// for its text (`PROSE-UI-228`, `PROSE-UI-229`). The first line may
    /// hang left of the rest, down to the left margin (`PROSE-UI-414`). The
    /// left block stops where a hanging first line meets it (`PROSE-UI-415`). A stop stays on the column.
    #[must_use]
    pub fn points_at(&self, handle: RulerHandle, x: Px<View>) -> PrintLength<Pt> {
        let held = match handle {
            RulerHandle::IndentFirst => self.indent_first,
            RulerHandle::IndentLeft | RulerHandle::Hanging | RulerHandle::NewStop => {
                self.indent_left
            }
            RulerHandle::IndentRight => self.indent_right,
            RulerHandle::Stop(stop) => stop.position,
        };
        let column = self.in_points(self.content_width);
        // The scale counts from the left margin, so a value snaps there,
        // whichever side it is read from.
        let on_scale = snapped(self.in_points(x - self.page_left), self.measure);
        let raw = match handle {
            // The first line counts from the left indent.
            RulerHandle::IndentFirst => on_scale - self.indent_left,
            RulerHandle::IndentRight => column - on_scale,
            _ => on_scale,
        };
        // A pointer that is not a number, or a point of no width, leaves the
        // value where it is.
        if !raw.is_finite() || !column.is_finite() {
            return held;
        }
        let room =
            |other: PrintLength<Pt>| (column - other - MIN_TEXT).max(PrintLength::<Pt>::ZERO);
        let ceiling = match handle {
            RulerHandle::IndentFirst => room(self.indent_left + self.indent_right),
            RulerHandle::IndentLeft | RulerHandle::Hanging => room(self.indent_right),
            RulerHandle::IndentRight => room(self.indent_left),
            RulerHandle::Stop(_) | RulerHandle::NewStop => column,
        };
        let floor = match handle {
            // A first line hangs as far as the left margin, and no further.
            RulerHandle::IndentFirst => -self.indent_left,
            // The block carries a hanging first line, which stops on the
            // margin first.
            RulerHandle::IndentLeft => (-self.indent_first).max(PrintLength::<Pt>::ZERO),
            _ => PrintLength::<Pt>::ZERO,
        };
        // A paragraph laid out past the column leaves a floor over the
        // ceiling: the ceiling wins, as it did before a first line could hang.
        raw.max(floor).min(ceiling)
    }
}

/// A handle in motion, held by the element. It paints the handle at the
/// pointer and writes nothing until [`RulerDrag::release`] (`PROSE-UI-076`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RulerDrag {
    pub handle: RulerHandle,
    /// Where the handle is painted, on the canvas.
    pub at: Px<View>,
    /// Whether a stop is pulled off the ruler.
    pub on: OnRuler,
}

impl RulerDrag {
    /// A press on a handle.
    #[must_use]
    pub fn press(handle: RulerHandle, x: Px<View>) -> Self {
        Self {
            handle,
            at: x,
            on: OnRuler::Over,
        }
    }

    /// The pointer moved: the handle follows it, and nothing else happens.
    pub fn move_to(&mut self, x: Px<View>) {
        self.at = x;
    }

    /// The pointer left the ruler, or came back over it. Only a stop that
    /// already stood can be pulled off.
    pub fn pull(&mut self, on: OnRuler) {
        if matches!(self.handle, RulerHandle::Stop(_)) {
            self.on = on;
        }
    }

    /// The release: the one value the whole gesture stands for. A new stop
    /// takes `alignment`, the pick of the selector.
    #[must_use]
    pub fn release(self, ruler: &RulerState, alignment: TabAlignment) -> RulerRelease {
        RulerRelease {
            handle: self.handle,
            points: ruler.points_at(self.handle, self.at),
            on: self.on,
            alignment,
        }
    }
}

/// A released handle, the value it set, and for a new stop its alignment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RulerRelease {
    pub handle: RulerHandle,
    pub points: PrintLength<Pt>,
    pub on: OnRuler,
    pub alignment: TabAlignment,
}

impl ProseUiState {
    /// The ruler as it stands. The handles follow the block the caret is in
    /// (`PROSE-UI-064`). They show the indents and the stops it is laid out
    /// with, not its stored keys (`PROSE-UI-075`). The scale is the page's
    /// content column, at the zoom and the offset the column is drawn at
    /// (`PROSE-UI-065`).
    #[must_use]
    pub fn ruler(&self) -> RulerState {
        let layout = &self.shaped.layout;
        let zoom = self.viewport.zoom;
        let sheet_left = self.column.left(&self.viewport);
        let mut ruler = RulerState {
            visible: RulerHandles::Hidden,
            canvas_width: self.viewport.width,
            page_left: sheet_left + layout.margin_left.zoomed(zoom),
            content_width: layout.content_width.zoomed(zoom),
            sheet_left,
            sheet_width: layout.page_width.zoomed(zoom),
            point_width: PrintLength::<Pt>::new(1.0).to_doc_px().zoomed(zoom),
            measure: self.shaped.measure,
            indent_first: PrintLength::<Pt>::ZERO,
            indent_left: PrintLength::<Pt>::ZERO,
            indent_right: PrintLength::<Pt>::ZERO,
            tab_stops: Vec::new(),
        };
        let style = self
            .cursor
            .as_ref()
            .map(|cursor| tree_id(cursor.block_id))
            .filter(|id| self.flow_index(id).is_some())
            .and_then(|id| self.shaped.blocks.get(&id))
            .and_then(|run| run.data().style().cloned());
        if let Some(style) = style {
            ruler.visible = RulerHandles::Visible;
            // A first line left of the rest shows left of the block, as the
            // page lays it out (`PROSE-UI-413`, `PROSE-FEAT-310`).
            ruler.indent_first = style.indent_first.to_pt();
            ruler.indent_left = style.indent_left.to_pt();
            ruler.indent_right = style.indent_right.to_pt();
            ruler.tab_stops = style.tab_stops;
        }
        ruler
    }

    /// The one command a released handle stands for. An indent carries the
    /// caret block's property that moved and no other, so a concurrent change
    /// to another property survives (`PROSE-FEAT-025`). A stop is placed,
    /// moved or removed in one write (`PROSE-UI-386` to `PROSE-UI-388`). A
    /// release that moved nothing writes nothing (`PROSE-UI-063`).
    #[must_use]
    pub fn ruler_release(&self, release: RulerRelease) -> Option<ProseCommand> {
        let ruler = self.ruler();
        if ruler.visible == RulerHandles::Hidden || !release.points.is_finite() {
            return None;
        }
        let block_id = self.cursor.as_ref()?.block_id;
        let points = release.points;
        let mut style = ParagraphStyle::default();
        match release.handle {
            RulerHandle::IndentFirst if points != ruler.indent_first => {
                style.indent_first = Some(points);
            }
            RulerHandle::IndentLeft if points != ruler.indent_left => {
                style.indent_left = Some(points);
            }
            // The first line keeps its place on the page, and hangs once the
            // rest passes it (`PROSE-UI-384`).
            RulerHandle::Hanging if points != ruler.indent_left => {
                style.indent_left = Some(points);
                style.indent_first = Some(ruler.indent_left + ruler.indent_first - points);
            }
            RulerHandle::IndentRight if points != ruler.indent_right => {
                style.indent_right = Some(points);
            }
            RulerHandle::Stop(stop) => {
                let to = (release.on == OnRuler::Over).then_some(TabStop {
                    position: points,
                    ..stop
                });
                if to == Some(stop) {
                    return None;
                }
                return Some(ProseCommand::SetTabStop {
                    block_id,
                    from: Some(stop.position),
                    to,
                });
            }
            RulerHandle::NewStop => {
                return Some(ProseCommand::SetTabStop {
                    block_id,
                    from: None,
                    to: Some(TabStop {
                        position: points,
                        alignment: release.alignment,
                        leader: TabLeader::None,
                    }),
                });
            }
            _ => return None,
        }
        Some(ProseCommand::SetParagraphStyle { block_id, style })
    }
}

/// The unit tests of the `ruler` module.
#[cfg(test)]
#[path = "ruler_tests.rs"]
mod tests;
