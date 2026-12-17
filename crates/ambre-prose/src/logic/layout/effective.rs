//! The effective style of one block: the document defaults resolved against
//! the block's own paragraph settings
//! (`features/ambre-spec-prose-pagination.md section 2`).

use super::measure::at_least_floor_of;
use crate::logic::document;
use crate::message::{
    Align, KeepTogether, KeepWithNext, LineHeight as StoredLineHeight, ParagraphStyle,
};
use ambre_core::{Doc, Px};
use ambre_core::{PrintLength, Pt, Weight};
use loro::LoroTree;
use parley::LineHeight;

/// The style one block is measured in.
///
/// It resolves the document defaults against the block's own paragraph
/// settings. That is the bottom of the four-level cascade, and all of the
/// cascade that exists today. The named built-in styles land with the
/// "Styles, lists and headings" Story (`ambre-roadmap.md` E5), and this is
/// where their sizes will arrive.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectiveStyle {
    pub font_family: ambre_core::FontFamily,
    pub font_size: Px<Doc>,
    pub line_height: LineHeight,
    /// The floor an `AtLeast` line height sets, in pixels. `None` for the two
    /// modes parley expresses on its own.
    pub at_least_floor: Option<Px<Doc>>,
    /// The face the block's text is set in, before its marks.
    pub weight: Weight,
    /// The slant the block's text is set in, before its marks.
    pub slant: ambre_core::Slant,
    pub align: Align,
    pub indent_first: Px<Doc>,
    pub indent_left: Px<Doc>,
    pub indent_right: Px<Doc>,
    pub space_before: Px<Doc>,
    pub space_after: Px<Doc>,
    pub keep_together: KeepTogether,
    pub keep_with_next: KeepWithNext,
    /// The block's own tab stops, by position (`PROSE-FEAT-343`).
    pub tab_stops: Vec<crate::message::TabStop>,
}

impl EffectiveStyle {
    /// The style a block is measured in: the document defaults, with every
    /// paragraph property the block sets written over them.
    #[must_use]
    pub fn resolve(
        defaults: &document::DocDefaults,
        tree: &LoroTree,
        id: &impl document::BlockRef,
        weight: Weight,
    ) -> Self {
        // A field the block sets wins over its named style, which wins over
        // its type (`PROSE-FEAT-020`).
        let named = document::sheet::style_of_block(tree, id);
        let paragraph = document::sheet::overlay(
            document::read_paragraph_style(tree, id),
            named
                .as_ref()
                .map(|style| defaults.styles.paragraph_of(style))
                .unwrap_or_default(),
        );
        let mut style = Self::from_parts(defaults, &paragraph, weight);
        style.tab_stops = document::read_tab_stops(tree, id);
        // A heading takes the heading font, and the body font while the
        // document names none: the version 1 rule (`PROSE-UI-266`).
        if let Some(family) = defaults.heading_font_family.as_ref()
            && document::block_type_of(tree, id) == Some(crate::message::BlockType::Heading)
        {
            style.font_family = family.clone();
        }
        // A heading is measured at the size of its level, as the cascade
        // draws it (`PROSE-UI-287`).
        if let Some(level) = document::heading_level_of(tree, id) {
            style.font_size =
                crate::logic::document::style::heading_size(level.clamped(), defaults).to_px();
        }
        // The built-in quote: italic, and set in from the left unless the
        // paragraph names its own indent (`PROSE-UI-263`).
        if document::style_of(tree, id).and_then(|s| document::BuiltInStyle::of(&s))
            == Some(document::BuiltInStyle::Quote)
        {
            style.slant = ambre_core::Slant::Italic;
            if paragraph.indent_left.is_none() {
                style.indent_left = document::QUOTE_INDENT.to_doc_px();
            }
        }
        if let Some(named) = named.as_ref() {
            style.take_named(&defaults.styles.marks_of(named));
        }
        style
    }

    /// The character defaults of the named style of the block, over what its
    /// type sets: its size, its family, its weight and its slant
    /// (`PROSE-FEAT-020`). A value that fails its grammar is dropped.
    fn take_named(&mut self, marks: &document::sheet::StyleMarks) {
        use crate::logic::document::mark::{self, MarkRoot};
        use ambre_core::crdt::CrdtName as _;
        let get = |root: MarkRoot| marks.get(root.as_str()).map(ambre_core::Opaque::as_str);
        if let Some(size) = get(MarkRoot::FontSize).and_then(mark::read_font_size) {
            self.font_size = size.to_px();
        }
        if let Some(family) = get(MarkRoot::FontFamily).filter(|family| !family.is_empty()) {
            self.font_family = ambre_core::FontFamily::from_label(family);
        }
        if get(MarkRoot::Bold).is_some() {
            self.weight = Weight::Bold;
        }
        if get(MarkRoot::Italic).is_some() {
            self.slant = ambre_core::Slant::Italic;
        }
    }

    /// The same resolution, from parts a caller already holds.
    #[must_use]
    pub fn from_parts(
        defaults: &document::DocDefaults,
        paragraph: &ParagraphStyle,
        weight: Weight,
    ) -> Self {
        // A stored size outside the range of a font size lays out at zero
        // rather than at a negative height.
        let font_size = defaults.font_size.to_px();
        Self {
            font_family: defaults.font_family.clone(),
            font_size,
            line_height: line_height_of(paragraph, defaults),
            at_least_floor: at_least_floor_of(paragraph),
            weight,
            slant: ambre_core::Slant::Upright,
            align: paragraph.align.unwrap_or(Align::Left),
            indent_first: paragraph
                .indent_first
                .unwrap_or(PrintLength::<Pt>::ZERO)
                .to_doc_px(),
            indent_left: paragraph
                .indent_left
                .unwrap_or(PrintLength::<Pt>::ZERO)
                .to_doc_px(),
            indent_right: paragraph
                .indent_right
                .unwrap_or(PrintLength::<Pt>::ZERO)
                .to_doc_px(),
            space_before: paragraph
                .space_before
                .unwrap_or(PrintLength::<Pt>::ZERO)
                .to_doc_px(),
            space_after: paragraph
                .space_after
                .unwrap_or(PrintLength::<Pt>::ZERO)
                .to_doc_px(),
            keep_together: paragraph.keep_together.unwrap_or_default(),
            keep_with_next: paragraph.keep_with_next.unwrap_or_default(),
            tab_stops: Vec::new(),
        }
    }

    /// The width the text is broken against: the content width, less the two
    /// side indents. Never below zero, so a pair of indents wider than the page
    /// still breaks one word per line rather than looping.
    #[must_use]
    pub fn text_width(&self, content_width: Px<Doc>) -> Px<Doc> {
        (content_width - self.indent_left - self.indent_right).max(Px::<Doc>::ZERO)
    }
}

/// The line-height parley is asked for, from the three modes the document has.
///
/// `AtLeast` has no parley equivalent: it is a floor on a height only shaping
/// knows. It is handed over as the font's own height here, and the floor is
/// applied by [`Measurer::shape`], which has the measured line to compare.
fn line_height_of(paragraph: &ParagraphStyle, defaults: &document::DocDefaults) -> LineHeight {
    match paragraph.line_height {
        None => LineHeight::FontSizeRelative(defaults.line_height.get()),
        Some(height) => match height {
            StoredLineHeight::Multiple(factor) => LineHeight::FontSizeRelative(factor.get()),
            StoredLineHeight::Exact(points) => LineHeight::Absolute(points.to_doc_px().get()),
            StoredLineHeight::AtLeast(_) => LineHeight::MetricsRelative(1.0),
        },
    }
}
