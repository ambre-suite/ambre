//! The events of the content plane, from the Logic thread to the UI thread.
//! It also holds the values they carry: a text edit, a shared layout and the
//! origin of a change.

use super::annotation::{CommentThread, FootnoteEntry, LinkSpan, ResolvedCrossRef, Suggestion};
use super::axes::{DocChar, Page, TextAck, TextChangeSeq};
use super::band::{BandSet, EditMode};
use super::block::BlockId;
use super::count::{SelectionCount, WordCount};
use super::find::FindMatch;
use super::interop::ProseConstruct;
use super::picture::PictureShown;
use super::presence::RemoteCursor;
use super::refusal::ProseError;
use super::toc::TableOfContents;
use super::toolbar::ActiveMarks;
use ambre_core::index::{Delta, Len, Pos, Span};
use std::any::Any;
use std::fmt;
use std::sync::Arc;

/// Whose change of the text an event answers: the view's own, which it drew
/// when it sent the command, or a change it never drew.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChangeOrigin {
    #[default]
    Remote,
    Local,
    /// The view deleted this text while suggesting. The document keeps it, and
    /// marks what was not marked yet (`PROSE-UI-708`).
    Marked,
}

/// What a block is, and the table cell it sits in. Tab reads both.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockSeat {
    /// `None` when the document holds the block no more.
    pub kind: Option<super::BlockType>,
    /// `None` for a block outside a table.
    pub cell: Option<BlockId>,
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
        /// the view did, as the view already drew it. It is
        /// [`ChangeOrigin::Marked`] when the text the view deleted stays. Any
        /// other change, remote or not, is [`ChangeOrigin::Remote`].
        origin: ChangeOrigin,
        /// The count of changes the view did not draw, this one included unless
        /// `origin` is [`ChangeOrigin::Local`]. The view hands it back in
        /// [`ProseCommand::Sync`](super::ProseCommand::Sync).
        seq: ambre_core::Seq<TextChangeSeq>,
        /// How many insertions and deletions of text the Logic thread has
        /// taken from the view so far.
        acked: ambre_core::Seq<TextAck>,
        /// One step after another, each in the text the previous one left.
        edits: Vec<TextStep>,
        /// The blocks the change deleted.
        removed: Vec<BlockId>,
    },
    /// The paragraph that parted, and the one that carries its tail. The view
    /// needs the new block's identity to leave the caret at its start
    /// (`PROSE-UI-141`): it cannot mint the id and cannot read the document.
    BlockSplit { source: BlockId, new_block: BlockId },
    /// Every command sent before the [`ProseCommand::Sync`] it answers has
    /// landed, and `acked` counts the text commands among them.
    ///
    /// [`ProseCommand::Sync`]: super::ProseCommand::Sync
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
    /// The title of a file that became the document, for a document the user
    /// gave no name (`PROSE-IO-191`).
    FileTitled {
        title: ambre_core::Validated<ambre_core::Name>,
    },
    /// The entries of one table-of-contents block, rebuilt from a layout
    /// (`PROSE-FEAT-003`).
    TocUpdated {
        block_id: BlockId,
        toc: TableOfContents,
    },
    /// Every heading of the body that holds text, in document order, after a
    /// pause (`PROSE-FEAT-482`, `PROSE-FEAT-484`).
    HeadingsUpdated { headings: Vec<super::HeadingEntry> },
    /// The five figures, after a recount or a new layout.
    WordCountUpdated { count: WordCount },
    /// The count a [`ProseCommand::CountSelection`] asked for, with that
    /// selection as it was sent (`PROSE-FEAT-517`).
    ///
    /// [`ProseCommand::CountSelection`]: super::ProseCommand::CountSelection
    SelectionCounted {
        selection: super::CountedSelection,
        count: SelectionCount,
    },
    /// The marks of the selection a [`ProseCommand::ReadMarks`] named, with
    /// that selection as it was sent (`PROSE-UI-057`).
    ///
    /// [`ProseCommand::ReadMarks`]: super::ProseCommand::ReadMarks
    SelectionMarks {
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        /// Boxed: the style list makes it the largest event a view queue
        /// holds, and every other event would pay its size.
        marks: Box<ActiveMarks>,
    },
    /// What a block is and the cell it sits in. It answers [`ProseCommand::ReadBlockKind`] (`PROSE-UI-503`).
    ///
    /// [`ProseCommand::ReadBlockKind`]: super::ProseCommand::ReadBlockKind
    BlockKind { block_id: BlockId, seat: BlockSeat },
    /// The live styles of the document and how each row draws its name. It
    /// answers [`StyleCommand::ListStyles`] (`PROSE-STYLE-084`).
    ///
    /// [`StyleCommand::ListStyles`]: super::StyleCommand::ListStyles
    StylesListed {
        styles: Vec<super::StyleChoice>,
        looks: Vec<super::StyleLook>,
    },
    /// The values a style resolves to, as the controls of the panel read a
    /// selection. It answers [`StyleCommand::ReadStyle`] and each local edit
    /// of that style.
    ///
    /// [`StyleCommand::ReadStyle`]: super::StyleCommand::ReadStyle
    /// Boxed, as for [`Self::SelectionMarks`].
    StyleValues(Box<super::StyleShown>),
    /// The style the open edit view shows is no longer in the document: a
    /// peer deleted it, or an undo or a redo did. The view closes
    /// (`PROSE-STYLE-083`).
    StyleLost(super::StyleId),
    /// A local deletion of a style, with what it changed. The notice of the
    /// deletion reads it (`PROSE-STYLE-066`). Boxed, as for
    /// [`Self::SelectionMarks`].
    StyleDeleted(Box<super::StyleGone>),
    /// The clipboard payload of the selection a [`ProseCommand::CopyRange`]
    /// named: its plain-text mirror (`PROSE-UI-108`), its HTML for another
    /// editor, and this application's own bytes.
    ///
    /// [`ProseCommand::CopyRange`]: super::ProseCommand::CopyRange
    Clipboard {
        /// The ticket of the copy it answers (`UI-THREAD-087`).
        ticket: ambre_bus::CopyTicket,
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
    /// What a reference can name: the headings, the pictures, then the notes,
    /// each in document order. It answers [`ProseCommand::ListRefTargets`].
    ///
    /// [`ProseCommand::ListRefTargets`]: super::ProseCommand::ListRefTargets
    RefTargets { targets: Vec<super::RefTarget> },
    /// Bring a block into view, from its first page (`PROSE-UI-085`).
    RevealBlock { block: BlockId, page: Pos<Page> },
    /// The four band blocks and their settings, after a band command
    /// (`PROSE-FEAT-160`).
    BandsUpdated { bands: BandSet },
    /// Every match of the open search, in document order, and the index of
    /// the current one. An empty list clears the highlight (`PROSE-FEAT-289`).
    /// It goes to the peer that searched and to no other (`PROSE-FEAT-148`).
    FindResults {
        /// Whether the view scrolls to the current match.
        reveal: super::FindReveal,
        matches: Vec<FindMatch>,
        current: Option<Pos<ambre_bus::app::find::Match>>,
    },
    /// A replace-all wrote, or suggested, `replaced` replacements in one undo
    /// item (`FIND-013`).
    ReplaceDone {
        replaced: ambre_core::index::Len<ambre_bus::app::find::Match>,
        mode: super::EditMode,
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
            Self::FileTitled { title } => fields!("FileTitled", title),
            Self::TocUpdated { block_id, toc } => fields!("TocUpdated", block_id, toc),
            Self::HeadingsUpdated { headings } => fields!("HeadingsUpdated", headings),
            Self::WordCountUpdated { count } => fields!("WordCountUpdated", count),
            Self::SelectionCounted { selection, count } => {
                fields!("SelectionCounted", selection, count)
            }
            Self::SelectionMarks {
                anchor,
                focus,
                marks,
            } => fields!("SelectionMarks", anchor, focus, marks),
            Self::BlockKind { block_id, seat } => fields!("BlockKind", block_id, seat),
            Self::StylesListed { styles, looks } => fields!("StylesListed", styles, looks),
            Self::StyleValues(shown) => f.debug_tuple("StyleValues").field(shown).finish(),
            Self::StyleLost(style) => f.debug_tuple("StyleLost").field(style).finish(),
            Self::StyleDeleted(gone) => f.debug_tuple("StyleDeleted").field(gone).finish(),
            Self::Clipboard {
                ticket,
                text,
                html,
                payload,
            } => f
                .debug_struct("Clipboard")
                .field("ticket", ticket)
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
            Self::RefTargets { targets } => fields!("RefTargets", targets),
            Self::RevealBlock { block, page } => fields!("RevealBlock", block, page),
            Self::BandsUpdated { bands } => fields!("BandsUpdated", bands),
            Self::FindResults {
                reveal,
                matches,
                current,
            } => fields!("FindResults", reveal, matches, current),
            Self::FindUpdated { current } => fields!("FindUpdated", current),
            Self::ReplaceDone { replaced, mode } => fields!("ReplaceDone", replaced, mode),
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

/// One run of text inserted or deleted in one block's body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextEdit {
    pub block_id: BlockId,
    /// Where the run starts, in the text as it stood before this edit.
    pub at: Pos<DocChar>,
    /// The code points inserted, positive, or deleted, negative.
    pub delta: Delta<DocChar>,
}

/// The end of one block's body that now stands in another block: a paragraph
/// a peer parted, or joined to the one before it.
///
/// The document tells it as a deletion and an insertion. What the view and the
/// catch-up hold there follows the text instead (`PROSE-UI-584`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextMove {
    pub from: BlockId,
    /// Where the text started. It ran to the end of `from`.
    pub at: Pos<DocChar>,
    pub len: Len<DocChar>,
    pub to: BlockId,
    /// Where it starts now, in the text of `to` as it stood before.
    pub to_at: Pos<DocChar>,
}

/// One step of what a change did to the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextStep {
    Edit(TextEdit),
    Move(TextMove),
}

impl From<TextEdit> for TextStep {
    fn from(edit: TextEdit) -> Self {
        Self::Edit(edit)
    }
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
