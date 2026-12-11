//! The cascade: what one run of text finally looks like
//! (`features/ambre-spec-prose-inline-styles.md section 3`).
//!
//! A property is taken from the first level that carries it. The inline mark on
//! the character comes first, then the built-in settings of the block type,
//! then the document defaults (`PROSE-FEAT-311`). Every field of [`ResolvedStyle`] is a
//! decided value, so a caller draws from it and never looks further up
//! (`PROSE-FEAT-177`).
//!
//! Nothing here writes. The resolution runs once per run per layout, which is
//! the row the budget pays for (`ambre-spec-budgets.md section 1`).

use ambre_core::{
    FontSize, Opaque, OpaqueKind, OpaqueLength, Rgba, Slant, Strikethrough, Underline, Weight,
};
use std::collections::BTreeMap;

use crate::logic::document::DocDefaults;
use crate::message::MarkKey;
use crate::message::{BlockType, HeadingLevel};

use crate::logic::document::mark::{self, InlineCode, MarkRoot, Script};
use ambre_core::Flag as _;
use ambre_core::crdt::CrdtName as _;

/// The kind of a mark value as the document holds it, never checked:
/// `Opaque<StoredMarkValues>`. A peer on another build may have written any
/// text, and [`resolve`] parses each one it reads and drops what fails. A
/// value may be a link or a family the user typed, so `Debug` prints its
/// length alone.
pub enum StoredMarkValues {}

impl OpaqueKind for StoredMarkValues {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("StoredMarkValue");
    const LENGTH: OpaqueLength = OpaqueLength::Chars;
}

/// The block a run sits in, which is the level between the mark and the
/// document defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockContext {
    pub block_type: BlockType,
    /// The heading's level, when the block is one.
    pub heading_level: Option<HeadingLevel>,
}

/// The result of the cascade for one run of text.
///
/// Every field is decided: a flag is on or off, and the two colours are a
/// decided presence or a decided absence (`PROSE-FEAT-177`).
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedStyle {
    pub bold: Weight,
    pub italic: Slant,
    pub underline: Underline,
    pub strikethrough: Strikethrough,
    /// Raised, lowered or neither: never both (`PROSE-FEAT-174`).
    pub script: Script,
    pub code_inline: InlineCode,
    pub color: Option<Rgba>,
    pub background: Option<Rgba>,
    pub font_size: FontSize,
    pub font_family: Option<ambre_core::FontFamily>,
    pub link: Option<ambre_core::LinkUrl>,
}

/// How much larger than the body a heading of `level` is drawn.
///
/// The built-in level of the cascade, and the one a named style would sit above
/// once one can be written (section 6 of the feature).
const fn heading_scale(level: HeadingLevel) -> f32 {
    match level {
        HeadingLevel::H1 => 2.0,
        HeadingLevel::H2 => 1.5,
        HeadingLevel::H3 => 1.25,
        HeadingLevel::H4 => 1.1,
        HeadingLevel::H5 => 1.0,
        HeadingLevel::H6 => 0.9,
    }
}

/// The size a heading of `level` is set in. It is the body size at the
/// scale of its level, held under the largest size a mark may name. The cascade and
/// the layout read it alike, so a heading is measured at the size it is
/// drawn at (`PROSE-UI-287`).
#[must_use]
pub fn heading_size(level: HeadingLevel, defaults: &DocDefaults) -> FontSize {
    FontSize::new(defaults.font_size.points() * heading_scale(level))
        .map_or(defaults.font_size, |size| size.at_most(mark::FONT_SIZE_MAX))
}

/// The family a code block and an inline code run are drawn in.
const MONOSPACE: ambre_core::FontFamily = ambre_core::FontFamily::Mono;

/// The bold a heading is drawn in, and the monospace of a code block, live here
/// rather than in the caller. The cascade is the one reader of the block type.
fn block_defaults(context: BlockContext, defaults: &DocDefaults) -> ResolvedStyle {
    let mut resolved = ResolvedStyle {
        bold: Weight::Regular,
        italic: Slant::Upright,
        underline: Underline::Plain,
        strikethrough: Strikethrough::Plain,
        script: Script::Baseline,
        code_inline: InlineCode::Prose,
        color: None,
        background: None,
        font_size: defaults.font_size,
        font_family: Some(defaults.font_family.clone()),
        link: None,
    };
    match context.block_type {
        BlockType::Heading => {
            resolved.bold = Weight::Bold;
            // Absent, the heading keeps the body font: the version 1 rule,
            // so a migrated document moves no heading (`PROSE-UI-266`).
            if let Some(family) = &defaults.heading_font_family {
                resolved.font_family = Some(family.clone());
            }
            let level = context.heading_level.unwrap_or(HeadingLevel::H1);
            resolved.font_size = heading_size(level, defaults);
        }
        BlockType::CodeBlock => {
            resolved.code_inline = InlineCode::Code;
            resolved.font_family = Some(MONOSPACE);
        }
        _ => {}
    }
    resolved
}

/// Resolve one run against its block and the document defaults
/// (`PROSE-FEAT-311`).
///
/// A mark the run carries wins over the block, which wins over the defaults.
/// A colour that fails its grammar is dropped rather than resolved to a wrong
/// one. The write path refused it already (`PROSE-FEAT-022`), so a malformed
/// value here came from a document this build did not write.
#[must_use]
pub fn resolve(
    marks: &BTreeMap<MarkKey, Opaque<StoredMarkValues>>,
    context: BlockContext,
    defaults: &DocDefaults,
) -> ResolvedStyle {
    let mut resolved = block_defaults(context, defaults);
    let has = |root: MarkRoot| marks.contains_key(root.as_str());
    let get = |root: MarkRoot| marks.get(root.as_str()).map(Opaque::as_str);
    if has(MarkRoot::Bold) {
        resolved.bold = Weight::Bold;
    }
    if has(MarkRoot::Italic) {
        resolved.italic = Slant::Italic;
    }
    resolved.underline = Underline::from_bool(has(MarkRoot::Underline));
    resolved.strikethrough = Strikethrough::from_bool(has(MarkRoot::Strike));
    if has(MarkRoot::Code) {
        resolved.code_inline = InlineCode::Code;
    }
    // Both marks are storable on one range, and neither write clears the other
    // (`PROSE-FEAT-173`). The raised one wins, by a priority fixed here rather
    // than by which mark arrived last (`PROSE-FEAT-174`).
    resolved.script = if has(MarkRoot::Superscript) {
        Script::Raised
    } else if has(MarkRoot::Subscript) {
        Script::Lowered
    } else {
        Script::Baseline
    };
    if let Some(raw) = get(MarkRoot::Ink) {
        resolved.color = mark::parse_color(raw).ok();
    }
    if let Some(raw) = get(MarkRoot::Highlight) {
        resolved.background = mark::parse_color(raw).ok();
    }
    if let Some(points) = get(MarkRoot::FontSize).and_then(mark::read_font_size) {
        resolved.font_size = points;
    }
    if let Some(family) = get(MarkRoot::FontFamily).filter(|family| !family.is_empty()) {
        resolved.font_family = Some(ambre_core::FontFamily::from_label(family));
    }
    resolved.link = get(MarkRoot::Link)
        .filter(|url| !url.is_empty())
        .map(|url| ambre_core::LinkUrl::new(url.to_owned()));
    resolved
}

/// The unit tests of the `style` module.
#[cfg(test)]
#[path = "style_tests.rs"]
mod tests;
