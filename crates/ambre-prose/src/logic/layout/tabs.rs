//! The advance of each tab of a paragraph, out to the stop it reaches
//! (`features/ambre-spec-prose-tabs.md section 3`).
//!
//! The shaper knows no tab stop. A tab is shaped as a space, which has the
//! same length in bytes, so every offset of the text holds. The space then
//! takes the letter spacing that carries its advance to the stop. That
//! advance depends on where the tab starts. The start depends on the line
//! it breaks on, so the paragraph is shaped again until the breaks hold.

use super::run::{LocalByte, ParleyRunData, RunLine};
use crate::message::{TabAlignment, TabLeader, TabStop};
use ambre_core::index::Pos;
use ambre_core::{Byte, Doc, PrintLength, Pt, Px};
use ambre_draw::ParleyBrush;
use parley::Layout;

/// The interval of the default stops: 708 twentieths of a point, the
/// interval the Word writer declares (`PROSE-FEAT-340`).
pub const DEFAULT_TAB_INTERVAL: PrintLength<Pt> = PrintLength::<Pt>::new(35.4);

/// How many times a paragraph holding a tab is shaped at most. The first
/// pass measures, the second sets the advances, and a third answers a tab
/// that moved to another line. A fourth pass would chase a line that
/// oscillates, and the last shaping stands.
const TAB_PASSES: usize = 4;

/// The gap under which a tab sits on a stop rather than short of it. A tab
/// that starts on a stop runs to the next one, as in every word processor.
const ON_STOP: Px<Doc> = Px::<Doc>::new(0.01);

/// The tabs of a text and the letter spacing each one is shaped with, in
/// text order.
pub(super) struct Tabbed<'a> {
    pub(super) tabs: &'a [Pos<Byte>],
    pub(super) spacing: &'a [Px<Doc>],
}

/// What shapes a text, its tabs set to the spacing given, broken and not yet
/// aligned.
pub(super) type ShapeTabbed<'a> = dyn FnMut(&str, &Tabbed<'_>) -> Layout<ParleyBrush> + 'a;

/// A stop as the layout reads it: its distance from the left indent, its
/// alignment and its leader (`PROSE-FEAT-343`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LaidStop {
    pub(crate) x: Px<Doc>,
    pub(crate) alignment: TabAlignment,
    pub(crate) leader: TabLeader,
}

impl LaidStop {
    /// The stops of a paragraph, from the left indent. A stop sits at its
    /// distance from the left edge of the column, whatever the indents.
    #[must_use]
    pub(crate) fn of(stops: &[TabStop], indent_left: Px<Doc>) -> Vec<Self> {
        stops
            .iter()
            .map(|stop| Self {
                x: stop.position.to_doc_px() - indent_left,
                alignment: stop.alignment,
                leader: stop.leader,
            })
            .collect()
    }
}

/// Shape `text`, each tab carried to its stop. A text with no tab is shaped
/// once. Right-to-left text keeps its tabs as glyphs: a stop counted from
/// the left edge means nothing to it. `first_box` is the first-line indent.
pub(super) fn shape(
    text: &str,
    first_box: Px<Doc>,
    stops: &[LaidStop],
    build: &mut ShapeTabbed<'_>,
) -> Layout<ParleyBrush> {
    let tabs = tabs_of(text);
    if tabs.is_empty() || text.chars().any(super::measure::right_to_left) {
        let none = Tabbed {
            tabs: &[],
            spacing: &[],
        };
        return build(text, &none);
    }
    let shaped = shaped_text(text);
    let mut spacing = vec![Px::<Doc>::ZERO; tabs.len()];
    let mut layout = build(
        &shaped,
        &Tabbed {
            tabs: &tabs,
            spacing: &spacing,
        },
    );
    for _ in 1..TAB_PASSES {
        let next = spacing_of(&layout, &shaped, &tabs, &spacing, first_box, stops);
        if settled(&spacing, &next) {
            break;
        }
        spacing = next;
        layout = build(
            &shaped,
            &Tabbed {
                tabs: &tabs,
                spacing: &spacing,
            },
        );
    }
    layout
}

/// The tabs of `text`, by the byte each one starts at, in text order.
#[must_use]
fn tabs_of(text: &str) -> Vec<Pos<Byte>> {
    text.char_indices()
        .filter(|&(_, c)| c == '\t')
        .map(|(at, _)| Pos::<Byte>::from_usize(at))
        .collect()
}

/// The text the shaper reads: each tab as a space, so a tab breaks a line
/// as a space does and every byte offset holds.
#[must_use]
fn shaped_text(text: &str) -> String {
    text.replace('\t', " ")
}

/// What one cluster of a line is to the walk of its tabs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum CellKind {
    /// A tab, by the byte it starts at.
    Tab(Pos<Byte>),
    /// A decimal separator, which a decimal stop lines up.
    Separator,
    /// Any other cluster.
    Text,
}

/// One cluster of a line: what it is, and how wide it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cell {
    pub(crate) kind: CellKind,
    pub(crate) advance: Px<Doc>,
}

/// Where one tab of a line runs: from where it starts, how wide it is, and
/// what fills it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LaidTab {
    pub(crate) tab: Pos<Byte>,
    pub(crate) width: Px<Doc>,
    pub(crate) leader: TabLeader,
}

/// The cells of `line`, each cluster read against `text`, the text its
/// layout was shaped from. A tab is a cluster `is_tab` names.
pub(crate) fn cells_of(
    line: &parley::Line<'_, ParleyBrush>,
    text: &str,
    is_tab: &dyn Fn(Pos<Byte>) -> bool,
) -> Vec<Cell> {
    let mut cells = Vec::new();
    for run in line.runs() {
        for cluster in run.visual_clusters() {
            let start = cluster.text_range().start;
            let at = Pos::<Byte>::from_usize(start);
            let kind = if is_tab(at) {
                CellKind::Tab(at)
            } else if matches!(
                text.get(start..).and_then(|t| t.chars().next()),
                Some('.' | ',')
            ) {
                CellKind::Separator
            } else {
                CellKind::Text
            };
            cells.push(Cell {
                kind,
                advance: Px::<Doc>::new(cluster.advance()),
            });
        }
    }
    cells
}

/// Walk one line from `pen`, its start, and lay each tab out. A tab runs
/// to the first stop of the paragraph past its start. Past the last of
/// them, it runs to the next default stop (`PROSE-FEAT-340`,
/// `PROSE-FEAT-343`).
///
/// The segment of a tab is the text after it, up to the next tab or the
/// line end. A left stop starts the segment on it. A centred stop centres
/// it there, and a right stop ends it there. A decimal stop puts its first
/// separator there (`PROSE-FEAT-344` to `PROSE-FEAT-346`). A tab never
/// runs backwards.
pub(crate) fn walk_line(cells: &[Cell], mut pen: Px<Doc>, stops: &[LaidStop]) -> Vec<LaidTab> {
    let interval = DEFAULT_TAB_INTERVAL.to_doc_px();
    let mut laid = Vec::new();
    for (index, cell) in cells.iter().enumerate() {
        let CellKind::Tab(tab) = cell.kind else {
            pen += cell.advance;
            continue;
        };
        let stop = stops.iter().find(|stop| stop.x > pen + ON_STOP).copied();
        let (end, leader) = match stop {
            Some(stop) => {
                let after = cells
                    .get(index + 1..)
                    .unwrap_or_default()
                    .iter()
                    .take_while(|cell| !matches!(cell.kind, CellKind::Tab(_)));
                let segment: Px<Doc> = after.clone().map(|cell| cell.advance).sum();
                let held = match stop.alignment {
                    TabAlignment::Left => Px::<Doc>::ZERO,
                    TabAlignment::Center => segment / 2.0,
                    TabAlignment::Right => segment,
                    TabAlignment::Decimal => after
                        .take_while(|cell| cell.kind != CellKind::Separator)
                        .map(|cell| cell.advance)
                        .sum(),
                };
                ((stop.x - held).max(pen), stop.leader)
            }
            None => (next_stop(pen, interval), TabLeader::None),
        };
        laid.push(LaidTab {
            tab,
            width: end - pen,
            leader,
        });
        pen = end;
    }
    laid
}

/// The letter spacing each tab of `tabs` takes, so that it ends where the
/// walk of its line lays it.
///
/// `spacing` is what the tabs were shaped with in `layout`, in the order of
/// `tabs`. `first_box` is the width of the box ahead of the first line, the
/// first-line indent. Each line is walked from its start, the left indent.
#[must_use]
fn spacing_of(
    layout: &Layout<ParleyBrush>,
    text: &str,
    tabs: &[Pos<Byte>],
    spacing: &[Px<Doc>],
    first_box: Px<Doc>,
    stops: &[LaidStop],
) -> Vec<Px<Doc>> {
    let mut next = spacing.to_vec();
    let is_tab = |at: Pos<Byte>| tabs.binary_search(&at).is_ok();
    for (index, line) in layout.lines().enumerate() {
        let cells = cells_of(&line, text, &is_tab);
        let pen = if index == 0 {
            first_box
        } else {
            Px::<Doc>::ZERO
        };
        for laid in walk_line(&cells, pen, stops) {
            let Ok(tab) = tabs.binary_search(&laid.tab) else {
                continue;
            };
            let shaped = spacing.get(tab).copied().unwrap_or(Px::<Doc>::ZERO);
            let drawn = cells
                .iter()
                .find(|cell| cell.kind == CellKind::Tab(laid.tab))
                .map_or(Px::<Doc>::ZERO, |cell| cell.advance);
            // The space's own advance, before the spacing it was given.
            let natural = drawn - shaped;
            if let Some(slot) = next.get_mut(tab) {
                *slot = laid.width - natural;
            }
        }
    }
    next
}

/// Whether two sets of spacing place every tab at the same point.
#[must_use]
fn settled(old: &[Px<Doc>], new: &[Px<Doc>]) -> bool {
    old.len() == new.len() && old.iter().zip(new).all(|(&a, &b)| (a - b).abs() < ON_STOP)
}

/// The first default stop past `pen`, every `interval` from the line start.
fn next_stop(pen: Px<Doc>, interval: Px<Doc>) -> Px<Doc> {
    if interval <= Px::<Doc>::ZERO {
        return pen;
    }
    let passed = ((pen + ON_STOP) / interval).floor();
    interval * (passed + 1.0)
}

/// A leader a tab draws: on which line of its run, from where to where
/// along the line, and what it is (`PROSE-FEAT-347`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeaderMark {
    pub line: Pos<RunLine>,
    pub from: Px<Doc>,
    pub to: Px<Doc>,
    pub leader: TabLeader,
}

impl ParleyRunData {
    /// The leaders the tabs of the run draw, each where its tab is drawn.
    ///
    /// Each line is walked again to find the stop each tab reached, and the
    /// leader comes from that stop. The tab itself sits where the shaper
    /// drew it, and the line is moved by its alignment.
    #[must_use]
    pub fn tab_leaders(&self) -> Vec<LeaderMark> {
        let Some(style) = self.style.as_ref() else {
            return Vec::new();
        };
        if style
            .tab_stops
            .iter()
            .all(|stop| stop.leader == TabLeader::None)
            || !self.text.contains('\t')
        {
            return Vec::new();
        }
        let stops = LaidStop::of(&style.tab_stops, style.indent_left);
        let mut marks = Vec::new();
        for line_at in self.lines.positions() {
            let (Some(at), Some((line, _))) = (self.lines.get(line_at), self.line(line_at)) else {
                continue;
            };
            let Some(segment) = self.segments.get(at.segment) else {
                continue;
            };
            let text = self.text.as_str();
            let to_run =
                |local: Pos<Byte>| segment.to_run(Pos::<LocalByte>::from_usize(local.to_usize()));
            let is_tab = |local: Pos<Byte>| {
                let byte = to_run(local).to_usize();
                text.get(byte..).is_some_and(|rest| rest.starts_with('\t'))
            };
            let local_text = self
                .text
                .get(
                    segment
                        .start
                        .to_usize()
                        .saturating_sub(segment.local_start.to_usize())..,
                )
                .unwrap_or_default();
            let cells = cells_of(&line, local_text, &is_tab);
            let first = line_at == Pos::<RunLine>::ZERO;
            let pen = if first {
                style.indent_first.max(Px::<Doc>::ZERO)
            } else {
                Px::<Doc>::ZERO
            };
            let laid = walk_line(&cells, pen, &stops);
            let mut x = pen + Px::<Doc>::new(line.metrics().offset);
            for cell in &cells {
                if let CellKind::Tab(tab) = cell.kind
                    && let Some(found) = laid.iter().find(|laid| laid.tab == tab)
                    && found.leader != TabLeader::None
                {
                    marks.push(LeaderMark {
                        line: line_at,
                        from: x,
                        to: x + cell.advance,
                        leader: found.leader,
                    });
                }
                x += cell.advance;
            }
        }
        marks
    }
}

/// The tests of the tab advance.
#[cfg(test)]
#[path = "tabs_tests.rs"]
mod tests;
