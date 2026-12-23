//! The marker of a list item and the indent of its level
//! (`features/ambre-spec-prose-lists.md section 3`). The marker is the bullet
//! or the number the item draws in the step before its text.
//!
//! The document stores neither. The depth is read from the parent chain
//! (`PROSE-005`). The number is counted when a layout is cut, over the blocks
//! in the order of the flow (`PROSE-FEAT-002`).

use std::collections::HashMap;

use ambre_core::index::{Pos, Span};
use ambre_core::{Count, Doc, Ordinal, PrintLength, Pt, Px};
use loro::{LoroTree, TreeID};

use super::place::MeasuredBlock;
use super::run::Flow;
use crate::logic::document;
use crate::logic::document::numbering::{ListDepth, ListItem};
use crate::message::{ListMarker, ListStyle, OrderedStyle, TodoMark};

/// The width of one level of a list: the room of the marker, before the
/// text.
pub(crate) const LIST_STEP: PrintLength<Pt> = PrintLength::<Pt>::new(22.0);

/// The style and the depth of a list item, as its measure read them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListMark {
    pub style: ListStyle,
    /// How many list items the item nests inside: zero for a top item.
    pub depth: Count<ListDepth>,
    /// The text around the number, or the bullet, the item names. `None`
    /// for the plain marker of its level.
    pub marker: Option<ListMarker>,
    /// Where the marker starts, from the left edge of the item's text.
    pub at: Px<Doc>,
}

impl ListMark {
    /// The marker of block `id`, `None` for a block that is no list item.
    pub(crate) fn of(
        tree: &LoroTree,
        sheet: &document::sheet::StyleSheet,
        id: &TreeID,
    ) -> Option<Self> {
        let style = document::sheet::list_style_resolved(tree, sheet, id)?;
        let depth = document::numbering::list_depth(tree, id);
        Some(Self {
            style,
            depth,
            marker: document::read_paragraph_style(tree, id).list_marker,
            at: -LIST_STEP.to_doc_px(),
        })
    }
}

/// Where the indents of a list item come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ItemIndent {
    /// The item names no indent: it takes one step per level.
    Steps,
    /// The item names its own indents, which place it as Word places it.
    Own,
}

/// The step of Word's default tab stops: half an inch. The text of a list
/// item whose own indents place it starts at the next one past its marker.
const DEFAULT_TAB: PrintLength<Pt> = PrintLength::<Pt>::new(36.0);

/// The indents of a list item, and where its marker starts from the left
/// edge of its text.
///
/// An item of no indent of its own takes one step per level, its marker in
/// the step before its text. An item whose own indents place it is set as
/// Word sets it. Its marker stands at the start of its first line. Its text
/// stands at the hanging indent when the marker ends before it, or else at
/// the next default tab stop past the marker. The marker is not shaped yet,
/// so its width is reckoned from its characters.
pub(crate) fn place_item(
    mark: &ListMark,
    indent: ItemIndent,
    font_size: Px<Doc>,
    indent_left: &mut Px<Doc>,
    indent_first: &mut Px<Doc>,
) -> Px<Doc> {
    if indent == ItemIndent::Steps {
        *indent_left += step_before(mark.depth);
        return -LIST_STEP.to_doc_px();
    }
    let left = *indent_left;
    let at = left + *indent_first;
    let chars = match mark.style {
        ListStyle::Ordered(_) => {
            2.0 + mark.marker.map_or(1.0, |m| {
                f32::from(u8::from(m.before.is_some()) + u8::from(m.after.is_some()))
            })
        }
        ListStyle::Bullet | ListStyle::Todo(_) => 1.0,
    };
    let end = at + font_size * (0.55 * chars);
    let tab = DEFAULT_TAB.to_doc_px();
    let start = if *indent_first < Px::<Doc>::ZERO && end <= left {
        left
    } else {
        tab * ((end / tab).floor() + 1.0)
    };
    *indent_first = (start - left).max(Px::<Doc>::ZERO);
    at - left
}

/// The indent a list item at `depth` takes before its text: one step per
/// level, its own included.
pub(crate) fn step_before(depth: Count<ListDepth>) -> Px<Doc> {
    let steps = f32::from(u16::try_from(depth.get().saturating_add(1)).unwrap_or(u16::MAX));
    PrintLength::<Pt>::new(LIST_STEP.get() * steps).to_doc_px()
}

/// The marker text of every list item among `measured[shown]`.
///
/// The count reads the flow from its first block. A number counts the
/// unbroken run of its neighbours at its depth that share its style
/// (`PROSE-FEAT-026`). A deeper item leaves the run open, and a shallower one
/// or any other block ends it. A run that resumes starts at one
/// (`PROSE-FEAT-136`). Two peers whose trees converged hold the same flow, so
/// they draw the same numbers (`PROSE-FEAT-137`).
pub(crate) fn markers(
    measured: &[MeasuredBlock],
    shown: Span<Flow>,
) -> HashMap<TreeID, (String, Px<Doc>)> {
    let mut runs: Vec<Option<(ListStyle, Ordinal<ListItem>)>> = Vec::new();
    let mut out = HashMap::new();
    for (index, block) in measured.iter().enumerate().take(shown.end.to_usize()) {
        let Some(mark) = block.list else {
            runs.clear();
            continue;
        };
        if mark.depth >= MAX_DEPTH {
            continue;
        }
        let depth = usize::try_from(mark.depth.get()).unwrap_or(usize::MAX);
        runs.truncate(depth + 1);
        runs.resize(depth + 1, None);
        let number = match (mark.style, runs.get(depth).copied().flatten()) {
            (ListStyle::Ordered(style), Some((ListStyle::Ordered(before), n)))
                if before == style =>
            {
                n.next()
            }
            _ => Ordinal::<ListItem>::FIRST,
        };
        if let Some(slot) = runs.get_mut(depth) {
            *slot = Some((mark.style, number));
        }
        if shown.contains(Pos::<Flow>::from_usize(index)) {
            out.insert(block.block_id, (marker_text(mark, number), mark.at));
        }
    }
    out
}

/// The deepest level a marker is drawn at. A peer writes the tree, and
/// nothing else bounds its depth.
const MAX_DEPTH: Count<ListDepth> = Count::<ListDepth>::new(64);

/// The text of a marker: a bullet that changes with the level, a number in
/// its ordered style, or a box.
fn marker_text(mark: ListMark, number: Ordinal<ListItem>) -> String {
    match (mark.style, mark.marker) {
        (
            ListStyle::Bullet,
            Some(ListMarker {
                before: Some(glyph),
                ..
            }),
        ) => glyph.to_string(),
        (ListStyle::Ordered(style), Some(marker)) => {
            let mut text = String::new();
            text.extend(marker.before);
            text.push_str(&spelled(style, number));
            text.extend(marker.after);
            text
        }
        _ => marker_plain(mark, number),
    }
}

/// The plain marker of a level: a bullet that changes with the level, a
/// number followed by a full stop, or a box.
fn marker_plain(mark: ListMark, number: Ordinal<ListItem>) -> String {
    match mark.style {
        ListStyle::Bullet => match mark.depth.get() % 3 {
            0 => "\u{2022}",
            1 => "\u{25e6}",
            _ => "\u{25aa}",
        }
        .to_owned(),
        ListStyle::Ordered(style) => format!("{}.", spelled(style, number)),
        ListStyle::Todo(TodoMark::Open) => "\u{2610}".to_owned(),
        ListStyle::Todo(TodoMark::Done) => "\u{2611}".to_owned(),
    }
}

/// `number` in an ordered style.
fn spelled(style: OrderedStyle, number: Ordinal<ListItem>) -> String {
    match style {
        OrderedStyle::Decimal => number.get().to_string(),
        OrderedStyle::LowerAlpha => alpha(number),
        OrderedStyle::UpperAlpha => alpha(number).to_uppercase(),
        OrderedStyle::LowerRoman => roman(number),
        OrderedStyle::UpperRoman => roman(number).to_uppercase(),
    }
}

/// `a` to `z`, then `aa`, `ab`, as a spreadsheet names its columns.
fn alpha(number: Ordinal<ListItem>) -> String {
    let mut n = number.get();
    let mut out = Vec::new();
    while n > 0 {
        n -= 1;
        out.push(char::from(b'a' + u8::try_from(n % 26).unwrap_or(0)));
        n /= 26;
    }
    out.iter().rev().collect()
}

/// A roman numeral, in lower case. Past 3999 the number is spelled in
/// digits, as no numeral writes it.
fn roman(number: Ordinal<ListItem>) -> String {
    const NUMERALS: [(u32, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut n = number.get();
    if n > 3999 {
        return n.to_string();
    }
    let mut out = String::new();
    for (value, numeral) in NUMERALS {
        while n >= value {
            out.push_str(numeral);
            n -= value;
        }
    }
    out
}

#[cfg(test)]
#[path = "markers_tests.rs"]
mod tests;
