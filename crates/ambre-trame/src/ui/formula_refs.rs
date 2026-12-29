//! The references of the formula being edited: the cells each one reads, its
//! colour, and the text a gesture on the grid writes for it.
//!
//! Pure for the host tier. The formula bar and the grid read the same list,
//! so a reference has one colour in both (`TRAME-UI-366`).

use ambre_bus::{CellPos, CellRect};
use ambre_core::index::Span;
use ambre_core::text_offset::Byte;
use ambre_xlsx::formula::{TypedRef, typed_references};

use crate::logic::document::columns::col_to_alpha;
use crate::message::{Selected, SelectionKind};
use crate::ui::typed_range::typed_range;

/// The colours the references take, in their order (`ref-1` to `ref-6` of the
/// design tokens). The seventh reference takes the first one again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RefInk {
    First,
    Second,
    Third,
    Fourth,
    Fifth,
    Sixth,
}

impl RefInk {
    const ALL: [Self; 6] = [
        Self::First,
        Self::Second,
        Self::Third,
        Self::Fourth,
        Self::Fifth,
        Self::Sixth,
    ];

    /// The CSS value of the colour, for the formula bar.
    #[must_use]
    pub const fn css(self) -> &'static str {
        match self {
            Self::First => "var(--ref-1)",
            Self::Second => "var(--ref-2)",
            Self::Third => "var(--ref-3)",
            Self::Fourth => "var(--ref-4)",
            Self::Fifth => "var(--ref-5)",
            Self::Sixth => "var(--ref-6)",
        }
    }

    /// The colour on the canvas.
    #[must_use]
    pub const fn on_canvas(
        self,
        palette: &ambre_canvas::theme::ChromePalette,
    ) -> ambre_draw::Color {
        match self {
            Self::First => palette.ref_1,
            Self::Second => palette.ref_2,
            Self::Third => palette.ref_3,
            Self::Fourth => palette.ref_4,
            Self::Fifth => palette.ref_5,
            Self::Sixth => palette.ref_6,
        }
    }
}

ambre_core::define_flag! {
    /// Which sheet the grid shows while a formula is open.
    pub(crate) enum SheetShown {
        /// The sheet of the formula.
        Home,
        /// Another one.
        Elsewhere,
    }
}

ambre_core::define_flag! {
    /// Whether a `$` holds one part of a reference.
    pub(crate) enum Held {
        /// The part moves with a copy of the formula.
        Free,
        /// A `$` stands before it.
        Anchored,
    }
}

/// The `$` marks of one corner of a reference.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CornerMarks {
    col: Held,
    row: Held,
}

impl CornerMarks {
    /// The marks of `corner`, such as `$B3`, `$C` or `$4`.
    fn of(corner: &str) -> Self {
        let held = |marked: bool| <Held as ambre_core::Flag>::from_bool(marked);
        let first = corner.starts_with('$');
        let letters = corner.chars().any(|c| c.is_ascii_alphabetic());
        Self {
            col: held(first && letters),
            row: held(if letters {
                corner.char_indices().any(|(at, c)| at > 0 && c == '$')
            } else {
                first
            }),
        }
    }
}

/// The `$` marks of the two corners of a reference. A single cell has the
/// same ones twice, so it keeps them when it grows into a range.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Marks {
    from: CornerMarks,
    to: CornerMarks,
}

impl Marks {
    fn of(cells: &str) -> Self {
        let (from, to) = cells.split_once(':').unwrap_or((cells, cells));
        Self {
            from: CornerMarks::of(from),
            to: CornerMarks::of(to),
        }
    }
}

/// One reference of the edited formula that names cells of a sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownRef {
    /// The bytes it covers, its sheet included.
    pub span: Span<Byte>,
    /// The cells it reads.
    pub cells: CellRect,
    pub ink: RefInk,
    /// The sheet as typed, its `!` included. Empty for the formula's own.
    pub(crate) sheet: String,
    pub(crate) marks: Marks,
}

impl ShownRef {
    /// Whether the reference reads the sheet `shown`. One with no sheet reads
    /// the formula's own, so `place` answers for it. Sheet names fold their case,
    /// as the engine reads them.
    pub(crate) fn reads(&self, shown: &str, place: SheetShown) -> bool {
        match sheet_named(&self.sheet) {
            Some(name) => name.to_lowercase() == shown.to_lowercase(),
            None => place == SheetShown::Home,
        }
    }
}

/// The references of `formula` with their cells and their colours. Two that
/// name the same cells take one colour, whatever their `$` marks. A text that
/// is no formula has none.
#[must_use]
pub fn shown_refs(formula: &str) -> Vec<ShownRef> {
    let mut keys: Vec<(String, CellRect)> = Vec::new();
    let mut shown = Vec::new();
    for found in typed_references(formula) {
        let TypedRef { sheet, cells } = found;
        let read = |span: Span<Byte>| formula.get(span.to_usize_range()).unwrap_or_default();
        let (sheet, text) = (read(sheet), read(cells));
        let Some(cells) = typed_range(text) else {
            continue;
        };
        let key = (sheet.to_lowercase(), cells);
        let slot = keys.iter().position(|k| *k == key).unwrap_or(keys.len());
        if slot == keys.len() {
            keys.push(key);
        }
        let ink = RefInk::ALL
            .get(slot % RefInk::ALL.len())
            .copied()
            .unwrap_or(RefInk::First);
        shown.push(ShownRef {
            span: found.whole(),
            cells,
            ink,
            sheet: sheet.to_owned(),
            marks: Marks::of(text),
        });
    }
    shown
}

/// The reference to `cells` as a person types it, with the `$` of `marks`:
/// `B2`, `$B$2:C5`, `B:C` or `2:5`.
#[must_use]
pub(crate) fn spell(cells: CellRect, marks: Marks) -> String {
    let sign = |held: Held| if held == Held::Anchored { "$" } else { "" };
    let col = |at: CellPos, m: CornerMarks| format!("{}{}", sign(m.col), col_to_alpha(at.col));
    let row = |at: CellPos, m: CornerMarks| format!("{}{}", sign(m.row), at.row.get() + 1);
    let cell = |at: CellPos, m: CornerMarks| format!("{}{}", col(at, m), row(at, m));
    let (from, to) = (cells.top_left, cells.bottom_right);
    match Selected::new(cells, SelectionKind::Cells) {
        Selected::Cells(_) if from == to => cell(from, marks.from),
        Selected::Cells(_) => format!("{}:{}", cell(from, marks.from), cell(to, marks.to)),
        Selected::Cols(_) | Selected::Sheet => {
            format!("{}:{}", col(from, marks.from), col(to, marks.to))
        }
        Selected::Rows(_) => format!("{}:{}", row(from, marks.from), row(to, marks.to)),
    }
}

/// The prefix that names the sheet `name` in a formula, its `!` included. A
/// name that is no plain word goes between quotes, as the engine writes it
/// back (`TRAME-236`).
#[must_use]
pub(crate) fn sheet_prefix(name: &str) -> String {
    let plain = name
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if plain {
        format!("{name}!")
    } else {
        format!("'{}'!", name.replace('\'', "''"))
    }
}

/// The name a typed prefix gives, or `None` for no prefix.
fn sheet_named(prefix: &str) -> Option<String> {
    let name = prefix.strip_suffix('!')?;
    Some(
        match name.strip_prefix('\'').and_then(|n| n.strip_suffix('\'')) {
            Some(quoted) => quoted.replace("''", "'"),
            None => name.to_owned(),
        },
    )
}

/// The text of `formula` cut where the colour changes, for the formula bar.
#[must_use]
pub fn inked(formula: &str) -> Vec<(String, Option<RefInk>)> {
    let mut cut = Vec::new();
    let mut read = 0;
    let mut push = |range: std::ops::Range<usize>, ink| {
        if let Some(text) = formula.get(range).filter(|text| !text.is_empty()) {
            cut.push((text.to_owned(), ink));
        }
    };
    for found in shown_refs(formula) {
        let span = found.span.to_usize_range();
        push(read..span.start, None);
        read = span.end;
        push(span, Some(found.ink));
    }
    push(read..formula.len(), None);
    cut
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "formula_refs_tests.rs"]
mod tests;
