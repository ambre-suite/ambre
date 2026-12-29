//! The annotations as the view lists them: the footnotes, the comment
//! threads, the suggestions, the links and the cross references.

use super::axes::DocChar;
use super::block::BlockId;
use super::{FootnoteCall, SuggestionKind};
use ambre_core::id::{self, Comment, Footnote, Id, Reply, User};
use ambre_core::index::Pos;
use ambre_core::{Authored, Instant, Ordinal, Rank};
use serde::{Deserialize, Serialize};
use std::fmt;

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

ambre_core::define_flag! {
    /// Whether the user of this page wrote a reply, so may edit it and
    /// delete it (`PROSE-FEAT-080`, `PROSE-FEAT-198`).
    pub enum ReplyOwner {
        /// Another member wrote it.
        Another,
        /// The user of this page wrote it.
        Me,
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
    /// Whether the reader of this page wrote it.
    pub owner: ReplyOwner,
    pub created_at: Instant<Authored>,
    /// When its author last corrected it. `None` for a reply nobody
    /// corrected (`PROSE-FEAT-514`).
    pub edited_at: Option<Instant<Authored>>,
    pub text: String,
}

// The reply's body is the author's: a log carries its length alone.
impl fmt::Debug for CommentReply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CommentReply")
            .field("reply_id", &self.reply_id)
            .field("author", &self.author)
            .field("user_id", &self.user_id)
            .field("owner", &self.owner)
            .field("created_at", &self.created_at)
            .field("edited_at", &self.edited_at)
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
    /// Who resolved the thread, when the document can name them.
    pub resolver: Option<Resolver>,
    pub replies: Vec<CommentReply>,
}

/// Who resolved a thread (`PROSE-FEAT-506`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolver {
    /// The user of this page.
    Me,
    /// Another member, by the name their messages carry.
    Another(ambre_core::Validated<ambre_core::DisplayName>),
}

/// One marked span of a suggestion, in its block's own offsets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SuggestionSpan {
    pub kind: SuggestionKind,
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
    pub author: Option<ambre_core::Validated<ambre_core::DisplayName>>,
    pub user_id: Id<User>,
    pub spans: Vec<SuggestionSpan>,
}

/// What a suggestion does to the text, read off its spans.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuggestionChange {
    Insertion,
    Deletion,
    /// It takes a text out and puts another in its place
    /// (`PROSE-FEAT-492`).
    Replacement,
}

impl Suggestion {
    /// The change a reviewer accepts or rejects.
    #[must_use]
    pub fn change(&self) -> SuggestionChange {
        let holds = |kind| self.spans.iter().any(|span| span.kind == kind);
        match (
            holds(SuggestionKind::Insertion),
            holds(SuggestionKind::Deletion),
        ) {
            (true, true) => SuggestionChange::Replacement,
            (_, false) => SuggestionChange::Insertion,
            (false, true) => SuggestionChange::Deletion,
        }
    }
}

/// What a cross reference shows (`features/ambre-spec-prose-cross-references.md`).
///
/// The reference record stores it, and the variant's position is its stored
/// code: a new kind is appended, never inserted.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CrossRefKind {
    /// The page the target starts on.
    PageNumber,
    /// The number the target is drawn with: the derived one of a heading, or
    /// the one of a note.
    Number,
    /// A label the author wrote, whatever characters it holds.
    CustomText(String),
    /// The words of the target: the text of a heading, or the caption of a
    /// picture (`PROSE-FEAT-512`).
    Words,
}

/// What a cross reference names. Each target keeps its identity while its
/// text, its number and its page move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossRefTarget {
    /// A block of the document: a heading, a picture or any other.
    Block(BlockId),
    /// A note, by the identity its call names (`PROSE-FEAT-513`).
    Note(Id<Footnote>),
}

// The label is the author's: a log carries its length alone.
impl fmt::Debug for CrossRefKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PageNumber => f.write_str("PageNumber"),
            Self::Number => f.write_str("Number"),
            Self::Words => f.write_str("Words"),
            Self::CustomText(text) => f
                .debug_tuple("CustomText")
                .field(&ambre_core::RedactedChars::of(text))
                .finish(),
        }
    }
}

/// The lists the picker of a cross reference offers, in its order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RefGroup {
    #[default]
    Headings,
    /// The pictures of the document.
    Figures,
    Notes,
}

/// One thing a reference can name, as the picker lists it (`PROSE-UI-583`).
#[derive(Clone, PartialEq, Eq)]
pub struct RefTarget {
    pub target: CrossRefTarget,
    pub group: RefGroup,
    /// The text of the heading or of the note, or the caption of the picture,
    /// on one line. Empty for a picture with no caption.
    pub words: String,
    /// The number of a note.
    pub number: Option<Ordinal<FootnoteCall>>,
    /// The page it starts on, once a layout placed it.
    pub page: Option<Rank<super::Page>>,
}

// The words are the author's: a log carries their length alone.
impl fmt::Debug for RefTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RefTarget")
            .field("target", &self.target)
            .field("group", &self.group)
            .field("words", &ambre_core::RedactedChars::of(&self.words))
            .field("number", &self.number)
            .field("page", &self.page)
            .finish()
    }
}

/// One cross reference as drawn from the last layout. Nothing here is stored
/// (`PROSE-FEAT-129`).
#[derive(Clone, PartialEq, Eq)]
pub struct ResolvedCrossRef {
    /// Where the reference sits: its block and its code-point offset.
    pub block_id: BlockId,
    pub offset: Pos<DocChar>,
    pub target: CrossRefTarget,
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
