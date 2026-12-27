//! The refusals and errors a command answers with, and the action each one
//! names.

use super::MarkKey;
use super::block::BlockId;
use super::find::FindRefusal;
use ambre_bus::app::grid::{Col, Row};
use ambre_core::id::{Comment, Footnote, Id, Reply};
use ambre_core::index::Len;
use ambre_core::{CommandNames, PrintLength, Pt, StaticKey};
use std::fmt;

// =============================================================================
// Errors
// =============================================================================

/// What the engine turned down, as a refusal names it (`PROSE-105`).
///
/// A command names itself through [`ProseCommand::name`]. The other variants
/// name what the engine refused when no command of the author was the cause.
///
/// [`ProseCommand::name`]: super::ProseCommand::name
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefusedAction {
    /// A refusal built deep in a handler, before the entry point names the
    /// command it came from. It reaches a screen only if a handler refuses
    /// where no command drives the engine, and no such path exists today.
    Unnamed,
    /// A command, under the name [`ProseCommand::name`](super::ProseCommand::name) gives it.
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

/// The pictures a paste left out (`PROSE-UI-528`).
#[derive(Debug)]
pub enum LeftOut {}

impl ambre_core::NarrowCount for LeftOut {
    const NAME: StaticKey<ambre_core::DebugNames> = StaticKey::new("LeftOutCount");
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
    /// A cell's padding.
    Padding(PrintLength<Pt>),
    /// A column narrower than the narrowest a column may be
    /// (`PROSE-FEAT-406`).
    NarrowColumn {
        asked: PrintLength<Pt>,
        narrowest: PrintLength<Pt>,
    },
    /// A table width past the text column, and the widest it may be
    /// (`PROSE-FEAT-422`).
    TableWidth {
        asked: PrintLength<Pt>,
        widest: PrintLength<Pt>,
    },
}

impl fmt::Display for TableValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Size { rows, cols } => write!(f, "{} by {}", rows.get(), cols.get()),
            Self::Width(width) => write!(f, "a width of {} pt", width.get()),
            Self::Padding(padding) => write!(f, "a padding of {} pt", padding.get()),
            Self::NarrowColumn { asked, narrowest } => write!(
                f,
                "a column of {} pt, narrower than the {} pt a column needs",
                asked.get(),
                narrowest.get()
            ),
            Self::TableWidth { asked, widest } => write!(
                f,
                "a table width of {} pt, past the text column of {} pt",
                asked.get(),
                widest.get()
            ),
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
    /// A tab stop outside the column, or one past the 64 a paragraph holds
    /// (`PROSE-FEAT-356`).
    #[error("a tab stop sits inside the column, and a paragraph holds 64 at most")]
    TabStopRefused,
    /// A drop cap of lines outside 2 to 5, or with a distance outside 0 to
    /// 72 points (`PROSE-FEAT-381`).
    #[error("a drop cap spans 2 to 5 lines, 0 to 72 points from its text")]
    DropCapRefused,
    /// A page length that is not a finite positive number, or margins that
    /// leave no content box (`PROSE-144`).
    #[error("the page format leaves no room for text")]
    PageWithoutContent,
    /// A picture command aimed at a block that holds no picture.
    #[error("block {0} holds no picture")]
    NotAPicture(BlockId),
    /// A distance outside 0 to 72 points between a picture and its text
    /// (`PROSE-187`).
    #[error("a picture stands 0 to 72 points from its text")]
    PictureDistance,
    /// A block that is no section break of the body (`PROSE-181`).
    #[error("block {0} opens no part of the document")]
    NotASectionBreak(BlockId),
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
    /// A picture of another document whose copy holds no file yet
    /// (`PROSE-UI-513`).
    #[error("the copied picture is not loaded: copy it again in its document")]
    PictureOfAnotherDocument,
    /// A picture of a page that the clipboard holds the address of alone
    /// (`PROSE-UI-541`).
    #[error("the clipboard holds the address of the picture and not its file")]
    PictureAtAnAddress,
    /// A picture of another document whose file is past what a copy carries
    /// (`PROSE-UI-526`).
    #[error("the copied picture is too large to paste here: insert it from its file")]
    CopiedPictureTooLarge,
    /// A paste that landed without some of its pictures (`PROSE-UI-528`).
    #[error("the paste left out {} of its pictures", .0.get())]
    PicturesLeftOut(ambre_core::Count<LeftOut>),
    /// A picture stored after a peer removed the text it was pasted in.
    #[error("the paragraph it was pasted in is gone")]
    PasteTargetGone,
    /// A write the CRDT engine itself refused.
    #[error("the document engine could not write the change")]
    WriteFailed,
    /// A style command the document cannot take
    /// (`features/ambre-spec-prose-style-management.md`).
    #[error("{0}")]
    Style(super::StyleRefusal),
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
            Self::BadMarkValue { key, value } => f
                .debug_struct("BadMarkValue")
                .field("key", key)
                .field("value", &ambre_core::RedactedChars::of(value))
                .finish(),
            Self::RemoteImportFailed => f.write_str("RemoteImportFailed"),
            Self::OutsideTheGrid => f.write_str("OutsideTheGrid"),
            Self::MergeNotRectangular => f.write_str("MergeNotRectangular"),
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
            Self::TabStopRefused => f.write_str("TabStopRefused"),
            Self::DropCapRefused => f.write_str("DropCapRefused"),
            Self::PageWithoutContent => f.write_str("PageWithoutContent"),
            Self::NotAPicture(block) => tuple!("NotAPicture", block),
            Self::PictureDistance => f.write_str("PictureDistance"),
            Self::NotASectionBreak(block) => tuple!("NotASectionBreak", block),
            Self::PictureWithoutArea => f.write_str("PictureWithoutArea"),
            Self::PictureUnreadable => f.write_str("PictureUnreadable"),
            Self::PictureNotStored => f.write_str("PictureNotStored"),
            Self::PictureOfAnotherDocument => f.write_str("PictureOfAnotherDocument"),
            Self::PictureAtAnAddress => f.write_str("PictureAtAnAddress"),
            Self::CopiedPictureTooLarge => f.write_str("CopiedPictureTooLarge"),
            Self::PicturesLeftOut(count) => tuple!("PicturesLeftOut", count),
            Self::PasteTargetGone => f.write_str("PasteTargetGone"),
            Self::WriteFailed => f.write_str("WriteFailed"),
            Self::Style(refusal) => tuple!("Style", refusal),
        }
    }
}
