//! The advance of each tab of a paragraph, out to the stop it reaches
//! (`features/ambre-spec-prose-tabs.md section 3`).
//!
//! The shaper knows no tab stop. A tab is shaped as a space, which has the
//! same length in bytes, so every offset of the text holds. The space then
//! takes the letter spacing that carries its advance to the stop. That
//! advance depends on where the tab starts. The start depends on the line
//! it breaks on, so the paragraph is shaped again until the breaks hold.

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

/// Shape `text`, each tab carried to its stop. A text with no tab is shaped
/// once. Right-to-left text keeps its tabs as glyphs: a stop counted from
/// the left edge means nothing to it. `first_box` is the first-line indent.
pub(super) fn shape(
    text: &str,
    first_box: Px<Doc>,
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
        let next = spacing_of(&layout, &tabs, &spacing, first_box);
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

/// The letter spacing each tab of `tabs` takes, so that it ends on its stop.
///
/// `spacing` is what the tabs were shaped with in `layout`, in the order of
/// `tabs`. `first_box` is the width of the box ahead of the first line, the
/// first-line indent. Each line is walked from its start, which is the left
/// indent, and each tab runs to the first default stop past its start.
#[must_use]
fn spacing_of(
    layout: &Layout<ParleyBrush>,
    tabs: &[Pos<Byte>],
    spacing: &[Px<Doc>],
    first_box: Px<Doc>,
) -> Vec<Px<Doc>> {
    let interval = DEFAULT_TAB_INTERVAL.to_doc_px();
    let mut next = spacing.to_vec();
    for (index, line) in layout.lines().enumerate() {
        let mut pen = if index == 0 {
            first_box
        } else {
            Px::<Doc>::ZERO
        };
        for run in line.runs() {
            for cluster in run.visual_clusters() {
                let advance = Px::<Doc>::new(cluster.advance());
                let at = Pos::<Byte>::from_usize(cluster.text_range().start);
                let Ok(tab) = tabs.binary_search(&at) else {
                    pen += advance;
                    continue;
                };
                let shaped = spacing.get(tab).copied().unwrap_or(Px::<Doc>::ZERO);
                // The space's own advance, before the spacing it was given.
                let natural = advance - shaped;
                let stop = next_stop(pen, interval);
                if let Some(slot) = next.get_mut(tab) {
                    *slot = stop - pen - natural;
                }
                pen = stop;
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

/// The tests of the tab advance.
#[cfg(test)]
#[path = "tabs_tests.rs"]
mod tests;
