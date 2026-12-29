//! The values the toolbar shows and sets for a selection: the mark actions,
//! the tri-state of a mark, and the paragraph kinds
//! (`features/ambre-spec-prose-toolbar.md`).

use super::HeadingLevel;
use super::block::ListStyle;
use super::paragraph::{Align, LineHeight};
use ambre_core::{PrintLength, Pt};

/// What a format command does to one presence mark over a selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkAction {
    Remove,
    Apply,
}

/// The two gestures that copy the format of a text onto another
/// (`PROSE-FEAT-461`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatStep {
    /// Read the format of the selection, and write nothing.
    Take,
    /// Write the format taken last over the selection.
    Lay,
}

/// One formatting control's state over a selection
/// (`features/ambre-spec-prose-toolbar.md section 3`).
///
/// Three states, not two: a selection formatted in part is neither on nor
/// off (`PROSE-UI-096`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TriState {
    #[default]
    Off,
    On,
    Mixed,
}

/// One default font of the document, and the family it takes
/// (`PROSE-UI-261`, `PROSE-UI-266`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DefaultFont {
    /// The font of every block no mark and no block type sets.
    Body(ambre_core::FontFamily),
    /// The font of every heading. `None` makes the headings follow the
    /// body font again.
    Heading(Option<ambre_core::FontFamily>),
}

/// What a paragraph is, as the paragraph style control names it
/// (`features/ambre-spec-prose-toolbar.md section 3`).
///
/// A quote is a paragraph under the built-in `quote` style, never a block
/// type of its own (`ambre-spec-prose-schema.md section 5`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParagraphKind {
    /// A plain paragraph, under no named style.
    Body,
    /// A heading of one level.
    Heading(HeadingLevel),
    /// A paragraph under the built-in `quote` style.
    Quote,
    /// A list item of one marker.
    List(ListStyle),
}

/// Which way a key moves the blocks of a selection, past one block
/// (`PROSE-192`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveStep {
    /// Before the block above.
    Up,
    /// After the block below.
    Down,
}

/// Which way an indent control moves the blocks of a selection
/// (`PROSE-UI-267`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndentStep {
    /// One level out, or one step to the left.
    Out,
    /// One level in, or one step to the right.
    In,
}

/// The value of each property over a selection, as the context panel reads
/// it (`CHROME-210`). A property the selection holds two values of reads
/// mixed. An absent mark reads as `None`: the block or the document decides.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionValues {
    pub font_family: ambre_commands::Reading<Option<ambre_core::FontFamily>>,
    pub font_size: ambre_commands::Reading<Option<ambre_core::FontSize>>,
    pub color: ambre_commands::Reading<Option<ambre_core::Rgba>>,
    pub highlight: ambre_commands::Reading<Option<ambre_core::Rgba>>,
    pub align: ambre_commands::Reading<Align>,
    /// `None` is the document default.
    pub line_height: ambre_commands::Reading<Option<LineHeight>>,
    pub indent_left: ambre_commands::Reading<PrintLength<Pt>>,
    pub indent_first: ambre_commands::Reading<PrintLength<Pt>>,
    /// The space above and under each paragraph (`PROSE-UI-668`).
    pub space_before: ambre_commands::Reading<PrintLength<Pt>>,
    pub space_after: ambre_commands::Reading<PrintLength<Pt>>,
    /// Whether a break may leave one line of the paragraphs alone on a page
    /// (`PROSE-164`).
    pub lone_lines: ambre_commands::Reading<super::LoneLines>,
    /// Whether the paragraphs add no space toward a neighbour of their style
    /// (`PROSE-UI-752`).
    pub same_style_gap: ambre_commands::Reading<super::SameStyleGap>,
    /// Whether the paragraphs may split across a page break.
    pub keep_together: ambre_commands::Reading<super::KeepTogether>,
    /// Whether the paragraphs stay on the page of the next one.
    pub keep_with_next: ambre_commands::Reading<super::KeepWithNext>,
    /// `None` for a block the paragraph style control does not name: a code
    /// block, a table cell's own structure.
    pub kind: ambre_commands::Reading<Option<ParagraphKind>>,
    /// Whether the selected blocks are code blocks, which no style list
    /// offers and each one names (`PROSE-UI-683`).
    pub text_kind: ambre_commands::Reading<crate::logic::layout::measure::TextKind>,
    /// The named style of the document the selected blocks carry, `None`
    /// for a block under a built-in one (`PROSE-UI-397`).
    pub named: ambre_commands::Reading<Option<super::block::StyleId>>,
    /// The live styles the document holds, which the style list offers
    /// after the built-in ones (`PROSE-UI-397`, `PROSE-STYLE-013`).
    pub styles: Vec<StyleChoice>,
    /// How each row of the style list draws its name: the built-ins, then
    /// the styles of the document (`PROSE-STYLE-012`).
    pub looks: Vec<StyleLook>,
    /// Whether Update to match can run: the first block sets something
    /// over its style (`PROSE-STYLE-059`).
    pub matchable: ambre_core::Availability,
    /// The text colours the document already holds, in the order the text
    /// first shows them, which the colour picker offers first.
    pub used_inks: Vec<ambre_core::Rgba>,
    /// The highlights the document already holds, in the same order.
    pub used_highlights: Vec<ambre_core::Rgba>,
    /// The text the selected list items draw around their number, or their
    /// bullet. `None` for the plain marker.
    pub list_marker: ambre_commands::Reading<Option<super::ListMarker>>,
    /// The bullets the document already draws, in the order of the text.
    pub used_bullets: Vec<super::ListMarker>,
    /// The numberings the document already draws: the style of the number
    /// and the text around it.
    pub used_numberings: Vec<(super::OrderedStyle, super::ListMarker)>,
    /// The drop cap of the selected paragraphs, `None` for none
    /// (`PROSE-UI-450`).
    pub drop_cap: ambre_commands::Reading<Option<super::DropCap>>,
}

/// A paragraph style of the document, as the paragraph style list offers
/// it. A user may have typed the name, so `Debug` prints its length alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyleChoice {
    pub id: super::block::StyleId,
    pub name: ambre_core::Redacted<String>,
    /// Whether the style formats a paragraph or a run.
    pub kind: crate::logic::document::sheet::StyleKind,
}

/// The face, the size, the weight, the slant and the ink of a style, as its
/// row of the style list draws its name (`PROSE-STYLE-012`).
#[derive(Clone, Debug, PartialEq)]
pub struct StyleLook {
    pub style: super::block::StyleId,
    /// `None` for the face of the document.
    pub family: Option<ambre_core::FontFamily>,
    pub size: ambre_core::FontSize,
    pub weight: ambre_core::Weight,
    pub slant: ambre_core::Slant,
    /// `None` for the ink of the page.
    pub ink: Option<ambre_core::Rgba>,
}

impl Default for SelectionValues {
    /// What an empty selection of a fresh paragraph reads.
    fn default() -> Self {
        use ambre_commands::Reading::Uniform;
        Self {
            font_family: Uniform(None),
            font_size: Uniform(None),
            color: Uniform(None),
            highlight: Uniform(None),
            align: Uniform(Align::Left),
            line_height: Uniform(None),
            indent_left: Uniform(PrintLength::<Pt>::ZERO),
            indent_first: Uniform(PrintLength::<Pt>::ZERO),
            space_before: Uniform(PrintLength::<Pt>::ZERO),
            space_after: Uniform(PrintLength::<Pt>::ZERO),
            lone_lines: Uniform(super::LoneLines::Guarded),
            same_style_gap: Uniform(super::SameStyleGap::Kept),
            keep_together: Uniform(super::KeepTogether::Splittable),
            keep_with_next: Uniform(super::KeepWithNext::Free),
            text_kind: Uniform(crate::logic::layout::measure::TextKind::Prose),
            kind: Uniform(Some(ParagraphKind::Body)),
            named: Uniform(None),
            styles: Vec::new(),
            looks: Vec::new(),
            matchable: ambre_core::Availability::Disabled,
            used_inks: Vec::new(),
            used_highlights: Vec::new(),
            list_marker: Uniform(None),
            used_bullets: Vec::new(),
            used_numberings: Vec::new(),
            drop_cap: Uniform(None),
        }
    }
}

/// The marks a selection carries, one state per control of the format bar
/// (`PROSE-UI-054`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActiveMarks {
    pub bold: TriState,
    pub italic: TriState,
    pub underline: TriState,
    pub strikethrough: TriState,
    pub code: TriState,
    pub superscript: TriState,
    pub subscript: TriState,
    /// The address, when the whole selection carries one link and the same
    /// one.
    pub link: Option<ambre_core::LinkUrl>,
    /// The value of each property the context panel edits.
    pub values: SelectionValues,
    /// For each property of the first character, the level of the cascade
    /// that gives it (`PROSE-STYLE-019`).
    pub source: Vec<super::SourceRow>,
}
