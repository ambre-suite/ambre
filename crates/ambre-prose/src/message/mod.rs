//! Prose (word processor) data plane: the whole typed content vocabulary of a
//! Prose document, both directions (`features/ambre-spec-prose-engine.md`).
//! It lives in the application's crate, beside the engine and the view that
//! use it, and the Sync worker never builds against it (`BUS-032`,
//! `ARCH-070`). The Logic runtime carries it as `AppCommand::Prose` and
//! `AppEvent::Prose`. The stateful engine (`ProseState`) and its
//! `ProseOutcome` wrapper stay outside this module.
//!
//! * Pure data only: block identity, the typed block initializer, the paragraph
//!   style register, the presence sample, and the command / event enums.
//! * No `LoroDoc` handle, no `unsafe`, US-keyboard characters only.
//!
//! **Why [`BlockId`] and not `loro::TreeID`.** A block's identity is the id the
//! tree mints (`PROSE-085`), and [`BlockId`] is that id's two numbers under a
//! name of this plane. The engine converts at its own boundary, so the plane
//! names no CRDT type and stays pure data. The value is the same pair on both
//! sides: it is one identity, not two.
//!
//! **The offset unit is the Unicode code point**, everywhere below
//! (`PROSE-FEAT-006`). It is what the CRDT indexes a body text and a cursor
//! with, so a command needs no conversion on the write path. A caret moves by
//! grapheme cluster, which is a rule of the view and not of this plane.

use ambre_core::index::{Axis, Delta, Len, MapsTo, MeasuresAs, Numbered, Pos, Shown, Span};
use ambre_core::{Ordinal, OrdinalKind, PrintLength, Redacted, Refused, Refuses, Validated};
use std::any::Any;
use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use ambre_core::id::{self, Comment, Footnote, Id, Reply, User};
use ambre_core::{CommandNames, Count, Pt, Rgb, StaticKey};

use ambre_bus::app::grid::{CellPos, Col, Row};

pub mod mark;
pub mod picture;
use ambre_core::{Authored, Instant};
pub use mark::MarkValue;
pub use picture::{
    DecodedPicture, DisplaySize, ImageAlign, MediaFailure, MediaRequest, Orientation, PictureShown,
    PrintedPicture,
};
// The kinds the intermediate form names live in its own crate, so the Office
// module can link the form (`features/ambre-spec-prose-import-export.md`).
pub use ambre_prose_form::{
    CodeLang, DroppedElement, EmptyCodeLang, FootnoteCall, HeadingLevel, HeadingLevelCode, MarkKey,
    MarkdownFlavor, OrderedStyle, OrderedStyleCode, SuggestionKind, TimeZone, TodoMark,
    UnsupportedFeature,
};

/// A code-point offset into the body of one block, as the CRDT counts it
/// (`PROSE-FEAT-006`). Every offset this plane carries is one. The view
/// lays a pending draft out in its own space, and converts at its edge.
#[derive(PartialEq, Eq)]
pub enum DocChar {}

impl Axis for DocChar {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Doc");
}

/// A block's body counts code points, so an offset of it is a code-point
/// offset of the block's text.
impl MeasuresAs<ambre_core::Char> for DocChar {}

/// A position crosses too: both axes start at the same place.
impl MapsTo<ambre_core::Char> for DocChar {}

/// The code points of a block's text are the code points its body counts.
impl MeasuresAs<DocChar> for ambre_core::Char {}

/// The number of a text change the view did not draw: a remote one, or a
/// local one the Logic thread rewrote. The view hands back the last it
/// applied in [`ProseCommand::Sync`].
/// It crosses the bus, so the family is a [`Wire`](ambre_core::seq::Wire)
/// one: its serde form is the bare number.
pub enum TextChangeSeq {}

impl ambre_core::SeqKind for TextChangeSeq {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("TextChangeSeq");
}

impl ambre_core::seq::Wire for TextChangeSeq {}

/// How many text commands of the view the Logic thread has taken: the number
/// a draft entry waits on. Apart from [`TextChangeSeq`], which counts the
/// other direction. The view and the Logic thread each count it on, so the
/// family is open, and it crosses the bus as a bare `u64`.
pub enum TextAck {}

impl ambre_core::SeqKind for TextAck {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("TextAck");
}

impl ambre_core::seq::Wire for TextAck {}

// =============================================================================
// Pages (`features/ambre-spec-prose-viewport.md`)
// =============================================================================

/// A page of one layout, counted from zero. The layout, the window and
/// the view count pages this way. A reader sees an [`Ordinal<Page>`].
#[derive(PartialEq, Eq)]
pub enum Page {}

impl Axis for Page {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Page");
}

/// A PDF export writes one page of the file for each page of the layout, in
/// order, from the first (`PROSE-IO-029`).
impl MeasuresAs<ambre_draw::list::PrintedPages> for Page {}
impl MapsTo<ambre_draw::list::PrintedPages> for Page {}

/// A page as a reader sees it: counted from one (`PROSE-FEAT-060`).
///
/// A table of contents and a page-number field show it. The layout counts
/// pages from zero in a [`Pos<Page>`], and [`Pos::number`] is the one way
/// from that count to this one. Zero is not a page number, so "no page
/// known" is an `Option` and never a zero.
impl OrdinalKind for Page {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("PageNumber");
}

/// The number a reader sees for a page: its index plus one. The one
/// conversion from a page index to a page number. It saturates at the last
/// number the axis holds.
impl Numbered for Page {
    type Number = Ordinal<Page>;

    fn number_of(pos: Pos<Page>) -> Ordinal<Page> {
        Ordinal::<Page>::of_index(pos)
    }
}

/// A layout shows its number of pages to a reader.
impl Shown for Page {}

// =============================================================================
// Block identity (`ambre-spec-prose-schema.md section 2`)
// =============================================================================

/// One block's identity: the peer that minted it and the counter it minted.
///
/// The two numbers of the `loro::TreeID` the tree mints, carried under a type
/// that pulls no CRDT into this crate. It survives a move, an indent and a
/// regroup, so every reference to a block holds (`PROSE-085`, `PROSE-086`).
///
/// It renders as `{counter}@{peer}`, which is the CRDT's own spelling. A body
/// key and a log line therefore read the same on both sides of the boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BlockId {
    pub peer: ambre_core::PeerId,
    pub counter: ambre_core::OpCounter,
}

impl BlockId {
    #[must_use]
    pub const fn new(peer: ambre_core::PeerId, counter: ambre_core::OpCounter) -> Self {
        Self { peer, counter }
    }
}

impl fmt::Display for BlockId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}@{}", self.counter.get(), self.peer)
    }
}

/// The name of a paragraph style a block carries, built-in or user-defined
/// (`ambre-spec-prose-schema.md`). The tree stores the name itself, so the
/// newtype exists only to keep it apart from the other strings of a command.
/// A user may have typed the name, so `Debug` prints its length alone.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct StyleId(Redacted<String>);

impl StyleId {
    /// Wraps a raw value. The constructor checks nothing.
    pub const fn new(value: String) -> Self {
        Self(Redacted::new(value))
    }

    /// Returns the raw text.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

// =============================================================================
// Block model (`ambre-spec-prose-schema.md section 3`)
// =============================================================================

/// The block types a document tree carries, and the `t` discriminant each one
/// is stored under.
///
/// A closed enum rather than a bare number, so a reader that meets an unknown
/// discriminant says so instead of guessing a type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BlockType {
    Paragraph = 0,
    Heading = 1,
    ListItem = 2,
    Table = 3,
    TableRow = 4,
    TableCell = 5,
    CodeBlock = 6,
    Image = 7,
    PageBreak = 8,
    HRule = 9,
    Toc = 10,
}

impl BlockType {
    /// The stored discriminant.
    #[must_use]
    pub fn code(self) -> u8 {
        self as u8
    }

    /// The type a stored discriminant names, or `None` for a number no build
    /// knows.
    #[must_use]
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Paragraph,
            1 => Self::Heading,
            2 => Self::ListItem,
            3 => Self::Table,
            4 => Self::TableRow,
            5 => Self::TableCell,
            6 => Self::CodeBlock,
            7 => Self::Image,
            8 => Self::PageBreak,
            9 => Self::HRule,
            10 => Self::Toc,
            _ => return None,
        })
    }

    /// Whether the type carries a body text container of its own
    /// (`ambre-spec-prose-schema.md section 3`). A leaf that holds no text, and
    /// every container type, answers `false`.
    #[must_use]
    pub fn has_body(self) -> bool {
        matches!(
            self,
            Self::Paragraph | Self::Heading | Self::ListItem | Self::CodeBlock
        )
    }

    /// Whether `child` may sit under this type, per the nesting table of
    /// `ambre-spec-prose-schema.md section 4` (`PROSE-095`).
    #[must_use]
    pub fn accepts(self, child: Self) -> bool {
        match self {
            Self::Table => child == Self::TableRow,
            Self::TableRow => child == Self::TableCell,
            Self::TableCell => {
                matches!(child, Self::Paragraph | Self::Heading | Self::ListItem)
            }
            Self::ListItem => matches!(child, Self::ListItem | Self::Paragraph),
            _ => false,
        }
    }

    /// Whether the type may sit at the root of the body tree, per the same
    /// table. `TableRow` and `TableCell` exist only under their own parent.
    #[must_use]
    pub fn accepted_at_root(self) -> bool {
        !matches!(self, Self::TableRow | Self::TableCell)
    }
}

/// How a list item is marked (`features/ambre-spec-prose-lists.md section 3`).
///
/// There is no list container: nesting is the block tree's own parent chain,
/// and the style is an attribute of the item. Two neighbours of different
/// styles are two runs, which is what breaks a numbering run
/// (`PROSE-FEAT-026`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListStyle {
    Bullet,
    Ordered(OrderedStyle),
    /// The checkbox, and whether it is ticked.
    Todo(TodoMark),
}

/// The text a block stores for `lang`: the tag, or the empty text of a plain
/// block.
pub fn stored_code_lang(lang: Option<&Validated<CodeLang>>) -> &str {
    lang.map_or("", Validated::as_str)
}

/// The typed initializer of `InsertBlock`.
///
/// Each variant carries exactly the creation attributes of its block type. The
/// handler therefore writes the node's attribute map with no stringly-typed
/// path, and no follow-up command corrects it. A type with a richer creation surface keeps
/// a command of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlockInit {
    Paragraph,
    /// The level is mandatory at creation.
    Heading {
        level: HeadingLevel,
    },
    /// The style is mandatory at creation, the way a heading's level is: an
    /// item minted without one would need a default and a follow-up command.
    ListItem {
        style: ListStyle,
    },
    /// `None` reads as plain.
    CodeBlock {
        lang: Option<Validated<CodeLang>>,
    },
    HRule,
    PageBreak,
}

impl BlockInit {
    /// The block type this initializer creates.
    #[must_use]
    pub fn block_type(&self) -> BlockType {
        match self {
            Self::Paragraph => BlockType::Paragraph,
            Self::Heading { .. } => BlockType::Heading,
            Self::ListItem { .. } => BlockType::ListItem,
            Self::CodeBlock { .. } => BlockType::CodeBlock,
            Self::HRule => BlockType::HRule,
            Self::PageBreak => BlockType::PageBreak,
        }
    }
}

/// Where a paragraph's text sits between its margins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left = 0,
    Center = 1,
    Right = 2,
    Justify = 3,
}

impl Align {
    #[must_use]
    pub fn code(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Left,
            1 => Self::Center,
            2 => Self::Right,
            3 => Self::Justify,
            _ => return None,
        })
    }
}

/// How a line's height is read from its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineHeightMode {
    /// A multiple of the font size.
    Multiple = 0,
    /// An exact height, in points.
    Exact = 1,
    /// A floor, in points.
    AtLeast = 2,
}

impl LineHeightMode {
    #[must_use]
    pub fn code(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Multiple,
            1 => Self::Exact,
            2 => Self::AtLeast,
            _ => return None,
        })
    }
}

/// A line height as a multiple of the font size: a bare ratio, finite and
/// above zero. A zero or negative multiple would stack every line on one.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct LineSpacingMultiple(f32);

impl LineSpacingMultiple {
    /// Single spacing.
    pub const SINGLE: Self = Self(1.0);
    /// One and a half lines, the seeded default.
    pub const ONE_AND_HALF: Self = Self(1.5);
    /// The spacing an office suite offers just above single.
    pub const ONE_AND_FIFTEEN: Self = Self(1.15);
    /// Double spacing.
    pub const DOUBLE: Self = Self(2.0);

    /// The multiple `ratio`, `None` unless it is finite and above zero.
    #[must_use]
    pub fn new(ratio: f32) -> Option<Self> {
        (ratio.is_finite() && ratio > 0.0).then_some(Self(ratio))
    }

    /// The bare ratio a layout engine reads.
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

impl fmt::Display for LineSpacingMultiple {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// A line-height multiple that is not finite and above zero: the marker of
/// its [`Refused<LineSpacingRatio>`], which echoes the ratio.
pub enum LineSpacingRatio {}

impl Refuses for LineSpacingRatio {
    type Raw = f32;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("InvalidLineSpacingMultiple");

    fn message(raw: &Self::Raw, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "a line-height multiple is finite and above zero, not {raw}"
        )
    }
}

impl TryFrom<f32> for LineSpacingMultiple {
    type Error = Refused<LineSpacingRatio>;

    fn try_from(ratio: f32) -> Result<Self, Self::Error> {
        Self::new(ratio).ok_or(Refused::new(ratio))
    }
}

impl From<LineSpacingMultiple> for f32 {
    fn from(multiple: LineSpacingMultiple) -> Self {
        multiple.0
    }
}

/// One line-height setting. The mode decides the unit of its number, so each
/// mode carries its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineHeight {
    /// A multiple of the font size.
    Multiple(LineSpacingMultiple),
    /// An exact height.
    Exact(PrintLength<Pt>),
    /// A floor on the height.
    AtLeast(PrintLength<Pt>),
}

impl LineHeight {
    /// The setting a stored mode and number read as. `None` for a multiple
    /// that is not finite and above zero, and for a height that is not finite.
    #[must_use]
    pub fn from_stored(mode: LineHeightMode, value: f32) -> Option<Self> {
        let height = || Some(PrintLength::<Pt>::new(value)).filter(|points| points.is_finite());
        Some(match mode {
            LineHeightMode::Multiple => Self::Multiple(LineSpacingMultiple::new(value)?),
            LineHeightMode::Exact => Self::Exact(height()?),
            LineHeightMode::AtLeast => Self::AtLeast(height()?),
        })
    }

    /// The mode the store writes.
    #[must_use]
    pub fn mode(self) -> LineHeightMode {
        match self {
            Self::Multiple(_) => LineHeightMode::Multiple,
            Self::Exact(_) => LineHeightMode::Exact,
            Self::AtLeast(_) => LineHeightMode::AtLeast,
        }
    }

    /// The number the store writes beside the mode.
    #[must_use]
    pub fn stored_value(self) -> f32 {
        match self {
            Self::Multiple(factor) => factor.get(),
            Self::Exact(height) | Self::AtLeast(height) => height.get(),
        }
    }
}

ambre_core::define_flag! {
    /// Whether a resize keeps the picture's proportions
    /// (`features/ambre-spec-prose-images.md section 3`).
    pub enum AspectLock {
        /// Each dimension takes the value the command names.
        Free,
        /// The dimension that moved most drives, and the other follows the
        /// picture's ratio (`PROSE-FEAT-214`).
        Locked,
    }
}

ambre_core::define_flag! {
    /// Whether a paragraph may split across a page break
    /// (`features/ambre-spec-prose-pagination.md`).
    pub enum KeepTogether {
        /// The paragraph may split across a page break.
        Splittable,
        /// The paragraph moves whole to the next page rather than split.
        Together,
    }

    /// Whether a paragraph stays on the page of the next one
    /// (`features/ambre-spec-prose-pagination.md`).
    pub enum KeepWithNext {
        /// A page break may fall between the paragraph and the next one.
        Free,
        /// The paragraph moves with the next one to its page.
        WithNext,
    }
}

/// The nine paragraph properties, each one optional.
///
/// `None` is "leave this property alone", never "clear it". The command is
/// coarse and the storage is one key per property (`PROSE-030`). The handler
/// writes only what the caller named, so two peers changing two properties lose
/// neither (`PROSE-092`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ParagraphStyle {
    pub align: Option<Align>,
    pub indent_first: Option<PrintLength<Pt>>,
    pub indent_left: Option<PrintLength<Pt>>,
    pub indent_right: Option<PrintLength<Pt>>,
    pub space_before: Option<PrintLength<Pt>>,
    pub space_after: Option<PrintLength<Pt>>,
    pub line_height: Option<LineHeight>,
    pub keep_together: Option<KeepTogether>,
    pub keep_with_next: Option<KeepWithNext>,
}

impl ParagraphStyle {
    /// Whether the value names no property at all. Such a command writes
    /// nothing, and therefore exports no delta (`PROSE-047`).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

// =============================================================================
// Presence (`1-Foundations/ambre-spec-presence.md`)
// =============================================================================

/// Where a caret is on this replica: the block, and the offset resolved
/// against the document this peer holds.
///
/// `offset` is a count of Unicode code points into the named block's body. A
/// command carries the position and the view is handed it. No frame carries
/// it: an offset names another character on a peer that has not applied the
/// same insertions. So the presence sample carries an [`EncodedCursor`]
/// instead (`PROSE-004`). The type derives `serde`, and nothing serializes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CursorPosition {
    pub block_id: BlockId,
    pub offset: Pos<DocChar>,
    /// The other end of a selection, when the caret has one.
    pub anchor: Option<(BlockId, Pos<DocChar>)>,
}

/// The peer-authored presence sample.
///
/// It carries a position and a self-asserted, cosmetic name, and no user id. The
/// canonical identity is the Sync-resolved one delivered out of band, so a peer
/// cannot forge another user's (`PRESENCE-002`, `PRESENCE-003`).
///
/// **The position is an encoded `loro::Cursor`, never an offset** (`PROSE-004`).
/// An offset names a different character on a peer that has applied an
/// insertion this one has not. A cursor rides the operation it was taken
/// against, so every peer resolves it to the same place once the two converge.
/// The bytes are opaque to this plane, which is why the block is named beside
/// them. A sample whose block this peer does not hold is dropped, and the cursor
/// is never decoded (`PROSE-057`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresencePayload {
    pub block_id: BlockId,
    pub cursor: ambre_core::Payload<EncodedCursor>,
    pub anchor: Option<(BlockId, ambre_core::Payload<EncodedCursor>)>,
    pub display_name: Option<ambre_core::Validated<ambre_core::DisplayName>>,
}

/// The role of a `loro::Cursor` as `Cursor::encode` writes it (`PROSE-004`):
/// `Payload<EncodedCursor>`.
///
/// The bytes are opaque to this plane. Only the engine that holds the document
/// decodes them, and bytes it cannot decode resolve to no caret
/// (`PROSE-057`). Serde sees the bare bytes, and `Debug` prints the length
/// alone.
pub enum EncodedCursor {}

impl ambre_core::PayloadKind for EncodedCursor {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("EncodedCursor");
}

/// One live collaborator's caret, as the view is handed it.
///
/// No colour: the view derives it from the `Id<User>` through
/// `ambre_draw::peer::peer_color`, so a collaborator keeps one colour across
/// Prose, Trame and Toile (`PRESENCE-004`). No serde: it moves by value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteCursor {
    pub user_id: Id<User>,
    pub display_name: Option<ambre_core::Validated<ambre_core::DisplayName>>,
    pub position: CursorPosition,
}

// =============================================================================
// Tables, the table of contents and the word count
// =============================================================================

/// Where a cell's content sits between its top and bottom edges
/// (`features/ambre-spec-prose-tables.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VAlign {
    Top = 0,
    Middle = 1,
    Bottom = 2,
}

impl VAlign {
    #[must_use]
    pub fn code(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Top,
            1 => Self::Middle,
            2 => Self::Bottom,
            _ => return None,
        })
    }
}

/// One border, applied to the four edges of a cell at once.
///
/// The document stores `color` as the `"#rrggbb"` record the mark registry
/// uses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellBorder {
    pub width: PrintLength<Pt>,
    pub color: Rgb,
}

/// A number of words, as Unicode word boundaries split the text.
pub enum Words {}

impl ambre_core::NarrowCount for Words {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("WordTotal");
}

/// A number of grapheme clusters: the characters a reader counts.
pub enum Graphemes {}

impl ambre_core::NarrowCount for Graphemes {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("GraphemeCount");
}

/// A number of paragraphs that hold a visible character.
pub enum Paragraphs {}

impl ambre_core::NarrowCount for Paragraphs {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ParagraphCount");
}

/// The five figures of the status bar (`features/ambre-spec-prose-word-count.md`).
///
/// Four are counts of the text. The fifth is read off the layout, and each
/// half is refreshed by its own trigger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WordCount {
    pub words: Count<Words>,
    /// Grapheme clusters that are not whitespace (`PROSE-FEAT-039`).
    pub characters: Count<Graphemes>,
    /// The same clusters, whitespace and paragraph breaks included
    /// (`PROSE-FEAT-121`).
    pub characters_with_spaces: Count<Graphemes>,
    pub paragraphs: Count<Paragraphs>,
    /// From the layout, never from the count (`PROSE-FEAT-038`).
    pub pages: Len<Page>,
}

/// An empty document lays out one blank page, so a count taken before any
/// layout reads one page, never zero.
impl Default for WordCount {
    fn default() -> Self {
        Self {
            words: Count::default(),
            characters: Count::default(),
            characters_with_spaces: Count::default(),
            paragraphs: Count::default(),
            pages: Len::<Page>::new(1),
        }
    }
}

/// What a format command does to one presence mark over a selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkAction {
    Remove,
    Apply,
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
    /// `None` for a block the paragraph style control does not name: a code
    /// block, a table cell's own structure.
    pub kind: ambre_commands::Reading<Option<ParagraphKind>>,
    /// The system the panel shows a length in, which the region of the
    /// document locale picks (`PROSE-UI-293`).
    pub measure: ambre_client_core::MeasureSystem,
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
            kind: Uniform(Some(ParagraphKind::Body)),
            measure: ambre_client_core::MeasureSystem::Metric,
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
}

/// A value a band resolves when its page is drawn, and never stores
/// (`features/ambre-spec-prose-headers-footers.md`, `PROSE-FEAT-065`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderField {
    PageNumber,
    PageCount,
    Date(DateFieldFormat),
    Title,
}

/// What the date field stores: a format, never a rendered date and never a
/// locale (`PROSE-FEAT-162`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateFieldFormat {
    /// The language's short form.
    Short,
    /// The language's long form.
    Long,
    /// The calendar date, the same in every language.
    Iso,
}

/// Which of the two blocks of a side a field insertion targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HfTarget {
    Regular,
    FirstPage,
}

/// The four band blocks and their settings, as the view needs them to aim
/// the ordinary text commands at a band (`PROSE-FEAT-160`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BandSet {
    pub header: Option<BlockId>,
    pub footer: Option<BlockId>,
    pub header_first: Option<BlockId>,
    pub footer_first: Option<BlockId>,
    pub header_shown: BandState,
    pub footer_shown: BandState,
    pub first_page: FirstPage,
}

/// Whose change of the text an event answers: the view's own, which it drew
/// when it sent the command, or a change it never drew.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChangeOrigin {
    #[default]
    Remote,
    Local,
}

/// Whether a session's edits land or wait as suggestions
/// (`features/ambre-spec-prose-track-changes.md`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EditMode {
    /// An edit lands in the text.
    #[default]
    Editing,
    /// An edit is marked as a suggestion, for another to accept or reject.
    Suggesting,
}

impl EditMode {
    /// The other mode: what the suggestion-mode command asks for
    /// (`PROSE-UI-274`).
    #[must_use]
    pub fn toggled(self) -> Self {
        match self {
            Self::Editing => Self::Suggesting,
            Self::Suggesting => Self::Editing,
        }
    }
}

/// Whether one side, the header or the footer, is drawn (`PROSE-FEAT-167`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BandState {
    #[default]
    Off,
    On,
}

impl BandState {
    /// [`BandState::On`] when the document's setting says the side shows.
    #[must_use]
    pub fn on_if(shown: bool) -> Self {
        if shown { Self::On } else { Self::Off }
    }

    /// The setting as the document stores it.
    #[must_use]
    pub fn is_on(self) -> bool {
        self == Self::On
    }
}

/// Whether the first page draws a header and a footer of its own
/// (`PROSE-FEAT-063`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FirstPage {
    /// The first page draws the regular pair.
    #[default]
    SameAsRest,
    /// The first page draws its own pair.
    OwnBands,
}

impl FirstPage {
    /// [`FirstPage::OwnBands`] when the document's setting says so.
    #[must_use]
    pub fn own_if(own: bool) -> Self {
        if own {
            Self::OwnBands
        } else {
            Self::SameAsRest
        }
    }

    /// The setting as the document stores it.
    #[must_use]
    pub fn has_own(self) -> bool {
        self == Self::OwnBands
    }
}

/// The refinements of a Prose search, which a
/// `FindQuery<FindOptions>` carries (`features/ambre-spec-prose-find-replace.md`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FindOptions {
    pub case: ambre_core::CaseMatch,
    pub word: ambre_core::WordMatch,
    /// [`PatternKind::Regex`] asks for the regular-expression search, unbuilt:
    /// the engine refuses a query that sets it.
    pub pattern: PatternKind,
}

/// How a find reads its text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PatternKind {
    /// The text is looked for as it is written.
    #[default]
    Literal,
    /// The text is a regular expression.
    Regex,
}

/// One match: a range of code points inside the body of one block
/// (`PROSE-FEAT-034`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FindMatch {
    pub block_id: BlockId,
    pub range: Span<DocChar>,
}

/// One footnote as the view lists it (`features/ambre-spec-prose-footnotes.md`).
///
/// The ordinal is counted from the calls in document order and never stored
/// (`PROSE-FEAT-013`, `PROSE-FEAT-095`). `None` marks a note no call reaches,
/// kept for the author to review (`PROSE-FEAT-098`).
#[derive(Clone, PartialEq, Eq)]
pub struct FootnoteEntry {
    pub footnote_id: Id<Footnote>,
    pub ordinal: Option<Ordinal<FootnoteCall>>,
    pub text: String,
}

// The note's body is the author's: a log carries its length alone.
impl fmt::Debug for FootnoteEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FootnoteEntry")
            .field("footnote_id", &self.footnote_id)
            .field("ordinal", &self.ordinal)
            .field("text", &ambre_core::RedactedChars::of(&self.text))
            .finish()
    }
}

/// One reply of a comment thread (`features/ambre-spec-prose-comments.md`).
///
/// The author is the one the writing session stamped, never a field the
/// command carried (`PROSE-FEAT-077`). The stamp is display only.
#[derive(Clone, PartialEq, Eq)]
pub struct CommentReply {
    pub reply_id: Id<Reply>,
    pub author: Option<ambre_core::Validated<ambre_core::DisplayName>>,
    pub user_id: Id<User>,
    pub created_at: Instant<Authored>,
    pub text: String,
}

// The reply's body is the author's: a log carries its length alone.
impl fmt::Debug for CommentReply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CommentReply")
            .field("reply_id", &self.reply_id)
            .field("author", &self.author)
            .field("user_id", &self.user_id)
            .field("created_at", &self.created_at)
            .field("text", &ambre_core::RedactedChars::of(&self.text))
            .finish()
    }
}

ambre_core::define_flag! {
    /// Whether a comment's mark still spans text (`PROSE-FEAT-202`,
    /// `PROSE-FEAT-203`).
    pub enum AnchorState {
        /// The mark spans text, so the anchor is its live span.
        Anchored,
        /// The text under the mark is gone, so the anchor is the last span
        /// the mark held.
        Orphaned,
    }
}

/// One comment thread as the view lists it.
///
/// The anchor is the live mark's span, or the last one it held when
/// `orphaned` reads [`AnchorState::Orphaned`] (`PROSE-FEAT-202`,
/// `PROSE-FEAT-203`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentThread {
    pub comment_id: Id<Comment>,
    pub anchor_block: Option<BlockId>,
    pub anchor_start: Pos<DocChar>,
    pub anchor_end: Pos<DocChar>,
    pub orphaned: AnchorState,
    pub resolved: ambre_core::ThreadState,
    pub replies: Vec<CommentReply>,
}

/// One marked span of a suggestion, in its block's own offsets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SuggestionSpan {
    pub block_id: BlockId,
    pub start: Pos<DocChar>,
    pub end: Pos<DocChar>,
}

/// One run of a link mark, in its block's own offsets, and the target it
/// names (`features/ambre-spec-prose-selection.md section 2`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkSpan {
    pub block_id: BlockId,
    pub start: Pos<DocChar>,
    pub end: Pos<DocChar>,
    pub url: ambre_core::LinkUrl,
}

/// One pending suggestion as the view lists it, derived from its marks and its
/// entry (`PROSE-FEAT-261`). A change across a paragraph break holds several
/// spans and stays one suggestion (`PROSE-FEAT-259`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub suggestion_id: Id<id::Suggestion>,
    pub kind: SuggestionKind,
    pub author: Option<ambre_core::Validated<ambre_core::DisplayName>>,
    pub user_id: Id<User>,
    pub spans: Vec<SuggestionSpan>,
}

/// What a cross reference shows (`features/ambre-spec-prose-cross-references.md`).
///
/// The reference record stores it, and the variant's position is its stored
/// code: a new kind is appended, never inserted.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CrossRefKind {
    /// The page the target starts on.
    PageNumber,
    /// The derived number of the target heading.
    HeadingNumber,
    /// A label the author wrote, whatever characters it holds.
    CustomText(String),
}

// The label is the author's: a log carries its length alone.
impl fmt::Debug for CrossRefKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PageNumber => f.write_str("PageNumber"),
            Self::HeadingNumber => f.write_str("HeadingNumber"),
            Self::CustomText(text) => f
                .debug_tuple("CustomText")
                .field(&ambre_core::RedactedChars::of(text))
                .finish(),
        }
    }
}

/// One cross reference as drawn from the last layout. Nothing here is stored
/// (`PROSE-FEAT-129`).
#[derive(Clone, PartialEq, Eq)]
pub struct ResolvedCrossRef {
    /// Where the reference sits: its block and its code-point offset.
    pub block_id: BlockId,
    pub offset: Pos<DocChar>,
    pub target: BlockId,
    /// The value drawn. `None` is the broken mark (`PROSE-FEAT-014`).
    pub shown: Option<String>,
}

// The value drawn may be a label the author wrote: a log carries its length.
impl fmt::Debug for ResolvedCrossRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResolvedCrossRef")
            .field("block_id", &self.block_id)
            .field("offset", &self.offset)
            .field("target", &self.target)
            .field(
                "shown",
                &self.shown.as_deref().map(ambre_core::RedactedChars::of),
            )
            .finish()
    }
}

/// The number drawn in front of a heading, one counter per level from the
/// first (`PROSE-FEAT-030`). The first second-level heading under the second
/// first-level one is `2.1`. It is derived, stored nowhere, and never empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeadingNumber(Vec<u32>);

impl HeadingNumber {
    /// The number made of `parts`, outermost level first. `None` for no part:
    /// a heading always has a counter at its own level.
    #[must_use]
    pub fn new(parts: Vec<u32>) -> Option<Self> {
        (!parts.is_empty()).then_some(Self(parts))
    }

    /// The counters, outermost level first.
    #[must_use]
    pub fn parts(&self) -> &[u32] {
        &self.0
    }
}

impl fmt::Display for HeadingNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, part) in self.0.iter().enumerate() {
            if index > 0 {
                f.write_str(".")?;
            }
            write!(f, "{part}")?;
        }
        Ok(())
    }
}

/// One line of a table of contents. Nothing here is persisted
/// (`features/ambre-spec-prose-table-of-contents.md`).
#[derive(Clone, PartialEq, Eq)]
pub struct TocEntry {
    pub block_id: BlockId,
    pub level: HeadingLevel,
    pub text: String,
    /// Present only while the block is configured as numbered
    /// (`PROSE-FEAT-062`).
    pub heading_number: Option<HeadingNumber>,
    /// The page the heading starts on (`PROSE-FEAT-060`). `None` while the
    /// layout places no block that holds the heading.
    pub page: Option<Ordinal<Page>>,
}

// The heading's text is the author's: a log carries its length alone.
impl fmt::Debug for TocEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TocEntry")
            .field("block_id", &self.block_id)
            .field("level", &self.level)
            .field("text", &ambre_core::RedactedChars::of(&self.text))
            .field("heading_number", &self.heading_number)
            .field("page", &self.page)
            .finish()
    }
}

/// The entries one table-of-contents block lists, built from the headings and
/// a layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableOfContents {
    pub entries: Vec<TocEntry>,
    pub max_level: HeadingLevel,
    pub numbered: TocNumbering,
}

/// Whether a table of contents prints the number of each heading
/// (`PROSE-FEAT-062`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TocNumbering {
    /// The entries show no heading number.
    #[default]
    Plain,
    /// Each entry shows the number of its heading.
    Numbered,
}

impl TocNumbering {
    /// [`TocNumbering::Numbered`] when the block's stored switch is on.
    #[must_use]
    pub fn numbered_if(numbered: bool) -> Self {
        if numbered {
            Self::Numbered
        } else {
            Self::Plain
        }
    }

    /// The switch as the block stores it.
    #[must_use]
    pub fn is_numbered(self) -> bool {
        self == Self::Numbered
    }
}

// =============================================================================
// Commands -- the content plane, UI thread -> Logic thread
// =============================================================================

/// One thing to do to a Prose document.
///
/// Values move on a `conduit` channel between the two threads, which share one linear
/// memory, so no shape here derives `serde`. Every offset is a count of Unicode
/// code points into the body of the block the command names (`PROSE-045`).
///
/// The variants are the ones the engine answers today. The pictures and the
/// spell checker reach this enum with the Story that builds each of them
/// (`ambre-roadmap.md`).
#[derive(Clone, PartialEq)]
pub enum ProseCommand {
    /// Changes nothing, and is the one command a test drives the empty outcome
    /// with (`PROSE-047`).
    Noop,
    /// The view has taken every text change up to `seen`, the number the
    /// last one it applied carried. The Logic thread answers with
    /// [`ProseEvent::Synced`] once everything sent before has landed.
    Sync {
        seen: ambre_core::Seq<TextChangeSeq>,
    },

    // -- Text editing (`features/ambre-spec-prose-text-editing.md`) --
    /// One committed run of text, at one position in one block.
    InsertText {
        block_id: BlockId,
        pos: Pos<DocChar>,
        text: String,
    },
    /// A range inside one block.
    DeleteText {
        block_id: BlockId,
        range: Span<DocChar>,
    },
    /// One arbitrary, possibly cross-block, selection deleted in one command.
    /// The endpoints arrive in either order and the handler normalizes them. It
    /// is also the single join primitive (`PROSE-037`, `PROSE-039`).
    DeleteRange {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    },
    /// The inverse of the join case above (`PROSE-038`).
    SplitBlock {
        block_id: BlockId,
        pos: Pos<DocChar>,
    },

    // -- Inline marks (`features/ambre-spec-prose-inline-styles.md`) --
    /// `value` is the mark's payload, checked by the grammar of the
    /// registry of `ambre-spec-prose-schema.md section 3` (`PROSE-008`).
    /// `None` is the value of a key whose presence alone is meaningful. The
    /// Logic thread checks the value again under `key`, since a sender may
    /// have checked it under another key.
    ApplyMark {
        block_id: BlockId,
        range: Span<DocChar>,
        key: MarkKey,
        value: Option<MarkValue>,
    },
    RemoveMark {
        block_id: BlockId,
        range: Span<DocChar>,
        key: MarkKey,
    },
    ClearInlineMarks {
        block_id: BlockId,
        range: Span<DocChar>,
    },

    // -- Block structure --
    /// `init` carries the attributes the block type needs at creation, so no
    /// handler invents a default a follow-up command must correct.
    InsertBlock {
        parent_id: Option<BlockId>,
        after_id: Option<BlockId>,
        init: BlockInit,
        style_id: Option<StyleId>,
    },
    DeleteBlock {
        block_id: BlockId,
    },
    MoveBlock {
        block_id: BlockId,
        new_parent: Option<BlockId>,
        after_id: Option<BlockId>,
    },
    SetBlockStyle {
        block_id: BlockId,
        style_id: StyleId,
    },
    /// `features/ambre-spec-prose-headings.md`. `None` takes the level away,
    /// and the block becomes a paragraph (`PROSE-FEAT-092`). One command for the two directions of one control:
    /// the style picker offers the six levels and the paragraph beside them.
    SetHeadingLevel {
        block_id: BlockId,
        level: Option<HeadingLevel>,
    },
    /// `None` sets the block back to plain.
    SetCodeLang {
        block_id: BlockId,
        lang: Option<Validated<CodeLang>>,
    },

    // -- Lists (`features/ambre-spec-prose-lists.md`) --
    /// Change an item's marker, which may break one numbering run into two
    /// (`PROSE-FEAT-140`, `PROSE-FEAT-278`).
    SetListStyle {
        block_id: BlockId,
        style: ListStyle,
    },
    /// Reparent the item under its previous neighbour. The first item of a run
    /// has none, and the command is refused rather than ignored
    /// (`PROSE-FEAT-028`).
    IndentList {
        block_id: BlockId,
    },
    /// Reparent the item under its grandparent, after its former parent's
    /// subtree. A top-level item leaves the list and becomes a paragraph
    /// (`PROSE-FEAT-027`).
    UnindentList {
        block_id: BlockId,
    },
    /// The command is coarse and the storage is per property: the handler
    /// writes only what the caller named (`PROSE-030`, `PROSE-092`).
    SetParagraphStyle {
        block_id: BlockId,
        style: ParagraphStyle,
    },

    // -- Tables (`features/ambre-spec-prose-tables.md`) --
    /// A table of `rows` by `cols`, each cell holding one empty paragraph,
    /// every column at the document's default width. A table carries more
    /// than `BlockInit` holds, so it keeps a command of its own.
    InsertTable {
        parent_id: Option<BlockId>,
        after_id: Option<BlockId>,
        rows: Len<Row>,
        cols: Len<Col>,
    },
    /// A row of one cell per column. `None` puts it first.
    InsertTableRow {
        table_id: BlockId,
        after_row: Option<BlockId>,
    },
    DeleteTableRow {
        row_id: BlockId,
    },
    /// `at_col` is the index the new column takes, from zero to the column
    /// count. `None` takes the document's default width (`PROSE-FEAT-232`).
    InsertTableCol {
        table_id: BlockId,
        at_col: Pos<Col>,
        width: Option<PrintLength<Pt>>,
    },
    DeleteTableCol {
        table_id: BlockId,
        col_index: Pos<Col>,
    },
    ResizeTableCol {
        table_id: BlockId,
        col_index: Pos<Col>,
        width: PrintLength<Pt>,
    },
    /// Two grid positions in either order. The handler resolves them to two
    /// block ids before it writes (`PROSE-FEAT-241`).
    MergeTableCells {
        table_id: BlockId,
        start: CellPos,
        end: CellPos,
    },
    UnmergeTableCell {
        cell_id: BlockId,
    },
    /// Each `None` leaves that property alone.
    SetCellStyle {
        cell_id: BlockId,
        bg: Option<Rgb>,
        valign: Option<VAlign>,
        border: Option<CellBorder>,
        padding: Option<PrintLength<Pt>>,
    },
    /// Tab and Shift-Tab: the next or the previous stop in reading order.
    /// Past the last cell, a row is appended (`PROSE-FEAT-251`).
    StepTableCell {
        cell_id: BlockId,
        direction: ambre_core::StepDirection,
    },

    // -- Table of contents (`features/ambre-spec-prose-table-of-contents.md`) --
    /// `max_level` is one of the six levels (`PROSE-FEAT-292`).
    InsertToc {
        parent_id: Option<BlockId>,
        after_id: Option<BlockId>,
        max_level: HeadingLevel,
        numbered: TocNumbering,
    },
    UpdateTocConfig {
        block_id: BlockId,
        max_level: HeadingLevel,
        numbered: TocNumbering,
    },

    // -- Pictures (`features/ambre-spec-prose-images.md`) --
    /// A picture block holding an address the media flow already gave. The
    /// parent is the document root alone (`PROSE-FEAT-211`).
    InsertImage {
        parent_id: Option<BlockId>,
        after_id: Option<BlockId>,
        content_hash: ambre_core::Validated<ambre_core::ContentHash>,
        alt: ambre_core::Validated<ambre_core::AltText>,
        size: DisplaySize,
    },
    /// A picture from a file the reader chose. The Logic thread checks and
    /// decodes it, then stores it through the media flow. The block is
    /// written once the address comes back (`PROSE-FEAT-316`).
    InsertImageFile {
        parent_id: Option<BlockId>,
        after_id: Option<BlockId>,
        data: ambre_core::Payload<ambre_client_core::FileBytes>,
        alt: ambre_core::Validated<ambre_core::AltText>,
    },
    /// Validates, clamps, then writes the display size (`PROSE-FEAT-058`,
    /// `PROSE-FEAT-059`).
    ResizeImage {
        block_id: BlockId,
        size: DisplaySize,
        lock_aspect: AspectLock,
    },
    SetImageAlign {
        block_id: BlockId,
        align: ImageAlign,
    },
    /// The text a screen reader announces.
    SetImageAlt {
        block_id: BlockId,
        alt: ambre_core::Validated<ambre_core::AltText>,
    },
    /// The caption drawn under the picture.
    SetImageCaption {
        block_id: BlockId,
        caption: ambre_core::Validated<ambre_core::Caption>,
    },
    /// Put a failed picture back to the unasked state and ask again
    /// (`PROSE-FEAT-221`).
    RetryImageLoad {
        block_id: BlockId,
    },

    // -- Viewport (`features/ambre-spec-prose-viewport.md`) --
    /// Hand the view the zero-based pages `first` to `last`, both included.
    /// The view sends it when the canvas nears a page the layout in force
    /// does not carry (`PROSE-UI-211`); it writes nothing.
    ShowPages {
        first: Pos<Page>,
        last: Pos<Page>,
    },
    /// Hand the view the pages around the page `block_id` starts on. The view
    /// sends it to reveal a block the layout in force does not carry
    /// (`PROSE-UI-212`); it writes nothing.
    ShowBlock {
        block_id: BlockId,
    },
    /// Lay the view out as one flow `width` wide, or as the pages for
    /// `None` (`PROSE-UI-354`). The view sends it when its canvas crosses
    /// the width of the page, or when a narrow canvas changes width
    /// (`PROSE-UI-359`). `anchor` is the block at the top of the canvas,
    /// whose pages the next layout carries. It writes nothing
    /// (`PROSE-UI-357`).
    FlowWidth {
        width: Option<ambre_core::Px<ambre_core::Doc>>,
        anchor: Option<BlockId>,
    },

    // -- Word count (`features/ambre-spec-prose-word-count.md`) --
    /// Recount the four text counts. The view sends it once a run of changes
    /// has stopped (`PROSE-FEAT-124`); it writes nothing.
    CountWords,

    // -- Format bar (`features/ambre-spec-prose-toolbar.md`) --
    /// Read the marks a selection carries. The endpoints arrive in either
    /// order; it writes nothing (`PROSE-UI-099`).
    ReadMarks {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    },

    // -- Clipboard (`features/ambre-spec-prose-clipboard.md`) --
    /// Build the clipboard payload of a whole selection. The endpoints
    /// arrive in either order; it writes nothing (`PROSE-UI-040`,
    /// `PROSE-UI-109`).
    CopyRange {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    },
    /// Insert what the clipboard held at one place, in one commit. The
    /// Logic thread takes the richest half it can read (`PROSE-UI-042`).
    /// This application's own bytes come first, marks and block structure
    /// kept (`PROSE-UI-107`). The HTML another application wrote comes next,
    /// then the plain text, one paragraph per line. The view only carries the halves
    /// (`PROSE-UI-105`).
    ///
    /// A paste over a selection carries the selection's end in `over`, and
    /// `at` is its start. The Logic thread takes the selection out and
    /// pastes in its place as one undo item (`CHROME-184`).
    Paste {
        at: (BlockId, Pos<DocChar>),
        over: Option<(BlockId, Pos<DocChar>)>,
        text: String,
        html: Option<String>,
        payload: Option<ambre_core::Payload<ambre_core::ClipboardBytes>>,
    },
    /// Apply one presence mark over a whole selection, or remove it. Every
    /// block the selection covers changes in one commit, so one undo takes
    /// the whole gesture back.
    FormatSelection {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        key: MarkKey,
        action: MarkAction,
    },

    // -- Headers and footers (`features/ambre-spec-prose-headers-footers.md`) --
    /// Show or hide the top band (`PROSE-FEAT-167`).
    SetHeaderEnabled {
        shown: BandState,
    },
    /// Show or hide the bottom band (`PROSE-FEAT-167`).
    SetFooterEnabled {
        shown: BandState,
    },
    /// Turn the first page's own header and footer on or off, together
    /// (`PROSE-FEAT-063`).
    SetDifferentFirstPage {
        first_page: FirstPage,
    },
    /// A field in the header block `target` names. A position past the end
    /// is clamped to it (`PROSE-FEAT-068`).
    InsertHeaderField {
        field: HeaderField,
        target: HfTarget,
        pos: Pos<DocChar>,
    },
    InsertFooterField {
        field: HeaderField,
        target: HfTarget,
        pos: Pos<DocChar>,
    },
    /// Align the band whose block is `block_id`, the one the caret is in
    /// (`PROSE-FEAT-171`). Justified is not a band alignment and is refused.
    SetBandAlign {
        block_id: BlockId,
        align: Align,
    },
    /// The view's wall clock, sent once a run of local changes stops. The
    /// engine writes it as the document's last-modified stamp when this peer
    /// wrote since the last one (`PROSE-FEAT-066`).
    StampModified {
        now: Instant<Authored>,
    },
    /// Set the document's locale, the `meta` register the date field reads
    /// (`LOCALE-001`). No block moves with it (`LOCALE-009`). An edit, so a
    /// viewer's is dropped (`LOCALE-007`).
    SetDocumentLocale {
        locale: ambre_client_core::DocumentLocale,
    },
    /// Set the page the document lays out on: its size, its orientation and
    /// its four margins, written together (`PROSE-032`, `PROSE-144`). The
    /// orientation follows the two dimensions. One undo takes it back
    /// (`PROSE-UI-252`).
    SetPageFormat {
        format: crate::doc::PageFormat,
    },
    /// Remove every formatting mark over every block a selection covers, in
    /// one commit, so one undo takes it back (`PROSE-UI-254`).
    ClearSelectionMarks {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    },
    /// Write one value mark over every block a selection covers, or remove
    /// it with `None`, in one commit (`PROSE-UI-190`, `PROSE-UI-188`). The
    /// mark is a font, a size, a colour, a highlight or a link. The Logic
    /// thread checks the value under `key`.
    MarkSelection {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        key: MarkKey,
        value: Option<MarkValue>,
    },
    /// Write the paragraph properties `style` names on every block a
    /// selection covers, in one commit (`PROSE-UI-259`).
    SetSelectionParagraph {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        style: ParagraphStyle,
    },
    /// Make every block a selection covers a body paragraph, a heading, a
    /// quote or a list item, in one commit (`PROSE-UI-189`).
    SetSelectionKind {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        kind: ParagraphKind,
    },
    /// Move every block a selection covers one step in or out, in one
    /// commit (`PROSE-UI-267`). A list item changes level, and any other
    /// block moves its left indent one step.
    IndentSelection {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        step: IndentStep,
    },
    /// Set the body font or the heading font of the document,
    /// `meta/defaults` (`PROSE-UI-261`, `PROSE-UI-266`).
    SetDefaultFont {
        font: DefaultFont,
    },
    /// Write the defaults of a new document (`PROSE-UI-285`, `PROSE-UI-304`).
    /// Only the client that created the document sends it (`PROSE-UI-306`).
    /// The body takes Noto Serif with 12 CSS pixels after each paragraph, and
    /// the headings Noto Sans. The margins read 2.5 cm. An undo never
    /// retracts it.
    SeedNewDocument,

    // -- Find and replace (`features/ambre-spec-prose-find-replace.md`) --
    /// Open a search, or replace the one open. It writes nothing
    /// (`PROSE-FEAT-151`). `None` is the emptied field: it closes the open
    /// search and the highlight clears (`FIND-005`).
    FindStart {
        query: Option<ambre_bus::app::find::FindQuery<FindOptions>>,
    },
    FindNext,
    FindPrev,
    /// End the session: the query, the matches and the index are dropped
    /// (`PROSE-FEAT-158`).
    FindClose,
    /// Replace the current match with `replacement`.
    ReplaceOne {
        replacement: String,
    },
    /// Replace every match, as one write and one undo item (`FIND-013`).
    ReplaceAll {
        replacement: String,
    },

    // -- Spell checking (`features/ambre-spec-prose-spell-check.md`) --
    /// Ask for the corrections of the misspelled word at `range`. It writes
    /// nothing, and the answer is [`ProseEvent::SpellingSuggestions`].
    SuggestSpelling {
        block_id: BlockId,
        range: Span<DocChar>,
    },
    /// Replace the misspelled word at `range` with `replacement`, as an
    /// ordinary edit (`PROSE-FEAT-109`).
    CorrectSpelling {
        block_id: BlockId,
        range: Span<DocChar>,
        replacement: ambre_core::Validated<ambre_convert::spelling::SpellWord>,
    },
    /// Stop underlining the word at `range` for this reader, for the session.
    /// It writes nothing (`PROSE-FEAT-108`).
    IgnoreSpelling {
        block_id: BlockId,
        range: Span<DocChar>,
    },

    // -- Footnotes (`features/ambre-spec-prose-footnotes.md`) --
    /// A note, and one call to it at `pos` in `block_id` (`PROSE-FEAT-099`).
    InsertFootnote {
        block_id: BlockId,
        pos: Pos<DocChar>,
        note_text: String,
    },
    /// Rewrite a note's body.
    EditFootnote {
        footnote_id: Id<Footnote>,
        new_text: String,
    },
    /// Remove a note and every call to it (`PROSE-FEAT-070`).
    DeleteFootnote {
        footnote_id: Id<Footnote>,
    },

    // -- Comments (`features/ambre-spec-prose-comments.md`) --
    /// A thread over `range` in `block_id`, opened by a reply holding `text`.
    /// `now` is the display stamp: the Logic thread reads no clock.
    AddComment {
        block_id: BlockId,
        range: Span<DocChar>,
        text: String,
        now: Instant<Authored>,
    },
    /// A reply at the end of the thread, which reopens it (`PROSE-FEAT-079`).
    ReplyToComment {
        comment_id: Id<Comment>,
        text: String,
        now: Instant<Authored>,
    },
    /// Close a thread.
    ResolveComment {
        comment_id: Id<Comment>,
    },
    /// Reopen a thread, with no reply added.
    ReopenComment {
        comment_id: Id<Comment>,
    },
    /// Remove a thread and its mark, and leave the text.
    DeleteComment {
        comment_id: Id<Comment>,
    },
    /// Remove one of the caller's replies, or the thread when it is the head
    /// (`PROSE-FEAT-081`).
    DeleteReply {
        comment_id: Id<Comment>,
        reply_id: Id<Reply>,
    },
    /// Rewrite one of the caller's replies (`PROSE-FEAT-080`).
    EditCommentReply {
        comment_id: Id<Comment>,
        reply_id: Id<Reply>,
        new_text: String,
    },

    // -- Track changes (`features/ambre-spec-prose-track-changes.md`) --
    /// Turn suggestion mode on or off for this session. Nothing pending is
    /// applied or cancelled (`PROSE-FEAT-089`).
    EnableTrackChanges {
        mode: EditMode,
    },
    /// Apply every span of one suggestion (`PROSE-FEAT-083`).
    AcceptSuggestion {
        suggestion_id: Id<id::Suggestion>,
    },
    /// Cancel every span of one suggestion (`PROSE-FEAT-273`).
    RejectSuggestion {
        suggestion_id: Id<id::Suggestion>,
    },
    /// Apply every pending suggestion.
    AcceptAllSuggestions,
    /// Cancel every pending suggestion.
    RejectAllSuggestions,

    // -- Cross references (`features/ambre-spec-prose-cross-references.md`) --
    /// A reference at `pos` in `block_id`, naming `target_block_id`
    /// (`PROSE-FEAT-134`).
    InsertCrossRef {
        block_id: BlockId,
        pos: Pos<DocChar>,
        target_block_id: BlockId,
        kind: CrossRefKind,
    },
    /// Bring the target of the reference at `pos` in `block_id` into view. It
    /// writes nothing (`PROSE-UI-086`).
    FollowCrossRef {
        block_id: BlockId,
        pos: Pos<DocChar>,
    },

    // -- Presence (`1-Foundations/ambre-spec-presence.md`) --
    /// The handler builds the presence sample and returns it as the outcome's
    /// ephemeral half. No user id is ever put on the wire.
    UpdateCursor {
        pos: CursorPosition,
    },

    // -- Local history (`features/ambre-spec-prose-undo.md`) --
    /// Applied to the document by the undo manager; the delta it produces is
    /// broadcast like any other mutation.
    Undo,
    Redo,

    // -- Import and export (`features/ambre-spec-prose-import-export.md`) --
    /// The shared import and export shape (`INTEROP-001`). An export writes
    /// the whole document out and emits no delta (`PROSE-IO-017`); the Logic
    /// dispatcher serves it, because the native header needs the identity its
    /// registry holds. An import brings a file in after the last block, as one
    /// batch (`PROSE-IO-027`, `PROSE-IO-051`). Each answers one
    /// [`ProseEvent::Interop`].
    Interop(ProseInterop),
}

/// The shared import and export command, over the formats Prose reads and
/// writes (`INTEROP-001`).
pub type ProseInterop = ambre_bus::interop::InteropRequest<ProseImport, ExportFormat>;

/// A file to bring into the document, and the format to read it as.
#[derive(Clone, Debug, PartialEq)]
pub struct ProseImport {
    pub format: ImportFormat,
    pub data: ambre_core::Payload<ambre_client_core::FileBytes>,
    /// When the user chose the file: the date a reply the file leaves
    /// undated lands at.
    pub now: Instant<Authored>,
    /// The session's zone, which a date the file wrote as a wall time
    /// alone is read in (`PROSE-IO-084`).
    pub zone: ambre_prose_form::TimeZone,
}

// A text a user typed prints its length alone, and every other field its own
// `Debug`. A log of a command carries none of the document's text.
impl fmt::Debug for ProseCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        macro_rules! fields {
            ($name:literal $(, $field:ident)*) => {
                f.debug_struct($name)$(.field(stringify!($field), $field))*.finish()
            };
        }
        macro_rules! texts {
            ($name:literal $(, $field:ident)* ; $text:ident $(, $tail:ident)*) => {
                f.debug_struct($name)
                    $(.field(stringify!($field), $field))*
                    .field(stringify!($text), &ambre_core::RedactedChars::of($text))
                    $(.field(stringify!($tail), $tail))*
                    .finish()
            };
        }
        match self {
            Self::Noop => f.write_str("Noop"),
            Self::Sync { seen } => fields!("Sync", seen),
            Self::InsertText {
                block_id,
                pos,
                text,
            } => texts!("InsertText", block_id, pos; text),
            Self::DeleteText { block_id, range } => fields!("DeleteText", block_id, range),
            Self::DeleteRange { anchor, focus } => fields!("DeleteRange", anchor, focus),
            Self::SplitBlock { block_id, pos } => fields!("SplitBlock", block_id, pos),
            Self::ApplyMark {
                block_id,
                range,
                key,
                value,
            } => fields!("ApplyMark", block_id, range, key, value),
            Self::RemoveMark {
                block_id,
                range,
                key,
            } => fields!("RemoveMark", block_id, range, key),
            Self::ClearInlineMarks { block_id, range } => {
                fields!("ClearInlineMarks", block_id, range)
            }
            Self::InsertBlock {
                parent_id,
                after_id,
                init,
                style_id,
            } => fields!("InsertBlock", parent_id, after_id, init, style_id),
            Self::DeleteBlock { block_id } => fields!("DeleteBlock", block_id),
            Self::MoveBlock {
                block_id,
                new_parent,
                after_id,
            } => fields!("MoveBlock", block_id, new_parent, after_id),
            Self::SetBlockStyle { block_id, style_id } => {
                fields!("SetBlockStyle", block_id, style_id)
            }
            Self::SetHeadingLevel { block_id, level } => {
                fields!("SetHeadingLevel", block_id, level)
            }
            Self::SetCodeLang { block_id, lang } => fields!("SetCodeLang", block_id, lang),
            Self::SetListStyle { block_id, style } => fields!("SetListStyle", block_id, style),
            Self::IndentList { block_id } => fields!("IndentList", block_id),
            Self::UnindentList { block_id } => fields!("UnindentList", block_id),
            Self::SetParagraphStyle { block_id, style } => {
                fields!("SetParagraphStyle", block_id, style)
            }
            Self::InsertTable {
                parent_id,
                after_id,
                rows,
                cols,
            } => fields!("InsertTable", parent_id, after_id, rows, cols),
            Self::InsertTableRow {
                table_id,
                after_row,
            } => fields!("InsertTableRow", table_id, after_row),
            Self::DeleteTableRow { row_id } => fields!("DeleteTableRow", row_id),
            Self::InsertTableCol {
                table_id,
                at_col,
                width,
            } => fields!("InsertTableCol", table_id, at_col, width),
            Self::DeleteTableCol {
                table_id,
                col_index,
            } => fields!("DeleteTableCol", table_id, col_index),
            Self::ResizeTableCol {
                table_id,
                col_index,
                width,
            } => fields!("ResizeTableCol", table_id, col_index, width),
            Self::MergeTableCells {
                table_id,
                start,
                end,
            } => fields!("MergeTableCells", table_id, start, end),
            Self::UnmergeTableCell { cell_id } => fields!("UnmergeTableCell", cell_id),
            Self::SetCellStyle {
                cell_id,
                bg,
                valign,
                border,
                padding,
            } => fields!("SetCellStyle", cell_id, bg, valign, border, padding),
            Self::StepTableCell { cell_id, direction } => {
                fields!("StepTableCell", cell_id, direction)
            }
            Self::InsertToc {
                parent_id,
                after_id,
                max_level,
                numbered,
            } => fields!("InsertToc", parent_id, after_id, max_level, numbered),
            Self::InsertImage {
                parent_id,
                after_id,
                content_hash,
                alt,
                size,
            } => fields!("InsertImage", parent_id, after_id, content_hash, alt, size),
            Self::InsertImageFile {
                parent_id,
                after_id,
                data,
                alt,
            } => fields!("InsertImageFile", parent_id, after_id, data, alt),
            Self::ResizeImage {
                block_id,
                size,
                lock_aspect,
            } => fields!("ResizeImage", block_id, size, lock_aspect),
            Self::SetImageAlign { block_id, align } => fields!("SetImageAlign", block_id, align),
            Self::SetImageAlt { block_id, alt } => fields!("SetImageAlt", block_id, alt),
            Self::SetImageCaption { block_id, caption } => {
                fields!("SetImageCaption", block_id, caption)
            }
            Self::RetryImageLoad { block_id } => fields!("RetryImageLoad", block_id),
            Self::UpdateTocConfig {
                block_id,
                max_level,
                numbered,
            } => fields!("UpdateTocConfig", block_id, max_level, numbered),
            Self::ShowPages { first, last } => fields!("ShowPages", first, last),
            Self::ShowBlock { block_id } => fields!("ShowBlock", block_id),
            Self::FlowWidth { width, anchor } => fields!("FlowWidth", width, anchor),
            Self::CountWords => f.write_str("CountWords"),
            Self::ReadMarks { anchor, focus } => fields!("ReadMarks", anchor, focus),
            Self::CopyRange { anchor, focus } => fields!("CopyRange", anchor, focus),
            Self::Paste {
                at,
                over,
                text,
                html,
                payload,
            } => f
                .debug_struct("Paste")
                .field("at", at)
                .field("over", over)
                .field("text", &ambre_core::RedactedChars::of(text))
                .field("html", &html.as_deref().map(ambre_core::RedactedChars::of))
                .field("payload", payload)
                .finish(),
            Self::FormatSelection {
                anchor,
                focus,
                key,
                action,
            } => fields!("FormatSelection", anchor, focus, key, action),
            Self::SetHeaderEnabled { shown } => fields!("SetHeaderEnabled", shown),
            Self::SetFooterEnabled { shown } => fields!("SetFooterEnabled", shown),
            Self::SetDifferentFirstPage { first_page } => {
                fields!("SetDifferentFirstPage", first_page)
            }
            Self::InsertHeaderField { field, target, pos } => {
                fields!("InsertHeaderField", field, target, pos)
            }
            Self::InsertFooterField { field, target, pos } => {
                fields!("InsertFooterField", field, target, pos)
            }
            Self::SetBandAlign { block_id, align } => fields!("SetBandAlign", block_id, align),
            Self::StampModified { now } => fields!("StampModified", now),
            Self::SetDocumentLocale { locale } => fields!("SetDocumentLocale", locale),
            Self::SetPageFormat { format } => fields!("SetPageFormat", format),
            Self::ClearSelectionMarks { anchor, focus } => {
                fields!("ClearSelectionMarks", anchor, focus)
            }
            Self::MarkSelection {
                anchor,
                focus,
                key,
                value,
            } => fields!("MarkSelection", anchor, focus, key, value),
            Self::SetSelectionParagraph {
                anchor,
                focus,
                style,
            } => fields!("SetSelectionParagraph", anchor, focus, style),
            Self::SetSelectionKind {
                anchor,
                focus,
                kind,
            } => fields!("SetSelectionKind", anchor, focus, kind),
            Self::IndentSelection {
                anchor,
                focus,
                step,
            } => fields!("IndentSelection", anchor, focus, step),
            Self::SetDefaultFont { font } => fields!("SetDefaultFont", font),
            Self::SeedNewDocument => f.write_str("SeedNewDocument"),
            Self::FindStart { query } => fields!("FindStart", query),
            Self::FindNext => f.write_str("FindNext"),
            Self::FindPrev => f.write_str("FindPrev"),
            Self::FindClose => f.write_str("FindClose"),
            Self::ReplaceOne { replacement } => texts!("ReplaceOne"; replacement),
            Self::ReplaceAll { replacement } => texts!("ReplaceAll"; replacement),
            Self::SuggestSpelling { block_id, range } => {
                fields!("SuggestSpelling", block_id, range)
            }
            Self::CorrectSpelling {
                block_id,
                range,
                replacement,
            } => fields!("CorrectSpelling", block_id, range, replacement),
            Self::IgnoreSpelling { block_id, range } => fields!("IgnoreSpelling", block_id, range),
            Self::InsertFootnote {
                block_id,
                pos,
                note_text,
            } => texts!("InsertFootnote", block_id, pos; note_text),
            Self::EditFootnote {
                footnote_id,
                new_text,
            } => texts!("EditFootnote", footnote_id; new_text),
            Self::DeleteFootnote { footnote_id } => fields!("DeleteFootnote", footnote_id),
            Self::AddComment {
                block_id,
                range,
                text,
                now,
            } => texts!("AddComment", block_id, range; text, now),
            Self::ReplyToComment {
                comment_id,
                text,
                now,
            } => texts!("ReplyToComment", comment_id; text, now),
            Self::ResolveComment { comment_id } => fields!("ResolveComment", comment_id),
            Self::ReopenComment { comment_id } => fields!("ReopenComment", comment_id),
            Self::DeleteComment { comment_id } => fields!("DeleteComment", comment_id),
            Self::DeleteReply {
                comment_id,
                reply_id,
            } => fields!("DeleteReply", comment_id, reply_id),
            Self::EditCommentReply {
                comment_id,
                reply_id,
                new_text,
            } => texts!("EditCommentReply", comment_id, reply_id; new_text),
            Self::EnableTrackChanges { mode } => fields!("EnableTrackChanges", mode),
            Self::AcceptSuggestion { suggestion_id } => {
                fields!("AcceptSuggestion", suggestion_id)
            }
            Self::RejectSuggestion { suggestion_id } => {
                fields!("RejectSuggestion", suggestion_id)
            }
            Self::AcceptAllSuggestions => f.write_str("AcceptAllSuggestions"),
            Self::RejectAllSuggestions => f.write_str("RejectAllSuggestions"),
            Self::InsertCrossRef {
                block_id,
                pos,
                target_block_id,
                kind,
            } => fields!("InsertCrossRef", block_id, pos, target_block_id, kind),
            Self::FollowCrossRef { block_id, pos } => fields!("FollowCrossRef", block_id, pos),
            Self::UpdateCursor { pos } => fields!("UpdateCursor", pos),
            Self::Undo => f.write_str("Undo"),
            Self::Redo => f.write_str("Redo"),
            Self::Interop(command) => f.debug_tuple("Interop").field(command).finish(),
        }
    }
}

/// The formats a file enters the editor in
/// (`features/ambre-spec-prose-import-export.md section 3`). A reader adds its
/// variant on the day it lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportFormat {
    Markdown,
    /// A Word package, read in the Office converter module.
    Word,
    /// An OpenDocument text, read in the Office converter module onto the
    /// Word model, so it lands as the same text from Word would.
    OpenDocument,
    /// An HTML document, read in the markup converter module by the walk a
    /// rich paste runs (`PROSE-IO-025`).
    Html,
}

impl ImportFormat {
    /// The reader for a file whose bytes carry `sniffed`, for the one picker
    /// of Import... (`CHROME-299`). Bytes of no known package read as
    /// Markdown, the plain text format of Prose.
    #[must_use]
    pub const fn of(sniffed: Option<ambre_client_core::interop::FileFormat>) -> Self {
        use ambre_client_core::interop::FileFormat;
        match sniffed {
            Some(FileFormat::Docx) => Self::Word,
            Some(FileFormat::Odt) => Self::OpenDocument,
            Some(FileFormat::Html) => Self::Html,
            _ => Self::Markdown,
        }
    }
}

/// The formats a document leaves the editor in
/// (`features/ambre-spec-prose-import-export.md section 3`). A writer adds its
/// variant on the day it lands, so the view never offers a format no code
/// writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    /// The native file: the shared header over the document's own snapshot.
    Ambre,
    /// Markdown text, in the flavour named.
    Markdown(MarkdownFlavor),
    /// A Word package, written in the Office converter module.
    Word(WordExport),
    /// An OpenDocument text, written in the Office converter module from
    /// the model a Word export writes. It reads the same options.
    OpenDocument(WordExport),
    /// A standalone HTML document, written in the markup converter module.
    /// It carries the review only when the user asks (`PROSE-IO-022`).
    Html(ReviewExport),
    /// A PDF file of the pages the engine laid out, written in the PDF
    /// converter module (`features/ambre-spec-prose-pdf-export.md`).
    Pdf(PdfExport),
}

/// What a PDF export reads beside the document.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PdfExport {
    /// The language the file declares. A request that names none takes the
    /// document's own, and a document with none gives a file with none
    /// (`PROSE-IO-032`, `PROSE-IO-035`, `LOCALE-011`).
    pub language: ambre_client_core::DocumentLocale,
}

/// What a Word export reads beside the document. It says whether the file
/// carries the review, and the zone each date's wall time is written in
/// (`PROSE-IO-081`, `PROSE-IO-085`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WordExport {
    pub review: ReviewExport,
    pub zone: ambre_prose_form::TimeZone,
}

/// Whether an export carries the review: the comment threads and the
/// suggestions. The review is internal by default, so publishing it takes an
/// act of its own (`PROSE-IO-081`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReviewExport {
    /// No thread and no suggestion: the text as it stood before the review.
    #[default]
    Omitted,
    /// Every thread a mark anchors, and every pending suggestion.
    Included,
}

/// What a finished Prose conversion carried and lost (`INTEROP-003`).
pub type ConversionReport = ambre_bus::interop::ConversionReport<ProseConstruct>;

/// Why a conversion produced nothing (`INTEROP-002`, `PROSE-IO-047`).
pub use ambre_bus::interop::InteropError;

/// A construct a Prose conversion carries or loses, as its report names it.
/// Three families have their own outcome. What a format lacks is dropped, and
/// so is what a reader does not know. What the tree refuses is moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProseConstruct {
    /// A construct the format has no syntax for (`PROSE-IO-004`).
    Feature(UnsupportedFeature),
    /// An element the reader does not recognise, its text kept where it has
    /// any (`PROSE-IO-005`).
    Element(DroppedElement),
    /// A block the tree refuses where the file put it (`PROSE-IO-026`).
    Block(LiftedBlock),
    /// A construct of a Word file, in the words of the Word reader, which
    /// names what it carried and what it lost (`PROSE-IO-074`).
    Word(ambre_prose_form::WordConstruct),
}

impl ambre_bus::interop::Construct for ProseConstruct {}

/// The words a person reads for a construct of a Prose report, in the
/// interface language (`PROSE-IO-004`, `SETTINGS-047`).
impl ambre_commands::interop::ConstructWords for ProseConstruct {
    fn words(self) -> ambre_commands::TitleWords {
        match self {
            Self::Feature(feature) => feature_words(feature),
            Self::Element(element) => element_words(element),
            Self::Block(block) => block_words(block),
            Self::Word(construct) => word_words(construct),
        }
    }

    fn plural_words(self) -> ambre_commands::TitleWords {
        match self {
            Self::Word(construct) => word_plural(construct),
            other => other.words(),
        }
    }
}

/// The words of a construct a format has no syntax for.
const fn feature_words(c: UnsupportedFeature) -> ambre_commands::TitleWords {
    match c {
        UnsupportedFeature::PageFormat => ambre_commands::words!("page format", "format de page"),
        UnsupportedFeature::HeaderAndFooter => {
            ambre_commands::words!("header and footer", "en-t\u{ea}te et pied de page")
        }
        UnsupportedFeature::ParagraphFormatting => {
            ambre_commands::words!("paragraph formatting", "mise en forme de paragraphe")
        }
        UnsupportedFeature::HeadingLevel => ambre_commands::words!(
            "heading level outside 1 to 6",
            "niveau de titre hors de 1 \u{e0} 6"
        ),
        UnsupportedFeature::MergedCells => {
            ambre_commands::words!("merged cells", "cellules fusionn\u{e9}es")
        }
        UnsupportedFeature::Image => ambre_commands::words!("image", "image"),
        UnsupportedFeature::PageBreak => ambre_commands::words!("page break", "saut de page"),
        UnsupportedFeature::TableOfContents => {
            ambre_commands::words!("table of contents", "table des mati\u{e8}res")
        }
        UnsupportedFeature::TodoItem => ambre_commands::words!("to-do item", "t\u{e2}che"),
        UnsupportedFeature::ListNumbering => ambre_commands::words!(
            "list numbering style",
            "style de num\u{e9}rotation de liste"
        ),
        UnsupportedFeature::CellFormatting => {
            ambre_commands::words!("cell formatting", "mise en forme de cellule")
        }
        UnsupportedFeature::Table => ambre_commands::words!("table", "tableau"),
        UnsupportedFeature::ColumnWidths => {
            ambre_commands::words!("column widths", "largeurs de colonne")
        }
        UnsupportedFeature::HeadingInCell => ambre_commands::words!(
            "heading in a table cell",
            "titre dans une cellule de tableau"
        ),
        UnsupportedFeature::ListInCell => {
            ambre_commands::words!("list in a table cell", "liste dans une cellule de tableau")
        }
        UnsupportedFeature::BlockInCell => {
            ambre_commands::words!("block in a table cell", "bloc dans une cellule de tableau")
        }
        UnsupportedFeature::ParagraphsInCell => ambre_commands::words!(
            "several paragraphs in a table cell",
            "plusieurs paragraphes dans une cellule de tableau"
        ),
        UnsupportedFeature::Footnote => ambre_commands::words!("footnote", "note de bas de page"),
        UnsupportedFeature::Underline => ambre_commands::words!("underline", "soulign\u{e9}"),
        UnsupportedFeature::Superscript => ambre_commands::words!("superscript", "exposant"),
        UnsupportedFeature::Subscript => ambre_commands::words!("subscript", "indice"),
        UnsupportedFeature::Strikethrough => ambre_commands::words!("strikethrough", "barr\u{e9}"),
        UnsupportedFeature::Styling => {
            ambre_commands::words!("colour, size or font", "couleur, taille ou police")
        }
        UnsupportedFeature::Comment => ambre_commands::words!("comment", "commentaire"),
        UnsupportedFeature::Suggestion => ambre_commands::words!("suggestion", "suggestion"),
        UnsupportedFeature::CrossReference => ambre_commands::words!("cross reference", "renvoi"),
        UnsupportedFeature::BlockInListItem => ambre_commands::words!(
            "block nested in a list item",
            "bloc imbriqu\u{e9} dans un \u{e9}l\u{e9}ment de liste"
        ),
        UnsupportedFeature::ListDepth => ambre_commands::words!(
            "list nesting deeper than nine levels",
            "imbrication de liste au-del\u{e0} de neuf niveaux"
        ),
        UnsupportedFeature::CodeLanguage => {
            ambre_commands::words!("code block language", "langage d'un bloc de code")
        }
        UnsupportedFeature::HorizontalRule => {
            ambre_commands::words!("horizontal rule", "ligne horizontale")
        }
        UnsupportedFeature::InlineCode => ambre_commands::words!("inline code", "code en ligne"),
        UnsupportedFeature::Endnote => ambre_commands::words!("endnote", "note de fin"),
        UnsupportedFeature::PictureMissing => {
            ambre_commands::words!("picture not available", "image indisponible")
        }
        UnsupportedFeature::PictureCaption => {
            ambre_commands::words!("picture caption", "l\u{e9}gende d'image")
        }
        UnsupportedFeature::PictureWrap => ambre_commands::words!(
            "picture with text wrapped beside it",
            "image avec du texte habill\u{e9} \u{e0} c\u{f4}t\u{e9}"
        ),
        UnsupportedFeature::SuggestionDate => {
            ambre_commands::words!("date of a suggestion", "date d'une suggestion")
        }
    }
}
/// The words of an element a reader does not recognise.
const fn element_words(c: DroppedElement) -> ambre_commands::TitleWords {
    match c {
        DroppedElement::Footnote => ambre_commands::words!("footnote", "note de bas de page"),
        DroppedElement::Html => ambre_commands::words!("HTML", "HTML"),
        DroppedElement::Math => ambre_commands::words!("math", "formule math\u{e9}matique"),
        DroppedElement::BlockQuote => ambre_commands::words!("block quote", "citation"),
        DroppedElement::Image => ambre_commands::words!("image", "image"),
        DroppedElement::UnknownBlock => ambre_commands::words!("unknown block", "bloc inconnu"),
        DroppedElement::DeepList => ambre_commands::words!(
            "list nesting deeper than 16",
            "imbrication de liste au-del\u{e0} de 16"
        ),
        DroppedElement::TableOfContents => {
            ambre_commands::words!("table of contents", "table des mati\u{e8}res")
        }
        DroppedElement::UnresolvedImage => ambre_commands::words!(
            "image at an address outside the file, unresolved",
            "image \u{e0} une adresse hors du fichier, non r\u{e9}solue"
        ),
        DroppedElement::Script => ambre_commands::words!("script", "script"),
        DroppedElement::Stylesheet => {
            ambre_commands::words!("stylesheet or font", "feuille de style ou police")
        }
        DroppedElement::EmbeddedContent => {
            ambre_commands::words!("embedded content", "contenu int\u{e9}gr\u{e9}")
        }
        DroppedElement::FormControl => {
            ambre_commands::words!("form control", "contr\u{f4}le de formulaire")
        }
    }
}
/// The words of a block the tree refuses where the file put it.
const fn block_words(c: LiftedBlock) -> ambre_commands::TitleWords {
    match c {
        LiftedBlock::Paragraph => ambre_commands::words!("paragraph", "paragraphe"),
        LiftedBlock::Heading => ambre_commands::words!("heading", "titre"),
        LiftedBlock::ListItem => ambre_commands::words!("list item", "\u{e9}l\u{e9}ment de liste"),
        LiftedBlock::Table => ambre_commands::words!("table", "tableau"),
        LiftedBlock::CodeBlock => ambre_commands::words!("code block", "bloc de code"),
        LiftedBlock::Image => ambre_commands::words!("image", "image"),
        LiftedBlock::PageBreak => ambre_commands::words!("page break", "saut de page"),
        LiftedBlock::Rule => ambre_commands::words!("rule", "r\u{e8}gle"),
        LiftedBlock::TableOfContents => {
            ambre_commands::words!("table of contents", "table des mati\u{e8}res")
        }
    }
}
/// The words of one construct of a Word file.
const fn word_words(c: ambre_prose_form::WordConstruct) -> ambre_commands::TitleWords {
    match c {
        ambre_prose_form::WordConstruct::Comment => {
            ambre_commands::words!("comment", "commentaire")
        }
        ambre_prose_form::WordConstruct::TrackedChange => {
            ambre_commands::words!("tracked change", "modification suivie")
        }
        ambre_prose_form::WordConstruct::TrackedMove => {
            ambre_commands::words!("tracked move", "d\u{e9}placement suivi")
        }
        ambre_prose_form::WordConstruct::FormatChange => ambre_commands::words!(
            "tracked format change",
            "modification de mise en forme suivie"
        ),
        ambre_prose_form::WordConstruct::ParagraphMarkChange => {
            ambre_commands::words!("tracked paragraph mark", "marque de paragraphe suivie")
        }
        ambre_prose_form::WordConstruct::Footnote => {
            ambre_commands::words!("footnote", "note de bas de page")
        }
        ambre_prose_form::WordConstruct::Endnote => {
            ambre_commands::words!("endnote", "note de fin")
        }
        ambre_prose_form::WordConstruct::Table => ambre_commands::words!("table", "tableau"),
        ambre_prose_form::WordConstruct::Picture => ambre_commands::words!("picture", "image"),
        ambre_prose_form::WordConstruct::FloatingPicture => {
            ambre_commands::words!("floating picture", "image flottante")
        }
        ambre_prose_form::WordConstruct::PictureFormat => ambre_commands::words!(
            "picture in an unsupported format",
            "image dans un format non pris en charge"
        ),
        ambre_prose_form::WordConstruct::LinkedPicture => {
            ambre_commands::words!("linked picture", "image li\u{e9}e")
        }
        ambre_prose_form::WordConstruct::Drawing => ambre_commands::words!("drawing", "dessin"),
        ambre_prose_form::WordConstruct::EmbeddedObject => {
            ambre_commands::words!("embedded object", "objet int\u{e9}gr\u{e9}")
        }
        ambre_prose_form::WordConstruct::Equation => {
            ambre_commands::words!("equation", "\u{e9}quation")
        }
        ambre_prose_form::WordConstruct::Field => ambre_commands::words!("field", "champ"),
        ambre_prose_form::WordConstruct::ContentControl => {
            ambre_commands::words!("content control", "contr\u{f4}le de contenu")
        }
        ambre_prose_form::WordConstruct::Section => ambre_commands::words!("section", "section"),
        ambre_prose_form::WordConstruct::PageBand => ambre_commands::words!(
            "first or even page header or footer",
            "en-t\u{ea}te ou pied de premi\u{e8}re page ou de page paire"
        ),
        ambre_prose_form::WordConstruct::Bookmark => ambre_commands::words!("bookmark", "signet"),
        ambre_prose_form::WordConstruct::ListFormat => ambre_commands::words!(
            "list numbering format",
            "format de num\u{e9}rotation de liste"
        ),
        ambre_prose_form::WordConstruct::ImportedChunk => {
            ambre_commands::words!("imported content", "contenu import\u{e9}")
        }
        ambre_prose_form::WordConstruct::Macro => ambre_commands::words!("macro", "macro"),
        ambre_prose_form::WordConstruct::UnknownElement => {
            ambre_commands::words!("unknown element", "\u{e9}l\u{e9}ment inconnu")
        }
        ambre_prose_form::WordConstruct::SmallCaps => {
            ambre_commands::words!("small capitals", "petites majuscules")
        }
        ambre_prose_form::WordConstruct::AllCaps => {
            ambre_commands::words!("all capitals", "majuscules")
        }
        ambre_prose_form::WordConstruct::HiddenText => {
            ambre_commands::words!("hidden text", "texte masqu\u{e9}")
        }
        ambre_prose_form::WordConstruct::DoubleStrike => {
            ambre_commands::words!("double strikethrough", "double barr\u{e9}")
        }
        ambre_prose_form::WordConstruct::LocalDate => {
            ambre_commands::words!("date with no time zone", "date sans fuseau horaire")
        }
    }
}
/// The words of several of one construct of a Word file.
const fn word_plural(c: ambre_prose_form::WordConstruct) -> ambre_commands::TitleWords {
    match c {
        ambre_prose_form::WordConstruct::Comment => {
            ambre_commands::words!("comments", "commentaires")
        }
        ambre_prose_form::WordConstruct::TrackedChange => {
            ambre_commands::words!("tracked changes", "modifications suivies")
        }
        ambre_prose_form::WordConstruct::TrackedMove => {
            ambre_commands::words!("tracked moves", "d\u{e9}placements suivis")
        }
        ambre_prose_form::WordConstruct::FormatChange => ambre_commands::words!(
            "tracked format changes",
            "modifications de mise en forme suivies"
        ),
        ambre_prose_form::WordConstruct::ParagraphMarkChange => {
            ambre_commands::words!("tracked paragraph marks", "marques de paragraphe suivies")
        }
        ambre_prose_form::WordConstruct::Footnote => {
            ambre_commands::words!("footnotes", "notes de bas de page")
        }
        ambre_prose_form::WordConstruct::Endnote => {
            ambre_commands::words!("endnotes", "notes de fin")
        }
        ambre_prose_form::WordConstruct::Table => ambre_commands::words!("tables", "tableaux"),
        ambre_prose_form::WordConstruct::Picture => ambre_commands::words!("pictures", "images"),
        ambre_prose_form::WordConstruct::FloatingPicture => {
            ambre_commands::words!("floating pictures", "images flottantes")
        }
        ambre_prose_form::WordConstruct::PictureFormat => ambre_commands::words!(
            "pictures in an unsupported format",
            "images dans un format non pris en charge"
        ),
        ambre_prose_form::WordConstruct::LinkedPicture => {
            ambre_commands::words!("linked pictures", "images li\u{e9}es")
        }
        ambre_prose_form::WordConstruct::Drawing => ambre_commands::words!("drawings", "dessins"),
        ambre_prose_form::WordConstruct::EmbeddedObject => {
            ambre_commands::words!("embedded objects", "objets int\u{e9}gr\u{e9}s")
        }
        ambre_prose_form::WordConstruct::Equation => {
            ambre_commands::words!("equations", "\u{e9}quations")
        }
        ambre_prose_form::WordConstruct::Field => ambre_commands::words!("fields", "champs"),
        ambre_prose_form::WordConstruct::ContentControl => {
            ambre_commands::words!("content controls", "contr\u{f4}les de contenu")
        }
        ambre_prose_form::WordConstruct::Section => ambre_commands::words!("sections", "sections"),
        ambre_prose_form::WordConstruct::PageBand => ambre_commands::words!(
            "first or even page headers or footers",
            "en-t\u{ea}tes ou pieds de premi\u{e8}re page ou de page paire"
        ),
        ambre_prose_form::WordConstruct::Bookmark => {
            ambre_commands::words!("bookmarks", "signets")
        }
        ambre_prose_form::WordConstruct::ListFormat => ambre_commands::words!(
            "list numbering formats",
            "formats de num\u{e9}rotation de liste"
        ),
        ambre_prose_form::WordConstruct::ImportedChunk => {
            ambre_commands::words!("imported contents", "contenus import\u{e9}s")
        }
        ambre_prose_form::WordConstruct::Macro => ambre_commands::words!("macros", "macros"),
        ambre_prose_form::WordConstruct::UnknownElement => {
            ambre_commands::words!("unknown elements", "\u{e9}l\u{e9}ments inconnus")
        }
        ambre_prose_form::WordConstruct::SmallCaps => {
            ambre_commands::words!("small capitals", "petites majuscules")
        }
        ambre_prose_form::WordConstruct::AllCaps => {
            ambre_commands::words!("all capitals", "majuscules")
        }
        ambre_prose_form::WordConstruct::HiddenText => {
            ambre_commands::words!("hidden texts", "textes masqu\u{e9}s")
        }
        ambre_prose_form::WordConstruct::DoubleStrike => {
            ambre_commands::words!("double strikethroughs", "doubles barr\u{e9}s")
        }
        ambre_prose_form::WordConstruct::LocalDate => {
            ambre_commands::words!("dates with no time zone", "dates sans fuseau horaire")
        }
    }
}

/// The kind of block a [`ProseConstruct::Block`] names. The three table types read as one table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LiftedBlock {
    Paragraph,
    Heading,
    ListItem,
    Table,
    CodeBlock,
    Image,
    PageBreak,
    Rule,
    TableOfContents,
}

impl LiftedBlock {
    /// The words the user reads for it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Paragraph => "paragraph",
            Self::Heading => "heading",
            Self::ListItem => "list item",
            Self::Table => "table",
            Self::CodeBlock => "code block",
            Self::Image => "image",
            Self::PageBreak => "page break",
            Self::Rule => "rule",
            Self::TableOfContents => "table of contents",
        }
    }
}

impl fmt::Display for LiftedBlock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Why a find was refused, the reason a [`ProseRefusal::FindRefused`] carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FindRefusal {
    RegexUnbuilt,
    NoSearch,
}

impl FindRefusal {
    /// The words the user reads for it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::RegexUnbuilt => "the regular-expression search is not built",
            Self::NoSearch => "no search is open",
        }
    }
}

impl fmt::Display for FindRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

impl ExportFormat {
    /// The format a report of this writer names.
    #[must_use]
    pub const fn file_format(&self) -> ambre_bus::interop::FileFormat {
        match self {
            Self::Ambre => ambre_bus::interop::FileFormat::Ambre,
            Self::Markdown(_) => ambre_bus::interop::FileFormat::Markdown,
            Self::Word(_) => ambre_bus::interop::FileFormat::Docx,
            Self::OpenDocument(_) => ambre_bus::interop::FileFormat::Odt,
            Self::Html(_) => ambre_bus::interop::FileFormat::Html,
            Self::Pdf(_) => ambre_bus::interop::FileFormat::Pdf,
        }
    }

    /// The media type of the bytes this format writes (`PROSE-IO-020`).
    #[must_use]
    pub fn media_type(&self) -> ambre_core::MediaType {
        ambre_core::MediaType::from(match self {
            Self::Ambre => "application/octet-stream",
            Self::Markdown(_) => "text/markdown; charset=utf-8",
            Self::Word(_) => {
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
            }
            Self::OpenDocument(_) => "application/vnd.oasis.opendocument.text",
            Self::Html(_) => "text/html; charset=utf-8",
            Self::Pdf(_) => "application/pdf",
        })
    }
}

impl ambre_bus::Mutation for ProseCommand {
    fn is_mutating(&self) -> bool {
        ProseCommand::is_mutating(self)
    }

    /// The marks query and the word count are lossy. The page asks the first
    /// again on a later frame, and the second on a later change. Every other
    /// command carries intent, or a request the page records as asked before
    /// it leaves, as the page window does. The match is exhaustive, so a new
    /// command does not build until it is classed.
    fn traffic(&self) -> ambre_bus::Traffic {
        match self {
            Self::ReadMarks { .. } | Self::CountWords => ambre_bus::Traffic::Lossy,
            Self::Noop
            | Self::Sync { .. }
            | Self::InsertText { .. }
            | Self::DeleteText { .. }
            | Self::DeleteRange { .. }
            | Self::SplitBlock { .. }
            | Self::ApplyMark { .. }
            | Self::RemoveMark { .. }
            | Self::ClearInlineMarks { .. }
            | Self::InsertBlock { .. }
            | Self::DeleteBlock { .. }
            | Self::MoveBlock { .. }
            | Self::SetBlockStyle { .. }
            | Self::SetHeadingLevel { .. }
            | Self::SetCodeLang { .. }
            | Self::SetListStyle { .. }
            | Self::IndentList { .. }
            | Self::UnindentList { .. }
            | Self::SetParagraphStyle { .. }
            | Self::InsertTable { .. }
            | Self::InsertTableRow { .. }
            | Self::DeleteTableRow { .. }
            | Self::InsertTableCol { .. }
            | Self::DeleteTableCol { .. }
            | Self::ResizeTableCol { .. }
            | Self::MergeTableCells { .. }
            | Self::UnmergeTableCell { .. }
            | Self::SetCellStyle { .. }
            | Self::StepTableCell { .. }
            | Self::InsertToc { .. }
            | Self::UpdateTocConfig { .. }
            | Self::InsertImage { .. }
            | Self::InsertImageFile { .. }
            | Self::ResizeImage { .. }
            | Self::SetImageAlign { .. }
            | Self::SetImageAlt { .. }
            | Self::SetImageCaption { .. }
            | Self::RetryImageLoad { .. }
            | Self::ShowPages { .. }
            | Self::ShowBlock { .. }
            | Self::FlowWidth { .. }
            | Self::CopyRange { .. }
            | Self::Paste { .. }
            | Self::FormatSelection { .. }
            | Self::SetHeaderEnabled { .. }
            | Self::SetFooterEnabled { .. }
            | Self::SetDifferentFirstPage { .. }
            | Self::InsertHeaderField { .. }
            | Self::InsertFooterField { .. }
            | Self::SetBandAlign { .. }
            | Self::StampModified { .. }
            | Self::SetDocumentLocale { .. }
            | Self::SetPageFormat { .. }
            | Self::ClearSelectionMarks { .. }
            | Self::MarkSelection { .. }
            | Self::SetSelectionParagraph { .. }
            | Self::SetSelectionKind { .. }
            | Self::IndentSelection { .. }
            | Self::SetDefaultFont { .. }
            | Self::SeedNewDocument
            | Self::FindStart { .. }
            | Self::FindNext
            | Self::FindPrev
            | Self::FindClose
            | Self::ReplaceOne { .. }
            | Self::ReplaceAll { .. }
            | Self::SuggestSpelling { .. }
            | Self::CorrectSpelling { .. }
            | Self::IgnoreSpelling { .. }
            | Self::InsertFootnote { .. }
            | Self::EditFootnote { .. }
            | Self::DeleteFootnote { .. }
            | Self::AddComment { .. }
            | Self::ReplyToComment { .. }
            | Self::ResolveComment { .. }
            | Self::ReopenComment { .. }
            | Self::DeleteComment { .. }
            | Self::DeleteReply { .. }
            | Self::EditCommentReply { .. }
            | Self::EnableTrackChanges { .. }
            | Self::AcceptSuggestion { .. }
            | Self::RejectSuggestion { .. }
            | Self::AcceptAllSuggestions
            | Self::RejectAllSuggestions
            | Self::InsertCrossRef { .. }
            | Self::FollowCrossRef { .. }
            | Self::UpdateCursor { .. }
            | Self::Undo
            | Self::Redo
            | Self::Interop(_) => ambre_bus::Traffic::Lossless,
        }
    }
}

impl ProseCommand {
    /// Whether this command can change the document's shared CRDT state.
    ///
    /// Used by the Logic dispatcher to gate a read-only caller
    /// (`ambre-spec-architecture.md section 2`). Presence is *not* mutating: a
    /// viewer still shows a cursor.
    #[must_use]
    pub fn is_mutating(&self) -> bool {
        !matches!(
            self,
            Self::Noop
                | Self::Sync { .. }
                | Self::UpdateCursor { .. }
                | Self::CountWords
                | Self::ShowPages { .. }
                | Self::ShowBlock { .. }
                | Self::FlowWidth { .. }
                | Self::ReadMarks { .. }
                | Self::FindStart { .. }
                | Self::FindNext
                | Self::FindPrev
                | Self::FindClose
                | Self::SuggestSpelling { .. }
                | Self::IgnoreSpelling { .. }
                | Self::FollowCrossRef { .. }
                | Self::RetryImageLoad { .. }
        ) && match self {
            Self::Interop(command) => command.is_mutating(),
            _ => true,
        }
    }

    /// The name of [`ProseCommand::ReplyToComment`], for a reader that must
    /// recognise that refusal without a command to ask.
    pub const REPLY_TO_COMMENT_NAME: StaticKey<CommandNames> =
        StaticKey::new("replying to the comment");

    /// The name of [`ProseCommand::InsertImageFile`], for the answer of an
    /// upload that comes back after the command ended.
    pub const INSERT_IMAGE_NAME: StaticKey<CommandNames> = StaticKey::new("inserting a picture");

    /// What a refusal calls this command when it tells the author
    /// (`PROSE-105`). The match is exhaustive, so a command added to the enum
    /// does not compile until it has a name a reader understands. Only this
    /// method and [`Self::REPLY_TO_COMMENT_NAME`] build a command name, so a
    /// refusal names only a command that exists.
    #[must_use]
    pub fn name(&self) -> StaticKey<CommandNames> {
        StaticKey::new(match self {
            Self::Noop => "nothing",
            Self::Sync { .. } => "catching up",
            Self::InsertText { .. } => "typing",
            Self::CopyRange { .. } => "copying",
            Self::Paste { .. } => "pasting",
            Self::DeleteText { .. } => "deleting text",
            Self::DeleteRange { .. } => "deleting the selection",
            Self::SplitBlock { .. } => "splitting the block",
            Self::ApplyMark { .. } => "applying the style",
            Self::RemoveMark { .. } => "removing the style",
            Self::ClearInlineMarks { .. } => "clearing the styles",
            Self::InsertBlock { .. } => "inserting a block",
            Self::DeleteBlock { .. } => "deleting the block",
            Self::MoveBlock { .. } => "moving the block",
            Self::SetBlockStyle { .. } => "setting the block style",
            Self::SetHeadingLevel { .. } => "setting the heading level",
            Self::SetListStyle { .. } => "setting the list style",
            Self::IndentList { .. } => "indenting a list item",
            Self::UnindentList { .. } => "outdenting a list item",
            Self::SetCodeLang { .. } => "setting the code language",
            Self::SetParagraphStyle { .. } => "setting the paragraph style",
            Self::InsertTable { .. } => "inserting a table",
            Self::InsertTableRow { .. } => "inserting a row",
            Self::DeleteTableRow { .. } => "deleting the row",
            Self::InsertTableCol { .. } => "inserting a column",
            Self::DeleteTableCol { .. } => "deleting the column",
            Self::ResizeTableCol { .. } => "resizing the column",
            Self::MergeTableCells { .. } => "merging the cells",
            Self::UnmergeTableCell { .. } => "unmerging the cells",
            Self::SetCellStyle { .. } => "styling the cell",
            Self::StepTableCell { .. } => "moving to another cell",
            Self::InsertToc { .. } => "inserting a table of contents",
            Self::UpdateTocConfig { .. } => "changing the table of contents",
            Self::InsertImage { .. } | Self::InsertImageFile { .. } => {
                return Self::INSERT_IMAGE_NAME;
            }
            Self::ResizeImage { .. } => "resizing the picture",
            Self::SetImageAlign { .. } => "aligning the picture",
            Self::SetImageAlt { .. } => "setting the picture's alternative text",
            Self::SetImageCaption { .. } => "setting the picture's caption",
            Self::RetryImageLoad { .. } => "asking for the picture again",
            Self::CountWords => "counting the words",
            Self::ShowPages { .. } => "showing the pages",
            Self::ShowBlock { .. } => "showing the block",
            Self::FlowWidth { .. } => "reflowing the view",
            Self::ReadMarks { .. } => "reading the styles",
            Self::FormatSelection { .. } => "formatting the selection",
            Self::SetHeaderEnabled { .. } => "showing or hiding the header",
            Self::SetFooterEnabled { .. } => "showing or hiding the footer",
            Self::SetDifferentFirstPage { .. } => "changing the first page's bands",
            Self::InsertHeaderField { .. } => "inserting a header field",
            Self::InsertFooterField { .. } => "inserting a footer field",
            Self::SetBandAlign { .. } => "aligning the band",
            Self::StampModified { .. } => "stamping the document",
            Self::SetDocumentLocale { .. } => "setting the document language",
            Self::SetPageFormat { .. } => "setting the page format",
            Self::ClearSelectionMarks { .. } => "clearing the formatting",
            Self::MarkSelection { .. } => "formatting the selection",
            Self::SetSelectionParagraph { .. } => "setting the paragraph",
            Self::SetSelectionKind { .. } => "setting the paragraph style",
            Self::IndentSelection { .. } => "indenting the paragraphs",
            Self::SetDefaultFont { .. } => "setting the default font",
            Self::SeedNewDocument => "setting the defaults of a new document",
            Self::FindStart { .. } => "searching",
            Self::FindNext => "going to the next match",
            Self::FindPrev => "going to the previous match",
            Self::FindClose => "closing the search",
            Self::ReplaceOne { .. } => "replacing the match",
            Self::ReplaceAll { .. } => "replacing every match",
            Self::SuggestSpelling { .. } => "asking for spelling suggestions",
            Self::CorrectSpelling { .. } => "correcting the spelling",
            Self::IgnoreSpelling { .. } => "ignoring the word",
            Self::InsertFootnote { .. } => "inserting a footnote",
            Self::EditFootnote { .. } => "editing the footnote",
            Self::DeleteFootnote { .. } => "deleting the footnote",
            Self::AddComment { .. } => "adding a comment",
            Self::ReplyToComment { .. } => return Self::REPLY_TO_COMMENT_NAME,
            Self::ResolveComment { .. } => "resolving the comment",
            Self::ReopenComment { .. } => "reopening the comment",
            Self::DeleteComment { .. } => "deleting the comment",
            Self::DeleteReply { .. } => "deleting the reply",
            Self::EditCommentReply { .. } => "editing the reply",
            Self::EnableTrackChanges { .. } => "switching suggestion mode",
            Self::AcceptSuggestion { .. } => "accepting the suggestion",
            Self::RejectSuggestion { .. } => "rejecting the suggestion",
            Self::AcceptAllSuggestions => "accepting every suggestion",
            Self::RejectAllSuggestions => "rejecting every suggestion",
            Self::InsertCrossRef { .. } => "inserting a cross reference",
            Self::FollowCrossRef { .. } => "following the cross reference",
            Self::UpdateCursor { .. } => "moving the cursor",
            Self::Undo => "undoing",
            Self::Redo => "redoing",
            Self::Interop(command) => match command.direction() {
                ambre_bus::interop::Direction::Export => "saving to a file",
                ambre_bus::interop::Direction::Import => "importing a file",
            },
        })
    }
}

// =============================================================================
// Events -- the content plane, Logic thread -> UI thread
// =============================================================================

/// One thing the view is told. A second enum would put a document fact in two
/// places and leave the dispatch with a hole (`PROSE-UI-001`).
#[derive(Clone, PartialEq)]
pub enum ProseEvent {
    /// A layout the Logic thread computed and shaped, whole. The view draws it
    /// and never lays text out itself (`PROSE-UI-006`).
    LayoutShaped { layout: SharedLayout },
    /// The confirmed change, local or imported. The bytes are the ones applied,
    /// never a re-export (`PROSE-023`, `PROSE-048`). A delta, or the snapshot
    /// an import adopted whole.
    DocUpdated { payload: ambre_core::LoroPayload },
    /// What that change did to the text, in code points, for a view that
    /// holds no document (`PROSE-UI-001`). The draft and the caret follow it
    /// (`PROSE-UI-005`, `PROSE-UI-028`, `PROSE-UI-143`).
    TextChanged {
        /// [`ChangeOrigin::Local`] when the change is what a text command of
        /// the view did, as the view already drew it. Any other change, remote
        /// or not, is [`ChangeOrigin::Remote`].
        origin: ChangeOrigin,
        /// The count of changes the view did not draw, this one included when
        /// `origin` is [`ChangeOrigin::Remote`]. The view hands it back in
        /// [`ProseCommand::Sync`].
        seq: ambre_core::Seq<TextChangeSeq>,
        /// How many insertions and deletions of text the Logic thread has
        /// taken from the view so far.
        acked: ambre_core::Seq<TextAck>,
        /// One run after another, each in the text the previous one left.
        edits: Vec<TextEdit>,
        /// The blocks the change deleted.
        removed: Vec<BlockId>,
    },
    /// The paragraph that parted, and the one that carries its tail. The view
    /// needs the new block's identity to leave the caret at its start
    /// (`PROSE-UI-141`): it cannot mint the id and cannot read the document.
    BlockSplit { source: BlockId, new_block: BlockId },
    /// Every command sent before the [`ProseCommand::Sync`] it answers has
    /// landed, and `acked` counts the text commands among them.
    Synced { acked: ambre_core::Seq<TextAck> },
    /// The whole live peer set, replaced rather than merged (`PRESENCE-009`).
    RemoteCursors { cursors: Vec<RemoteCursor> },
    /// What the view shows for one address changed: decoded, failed, or
    /// back to waiting (`PROSE-059`, `PROSE-060`). The blocks that show it are
    /// named, so the view repaints them alone. The samples sit on the shared
    /// heap, and the view never decodes.
    PictureState {
        content_hash: ambre_core::Validated<ambre_core::ContentHash>,
        shown: PictureShown,
        blocks: Vec<BlockId>,
    },
    /// A full-state read the schema gate refused (`SCHEMA-008`).
    DocumentRefused { refusal: ambre_core::SchemaRefusal },
    /// The shared answer of an import or an export (`INTEROP-001`). A
    /// finished export carries the bytes, their name and their media type, so
    /// one download path serves every format (`PROSE-IO-020`). The view hands
    /// them to the browser (`PROSE-IO-056`). Each finished conversion carries
    /// its report (`PROSE-IO-053`), and one that produced nothing its error
    /// (`PROSE-IO-047`).
    Interop(ambre_bus::interop::InteropAnswer<ProseConstruct>),
    /// The entries of one table-of-contents block, rebuilt from a layout
    /// (`PROSE-FEAT-003`).
    TocUpdated {
        block_id: BlockId,
        toc: TableOfContents,
    },
    /// The five figures, after a recount or a new layout.
    WordCountUpdated { count: WordCount },
    /// The marks of the selection a [`ProseCommand::ReadMarks`] named, with
    /// that selection as it was sent (`PROSE-UI-057`).
    SelectionMarks {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        marks: ActiveMarks,
    },
    /// The clipboard payload of the selection a [`ProseCommand::CopyRange`]
    /// named: its plain-text mirror (`PROSE-UI-108`), its HTML for another
    /// editor, and this application's own bytes.
    Clipboard {
        text: String,
        html: String,
        payload: ambre_core::Payload<ambre_core::ClipboardBytes>,
    },
    /// A cell a merge covers still holds text: masked, not destroyed. A hint,
    /// and it blocks nothing (`PROSE-FEAT-255`).
    MergeConflictDetected { cell_id: BlockId },
    /// Where the caret lands after a step between cells: the first text block
    /// of `cell`, at its start (`PROSE-FEAT-250`, `PROSE-FEAT-251`).
    CellEntered { cell: BlockId, block: BlockId },
    /// Where the caret lands after an undo or a redo: the edit taken back or
    /// put back (`PROSE-UI-045`). After a paste, it lands after the text
    /// pasted. The view collapses any selection to it
    /// (`PROSE-UI-073`) and writes nothing back (`PROSE-UI-074`).
    CaretPlaced {
        block: BlockId,
        offset: Pos<DocChar>,
    },
    /// Every footnote, in the order of its calls, orphans last
    /// (`PROSE-FEAT-013`, `PROSE-FEAT-098`).
    FootnotesUpdated { notes: Vec<FootnoteEntry> },
    /// Every comment thread, in document order of its anchor, orphans last.
    CommentsUpdated { threads: Vec<CommentThread> },
    /// Every pending suggestion, in document order of its first span, and
    /// whether this session is suggesting.
    SuggestionsUpdated {
        mode: EditMode,
        suggestions: Vec<Suggestion>,
    },
    /// Every run of a link mark, in document order.
    LinksUpdated { links: Vec<LinkSpan> },
    /// Every cross reference, resolved against the last layout.
    CrossRefsUpdated { refs: Vec<ResolvedCrossRef> },
    /// Bring a block into view, from its first page (`PROSE-UI-085`).
    RevealBlock { block: BlockId, page: Pos<Page> },
    /// The four band blocks and their settings, after a band command
    /// (`PROSE-FEAT-160`).
    BandsUpdated { bands: BandSet },
    /// Every match of the open search, in document order, and the index of
    /// the current one. An empty list clears the highlight (`PROSE-FEAT-289`).
    /// It goes to the peer that searched and to no other (`PROSE-FEAT-148`).
    FindResults {
        matches: Vec<FindMatch>,
        current: Option<Pos<ambre_bus::app::find::Match>>,
    },
    /// The misspelled words of one block, as the last check found them, in
    /// code points of its text. An empty list clears the block's underline
    /// (`PROSE-FEAT-333`). It goes to this reader alone (`PROSE-FEAT-106`).
    Misspelled {
        block_id: BlockId,
        ranges: Vec<Span<DocChar>>,
    },
    /// The corrections of the misspelled word at `range`, best first, at most
    /// five (`PROSE-FEAT-105`). An empty list offers none.
    SpellingSuggestions {
        block_id: BlockId,
        range: Span<DocChar>,
        suggestions: Vec<ambre_core::Validated<ambre_convert::spelling::SpellWord>>,
    },
    /// The current match moved; the list did not (`PROSE-FEAT-152`).
    FindUpdated {
        current: Option<Pos<ambre_bus::app::find::Match>>,
    },
    /// What the local history holds after a command that wrote. The chrome
    /// disables its undo and redo affordances from this alone (`UNDO-006`),
    /// and a command that wrote nothing sends none (`UNDO-009`).
    UndoState {
        undo: ambre_core::Availability,
        redo: ambre_core::Availability,
    },
    /// A command the engine could not honour. The value names what was
    /// refused and why (`PROSE-105`).
    Error(ProseError),
}

// The clipboard text is the author's and prints its length alone; every other
// field prints its own `Debug`, which holds no text of the document.
impl fmt::Debug for ProseEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        macro_rules! fields {
            ($name:literal $(, $field:ident)*) => {
                f.debug_struct($name)$(.field(stringify!($field), $field))*.finish()
            };
        }
        match self {
            Self::LayoutShaped { layout } => fields!("LayoutShaped", layout),
            Self::DocUpdated { payload } => fields!("DocUpdated", payload),
            Self::TextChanged {
                origin,
                seq,
                acked,
                edits,
                removed,
            } => fields!("TextChanged", origin, seq, acked, edits, removed),
            Self::BlockSplit { source, new_block } => fields!("BlockSplit", source, new_block),
            Self::Synced { acked } => fields!("Synced", acked),
            Self::RemoteCursors { cursors } => fields!("RemoteCursors", cursors),
            Self::PictureState {
                content_hash,
                shown,
                blocks,
            } => fields!("PictureState", content_hash, shown, blocks),
            Self::DocumentRefused { refusal } => fields!("DocumentRefused", refusal),
            Self::Interop(event) => f.debug_tuple("Interop").field(event).finish(),
            Self::TocUpdated { block_id, toc } => fields!("TocUpdated", block_id, toc),
            Self::WordCountUpdated { count } => fields!("WordCountUpdated", count),
            Self::SelectionMarks {
                anchor,
                focus,
                marks,
            } => fields!("SelectionMarks", anchor, focus, marks),
            Self::Clipboard {
                text,
                html,
                payload,
            } => f
                .debug_struct("Clipboard")
                .field("text", &ambre_core::RedactedChars::of(text))
                .field("html", &ambre_core::RedactedChars::of(html))
                .field("payload", payload)
                .finish(),
            Self::MergeConflictDetected { cell_id } => fields!("MergeConflictDetected", cell_id),
            Self::CellEntered { cell, block } => fields!("CellEntered", cell, block),
            Self::CaretPlaced { block, offset } => fields!("CaretPlaced", block, offset),
            Self::FootnotesUpdated { notes } => fields!("FootnotesUpdated", notes),
            Self::CommentsUpdated { threads } => fields!("CommentsUpdated", threads),
            Self::SuggestionsUpdated { mode, suggestions } => {
                fields!("SuggestionsUpdated", mode, suggestions)
            }
            Self::LinksUpdated { links } => fields!("LinksUpdated", links),
            Self::CrossRefsUpdated { refs } => fields!("CrossRefsUpdated", refs),
            Self::RevealBlock { block, page } => fields!("RevealBlock", block, page),
            Self::BandsUpdated { bands } => fields!("BandsUpdated", bands),
            Self::FindResults { matches, current } => fields!("FindResults", matches, current),
            Self::FindUpdated { current } => fields!("FindUpdated", current),
            Self::Misspelled { block_id, ranges } => fields!("Misspelled", block_id, ranges),
            Self::SpellingSuggestions {
                block_id,
                range,
                suggestions,
            } => fields!("SpellingSuggestions", block_id, range, suggestions),
            Self::UndoState { undo, redo } => fields!("UndoState", undo, redo),
            Self::Error(error) => f.debug_tuple("Error").field(error).finish(),
        }
    }
}

// =============================================================================
// Errors
// =============================================================================

/// What the engine turned down, as a refusal names it (`PROSE-105`).
///
/// A command names itself through [`ProseCommand::name`]. The other variants
/// name what the engine refused when no command of the author was the cause.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefusedAction {
    /// A refusal built deep in a handler, before the entry point names the
    /// command it came from. It reaches a screen only if a handler refuses
    /// where no command drives the engine, and no such path exists today.
    Unnamed,
    /// A command, under the name [`ProseCommand::name`] gives it.
    Command(StaticKey<CommandNames>),
    /// Growing a block back into a document that a command left empty.
    KeepingBlock,
    /// A collaborator's update. It enters the engine the way a command does
    /// and fails on the same terms.
    RemoteUpdate,
    /// Writing the document out to a file.
    Exporting,
}

impl RefusedAction {
    /// The words a refusal prints for what it refused.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Unnamed => "that",
            Self::Command(name) => name.as_str(),
            Self::KeepingBlock => "keeping a block",
            Self::RemoteUpdate => "a collaborator's update",
            Self::Exporting => "exporting",
        }
    }
}

impl fmt::Display for RefusedAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// One refusal, as the author is told about it.
///
/// A number and a message named neither the command nor a reason, so a view
/// could only print it. Both halves here are readable by code. The view picks
/// where to put the message from `refused`, and the message itself from
/// `reason` (`PROSE-105`, `PROSE-106`).
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[error("{refused} refused: {reason}")]
pub struct ProseError {
    /// What the engine turned down.
    pub refused: RefusedAction,
    /// Why.
    pub reason: ProseRefusal,
}

impl ProseError {
    #[must_use]
    pub fn new(refused: RefusedAction, reason: ProseRefusal) -> Self {
        Self { refused, reason }
    }
}

/// A table value the format cannot hold, as a table command asked for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TableValue {
    /// A table of no row or no column (`PROSE-FEAT-228`).
    Size { rows: Len<Row>, cols: Len<Col> },
    /// A column width.
    Width(PrintLength<Pt>),
    /// A cell border's width.
    Border(PrintLength<Pt>),
    /// A cell's padding.
    Padding(PrintLength<Pt>),
}

impl fmt::Display for TableValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size { rows, cols } => write!(f, "{} by {}", rows.get(), cols.get()),
            Self::Width(width) => write!(f, "a width of {} pt", width.get()),
            Self::Border(width) => write!(f, "a border of {} pt", width.get()),
            Self::Padding(padding) => write!(f, "a padding of {} pt", padding.get()),
        }
    }
}

/// Why the engine refused.
///
/// One variant per reason the engine can state, never one per call site. Two
/// handlers refusing a range out of bounds carry the same variant. They differ
/// by the command they name.
///
/// `Debug` prints a refused mark value by its length: the author typed it.
/// `Display` keeps it, because the author reads the refusal.
#[derive(Clone, PartialEq, thiserror::Error)]
pub enum ProseRefusal {
    /// A block id that resolves to no live block.
    #[error("block {0} is not in the document")]
    NoSuchBlock(BlockId),
    /// An offset or a range outside the body text it addresses
    /// (`PROSE-045`).
    #[error("the range leaves the body of the block the command names")]
    BadRange,
    /// A move or an insert the nesting table refuses (`PROSE-040`,
    /// `PROSE-095`).
    #[error("the document refuses that block under that parent")]
    NestingRefused,
    /// A mark key the registry of `ambre-spec-prose-schema.md section 3` does
    /// not declare (`PROSE-008`).
    #[error("the mark registry declares no key {0}")]
    UnknownMark(MarkKey),
    /// A style command aimed at an anchor key, which only its own command
    /// writes (`PROSE-FEAT-298`, `PROSE-FEAT-299`).
    #[error("{0} is not a style, and only its own command writes it")]
    AnchorKey(MarkKey),
    /// A mark value the key's own grammar refuses (`PROSE-008`).
    #[error("{value} is not a value the {key} style takes")]
    BadMarkValue { key: MarkKey, value: String },
    /// A collaborator's change this peer could not apply.
    #[error("a collaborator's change could not be applied; the document may be behind")]
    RemoteImportFailed,
    /// A row or a column index outside the grid the table has now
    /// (`PROSE-FEAT-233`).
    #[error("that row or column is not in the table")]
    OutsideTheGrid,
    /// A merge whose covered cells do not form a solid rectangle
    /// (`PROSE-FEAT-047`).
    #[error("the cells to merge do not form a rectangle")]
    MergeNotRectangular,
    /// A merge over a cell that still holds text (`PROSE-FEAT-046`).
    #[error("a cell to merge still holds text")]
    MergeOverText,
    /// A table dimension or a width the format cannot hold.
    #[error("{0} is not a value a table takes")]
    BadTableValue(TableValue),
    /// A justified header or footer: a band is aligned left, centred or
    /// right, and nothing else (`PROSE-FEAT-171`).
    #[error("a header or a footer cannot be justified")]
    BandJustified,
    /// A field aimed at the first page's own block while the setting is off
    /// (`PROSE-FEAT-067`).
    #[error("the first page has no band of its own while the setting is off")]
    FirstPageBandOff,
    /// A search or a replacement with no search open, or a query this build
    /// cannot run.
    #[error("{0}")]
    FindRefused(FindRefusal),
    /// A footnote asked for in a header or a footer (`PROSE-FEAT-071`).
    #[error("a header or a footer cannot hold a footnote")]
    FootnoteInBand,
    /// A footnote asked for in a note's own text (`PROSE-FEAT-306`).
    #[error("a footnote cannot hold a footnote")]
    FootnoteInNote,
    /// The command names a footnote the document does not hold.
    #[error("footnote {0} is not in the document")]
    NoSuchFootnote(Id<Footnote>),
    /// A comment asked for in a header or a footer, drawn on every page.
    #[error("a header or a footer cannot hold a comment")]
    CommentInBand,
    /// A comment asked for in a note's text, which the comment panel does not
    /// place (`PROSE-FEAT-307`).
    #[error("a footnote cannot hold a comment")]
    CommentInNote,
    /// The command names a comment thread the document does not hold.
    #[error("comment {0} is not in the document")]
    NoSuchComment(Id<Comment>),
    /// The command names a reply the thread does not hold.
    #[error("reply {0} is not in the thread")]
    NoSuchReply(Id<Reply>),
    /// A reply edited or deleted by someone other than its author
    /// (`PROSE-FEAT-080`, `PROSE-FEAT-198`).
    #[error("only its author can change a reply")]
    NotYourReply,
    /// A comment written before the session named its user.
    #[error("the session has no user to sign the comment")]
    NoIdentity,
    /// A command suggestion mode does not intercept: only typing and deleting
    /// become suggestions, so structure and formatting wait for the mode to
    /// be off.
    #[error("suggestion mode records typing and deleting only")]
    NotWhileSuggesting,
    /// The position holds no cross reference to follow.
    #[error("no cross reference sits there")]
    NoCrossRef,
    /// A paragraph length or line height that is not a finite number. The
    /// store never receives one.
    #[error("a paragraph length must be a finite number")]
    NonFiniteLength,
    /// A page length that is not a finite positive number, or margins that
    /// leave no content box (`PROSE-144`).
    #[error("the page format leaves no room for text")]
    PageWithoutContent,
    /// A picture command aimed at a block that holds no picture.
    #[error("block {0} holds no picture")]
    NotAPicture(BlockId),
    /// A picture resized to a width or a height of zero (`PROSE-FEAT-058`).
    #[error("a picture cannot be resized to a width or a height of zero")]
    PictureWithoutArea,
    /// A file that is not a picture this build reads, or one whose size
    /// passes the source bound (`PROSE-FEAT-314`).
    #[error("the file is not a picture this application reads, or it is too large")]
    PictureUnreadable,
    /// A picture the media flow did not store (`PROSE-FEAT-318`).
    #[error("the picture could not be stored")]
    PictureNotStored,
    /// A write the CRDT engine itself refused.
    #[error("the document engine could not write the change")]
    WriteFailed,
}

impl fmt::Debug for ProseRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        macro_rules! tuple {
            ($name:literal, $value:expr) => {
                f.debug_tuple($name).field($value).finish()
            };
        }
        match self {
            Self::NoSuchBlock(block) => tuple!("NoSuchBlock", block),
            Self::BadRange => f.write_str("BadRange"),
            Self::NestingRefused => f.write_str("NestingRefused"),
            Self::UnknownMark(key) => tuple!("UnknownMark", key),
            Self::AnchorKey(key) => tuple!("AnchorKey", key),
            Self::BadMarkValue { key, value } => f
                .debug_struct("BadMarkValue")
                .field("key", key)
                .field("value", &ambre_core::RedactedChars::of(value))
                .finish(),
            Self::RemoteImportFailed => f.write_str("RemoteImportFailed"),
            Self::OutsideTheGrid => f.write_str("OutsideTheGrid"),
            Self::MergeNotRectangular => f.write_str("MergeNotRectangular"),
            Self::MergeOverText => f.write_str("MergeOverText"),
            Self::BadTableValue(value) => tuple!("BadTableValue", value),
            Self::BandJustified => f.write_str("BandJustified"),
            Self::FirstPageBandOff => f.write_str("FirstPageBandOff"),
            Self::FindRefused(refusal) => tuple!("FindRefused", refusal),
            Self::FootnoteInBand => f.write_str("FootnoteInBand"),
            Self::FootnoteInNote => f.write_str("FootnoteInNote"),
            Self::NoSuchFootnote(footnote) => tuple!("NoSuchFootnote", footnote),
            Self::CommentInBand => f.write_str("CommentInBand"),
            Self::CommentInNote => f.write_str("CommentInNote"),
            Self::NoSuchComment(comment) => tuple!("NoSuchComment", comment),
            Self::NoSuchReply(reply) => tuple!("NoSuchReply", reply),
            Self::NotYourReply => f.write_str("NotYourReply"),
            Self::NoIdentity => f.write_str("NoIdentity"),
            Self::NotWhileSuggesting => f.write_str("NotWhileSuggesting"),
            Self::NoCrossRef => f.write_str("NoCrossRef"),
            Self::NonFiniteLength => f.write_str("NonFiniteLength"),
            Self::PageWithoutContent => f.write_str("PageWithoutContent"),
            Self::NotAPicture(block) => tuple!("NotAPicture", block),
            Self::PictureWithoutArea => f.write_str("PictureWithoutArea"),
            Self::PictureUnreadable => f.write_str("PictureUnreadable"),
            Self::PictureNotStored => f.write_str("PictureNotStored"),
            Self::WriteFailed => f.write_str("WriteFailed"),
        }
    }
}

/// One run of text inserted or deleted in one block's body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextEdit {
    pub block_id: BlockId,
    /// Where the run starts, in the text as it stood before this edit.
    pub at: Pos<DocChar>,
    /// The code points inserted, positive, or deleted, negative.
    pub delta: Delta<DocChar>,
}

/// A value handed from the Logic thread to the UI thread over the shared heap,
/// opaque to this crate.
///
/// The layout type belongs to the engine crate, which depends on this one, so
/// the envelope cannot name it. Both threads share one heap (`ARCH-001`), so the
/// value moves as a pointer and is never copied or serialized. This envelope
/// never crosses to the Sync worker.
#[derive(Clone)]
pub struct SharedLayout(Arc<dyn Any + Send + Sync>);

impl SharedLayout {
    pub fn new<T: Any + Send + Sync>(value: T) -> Self {
        Self(Arc::new(value))
    }

    /// A value the sender keeps a handle on, so the last handle dropped is
    /// its own and the receiver never frees the value.
    pub fn from_arc<T: Any + Send + Sync>(value: Arc<T>) -> Self {
        Self(value)
    }

    /// The value as a handle of its own, when it is of the type asked for.
    #[must_use]
    pub fn shared<T: Any + Send + Sync>(&self) -> Option<Arc<T>> {
        Arc::clone(&self.0).downcast().ok()
    }

    /// The value, when it is of the type asked for.
    #[must_use]
    pub fn get<T: Any>(&self) -> Option<&T> {
        self.0.downcast_ref()
    }
}

/// Two handles are equal when they point at the same value: a layout is a
/// whole value, never compared field by field.
impl PartialEq for SharedLayout {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl fmt::Debug for SharedLayout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SharedLayout(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambre_core::{Authored, Instant};

    /// A refused heading level, ordinal style or line-height multiple echoes
    /// the value, with the message and the `Debug` name it always had.
    #[test]
    fn a_refused_code_or_ratio_echoes_its_value() {
        let level = HeadingLevel::try_from(7).expect_err("past six");
        assert_eq!(level.get(), 7);
        assert_eq!(level.to_string(), "a heading level is one to six, not 7");
        assert_eq!(format!("{level:?}"), "InvalidHeadingLevel(7)");
        let style = OrderedStyle::try_from(5).expect_err("past four");
        assert_eq!(style.get(), 5);
        assert_eq!(
            style.to_string(),
            "an ordinal style is a code of zero to four, not 5"
        );
        assert_eq!(format!("{style:?}"), "InvalidOrderedStyle(5)");
        let ratio = LineSpacingMultiple::try_from(0.0).expect_err("not above zero");
        assert_eq!(ratio.get(), 0.0);
        assert_eq!(
            ratio.to_string(),
            "a line-height multiple is finite and above zero, not 0"
        );
        assert_eq!(format!("{ratio:?}"), "InvalidLineSpacingMultiple(0.0)");
    }

    /// A code language is a word the user typed after a fence: `Debug` prints
    /// its length alone, and the empty text names no language.
    #[test]
    fn a_code_language_prints_its_length_alone_and_is_never_empty() {
        let lang = Validated::<CodeLang>::parse("privatelang").expect("a tag");
        assert_eq!(format!("{lang:?}"), "11 chars");
        assert_eq!(stored_code_lang(Some(&lang)), "privatelang");
        assert_eq!(stored_code_lang(None), "");
        assert_eq!(Validated::<CodeLang>::parse(""), Err(EmptyCodeLang));
    }

    /// A style name and a mark value print their length alone in `Debug`,
    /// and none of the text a user may have typed.
    #[test]
    fn a_style_name_and_a_mark_value_print_their_length_alone() {
        let style = StyleId(Redacted::new("My notes".to_owned()));
        assert_eq!(format!("{style:?}"), "StyleId(8 chars)");
        let link = mark::MarkRoot::Link.key();
        let value = mark::validate_value(&link, Some("https://a.example")).unwrap();
        assert_eq!(format!("{value:?}"), "MarkValue(17 chars)");
        let refused = ProseRefusal::BadMarkValue {
            key: link,
            value: "Q3 layoffs".to_owned(),
        };
        let printed = format!("{refused:?}");
        assert!(printed.contains("10 chars"), "{printed}");
        assert!(!printed.contains("Q3 layoffs"), "{printed}");
        assert!(refused.to_string().contains("Q3 layoffs"));
    }

    /// A parse failure names its kind and quotes nothing of the foreign file.
    #[test]
    fn a_parse_failure_names_its_kind_alone() {
        let failed = InteropError::ParseFailed(ambre_core::FileRefusal::Malformed);
        assert_eq!(
            format!("{failed:?}"),
            "ParseFailed(a part of the file does not read)"
        );
        let large = InteropError::TooLarge(ambre_core::Count::<ambre_core::Octets>::new(9));
        assert_eq!(
            format!("{large:?}"),
            format!(
                "TooLarge({:?})",
                ambre_core::Count::<ambre_core::Octets>::new(9)
            )
        );
    }

    /// A heading number reads as its counters joined by dots, and there is
    /// none without a counter.
    #[test]
    fn a_heading_number_reads_dotted_and_is_never_empty() {
        let number = HeadingNumber::new(vec![2, 1, 3]).expect("three counters");
        assert_eq!(number.to_string(), "2.1.3");
        assert_eq!(number.parts(), [2, 1, 3]);
        assert_eq!(HeadingNumber::new(vec![]), None);
    }

    /// Each refused action prints the words a refusal printed before it was
    /// typed (`PROSE-105`).
    #[test]
    fn each_refused_action_keeps_its_label() {
        for (action, label) in [
            (RefusedAction::Unnamed, "that"),
            (RefusedAction::Command(ProseCommand::Undo.name()), "undoing"),
            (RefusedAction::KeepingBlock, "keeping a block"),
            (RefusedAction::RemoteUpdate, "a collaborator's update"),
            (RefusedAction::Exporting, "exporting"),
        ] {
            assert_eq!(action.label(), label);
            let error = ProseError::new(action, ProseRefusal::NestingRefused);
            assert_eq!(
                error.to_string(),
                format!("{label} refused: {}", ProseRefusal::NestingRefused)
            );
        }
    }

    #[test]
    fn a_command_name_prints_the_words_it_was_given() {
        for (command, label) in [
            (ProseCommand::Undo, "undoing"),
            (ProseCommand::Redo, "redoing"),
            (ProseCommand::CountWords, "counting the words"),
            (
                ProseCommand::AcceptAllSuggestions,
                "accepting every suggestion",
            ),
        ] {
            let name = command.name();
            assert_eq!(name.as_str(), label);
            assert_eq!(name.to_string(), label);
            assert_eq!(format!("{name:?}"), format!("CommandName({label:?})"));
            assert_eq!(RefusedAction::Command(name).to_string(), label);
        }
        assert_ne!(ProseCommand::Undo.name(), ProseCommand::Redo.name());
    }

    #[test]
    fn every_block_discriminant_round_trips() {
        for code in 0u8..=10 {
            let block_type = BlockType::from_code(code).expect("a declared discriminant");
            assert_eq!(block_type.code(), code);
        }
        assert_eq!(BlockType::from_code(11), None);
    }

    #[test]
    fn the_nesting_table_refuses_a_table_inside_a_cell() {
        assert!(BlockType::TableCell.accepts(BlockType::Paragraph));
        assert!(!BlockType::TableCell.accepts(BlockType::Table));
        assert!(BlockType::Table.accepts(BlockType::TableRow));
        assert!(!BlockType::Table.accepts(BlockType::Paragraph));
        assert!(!BlockType::Paragraph.accepts(BlockType::Paragraph));
    }

    #[test]
    fn a_row_and_a_cell_are_refused_at_the_root() {
        assert!(BlockType::Paragraph.accepted_at_root());
        assert!(BlockType::Table.accepted_at_root());
        assert!(!BlockType::TableRow.accepted_at_root());
        assert!(!BlockType::TableCell.accepted_at_root());
    }

    /// Every command, event and listed record that holds a text the author
    /// wrote prints its length in `Debug`, and none of the text.
    #[test]
    fn an_authored_text_prints_its_length_alone() {
        let secret = "Q3 layoffs".to_owned();
        let block_id = BlockId::new(ambre_core::PeerId::new(1), ambre_core::OpCounter::new(0));
        let pos = Pos::<DocChar>::ZERO;
        let now = Instant::<Authored>::default();
        let comment_id = Id::<Comment>::mint();
        let reply_id = Id::<Reply>::mint();
        let footnote_id = Id::<Footnote>::mint();
        let printed = [
            format!(
                "{:?}",
                ProseCommand::InsertText {
                    block_id,
                    pos,
                    text: secret.clone(),
                }
            ),
            format!(
                "{:?}",
                ProseCommand::Paste {
                    at: (block_id, pos),
                    over: None,
                    text: secret.clone(),
                    html: Some(secret.clone()),
                    payload: None,
                }
            ),
            format!(
                "{:?}",
                ProseCommand::ReplaceOne {
                    replacement: secret.clone(),
                }
            ),
            format!(
                "{:?}",
                ProseCommand::ReplaceAll {
                    replacement: secret.clone(),
                }
            ),
            format!(
                "{:?}",
                ProseCommand::InsertFootnote {
                    block_id,
                    pos,
                    note_text: secret.clone(),
                }
            ),
            format!(
                "{:?}",
                ProseCommand::EditFootnote {
                    footnote_id,
                    new_text: secret.clone(),
                }
            ),
            format!(
                "{:?}",
                ProseCommand::AddComment {
                    block_id,
                    range: Span::<DocChar>::new(pos, pos),
                    text: secret.clone(),
                    now,
                }
            ),
            format!(
                "{:?}",
                ProseCommand::ReplyToComment {
                    comment_id,
                    text: secret.clone(),
                    now,
                }
            ),
            format!(
                "{:?}",
                ProseCommand::EditCommentReply {
                    comment_id,
                    reply_id,
                    new_text: secret.clone(),
                }
            ),
            format!(
                "{:?}",
                ProseCommand::InsertCrossRef {
                    block_id,
                    pos,
                    target_block_id: block_id,
                    kind: CrossRefKind::CustomText(secret.clone()),
                }
            ),
            format!(
                "{:?}",
                ProseEvent::Clipboard {
                    text: secret.clone(),
                    html: secret.clone(),
                    payload: ambre_core::Payload::default(),
                }
            ),
            format!(
                "{:?}",
                FootnoteEntry {
                    footnote_id,
                    ordinal: None,
                    text: secret.clone(),
                }
            ),
            format!(
                "{:?}",
                CommentReply {
                    reply_id,
                    author: None,
                    user_id: Id::<User>::mint(),
                    created_at: now,
                    text: secret.clone(),
                }
            ),
            format!(
                "{:?}",
                TocEntry {
                    block_id,
                    level: HeadingLevel::new(1).expect("a level"),
                    text: secret.clone(),
                    heading_number: None,
                    page: None,
                }
            ),
            format!(
                "{:?}",
                ResolvedCrossRef {
                    block_id,
                    offset: pos,
                    target: block_id,
                    shown: Some(secret.clone()),
                }
            ),
        ];
        for line in printed {
            assert!(line.contains("10 chars"), "{line}");
            assert!(!line.contains("Q3 layoffs"), "{line}");
        }
    }

    #[test]
    fn presence_is_not_a_mutation() {
        let pos = CursorPosition {
            block_id: BlockId::new(ambre_core::PeerId::new(1), ambre_core::OpCounter::new(0)),
            offset: Pos::<DocChar>::ZERO,
            anchor: None,
        };
        assert!(!ProseCommand::UpdateCursor { pos }.is_mutating());
        assert!(!ProseCommand::Noop.is_mutating());
        assert!(
            ProseCommand::SplitBlock {
                block_id: BlockId::new(ambre_core::PeerId::new(1), ambre_core::OpCounter::new(0)),
                pos: Pos::<DocChar>::ZERO
            }
            .is_mutating()
        );
    }
}
