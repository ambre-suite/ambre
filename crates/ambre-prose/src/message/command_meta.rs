//! What each command declares beside its payload: its debug form, which
//! prints no user text, whether it mutates the document, and its name.

use super::command::ProseCommand;
use super::find::FindCommand;
use super::spelling::SpellingCommand;
use super::style::StyleCommand;
use ambre_core::{CommandNames, StaticKey};
use std::fmt;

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
            Self::Sync { seen } => fields!("Sync", seen),
            Self::InsertText {
                block_id,
                pos,
                text,
            } => texts!("InsertText", block_id, pos; text),
            Self::InsertHeld {
                block_id,
                pos,
                text,
                held,
            } => texts!("InsertHeld", block_id, pos; text, held),
            Self::DeleteText { block_id, range } => fields!("DeleteText", block_id, range),
            Self::Typeset(typeset) => typeset.fmt(f),
            Self::Find(command) => command.fmt(f),
            Self::Spelling(command) => command.fmt(f),
            Self::Style(command) => command.fmt(f),
            Self::DeleteRange { anchor, focus } => fields!("DeleteRange", anchor, focus),
            Self::JoinBlock {
                block_id,
                pos,
                side,
            } => fields!("JoinBlock", block_id, pos, side),
            Self::SplitBlock { block_id, pos } => fields!("SplitBlock", block_id, pos),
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
            Self::SetHeadingLevel { block_id, level } => {
                fields!("SetHeadingLevel", block_id, level)
            }
            Self::SetCodeLang { block_id, lang } => fields!("SetCodeLang", block_id, lang),
            Self::SetListStyle { block_id, style } => fields!("SetListStyle", block_id, style),
            Self::StartTypedList { block_id, marker } => {
                fields!("StartTypedList", block_id, marker)
            }
            Self::IndentList { block_id } => fields!("IndentList", block_id),
            Self::UnindentList { block_id } => fields!("UnindentList", block_id),
            Self::SetTabStop { block_id, from, to } => {
                fields!("SetTabStop", block_id, from, to)
            }
            Self::SetParagraphStyle { block_id, style } => {
                fields!("SetParagraphStyle", block_id, style)
            }
            Self::InsertTable {
                parent_id,
                after_id,
                rows,
                cols,
            } => fields!("InsertTable", parent_id, after_id, rows, cols),
            Self::ResizeTableCol {
                table_id,
                col_index,
                width,
            } => fields!("ResizeTableCol", table_id, col_index, width),
            Self::MergeTableCells {
                table_id,
                start,
                end,
                mode,
            } => fields!("MergeTableCells", table_id, start, end, mode),
            Self::UnmergeTableCell { cell_id } => fields!("UnmergeTableCell", cell_id),
            Self::DrawTableBorders(borders) => {
                f.debug_tuple("DrawTableBorders").field(borders).finish()
            }
            Self::FormatTableCells {
                table_id,
                start,
                end,
                format,
            } => fields!("FormatTableCells", table_id, start, end, format),
            Self::InsertTableLines {
                table_id,
                start,
                end,
                side,
            } => fields!("InsertTableLines", table_id, start, end, side),
            Self::DeleteTableLines {
                table_id,
                start,
                end,
                axis,
            } => fields!("DeleteTableLines", table_id, start, end, axis),
            Self::PickTable {
                after_id,
                rows,
                cols,
            } => fields!("PickTable", after_id, rows, cols),
            Self::DeleteTable { table_id } => fields!("DeleteTable", table_id),
            Self::ClearTableCells {
                table_id,
                start,
                end,
            } => fields!("ClearTableCells", table_id, start, end),
            Self::SizeTableCols {
                table_id,
                first,
                last,
                size,
            } => fields!("SizeTableCols", table_id, first, last, size),
            Self::ResizeTableRows {
                table_id,
                first,
                last,
                height,
            } => fields!("ResizeTableRows", table_id, first, last, height),
            Self::SetTableWidth { table_id, width } => fields!("SetTableWidth", table_id, width),
            Self::SetTablePlace { table_id, place } => fields!("SetTablePlace", table_id, place),
            Self::RepeatHeaderRows { table_id, through } => {
                fields!("RepeatHeaderRows", table_id, through)
            }
            Self::StepTableCell { cell_id, direction } => {
                fields!("StepTableCell", cell_id, direction)
            }
            Self::InsertToc {
                parent_id,
                after_id,
                max_level,
                numbered,
            } => fields!("InsertToc", parent_id, after_id, max_level, numbered),
            Self::InsertImageFile {
                parent_id,
                after_id,
                data,
                alt,
            } => fields!("InsertImageFile", parent_id, after_id, data, alt),
            Self::InsertPictures { place, files } => fields!("InsertPictures", place, files),
            Self::ResizeImage {
                block_id,
                size,
                lock_aspect,
            } => fields!("ResizeImage", block_id, size, lock_aspect),
            Self::SetImageAlign { block_id, align } => fields!("SetImageAlign", block_id, align),
            Self::SetImageWrap { block_id, wrap } => fields!("SetImageWrap", block_id, wrap),
            Self::SetImageDistance { block_id, distance } => {
                fields!("SetImageDistance", block_id, distance)
            }
            Self::SetEveryPage { edit } => fields!("SetEveryPage", edit),
            Self::InsertBreak {
                block_id,
                pos,
                kind,
            } => fields!("InsertBreak", block_id, pos, kind),
            Self::SetSection { block_id, edit } => fields!("SetSection", block_id, edit),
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
            Self::CountSelection { selection } => fields!("CountSelection", selection),
            Self::ReadBlockKind { block_id } => fields!("ReadBlockKind", block_id),
            Self::ReadMarks { anchor, focus } => fields!("ReadMarks", anchor, focus),
            Self::CopyPicture(ticket, block) => f
                .debug_tuple("CopyPicture")
                .field(ticket)
                .field(block)
                .finish(),
            Self::CopyRange {
                ticket,
                anchor,
                focus,
            } => fields!("CopyRange", ticket, anchor, focus),
            Self::Paste {
                at,
                over,
                text,
                html,
                payload,
                held,
            } => f
                .debug_struct("Paste")
                .field("at", at)
                .field("over", over)
                .field("text", &ambre_core::RedactedChars::of(text))
                .field("html", &html.as_deref().map(ambre_core::RedactedChars::of))
                .field("payload", payload)
                .field("held", held)
                .finish(),
            Self::ToggleSelectionMark { anchor, focus, key } => {
                fields!("ToggleSelectionMark", anchor, focus, key)
            }
            Self::SetHeaderEnabled { shown } => fields!("SetHeaderEnabled", shown),
            Self::SetFooterEnabled { shown } => fields!("SetFooterEnabled", shown),
            Self::SetDifferentFirstPage { first_page } => {
                fields!("SetDifferentFirstPage", first_page)
            }
            Self::InsertHeaderField {
                part,
                field,
                target,
                pos,
            } => {
                fields!("InsertHeaderField", part, field, target, pos)
            }
            Self::InsertFooterField {
                part,
                field,
                target,
                pos,
            } => {
                fields!("InsertFooterField", part, field, target, pos)
            }
            Self::SetBandAlign { block_id, align } => fields!("SetBandAlign", block_id, align),
            Self::InsertPageNumber { part, target } => fields!("InsertPageNumber", part, target),
            Self::SetDocumentName { name } => fields!("SetDocumentName", name),
            Self::StampModified { now } => fields!("StampModified", now),
            Self::SetDocumentLocale { locale } => fields!("SetDocumentLocale", locale),
            Self::SeedDocumentLocale { locale } => fields!("SeedDocumentLocale", locale),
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
            Self::SetSelectionDropCap {
                anchor,
                focus,
                edit,
            } => fields!("SetSelectionDropCap", anchor, focus, edit),
            Self::SetSelectionCase {
                anchor,
                focus,
                step,
            } => fields!("SetSelectionCase", anchor, focus, step),
            Self::SetSelectionKind {
                anchor,
                focus,
                kind,
            } => fields!("SetSelectionKind", anchor, focus, kind),
            Self::ToggleSelectionHeading {
                anchor,
                focus,
                level,
            } => fields!("ToggleSelectionHeading", anchor, focus, level),
            Self::SetSelectionList {
                anchor,
                focus,
                edit,
            } => fields!("SetSelectionList", anchor, focus, edit),
            Self::SetSelectionStyle {
                anchor,
                focus,
                style,
            } => fields!("SetSelectionStyle", anchor, focus, style),
            Self::CopyFormat {
                anchor,
                focus,
                step,
            } => fields!("CopyFormat", anchor, focus, step),
            Self::IndentSelection {
                anchor,
                focus,
                step,
            } => fields!("IndentSelection", anchor, focus, step),
            Self::MoveSelection {
                anchor,
                focus,
                step,
            } => fields!("MoveSelection", anchor, focus, step),
            Self::DeleteBlocks { anchor, focus } => fields!("DeleteBlocks", anchor, focus),
            Self::SetDefaultFont { font } => fields!("SetDefaultFont", font),
            Self::SeedNewDocument => f.write_str("SeedNewDocument"),
            Self::InsertFootnote {
                block_id,
                pos,
                note_text,
            } => texts!("InsertFootnote", block_id, pos; note_text),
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
                now,
            } => texts!("EditCommentReply", comment_id, reply_id, now; new_text),
            Self::EnableTrackChanges { mode } => fields!("EnableTrackChanges", mode),
            Self::Suggestion(verdict) => f.debug_tuple("Suggestion").field(verdict).finish(),
            Self::InsertCrossRef {
                block_id,
                pos,
                target,
                kind,
            } => fields!("InsertCrossRef", block_id, pos, target, kind),
            Self::ListRefTargets => f.write_str("ListRefTargets"),
            Self::FollowCrossRef { block_id, pos } => fields!("FollowCrossRef", block_id, pos),
            Self::UpdateCursor { pos, told } => fields!("UpdateCursor", pos, told),
            Self::Undo => f.write_str("Undo"),
            Self::Redo => f.write_str("Redo"),
            Self::Interop(command) => f.debug_tuple("Interop").field(command).finish(),
        }
    }
}

impl ambre_bus::Mutation for ProseCommand {
    fn is_mutating(&self) -> bool {
        ProseCommand::is_mutating(self)
    }

    /// The marks query, the style list and the two word counts are lossy. The
    /// page asks the count of the document again on a later change, and the
    /// three others on a later frame. Every other
    /// command carries intent, or a request the page records as asked before
    /// it leaves, as the page window does. The match is exhaustive, so a new
    /// command does not build until it is classed.
    fn traffic(&self) -> ambre_bus::Traffic {
        match self {
            Self::ReadMarks { .. }
            | Self::CountWords
            | Self::CountSelection { .. }
            | Self::UpdateCursor { .. } => ambre_bus::Traffic::Lossy,
            Self::Style(command) => command.traffic(),
            Self::Sync { .. }
            | Self::ReadBlockKind { .. }
            | Self::InsertText { .. }
            | Self::InsertHeld { .. }
            | Self::DeleteText { .. }
            | Self::Typeset(_)
            | Self::DeleteRange { .. }
            | Self::JoinBlock { .. }
            | Self::SplitBlock { .. }
            | Self::InsertBlock { .. }
            | Self::InsertBreak { .. }
            | Self::DeleteBlock { .. }
            | Self::MoveBlock { .. }
            | Self::SetHeadingLevel { .. }
            | Self::SetCodeLang { .. }
            | Self::SetListStyle { .. }
            | Self::StartTypedList { .. }
            | Self::IndentList { .. }
            | Self::UnindentList { .. }
            | Self::SetParagraphStyle { .. }
            | Self::SetTabStop { .. }
            | Self::InsertTable { .. }
            | Self::ResizeTableCol { .. }
            | Self::MergeTableCells { .. }
            | Self::UnmergeTableCell { .. }
            | Self::DrawTableBorders(_)
            | Self::FormatTableCells { .. }
            | Self::InsertTableLines { .. }
            | Self::DeleteTableLines { .. }
            | Self::PickTable { .. }
            | Self::DeleteTable { .. }
            | Self::ClearTableCells { .. }
            | Self::SizeTableCols { .. }
            | Self::ResizeTableRows { .. }
            | Self::SetTableWidth { .. }
            | Self::SetTablePlace { .. }
            | Self::RepeatHeaderRows { .. }
            | Self::StepTableCell { .. }
            | Self::InsertToc { .. }
            | Self::UpdateTocConfig { .. }
            | Self::InsertImageFile { .. }
            | Self::InsertPictures { .. }
            | Self::ResizeImage { .. }
            | Self::SetImageAlign { .. }
            | Self::SetImageWrap { .. }
            | Self::SetImageDistance { .. }
            | Self::SetSection { .. }
            | Self::SetImageAlt { .. }
            | Self::SetImageCaption { .. }
            | Self::RetryImageLoad { .. }
            | Self::ShowPages { .. }
            | Self::ShowBlock { .. }
            | Self::FlowWidth { .. }
            | Self::CopyRange { .. }
            | Self::CopyPicture(..)
            | Self::Paste { .. }
            | Self::ToggleSelectionMark { .. }
            | Self::SetHeaderEnabled { .. }
            | Self::SetFooterEnabled { .. }
            | Self::SetDifferentFirstPage { .. }
            | Self::InsertHeaderField { .. }
            | Self::InsertFooterField { .. }
            | Self::SetBandAlign { .. }
            | Self::InsertPageNumber { .. }
            | Self::SetDocumentName { .. }
            | Self::StampModified { .. }
            | Self::SetDocumentLocale { .. }
            | Self::SeedDocumentLocale { .. }
            | Self::SetPageFormat { .. }
            | Self::SetEveryPage { .. }
            | Self::ClearSelectionMarks { .. }
            | Self::MarkSelection { .. }
            | Self::SetSelectionParagraph { .. }
            | Self::SetSelectionDropCap { .. }
            | Self::SetSelectionCase { .. }
            | Self::SetSelectionKind { .. }
            | Self::ToggleSelectionHeading { .. }
            | Self::SetSelectionList { .. }
            | Self::SetSelectionStyle { .. }
            | Self::CopyFormat { .. }
            | Self::IndentSelection { .. }
            | Self::MoveSelection { .. }
            | Self::DeleteBlocks { .. }
            | Self::SetDefaultFont { .. }
            | Self::SeedNewDocument
            | Self::InsertFootnote { .. }
            | Self::DeleteFootnote { .. }
            | Self::AddComment { .. }
            | Self::ReplyToComment { .. }
            | Self::ResolveComment { .. }
            | Self::ReopenComment { .. }
            | Self::DeleteComment { .. }
            | Self::DeleteReply { .. }
            | Self::EditCommentReply { .. }
            | Self::EnableTrackChanges { .. }
            | Self::Suggestion(_)
            | Self::Find(_)
            | Self::Spelling(_)
            | Self::InsertCrossRef { .. }
            | Self::ListRefTargets
            | Self::FollowCrossRef { .. }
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
            Self::Sync { .. }
                | Self::UpdateCursor { .. }
                | Self::CountWords
                | Self::CountSelection { .. }
                | Self::ShowPages { .. }
                | Self::ShowBlock { .. }
                | Self::FlowWidth { .. }
                | Self::SetDocumentName { .. }
                | Self::ReadMarks { .. }
                | Self::CopyFormat {
                    step: super::FormatStep::Take,
                    ..
                }
                | Self::ReadBlockKind { .. }
                | Self::Find(
                    FindCommand::FindStart { .. }
                        | FindCommand::FindNext
                        | FindCommand::FindPrev
                        | FindCommand::FindClose
                )
                | Self::Spelling(
                    SpellingCommand::SuggestSpelling { .. }
                        | SpellingCommand::IgnoreSpelling { .. }
                        | SpellingCommand::AddToDictionary { .. }
                )
                | Self::Style(
                    StyleCommand::ListStyles
                        | StyleCommand::ReadStyle { .. }
                        | StyleCommand::StopReadingStyle
                )
                | Self::CopyRange { .. }
                | Self::CopyPicture(..)
                | Self::ListRefTargets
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

    /// The name of [`ProseCommand::Paste`], for the same use.
    pub const PASTE_NAME: StaticKey<CommandNames> = StaticKey::new("pasting");

    /// What a refusal calls this command when it tells the author
    /// (`PROSE-105`). The match is exhaustive, so a command added to the enum
    /// does not compile until it has a name a reader understands. A command
    /// name is built here, in the `name` of each family of commands and in the
    /// constants above. So a refusal names only a command that exists.
    #[must_use]
    pub fn name(&self) -> StaticKey<CommandNames> {
        StaticKey::new(match self {
            Self::Sync { .. } => "catching up",
            Self::InsertText { .. } | Self::InsertHeld { .. } | Self::Typeset(_) => "typing",
            Self::CopyRange { .. } | Self::CopyPicture(..) => "copying",
            Self::Paste { .. } => return Self::PASTE_NAME,
            Self::DeleteText { .. } => "deleting text",
            Self::DeleteRange { .. } => "deleting the selection",
            Self::JoinBlock { .. } => "joining the blocks",
            Self::SplitBlock { .. } => "splitting the block",
            Self::InsertBlock { .. } => "inserting a block",
            Self::InsertBreak { .. } => "inserting a break",
            Self::DeleteBlock { .. } => "deleting the block",
            Self::MoveBlock { .. } => "moving the block",
            Self::SetHeadingLevel { .. } => "setting the heading level",
            Self::SetListStyle { .. } => "setting the list style",
            Self::StartTypedList { .. } => "starting a list",
            Self::IndentList { .. } => "indenting a list item",
            Self::UnindentList { .. } => "outdenting a list item",
            Self::SetCodeLang { .. } => "setting the code language",
            Self::SetParagraphStyle { .. } => "setting the paragraph style",
            Self::SetTabStop { .. } => "setting a tab stop",
            Self::InsertTable { .. } => "inserting a table",
            Self::ResizeTableCol { .. } => "resizing the column",
            Self::MergeTableCells { .. } => "merging the cells",
            Self::UnmergeTableCell { .. } => "unmerging the cells",
            Self::DrawTableBorders(_) => "drawing the borders",
            Self::FormatTableCells { .. } => "formatting the cells",
            Self::InsertTableLines { .. } => "inserting the lines",
            Self::DeleteTableLines { .. } => "deleting the lines",
            Self::PickTable { .. } => "inserting the table",
            Self::DeleteTable { .. } => "deleting the table",
            Self::ClearTableCells { .. } => "clearing the cells",
            Self::SizeTableCols { .. } => "sizing the columns",
            Self::ResizeTableRows { .. } => "sizing the rows",
            Self::SetTableWidth { .. } => "sizing the table",
            Self::SetTablePlace { .. } => "placing the table",
            Self::RepeatHeaderRows { .. } => "repeating the header rows",
            Self::StepTableCell { .. } => "moving to another cell",
            Self::InsertToc { .. } => "inserting a table of contents",
            Self::UpdateTocConfig { .. } => "changing the table of contents",
            Self::InsertImageFile { .. } | Self::InsertPictures { .. } => {
                return Self::INSERT_IMAGE_NAME;
            }
            Self::ResizeImage { .. } => "resizing the picture",
            Self::SetImageAlign { .. } => "aligning the picture",
            Self::SetImageWrap { .. } => "running the text around the picture",
            Self::SetImageDistance { .. } => "setting the distance of the picture",
            Self::SetSection { .. } => "setting the section",
            Self::SetImageAlt { .. } => "setting the picture's alternative text",
            Self::SetImageCaption { .. } => "setting the picture's caption",
            Self::RetryImageLoad { .. } => "asking for the picture again",
            Self::CountWords => "counting the words",
            Self::CountSelection { .. } => "counting the selected words",
            Self::ReadBlockKind { .. } => "reading a paragraph",
            Self::ShowPages { .. } => "showing the pages",
            Self::ShowBlock { .. } => "showing the block",
            Self::FlowWidth { .. } => "reflowing the view",
            Self::ReadMarks { .. } => "reading the styles",
            Self::ToggleSelectionMark { .. } => "formatting the selection",
            Self::SetHeaderEnabled { .. } => "showing or hiding the header",
            Self::SetFooterEnabled { .. } => "showing or hiding the footer",
            Self::SetDifferentFirstPage { .. } => "changing the first page's bands",
            Self::InsertHeaderField { .. } => "inserting a header field",
            Self::InsertFooterField { .. } => "inserting a footer field",
            Self::SetBandAlign { .. } => "aligning the band",
            Self::InsertPageNumber { .. } => "inserting the page number",
            Self::SetDocumentName { .. } => "naming the document",
            Self::StampModified { .. } => "stamping the document",
            Self::SetDocumentLocale { .. } => "setting the document language",
            Self::SeedDocumentLocale { .. } => "setting the language of a new document",
            Self::SetPageFormat { .. } => "setting the page format",
            Self::SetEveryPage { .. } => "setting the page of every section",
            Self::ClearSelectionMarks { .. } => "clearing the formatting",
            Self::MarkSelection { .. } => "formatting the selection",
            Self::SetSelectionParagraph { .. } => "setting the paragraph",
            Self::SetSelectionDropCap { .. } => "setting the drop cap",
            Self::SetSelectionCase { .. } => "changing the case",
            Self::SetSelectionKind { .. } | Self::ToggleSelectionHeading { .. } => {
                "setting the paragraph style"
            }
            Self::SetSelectionList { .. } => "setting the list marker",
            Self::SetSelectionStyle { .. } => "setting a style of the document",
            Self::CopyFormat { .. } => "copying the formatting",
            Self::IndentSelection { .. } => "indenting the paragraphs",
            Self::MoveSelection { .. } => "moving the paragraphs",
            Self::DeleteBlocks { .. } => "deleting the blocks",
            Self::SetDefaultFont { .. } => "setting the default font",
            Self::SeedNewDocument => "setting the defaults of a new document",
            Self::InsertFootnote { .. } => "inserting a footnote",
            Self::DeleteFootnote { .. } => "deleting the footnote",
            Self::AddComment { .. } => "adding a comment",
            Self::ReplyToComment { .. } => return Self::REPLY_TO_COMMENT_NAME,
            Self::ResolveComment { .. } => "resolving the comment",
            Self::ReopenComment { .. } => "reopening the comment",
            Self::DeleteComment { .. } => "deleting the comment",
            Self::DeleteReply { .. } => "deleting the reply",
            Self::EditCommentReply { .. } => "editing the reply",
            Self::EnableTrackChanges { .. } => "switching suggestion mode",
            Self::Suggestion(verdict) => verdict.doing(),
            Self::Find(command) => return command.name(),
            Self::Spelling(command) => return command.name(),
            Self::Style(command) => return command.name(),
            Self::InsertCrossRef { .. } => "inserting a cross reference",
            Self::ListRefTargets => "listing what a reference can name",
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
