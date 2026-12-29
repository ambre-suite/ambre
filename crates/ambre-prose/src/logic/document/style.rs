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
//!
//! The built-in paragraph styles follow the cascade, with the paragraph style of
//! a block, read and written one key per property (`PROSE-030`).

use super::Fields;
use super::containers::{fields_of, map_at};
use super::error::{RefusalCause, WriteError};
use super::keys::{LineHeightKey, NodeKey};
use super::tree::{BlockRef, block_fields};
use super::values::{read_bool, read_f64, read_i64, read_pt};
use crate::logic::document::DocDefaults;
use crate::logic::document::mark::{self, InlineCode, MarkRoot, Script};
use crate::message::BlockType;
use crate::message::MarkKey;
use crate::message::{
    Align, HeadingLevel, KeepTogether, KeepWithNext, LineHeight, LineHeightMode, LoneLines,
    ParagraphStyle, SameStyleGap, StyleId,
};
use ambre_core::Flag as _;
use ambre_core::crdt::CrdtName as _;
use ambre_core::{
    FontSize, Opaque, OpaqueKind, OpaqueLength, Rgba, Slant, Strikethrough, Underline, Weight,
};
use ambre_core::{PrintLength, Pt};
use loro::LoroTree;
use std::collections::BTreeMap;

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

impl BlockContext {
    /// The block a built-in style names, and a paragraph for any other style.
    #[must_use]
    pub const fn of_built_in(built_in: Option<BuiltInStyle>) -> Self {
        let (block_type, heading_level) = match built_in {
            Some(BuiltInStyle::Heading(level)) => (BlockType::Heading, Some(level)),
            Some(BuiltInStyle::Code) => (BlockType::CodeBlock, None),
            _ => (BlockType::Paragraph, None),
        };
        Self {
            block_type,
            heading_level,
        }
    }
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

/// The family a code block is drawn in (`PROSE-UI-679`).
pub const MONOSPACE: ambre_core::FontFamily = ambre_core::FontFamily::Mono;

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
    // A bold mark wins over a regular one, and a regular one over the weight
    // of the block (`PROSE-IO-161`).
    if has(MarkRoot::Bold) {
        resolved.bold = Weight::Bold;
    } else if has(MarkRoot::Regular) {
        resolved.bold = Weight::Regular;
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

/// How far the built-in quote sets a paragraph in from the left, when the
/// paragraph names no left indent of its own.
pub const QUOTE_INDENT: PrintLength<Pt> = PrintLength::<Pt>::new(24.0);

/// The ten built-in styles. A document written by an older client renders
/// them from the client rather than from stale copies of its own
/// (`PROSE-093`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BuiltInStyle {
    Body,
    Heading(HeadingLevel),
    Code,
    Quote,
    /// The style of a list item. It reads on through Body, so it gives what
    /// Body gives save what it sets itself (`PROSE-STYLE-086`).
    List,
}

impl BuiltInStyle {
    /// The ten, body first.
    pub const ALL: [Self; 10] = [
        Self::Body,
        Self::Heading(HeadingLevel::H1),
        Self::Heading(HeadingLevel::H2),
        Self::Heading(HeadingLevel::H3),
        Self::Heading(HeadingLevel::H4),
        Self::Heading(HeadingLevel::H5),
        Self::Heading(HeadingLevel::H6),
        Self::Code,
        Self::Quote,
        Self::List,
    ];

    /// The name the tree stores for it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Body => "body",
            Self::Heading(HeadingLevel::H1) => "heading-1",
            Self::Heading(HeadingLevel::H2) => "heading-2",
            Self::Heading(HeadingLevel::H3) => "heading-3",
            Self::Heading(HeadingLevel::H4) => "heading-4",
            Self::Heading(HeadingLevel::H5) => "heading-5",
            Self::Heading(HeadingLevel::H6) => "heading-6",
            Self::Code => "code",
            Self::Quote => "quote",
            Self::List => "list",
        }
    }

    /// The built-in style a style id names, or `None` for a user's own.
    #[must_use]
    pub fn of(style_id: &StyleId) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|style| style.name() == style_id.as_str())
    }
}

/// Whether `style_id` is one of the ten names every build compiles in.
#[must_use]
pub fn is_built_in_style(style_id: &StyleId) -> bool {
    BuiltInStyle::of(style_id).is_some()
}

// -----------------------------------------------------------------------------
// The paragraph style, one key per property (`PROSE-030`)
// -----------------------------------------------------------------------------

/// Write the properties the caller named, and no other key (`PROSE-096`).
///
/// `None` is "leave this property alone". Two peers writing two different
/// properties therefore touch two different keys, and the merge keeps both
/// (`PROSE-092`).
///
/// # Errors
/// [`RefusalCause::NonFiniteLength`] when a length is not a finite number,
/// before any key is written. The CRDT engine's own refusal of a write.
pub(crate) fn write_paragraph_style(
    node: &Fields<NodeKey>,
    style: &ParagraphStyle,
) -> Result<(), WriteError> {
    let lengths = [
        (NodeKey::IndentFirst, style.indent_first),
        (NodeKey::IndentLeft, style.indent_left),
        (NodeKey::IndentRight, style.indent_right),
        (NodeKey::SpaceBefore, style.space_before),
        (NodeKey::SpaceAfter, style.space_after),
    ];
    // A reader takes a non-finite length for an absent one, so the store
    // never receives one.
    let line_height = style.line_height.map(LineHeight::stored_value);
    if lengths
        .iter()
        .any(|(_, value)| value.is_some_and(|points| !points.is_finite()))
        || line_height.is_some_and(|value| !value.is_finite())
    {
        return Err(WriteError::Refused(RefusalCause::NonFiniteLength));
    }
    if let Some(align) = style.align {
        node.insert(NodeKey::Align, i64::from(align.code()))?;
    }
    for (key, value) in lengths {
        if let Some(points) = value {
            node.insert(key, f64::from(points.get()))?;
        }
    }
    // The store keeps a `bool` per key (`PROSE-030`).
    if let Some(keep) = style.keep_together {
        node.insert(NodeKey::KeepTogether, keep.as_bool())?;
    }
    if let Some(keep) = style.keep_with_next {
        node.insert(NodeKey::KeepWithNext, keep.as_bool())?;
    }
    if let Some(lone) = style.lone_lines {
        node.insert(NodeKey::LoneLines, lone.as_bool())?;
    }
    if let Some(gap) = style.same_style_gap {
        node.insert(NodeKey::CloseGap, gap.as_bool())?;
    }
    if let Some(marker) = style.list_marker {
        node.insert(NodeKey::ListMarker, marker_template(marker))?;
    }
    if let Some(line_height) = style.line_height {
        let Some(map) = map_at(node, NodeKey::LineHeight).map(Fields::<LineHeightKey>::new) else {
            return Err(WriteError::Engine(loro::LoroError::NotFoundError(
                "the line-height register refused a container".into(),
            )));
        };
        map.insert(LineHeightKey::Mode, i64::from(line_height.mode().code()))?;
        map.insert(LineHeightKey::Value, f64::from(line_height.stored_value()))?;
    }
    Ok(())
}

/// The properties of `wanted` whose value is not the one already stored
/// (`PROSE-FEAT-025`).
///
/// A property the command did not carry stays absent, and so does one whose
/// value is already in the document. The command is coarse and the storage is
/// per key, which is what lets two authors change two properties of one
/// paragraph at once (`PROSE-FEAT-176`).
#[must_use]
pub(crate) fn changed_paragraph_style(
    stored: &ParagraphStyle,
    wanted: &ParagraphStyle,
) -> ParagraphStyle {
    /// A property survives the diff when it was asked for and differs.
    fn kept<T: PartialEq + Copy>(stored: Option<T>, wanted: Option<T>) -> Option<T> {
        wanted.filter(|value| stored != Some(*value))
    }
    ParagraphStyle {
        align: kept(stored.align, wanted.align),
        indent_first: kept(stored.indent_first, wanted.indent_first),
        indent_left: kept(stored.indent_left, wanted.indent_left),
        indent_right: kept(stored.indent_right, wanted.indent_right),
        space_before: kept(stored.space_before, wanted.space_before),
        space_after: kept(stored.space_after, wanted.space_after),
        line_height: kept(stored.line_height, wanted.line_height),
        keep_together: kept(stored.keep_together, wanted.keep_together),
        keep_with_next: kept(stored.keep_with_next, wanted.keep_with_next),
        lone_lines: kept(stored.lone_lines, wanted.lone_lines),
        same_style_gap: kept(stored.same_style_gap, wanted.same_style_gap),
        list_marker: kept(stored.list_marker, wanted.list_marker),
    }
}

/// The text a list marker is stored as: `%` for the number between the two
/// characters around it. A bullet is its character before the `%`.
fn marker_template(marker: crate::message::ListMarker) -> String {
    let mut text = String::new();
    text.extend(marker.before);
    text.push('%');
    text.extend(marker.after);
    text
}

/// The marker a stored text spells, `None` for an unreadable one.
fn marker_of(text: &str) -> Option<crate::message::ListMarker> {
    let mut chars = text.chars();
    let first = chars.next()?;
    let rest: Vec<char> = chars.collect();
    let marker = match (first, rest.as_slice()) {
        ('%', []) => crate::message::ListMarker::default(),
        ('%', [after]) => crate::message::ListMarker {
            before: None,
            after: Some(*after),
        },
        (before, ['%']) => crate::message::ListMarker {
            before: Some(before),
            after: None,
        },
        (before, ['%', after]) => crate::message::ListMarker {
            before: Some(before),
            after: Some(*after),
        },
        (glyph, []) => crate::message::ListMarker {
            before: Some(glyph),
            after: None,
        },
        _ => return None,
    };
    Some(marker)
}

/// The paragraph style a block carries. An absent key is an unset property, and
/// the default is what the cascade resolves (`PROSE-096`).
#[must_use]
pub fn read_paragraph_style(tree: &LoroTree, id: &impl BlockRef) -> ParagraphStyle {
    read_paragraph_style_inner(tree, id)
}

/// Write the marks of the paragraph mark of an empty paragraph, each under
/// its key as a run stores it.
///
/// # Errors
/// The CRDT engine's refusal of a write.
pub(crate) fn write_mark_look(
    node: &Fields<NodeKey>,
    marks: &[(MarkKey, loro::LoroValue)],
) -> Result<(), WriteError> {
    if marks.is_empty() {
        return Ok(());
    }
    let Some(map) = map_at(node, NodeKey::MarkLook) else {
        return Err(WriteError::Engine(loro::LoroError::NotFoundError(
            "the mark-look register refused a container".into(),
        )));
    };
    for (key, value) in marks {
        map.insert(key.as_str(), value.clone())?;
    }
    Ok(())
}

/// The marks of the paragraph mark of a block, as a run stores them: empty
/// for a block that holds none.
#[must_use]
pub(crate) fn read_mark_look(tree: &LoroTree, id: &impl BlockRef) -> super::sheet::StyleMarks {
    let Some(node) = block_fields(tree, id) else {
        return super::sheet::StyleMarks::new();
    };
    let Some(map) = node
        .get(NodeKey::MarkLook)
        .and_then(|found| found.into_container().ok())
        .and_then(|container| container.into_map().ok())
    else {
        return super::sheet::StyleMarks::new();
    };
    let mut marks = super::sheet::StyleMarks::new();
    map.for_each(|key, value| {
        if let Ok(loro::LoroValue::String(text)) = value.into_value() {
            marks.insert(MarkKey::new(key.to_owned()), Opaque::new(text.to_string()));
        }
    });
    marks
}

fn read_paragraph_style_inner(tree: &LoroTree, id: &impl BlockRef) -> ParagraphStyle {
    block_fields(tree, id).map_or_else(ParagraphStyle::default, |node| read_paragraph_fields(&node))
}

/// The paragraph fields a map holds under the names of the block node map: a
/// block, or an entry of `styles` (`PROSE-FEAT-360`).
#[must_use]
pub(crate) fn read_paragraph_fields(node: &Fields<NodeKey>) -> ParagraphStyle {
    ParagraphStyle {
        align: read_i64(node, NodeKey::Align)
            .and_then(|n| u8::try_from(n).ok())
            .and_then(Align::from_code),
        indent_first: read_pt(node, NodeKey::IndentFirst),
        indent_left: read_pt(node, NodeKey::IndentLeft),
        indent_right: read_pt(node, NodeKey::IndentRight),
        space_before: read_pt(node, NodeKey::SpaceBefore),
        space_after: read_pt(node, NodeKey::SpaceAfter),
        line_height: read_line_height(node),
        keep_together: read_bool(node, NodeKey::KeepTogether).map(KeepTogether::from_bool),
        keep_with_next: read_bool(node, NodeKey::KeepWithNext).map(KeepWithNext::from_bool),
        lone_lines: read_bool(node, NodeKey::LoneLines).map(LoneLines::from_bool),
        same_style_gap: read_bool(node, NodeKey::CloseGap).map(SameStyleGap::from_bool),
        list_marker: node.get(NodeKey::ListMarker).and_then(|value| match value {
            loro::ValueOrContainer::Value(loro::LoroValue::String(text)) => marker_of(&text),
            _ => None,
        }),
    }
}

fn read_line_height(node: &Fields<NodeKey>) -> Option<LineHeight> {
    let map: Fields<LineHeightKey> = node.get(NodeKey::LineHeight).and_then(fields_of)?;
    let mode = u8::try_from(read_i64(&map, LineHeightKey::Mode)?)
        .ok()
        .and_then(LineHeightMode::from_code)?;
    let value = read_f64(&map, LineHeightKey::Value)?;
    LineHeight::from_stored(mode, value as f32)
}

/// The unit tests of the `style` module.
#[cfg(test)]
#[path = "style_tests.rs"]
mod tests;
