//! The named styles of a document: the `styles` store, read whole as a sheet,
//! and the walk of a style up its parents
//! (`features/ambre-spec-prose-inline-styles.md section 3`).
//!
//! A named paragraph style sits between the inline mark and the block type
//! (`PROSE-FEAT-020`). A character style sits between the inline mark and the
//! paragraph style (`PROSE-FEAT-362`). Each entry keeps one key per field, so
//! two peers that set two fields of one style keep both (`PROSE-FEAT-360`).
//!
//! The ten built-in names are never stored (`PROSE-093`). A file that
//! redefines one stores a style of its own that names the built-in it takes
//! the place of (`PROSE-FEAT-361`).

use super::Fields;
use super::containers::{fields_of, root_map_read};
use super::error::{RefusalCause, WriteError};
use super::keys::{NodeKey, Root, StyleKey};
use super::style::write_paragraph_style;
use super::style::{BuiltInStyle, StoredMarkValues, read_paragraph_fields};
use super::values::{read_i64, read_string};
use crate::logic::Roots;
use crate::message::mark::MarkRoot;
use crate::message::{MarkKey, ParagraphStyle, SourceProperty, StyleId};
use ambre_core::Opaque;
use ambre_core::crdt::CrdtName as _;
use loro::{LoroDoc, LoroMap, LoroValue};
use std::collections::{BTreeMap, BTreeSet};

/// The marks a style gives its text, keyed by mark key, each value in the
/// grammar of its mark. Read, never checked: [`super::style::resolve`] parses
/// each value and drops what fails.
pub type StyleMarks = BTreeMap<MarkKey, Opaque<StoredMarkValues>>;

/// The most parents a walk reads before it stops. A chain of a file is a few
/// levels deep, so the bound costs nothing and ends a chain a peer made
/// endless (`PROSE-FEAT-365`).
pub const MAX_STYLE_DEPTH: usize = 16;

/// The most named styles a sheet reads, the first by id, so every peer reads
/// the same ones (`PROSE-162`). A Word file brings a few hundred at most.
pub const MAX_STYLES: usize = 1024;

/// The longest value of a character default a style carries, in bytes
/// (`PROSE-162`). The longest a style needs is a font family name.
pub const MAX_STYLE_MARK_BYTES: ambre_core::index::Len<ambre_core::Byte> =
    ambre_core::index::Len::<ambre_core::Byte>::new(256);

/// The marks a style may carry: the character formatting alone. An anchor, a
/// link and a character style are no default of a style.
const STYLE_MARK_ROOTS: [MarkRoot; 16] = [
    MarkRoot::Bold,
    MarkRoot::Regular,
    MarkRoot::Italic,
    MarkRoot::Underline,
    MarkRoot::Strike,
    MarkRoot::Upright,
    MarkRoot::NoUnderline,
    MarkRoot::NoStrike,
    MarkRoot::Caps,
    MarkRoot::Superscript,
    MarkRoot::Subscript,
    MarkRoot::Code,
    MarkRoot::Ink,
    MarkRoot::Highlight,
    MarkRoot::FontSize,
    MarkRoot::FontFamily,
];

/// What a named style formats. The order is that of the style list: the
/// paragraph styles first (`PROSE-STYLE-013`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StyleKind {
    /// The paragraph a block's `s` field names.
    #[default]
    Paragraph,
    /// The text a `cs` mark covers.
    Character,
}

impl StyleKind {
    /// The byte the entry stores.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Paragraph => 0,
            Self::Character => 1,
        }
    }

    /// The kind a stored byte names. Any byte but 1 reads as a paragraph
    /// style, which is what an entry with no kind is.
    #[must_use]
    pub const fn from_code(code: i64) -> Self {
        if code == 1 {
            Self::Character
        } else {
            Self::Paragraph
        }
    }
}

/// The display name of a style, which a file or a user gave it. A user may
/// have typed it, so `Debug` prints its length alone.
pub enum StyleNames {}

impl ambre_core::OpaqueKind for StyleNames {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("StyleName");
    const LENGTH: ambre_core::OpaqueLength = ambre_core::OpaqueLength::Chars;
}

/// Whether a stored style is live or deleted. A deletion marks the entry and
/// keeps it, so an undo and a late peer still find it (`PROSE-STYLE-002`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StyleLife {
    #[default]
    Live,
    /// The cascade skips its fields and reads on through its parent
    /// (`PROSE-STYLE-003`).
    Deleted,
}

/// One entry of `styles`, as a reader gets it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NamedStyle {
    pub name: Option<Opaque<StyleNames>>,
    pub kind: StyleKind,
    /// The style this one is based on: a key of `styles` or a built-in name.
    pub based_on: Option<StyleId>,
    /// The built-in this style takes the place of (`PROSE-FEAT-361`).
    pub overrides: Option<BuiltInStyle>,
    /// The paragraph fields, each one set or left to the parent.
    pub paragraph: ParagraphStyle,
    /// The character defaults, each one set or left to the parent.
    pub marks: StyleMarks,
    /// Live or deleted (`PROSE-STYLE-002`).
    pub life: StyleLife,
    /// The style of the paragraph a split at the end opens. Read on this
    /// style alone, never through its parents (`PROSE-STYLE-007`).
    pub next: Option<StyleId>,
    /// The list kind a paragraph of the style takes (`PROSE-STYLE-008`).
    pub numbering: Option<crate::message::ListStyle>,
}

impl NamedStyle {
    /// Whether a user deleted the style.
    #[must_use]
    pub fn is_deleted(&self) -> bool {
        self.life == StyleLife::Deleted
    }
}

/// Every named style of a document, read once per layout.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StyleSheet {
    styles: BTreeMap<StyleId, NamedStyle>,
}

impl StyleSheet {
    /// A sheet of the styles given, for a caller that builds one by hand.
    #[must_use]
    pub fn of(styles: impl IntoIterator<Item = (StyleId, NamedStyle)>) -> Self {
        Self {
            styles: styles.into_iter().collect(),
        }
    }

    /// Whether the document stores no named style.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.styles.is_empty()
    }

    /// Each stored style, by id.
    pub fn iter(&self) -> impl Iterator<Item = (&StyleId, &NamedStyle)> {
        self.styles.iter()
    }

    /// The stored style `id` names, or `None`.
    #[must_use]
    pub fn get(&self, id: &StyleId) -> Option<&NamedStyle> {
        self.styles.get(id)
    }

    /// Each live style, by id: what the style lists offer
    /// (`PROSE-STYLE-010`).
    pub fn live(&self) -> impl Iterator<Item = (&StyleId, &NamedStyle)> {
        self.styles.iter().filter(|(_, style)| !style.is_deleted())
    }

    /// The style that takes the place of `built_in`: the live one of least
    /// id. Every peer then picks the same one when two files redefined it
    /// (`PROSE-FEAT-361`, `PROSE-STYLE-006`).
    #[must_use]
    pub fn override_of(&self, built_in: BuiltInStyle) -> Option<&NamedStyle> {
        self.override_entry(built_in).map(|(_, style)| style)
    }

    /// The id and the entry of [`Self::override_of`].
    #[must_use]
    pub fn override_entry(&self, built_in: BuiltInStyle) -> Option<(&StyleId, &NamedStyle)> {
        self.live().find(|(_, style)| {
            style.kind == StyleKind::Paragraph && style.overrides == Some(built_in)
        })
    }

    /// The styles a run of `id` draws from, the style itself first, then each
    /// parent in turn.
    ///
    /// A built-in name gives the style that overrides it, and no parent. List
    /// alone reads on: through the parent its entry names, else through Body
    /// (`PROSE-STYLE-086`). A name
    /// no entry holds gives nothing, so its block resolves as its type
    /// (`PROSE-FEAT-366`). A deleted style gives none of its fields, and the
    /// walk reads on through its parent (`PROSE-STYLE-003`). The walk stops at
    /// [`MAX_STYLE_DEPTH`] and at a style it met already (`PROSE-FEAT-365`).
    #[must_use]
    pub fn chain(&self, id: &StyleId) -> Vec<&NamedStyle> {
        self.named_chain(id)
            .into_iter()
            .map(|(_, style)| style)
            .collect()
    }

    /// [`Self::chain`], each style beside the id the walk named it by. The
    /// entry that takes the place of a built-in goes by the built-in's name.
    #[must_use]
    pub fn named_chain(&self, id: &StyleId) -> Vec<(StyleId, &NamedStyle)> {
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        let mut next = Some(id.clone());
        while let Some(current) = next.take() {
            if out.len() == MAX_STYLE_DEPTH || !seen.insert(current.clone()) {
                break;
            }
            if let Some(built_in) = BuiltInStyle::of(&current) {
                let entry = self.override_of(built_in);
                out.extend(entry.map(|style| (current, style)));
                if built_in != BuiltInStyle::List {
                    break;
                }
                next = entry
                    .and_then(|style| style.based_on.clone())
                    .or_else(|| Some(StyleId::new(BuiltInStyle::Body.name().to_owned())));
                continue;
            }
            let Some(style) = self.styles.get(&current) else {
                break;
            };
            if !style.is_deleted() {
                out.push((current.clone(), style));
            }
            next.clone_from(&style.based_on);
        }
        out
    }

    /// The name two paragraphs of the style `id` share: that of the built-in
    /// the style takes the place of, else its own. A file names its list
    /// style, and an item of Ambre names none, so both read as one style
    /// (`PROSE-UI-752`).
    #[must_use]
    pub fn role_of(&self, id: &StyleId) -> StyleId {
        let of_role = self.get(id).and_then(|style| style.overrides);
        match of_role.filter(|b| self.override_entry(*b).is_some_and(|(held, _)| held == id)) {
            Some(built_in) => StyleId::new(built_in.name().to_owned()),
            None => id.clone(),
        }
    }

    /// The live stored style that `id` stands for in a file
    /// (`PROSE-STYLE-077`, `PROSE-STYLE-078`). It is `id` while it is live,
    /// else the nearest live parent of a deleted style. A walk that ends on
    /// a built-in name, a missing entry or a loop gives `None`. So does one
    /// past [`MAX_STYLE_DEPTH`]. The block then leaves under its built-in.
    #[must_use]
    pub fn live_of(&self, id: &StyleId) -> Option<StyleId> {
        let mut seen = BTreeSet::new();
        let mut next = Some(id.clone());
        while let Some(current) = next.take() {
            if seen.len() == MAX_STYLE_DEPTH || !seen.insert(current.clone()) {
                return None;
            }
            if BuiltInStyle::of(&current).is_some() {
                return None;
            }
            let style = self.styles.get(&current)?;
            if !style.is_deleted() {
                return Some(current);
            }
            next.clone_from(&style.based_on);
        }
        None
    }

    /// The paragraph fields style `id` resolves to: each field from the
    /// nearest style of its chain that sets it.
    #[must_use]
    pub fn paragraph_of(&self, id: &StyleId) -> ParagraphStyle {
        self.chain(id)
            .into_iter()
            .fold(ParagraphStyle::default(), |nearer, style| {
                overlay(nearer, style.paragraph)
            })
    }

    /// The numbering style `id` resolves to: that of the nearest style of its
    /// chain that carries one (`PROSE-STYLE-008`).
    #[must_use]
    pub fn numbering_of(&self, id: &StyleId) -> Option<crate::message::ListStyle> {
        self.chain(id).into_iter().find_map(|style| style.numbering)
    }

    /// The marks style `id` resolves to: each key from the nearest style of its
    /// chain that sets it.
    #[must_use]
    pub fn marks_of(&self, id: &StyleId) -> StyleMarks {
        let mut out = StyleMarks::new();
        for style in self.chain(id) {
            lay_under(&mut out, &style.marks);
        }
        out
    }
}

/// `nearer` with each field it leaves unset taken from `further`.
#[must_use]
pub fn overlay(nearer: ParagraphStyle, further: ParagraphStyle) -> ParagraphStyle {
    ParagraphStyle {
        align: nearer.align.or(further.align),
        indent_first: nearer.indent_first.or(further.indent_first),
        indent_left: nearer.indent_left.or(further.indent_left),
        indent_right: nearer.indent_right.or(further.indent_right),
        space_before: nearer.space_before.or(further.space_before),
        space_after: nearer.space_after.or(further.space_after),
        line_height: nearer.line_height.or(further.line_height),
        keep_together: nearer.keep_together.or(further.keep_together),
        keep_with_next: nearer.keep_with_next.or(further.keep_with_next),
        lone_lines: nearer.lone_lines.or(further.lone_lines),
        same_style_gap: nearer.same_style_gap.or(further.same_style_gap),
        list_marker: nearer.list_marker.or(further.list_marker),
    }
}

/// The style a block's paragraph takes its named fields from: the `s` field
/// it carries, or else the built-in of its type. A heading reads its level's
/// built-in, so a file that redefines a heading reaches each heading
/// (`PROSE-FEAT-361`).
#[must_use]
pub fn style_of_block(tree: &loro::LoroTree, id: &impl super::tree::BlockRef) -> Option<StyleId> {
    if let Some(named) = super::tree::style_of(tree, id) {
        return Some(named);
    }
    let built_in = match super::tree::block_type_of(tree, id)? {
        crate::message::BlockType::Paragraph => BuiltInStyle::Body,
        crate::message::BlockType::ListItem => BuiltInStyle::List,
        crate::message::BlockType::Heading => {
            BuiltInStyle::Heading(super::heading_level_of(tree, id)?.clamped())
        }
        crate::message::BlockType::CodeBlock => BuiltInStyle::Code,
        _ => return None,
    };
    Some(StyleId::new(built_in.name().to_owned()))
}

/// The list kind of a live list item: its own, else the numbering of its
/// paragraph style (`PROSE-STYLE-008`). A block that is no list item answers
/// `None`, and so does an item whose own marker is unreadable.
#[must_use]
pub fn list_style_resolved(
    tree: &loro::LoroTree,
    sheet: &StyleSheet,
    id: &loro::TreeID,
) -> Option<crate::message::ListStyle> {
    if super::tree::block_type_of(tree, id) != Some(crate::message::BlockType::ListItem) {
        return None;
    }
    if has_own_list_kind(tree, id) {
        return super::tree::list_style_of(tree, id);
    }
    sheet.numbering_of(&super::tree::style_of(tree, id)?)
}

/// Whether block `id` stores a list marker of its own.
#[must_use]
pub fn has_own_list_kind(tree: &loro::LoroTree, id: &loro::TreeID) -> bool {
    super::tree::attrs_read(tree, id).is_some_and(|attrs| attrs.contains(super::AttrKey::Marker))
}

/// The marks a run carries over the marks of its styles. An inline mark wins
/// over a character style, which wins over the paragraph style
/// (`PROSE-FEAT-020`, `PROSE-FEAT-362`).
///
/// `paragraph` is the `s` field of the block, and the character style is the
/// value of the run's `cs` mark.
#[must_use]
pub fn styled_marks(
    inline: &StyleMarks,
    paragraph: Option<&StyleId>,
    sheet: &StyleSheet,
) -> StyleMarks {
    let mut out = inline.clone();
    for id in [character_style_of(inline).as_ref(), paragraph]
        .into_iter()
        .flatten()
    {
        lay_under(&mut out, &sheet.marks_of(id));
    }
    out
}

/// Lay the marks of a further level under `nearer`: each key it lacks. One
/// mark turns a property on and another turns it off, and the nearer of the
/// two hides the other (`PROSE-FEAT-544`).
pub(in crate::logic) fn lay_under(nearer: &mut StyleMarks, further: &StyleMarks) {
    let laid: Vec<_> = further
        .iter()
        .filter(|(key, _)| opposite(key).is_none_or(|other| !nearer.contains_key(other.as_str())))
        .collect();
    for (key, value) in laid {
        nearer.entry(key.clone()).or_insert_with(|| value.clone());
    }
}

/// The other mark of the property `key` names, on or off.
fn opposite(key: &MarkKey) -> Option<MarkRoot> {
    MarkRoot::exactly(key)?.opposite()
}

/// The character style a run names: the value of its `cs` mark.
#[must_use]
pub fn character_style_of(inline: &StyleMarks) -> Option<StyleId> {
    inline
        .get(crate::message::mark::MarkRoot::CharStyle.as_str())
        .map(|value| StyleId::new(value.as_str().to_owned()))
}

/// Read every entry of `styles`. A document that never reached the root reads
/// as an empty sheet (`PROSE-142`).
#[must_use]
pub fn read_sheet(doc: &LoroDoc, roots: &Roots) -> StyleSheet {
    let Some(styles) = root_map_read(doc, roots, Root::Styles) else {
        return StyleSheet::default();
    };
    // The first ids alone, whatever order the engine lists them in, so a
    // peer that writes many styles sizes no read (`PROSE-162`).
    let mut keys: Vec<String> = styles.keys().map(|key| key.to_string()).collect();
    if keys.len() > MAX_STYLES {
        keys.select_nth_unstable(MAX_STYLES);
        keys.truncate(MAX_STYLES);
    }
    let mut out = BTreeMap::new();
    for key in keys {
        let Some(entry) = styles.get(&key).and_then(fields_of::<StyleKey>) else {
            continue;
        };
        let id = StyleId::new(key);
        // A built-in name is never stored (`PROSE-093`), so one an older
        // build wrote is read as absent.
        if BuiltInStyle::of(&id).is_none() {
            out.insert(id, read_entry(&entry));
        }
    }
    StyleSheet { styles: out }
}

/// One entry, field by field.
fn read_entry(entry: &Fields<StyleKey>) -> NamedStyle {
    let paragraph = Fields::<NodeKey>::new(entry.map().clone());
    let marks = entry
        .get(StyleKey::Run)
        .and_then(|value| value.into_container().ok())
        .and_then(|container| container.into_map().ok())
        .map(|map| read_marks(&map))
        .unwrap_or_default();
    NamedStyle {
        name: read_string(entry, StyleKey::Name).map(Opaque::new),
        kind: read_i64(entry, StyleKey::Kind).map_or(StyleKind::Paragraph, StyleKind::from_code),
        based_on: read_string(entry, StyleKey::BasedOn)
            .filter(|parent| !parent.is_empty())
            .map(StyleId::new),
        overrides: read_string(entry, StyleKey::Overrides)
            .and_then(|name| BuiltInStyle::of(&StyleId::new(name))),
        paragraph: read_paragraph_fields(&paragraph),
        marks,
        life: if entry.contains(StyleKey::Gone) {
            StyleLife::Deleted
        } else {
            StyleLife::Live
        },
        next: read_string(entry, StyleKey::Next)
            .filter(|next| !next.is_empty())
            .map(StyleId::new),
        numbering: read_numbering(entry),
    }
}

/// The list kind an entry gives its paragraphs, in the grammar of the list
/// item attributes. A kind this build does not read is no numbering.
fn read_numbering(entry: &Fields<StyleKey>) -> Option<crate::message::ListStyle> {
    use crate::message::{ListStyle, OrderedStyle, TodoMark};
    match u8::try_from(read_i64(entry, StyleKey::ListKind)?).ok()? {
        0 => Some(ListStyle::Bullet),
        1 => OrderedStyle::from_code(u8::try_from(read_i64(entry, StyleKey::ListOrder)?).ok()?)
            .map(ListStyle::Ordered),
        2 => Some(ListStyle::Todo(TodoMark::Open)),
        _ => None,
    }
}

/// Write `numbering` into an entry, or take it away for `None`.
///
/// # Errors
/// The refusal of the CRDT engine.
pub(crate) fn write_numbering(
    entry: &Fields<StyleKey>,
    numbering: Option<crate::message::ListStyle>,
) -> Result<(), WriteError> {
    use crate::message::ListStyle;
    match numbering {
        None => {
            delete_key(entry, StyleKey::ListKind)?;
            delete_key(entry, StyleKey::ListOrder)?;
        }
        Some(ListStyle::Bullet) => {
            entry.insert(StyleKey::ListKind, 0_i64)?;
            delete_key(entry, StyleKey::ListOrder)?;
        }
        Some(ListStyle::Ordered(order)) => {
            entry.insert(StyleKey::ListKind, 1_i64)?;
            entry.insert(StyleKey::ListOrder, i64::from(order.code()))?;
        }
        Some(ListStyle::Todo(_)) => {
            entry.insert(StyleKey::ListKind, 2_i64)?;
            delete_key(entry, StyleKey::ListOrder)?;
        }
    }
    Ok(())
}

/// Delete `key` when the entry holds it, so a reset of an absent field
/// writes nothing.
///
/// # Errors
/// The refusal of the CRDT engine.
pub(crate) fn delete_key<K: ambre_core::crdt::FieldKey + Copy>(
    entry: &Fields<K>,
    key: K,
) -> Result<(), WriteError> {
    if entry.contains(key) {
        entry.delete(key)?;
    }
    Ok(())
}

/// The character defaults of an entry: each formatting key that holds a
/// value its grammar accepts, within [`MAX_STYLE_MARK_BYTES`]. Any other key
/// a peer wrote is read as absent, so a run copies a bounded set
/// (`PROSE-162`).
fn read_marks(map: &LoroMap) -> StyleMarks {
    let mut out = StyleMarks::new();
    for root in STYLE_MARK_ROOTS {
        let Some(Ok(LoroValue::String(text))) = map
            .get(root.as_str())
            .map(loro::ValueOrContainer::into_value)
        else {
            continue;
        };
        let key = root.key();
        if ambre_core::index::Len::<ambre_core::Byte>::of(text.len()) <= MAX_STYLE_MARK_BYTES
            && crate::message::mark::validate_value(&key, Some(&text)).is_ok()
        {
            out.insert(key, Opaque::new(text.to_string()));
        }
    }
    out
}

/// Write the fields `style` sets into the entry `id` of `styles`, and no other
/// key. A peer that writes another field at once then keeps it
/// (`PROSE-FEAT-360`).
///
/// # Errors
/// [`RefusalCause::BuiltInStyleName`] for one of the ten built-in names,
/// which are never stored (`PROSE-093`), before any key is written. The
/// refusal of the paragraph fields of [`write_paragraph_style`], and the
/// refusal of the CRDT engine.
pub(crate) fn write_named_style(
    doc: &LoroDoc,
    id: &StyleId,
    style: &NamedStyle,
) -> Result<(), WriteError> {
    if BuiltInStyle::of(id).is_some() || id.as_str().is_empty() {
        return Err(WriteError::Refused(RefusalCause::BuiltInStyleName));
    }
    let styles = super::containers::root_map(doc, Root::Styles);
    // A mergeable map: two peers creating one style at once write one entry.
    let entry = Fields::<StyleKey>::new(styles.ensure_mergeable_map(id.as_str())?);
    write_paragraph_style(
        &Fields::<NodeKey>::new(entry.map().clone()),
        &style.paragraph,
    )?;
    if let Some(name) = &style.name {
        entry.insert(StyleKey::Name, name.as_str())?;
    }
    if style.kind != StyleKind::Paragraph {
        entry.insert(StyleKey::Kind, i64::from(style.kind.code()))?;
    }
    if let Some(parent) = &style.based_on {
        entry.insert(StyleKey::BasedOn, parent.as_str())?;
    }
    if let Some(built_in) = style.overrides {
        entry.insert(StyleKey::Overrides, built_in.name())?;
    }
    if let Some(next) = &style.next {
        entry.insert(StyleKey::Next, next.as_str())?;
    }
    if style.numbering.is_some() {
        write_numbering(&entry, style.numbering)?;
    }
    if !style.marks.is_empty() {
        let run = entry.ensure_mergeable_map(StyleKey::Run)?;
        for (key, value) in &style.marks {
            run.insert(key.as_str(), value.as_str())?;
        }
    }
    Ok(())
}

/// One write into the entry of a stored style, which the style commands make
/// (`features/ambre-spec-prose-style-management.md section 3`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum EntryWrite<'a> {
    /// The paragraph fields the value sets, and no other.
    Paragraph(&'a ParagraphStyle),
    /// One character default, in its canonical spelling.
    Mark(&'a MarkKey, &'a Opaque<StoredMarkValues>),
    /// These paragraph fields and character defaults, taken away.
    Reset(&'a [SourceProperty]),
    Name(&'a Opaque<StyleNames>),
    Parent(&'a StyleId),
    Next(Option<&'a StyleId>),
    Numbering(Option<crate::message::ListStyle>),
    /// The built-in the entry takes the place of.
    Overrides(BuiltInStyle),
    /// The deletion marker: the peer id of the session, in decimal.
    Deleted(ambre_core::PeerId),
    /// The deletion marker, taken away.
    Restored,
}

/// The node key a paragraph field is stored under, in a block and in a style.
#[must_use]
pub(crate) const fn field_key(field: crate::message::ParagraphField) -> NodeKey {
    use crate::message::ParagraphField as F;
    match field {
        F::Align => NodeKey::Align,
        F::IndentFirst => NodeKey::IndentFirst,
        F::IndentLeft => NodeKey::IndentLeft,
        F::IndentRight => NodeKey::IndentRight,
        F::SpaceBefore => NodeKey::SpaceBefore,
        F::SpaceAfter => NodeKey::SpaceAfter,
        F::LineHeight => NodeKey::LineHeight,
        F::KeepTogether => NodeKey::KeepTogether,
        F::KeepWithNext => NodeKey::KeepWithNext,
        F::LoneLines => NodeKey::LoneLines,
        F::SameStyleGap => NodeKey::CloseGap,
    }
}

/// Whether a style may carry `key` as a character default: the formatting
/// alone, never an anchor, a link or a character style.
#[must_use]
pub(crate) fn is_style_mark(key: &MarkKey) -> bool {
    STYLE_MARK_ROOTS
        .iter()
        .any(|root| root.as_str() == key.as_str())
}

/// Make one write into the entry `id` of `styles`, minted when absent. Each
/// write touches one key, so two peers that edit two fields keep both
/// (`PROSE-FEAT-360`).
///
/// # Errors
/// [`RefusalCause::BuiltInStyleName`] for a built-in name (`PROSE-093`), the
/// refusal of [`write_paragraph_style`], and the refusal of the CRDT engine.
pub(crate) fn write_entry(
    doc: &LoroDoc,
    id: &StyleId,
    write: EntryWrite<'_>,
) -> Result<(), WriteError> {
    if BuiltInStyle::of(id).is_some() || id.as_str().is_empty() {
        return Err(WriteError::Refused(RefusalCause::BuiltInStyleName));
    }
    let styles = super::containers::root_map(doc, Root::Styles);
    let entry = Fields::<StyleKey>::new(styles.ensure_mergeable_map(id.as_str())?);
    match write {
        EntryWrite::Paragraph(style) => {
            write_paragraph_style(&Fields::<NodeKey>::new(entry.map().clone()), style)?;
        }
        EntryWrite::Mark(key, value) => {
            let run = entry.ensure_mergeable_map(StyleKey::Run)?;
            run.insert(key.as_str(), value.as_str())?;
            if let Some(other) = opposite(key).filter(|other| run.get(other.as_str()).is_some()) {
                run.delete(other.as_str())?;
            }
        }
        EntryWrite::Reset(properties) => {
            for property in properties {
                reset_property(&entry, property)?;
            }
        }
        EntryWrite::Name(name) => entry.insert(StyleKey::Name, name.as_str())?,
        EntryWrite::Parent(parent) => entry.insert(StyleKey::BasedOn, parent.as_str())?,
        EntryWrite::Next(Some(next)) => entry.insert(StyleKey::Next, next.as_str())?,
        EntryWrite::Next(None) => delete_key(&entry, StyleKey::Next)?,
        EntryWrite::Numbering(numbering) => write_numbering(&entry, numbering)?,
        EntryWrite::Overrides(built_in) => entry.insert(StyleKey::Overrides, built_in.name())?,
        EntryWrite::Deleted(peer) => entry.insert(StyleKey::Gone, peer.to_string())?,
        EntryWrite::Restored => delete_key(&entry, StyleKey::Gone)?,
    }
    Ok(())
}

/// Take one property off the entry of a style (`PROSE-STYLE-052`).
fn reset_property(entry: &Fields<StyleKey>, property: &SourceProperty) -> Result<(), WriteError> {
    match property {
        SourceProperty::Paragraph(field) => {
            let node = Fields::<NodeKey>::new(entry.map().clone());
            delete_key(&node, field_key(*field))
        }
        SourceProperty::Mark(key) => {
            let run = entry
                .get(StyleKey::Run)
                .and_then(|value| value.into_container().ok())
                .and_then(|container| container.into_map().ok())
                .filter(|run| run.get(key.as_str()).is_some());
            if let Some(run) = run {
                run.delete(key.as_str())?;
            }
            Ok(())
        }
    }
}

/// Remove the entry `id` of `styles`, as a take-back of the import that
/// wrote it does (`PROSE-IO-113`). An absent entry is no error.
///
/// # Errors
/// The refusal of the CRDT engine.
pub(crate) fn remove_named_style(doc: &LoroDoc, id: &StyleId) -> Result<(), WriteError> {
    let styles = super::containers::root_map(doc, Root::Styles);
    if styles.get(id.as_str()).is_some() {
        styles.delete(id.as_str())?;
    }
    Ok(())
}

/// The unit tests of the named styles.
#[cfg(test)]
#[path = "sheet_tests.rs"]
mod tests;
