//! The built-in paragraph styles, and the paragraph style of a block, read
//! and written one key per property (`PROSE-030`).

use super::Fields;
use super::containers::{fields_of, map_at};
use super::error::{RefusalCause, WriteError};
use super::keys::{LineHeightKey, NodeKey};
use super::tree::{BlockRef, block_fields};
use super::values::{read_bool, read_f64, read_i64, read_pt};
use crate::message::{
    Align, HeadingLevel, KeepTogether, KeepWithNext, LineHeight, LineHeightMode, ParagraphStyle,
    StyleId,
};
use ambre_core::Flag as _;
use ambre_core::{PrintLength, Pt};
use loro::LoroTree;

/// How far the built-in quote sets a paragraph in from the left, when the
/// paragraph names no left indent of its own.
pub const QUOTE_INDENT: PrintLength<Pt> = PrintLength::<Pt>::new(24.0);

/// The nine built-in styles. A document written by an older client renders
/// them from the client rather than from stale copies of its own
/// (`PROSE-093`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BuiltInStyle {
    Body,
    Heading(HeadingLevel),
    Code,
    Quote,
}

impl BuiltInStyle {
    /// The nine, body first.
    pub const ALL: [Self; 9] = [
        Self::Body,
        Self::Heading(HeadingLevel::H1),
        Self::Heading(HeadingLevel::H2),
        Self::Heading(HeadingLevel::H3),
        Self::Heading(HeadingLevel::H4),
        Self::Heading(HeadingLevel::H5),
        Self::Heading(HeadingLevel::H6),
        Self::Code,
        Self::Quote,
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

/// Whether `style_id` is one of the nine names every build compiles in.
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
    }
}

/// The paragraph style a block carries. An absent key is an unset property, and
/// the default is what the cascade resolves (`PROSE-096`).
#[must_use]
pub fn read_paragraph_style(tree: &LoroTree, id: &impl BlockRef) -> ParagraphStyle {
    let Some(node) = block_fields(tree, id) else {
        return ParagraphStyle::default();
    };
    ParagraphStyle {
        align: read_i64(&node, NodeKey::Align)
            .and_then(|n| u8::try_from(n).ok())
            .and_then(Align::from_code),
        indent_first: read_pt(&node, NodeKey::IndentFirst),
        indent_left: read_pt(&node, NodeKey::IndentLeft),
        indent_right: read_pt(&node, NodeKey::IndentRight),
        space_before: read_pt(&node, NodeKey::SpaceBefore),
        space_after: read_pt(&node, NodeKey::SpaceAfter),
        line_height: read_line_height(&node),
        keep_together: read_bool(&node, NodeKey::KeepTogether).map(KeepTogether::from_bool),
        keep_with_next: read_bool(&node, NodeKey::KeepWithNext).map(KeepWithNext::from_bool),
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
