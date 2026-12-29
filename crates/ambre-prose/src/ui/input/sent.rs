//! What the view remembers of a command it sent. It is the text it drew
//! ahead, or a structural change that holds the input after it
//! (`PROSE-UI-183`, `PROSE-UI-502`).

use ambre_core::index::Delta;
use ambre_core::index::Pos;

use crate::message::{BlockId, HeldMarks};
use crate::message::{
    DocChar, FindCommand, ProseCommand, SpellingCommand, StyleCommand, TextEdit, Typeset,
};
use crate::ui::state::ProseUiState;

/// A command sent, as the view keeps track of it.
pub(in crate::ui) enum Sent {
    /// An insertion or a deletion inside one block, in the text the view
    /// shows, with the text an insertion carries.
    Text(TextEdit, Option<(String, HeldMarks)>),
    /// Typed characters replaced by their typographic form.
    Form(Typeset),
    /// A command that adds or removes a block, or puts the caret elsewhere.
    Barrier,
    /// A command that turns a block into another kind and moves nothing. The
    /// input flows on, and Tab asks for the kind (`PROSE-UI-503`).
    Kind,
    /// A command whose answer the next input reads: the input waits for it.
    Question,
}

impl Sent {
    /// The insertion of `text`, with the marks it writes.
    fn typed((block_id, at): (BlockId, Pos<DocChar>), text: &str, held: HeldMarks) -> Self {
        let n = ambre_core::char_len(text).as_axis::<DocChar>();
        let edit = TextEdit {
            block_id,
            at,
            delta: Delta::<DocChar>::from_len(n),
        };
        Self::Text(edit, Some((text.to_owned(), held)))
    }

    /// How the view keeps track of `command`, `None` when it holds nothing.
    ///
    /// No wildcard: a new command does not build until its author says
    /// whether it holds the inputs after it (`PROSE-UI-502`).
    pub(in crate::ui) fn of(command: &ProseCommand) -> Option<Self> {
        Some(match command {
            ProseCommand::InsertText {
                block_id,
                pos,
                text,
            } => Self::typed((*block_id, *pos), text, HeldMarks::default()),
            ProseCommand::InsertHeld {
                block_id,
                pos,
                text,
                held,
            } => Self::typed((*block_id, *pos), text, *held),
            ProseCommand::DeleteText { block_id, range } => {
                let (start, end) = (range.start.min(range.end), range.start.max(range.end));
                Self::Text(
                    TextEdit {
                        block_id: *block_id,
                        at: start,
                        delta: Delta::<DocChar>::from_len(end.len_from(start)).reversed(),
                    },
                    None,
                )
            }
            ProseCommand::Typeset(typeset) => Self::Form(typeset.clone()),
            // It takes characters out before the caret, and the catch-up
            // moves no position of a paste through that (`PROSE-UI-504`).
            ProseCommand::StartTypedList { .. } => Self::Barrier,
            // They add, hide or remove a block, or put the caret elsewhere.
            ProseCommand::SplitBlock { .. }
            | ProseCommand::JoinBlock { .. }
            | ProseCommand::DeleteRange { .. }
            | ProseCommand::InsertBlock { .. }
            | ProseCommand::InsertBreak { .. }
            | ProseCommand::DeleteBlock { .. }
            | ProseCommand::DeleteBlocks { .. }
            | ProseCommand::InsertTable { .. }
            | ProseCommand::PickTable { .. }
            | ProseCommand::DeleteTable { .. }
            | ProseCommand::InsertTableLines { .. }
            | ProseCommand::DeleteTableLines { .. }
            | ProseCommand::MergeTableCells { .. }
            | ProseCommand::UnmergeTableCell { .. }
            | ProseCommand::ClearTableCells { .. }
            | ProseCommand::StepTableCell { .. }
            | ProseCommand::InsertToc { .. }
            | ProseCommand::Paste { .. }
            | ProseCommand::InsertFootnote { .. }
            | ProseCommand::InsertCrossRef { .. }
            | ProseCommand::DeleteFootnote { .. }
            | ProseCommand::SetHeaderEnabled { .. }
            | ProseCommand::SetFooterEnabled { .. }
            | ProseCommand::InsertHeaderField { .. }
            | ProseCommand::InsertFooterField { .. }
            | ProseCommand::InsertPageNumber { .. }
            | ProseCommand::Undo
            | ProseCommand::Redo => Self::Barrier,
            // They may turn a block into a paragraph, a heading or an item.
            ProseCommand::SetHeadingLevel { .. }
            | ProseCommand::SetSelectionKind { .. }
            | ProseCommand::ToggleSelectionHeading { .. }
            | ProseCommand::SetSelectionList { .. }
            | ProseCommand::SetSelectionStyle { .. }
            | ProseCommand::CopyFormat { .. }
            | ProseCommand::UnindentList { .. }
            | ProseCommand::IndentSelection { .. } => Self::Kind,
            // The key that asks acts on the answer.
            ProseCommand::ReadBlockKind { .. } => Self::Question,
            // The next press on a box reads the state this one leaves
            // (`PROSE-UI-570`).
            ProseCommand::SetListStyle { .. } => Self::Question,
            // They write marks, styles or attributes over blocks that stay.
            ProseCommand::ToggleSelectionMark { .. }
            | ProseCommand::ClearSelectionMarks { .. }
            | ProseCommand::MarkSelection { .. }
            | ProseCommand::Style(StyleCommand::ClearSourceProperty { .. })
            | ProseCommand::SetCodeLang { .. }
            | ProseCommand::SetParagraphStyle { .. }
            | ProseCommand::SetTabStop { .. }
            | ProseCommand::SetSelectionParagraph { .. }
            | ProseCommand::SetSelectionDropCap { .. }
            | ProseCommand::SetBandAlign { .. }
            | ProseCommand::UpdateTocConfig { .. }
            | ProseCommand::ResizeImage { .. }
            | ProseCommand::SetImageAlign { .. }
            | ProseCommand::SetImageWrap { .. }
            | ProseCommand::SetImageDistance { .. }
            | ProseCommand::SetSection { .. }
            | ProseCommand::SetImageAlt { .. }
            | ProseCommand::SetImageCaption { .. }
            // They move a block, which keeps its id, its text and the caret.
            | ProseCommand::MoveBlock { .. }
            | ProseCommand::MoveSelection { .. }
            | ProseCommand::IndentList { .. }
            // They size or draw a table, and keep each cell.
            | ProseCommand::ResizeTableCol { .. }
            | ProseCommand::DrawTableBorders(_)
            | ProseCommand::FormatTableCells { .. }
            | ProseCommand::SizeTableCols { .. }
            | ProseCommand::ResizeTableRows { .. }
            | ProseCommand::SetTableWidth { .. }
            | ProseCommand::SetTablePlace { .. }
            | ProseCommand::RepeatHeaderRows { .. }
            // They write the style sheet or a setting of the document.
            | ProseCommand::Style(StyleCommand::CreateStyleFromSelection { .. } | StyleCommand::EditStyle { .. } | StyleCommand::UpdateStyleToMatch { .. } | StyleCommand::RenameStyle { .. } | StyleCommand::DeleteStyle { .. } | StyleCommand::RestoreStyle { .. })
            | ProseCommand::SetDefaultFont { .. }
            | ProseCommand::SeedNewDocument
            | ProseCommand::SetDifferentFirstPage { .. }
            | ProseCommand::SetPageFormat { .. }
            | ProseCommand::SetEveryPage { .. }
            | ProseCommand::SetDocumentLocale { .. }
            | ProseCommand::SeedDocumentLocale { .. }
            | ProseCommand::StampModified { .. }
            | ProseCommand::EnableTrackChanges { .. }
            // They change text inside a block. The catch-up moves the typing
            // sent meanwhile through that change (`PROSE-UI-182`).
            | ProseCommand::Find(FindCommand::ReplaceOne { .. } | FindCommand::ReplaceAll { .. })
            | ProseCommand::Spelling(SpellingCommand::CorrectSpelling { .. })
            | ProseCommand::SetSelectionCase { .. }
            | ProseCommand::Suggestion(_)
            // They write a thread beside the text.
            | ProseCommand::AddComment { .. }
            | ProseCommand::ReplyToComment { .. }
            | ProseCommand::ResolveComment { .. }
            | ProseCommand::ReopenComment { .. }
            | ProseCommand::DeleteComment { .. }
            | ProseCommand::DeleteReply { .. }
            | ProseCommand::EditCommentReply { .. }
            // Their block lands once bytes are stored or read, long after
            // the gesture, so an answer to wait for says nothing of it.
            | ProseCommand::InsertImageFile { .. }
            | ProseCommand::InsertPictures { .. }
            | ProseCommand::RetryImageLoad { .. }
            | ProseCommand::Interop(_)
            // They read, search or tell the view's state, and write nothing.
            | ProseCommand::Sync { .. }
            | ProseCommand::ShowPages { .. }
            | ProseCommand::ShowBlock { .. }
            | ProseCommand::FlowWidth { .. }
            | ProseCommand::SetDocumentName { .. }
            | ProseCommand::CountWords
            | ProseCommand::CountSelection { .. }
            | ProseCommand::ReadMarks { .. }
            | ProseCommand::Style(StyleCommand::ListStyles | StyleCommand::ReadStyle { .. } | StyleCommand::StopReadingStyle)
            | ProseCommand::CopyRange { .. }
            | ProseCommand::CopyPicture(..)
            | ProseCommand::Find(FindCommand::FindStart { .. } | FindCommand::FindNext | FindCommand::FindPrev | FindCommand::FindClose)
            | ProseCommand::Spelling(SpellingCommand::SuggestSpelling { .. } | SpellingCommand::IgnoreSpelling { .. } | SpellingCommand::AddToDictionary { .. })
            | ProseCommand::ListRefTargets
            | ProseCommand::FollowCrossRef { .. }
            | ProseCommand::UpdateCursor { .. } => return None,
        })
    }
}

impl ProseUiState {
    /// The number the Logic thread acknowledges the last text command by: the
    /// last taken, then one for each command in flight.
    pub(super) fn last_sent(&self) -> ambre_core::Seq<crate::message::TextAck> {
        self.inflight.iter().fold(self.popped, |seq, _| seq.next())
    }

    /// Draw a text edit in the draft, before the Logic thread answers it.
    /// `typed` is what an insertion carries: its text and its marks.
    pub(super) fn draw_ahead(&mut self, edit: TextEdit, typed: Option<(&str, HeldMarks)>) {
        let seq = self.last_sent().next();
        match typed {
            Some((text, held)) => {
                self.draft
                    .push_held(seq, (text, held), &edit.block_id, edit.at);
            }
            None => {
                let len = edit.delta.magnitude();
                self.draft
                    .push_delete(seq, &edit.block_id, edit.at, edit.at + len);
            }
        }
        self.inflight.push_back(edit);
        self.end_start();
        self.carry_told(&[edit.into()]);
    }
}
