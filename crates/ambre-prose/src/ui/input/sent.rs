//! What the view remembers of a command it sent. It is the text it drew
//! ahead, or a structural change that holds the input after it
//! (`PROSE-UI-183`, `PROSE-UI-502`).

use ambre_core::index::Delta;

use crate::message::{DocChar, ProseCommand, TextEdit};

/// A command sent, as the view keeps track of it.
pub(super) enum Sent {
    /// An insertion or a deletion inside one block, in the text the view
    /// shows, with the text an insertion carries.
    Text(TextEdit, Option<String>),
    /// A command that adds or removes a block, or puts the caret elsewhere.
    Barrier,
}

impl Sent {
    pub(super) fn of(command: &ProseCommand) -> Option<Self> {
        Some(match command {
            ProseCommand::InsertText {
                block_id,
                pos,
                text,
            } => Self::Text(
                TextEdit {
                    block_id: *block_id,
                    at: *pos,
                    delta: Delta::<DocChar>::from_len(
                        ambre_core::char_len(text).as_axis::<DocChar>(),
                    ),
                },
                Some(text.clone()),
            ),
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
            ProseCommand::SplitBlock { .. }
            | ProseCommand::DeleteRange { .. }
            | ProseCommand::InsertBlock { .. }
            | ProseCommand::InsertTable { .. }
            | ProseCommand::PickTable { .. }
            | ProseCommand::InsertToc { .. }
            | ProseCommand::InsertTableLines { .. }
            | ProseCommand::DeleteTableLines { .. }
            | ProseCommand::MergeTableCells { .. }
            | ProseCommand::UnmergeTableCell { .. }
            | ProseCommand::DeleteTable { .. }
            | ProseCommand::ClearTableCells { .. }
            | ProseCommand::DeleteBlock { .. }
            | ProseCommand::InsertTableRow { .. }
            | ProseCommand::DeleteTableRow { .. }
            | ProseCommand::InsertTableCol { .. }
            | ProseCommand::DeleteTableCol { .. }
            | ProseCommand::StepTableCell { .. }
            | ProseCommand::InsertImage { .. }
            | ProseCommand::Undo
            | ProseCommand::Redo
            | ProseCommand::Paste { .. } => Self::Barrier,
            _ => return None,
        })
    }
}
