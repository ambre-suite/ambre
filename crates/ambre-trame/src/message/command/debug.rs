//! The `Debug` form of a command, which names each variant and redacts the
//! document content it carries.

use crate::message::*;

// A text a user typed prints its length alone, and every other field its own
// `Debug`. A log of a command carries none of the sheet's text.
impl std::fmt::Debug for TrameCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use ambre_core::RedactedChars;
        macro_rules! fields {
            ($name:literal $(, $field:ident)*) => {
                f.debug_struct($name)$(.field(stringify!($field), $field))*.finish()
            };
        }
        match self {
            Self::ScrollViewport {
                version,
                row_start,
                row_end,
                col_start,
                col_end,
            } => fields!(
                "ScrollViewport",
                version,
                row_start,
                row_end,
                col_start,
                col_end
            ),
            Self::SetActiveCell {
                row,
                col,
                corner_row,
                corner_col,
                extra,
                kind,
            } => fields!(
                "SetActiveCell",
                row,
                col,
                corner_row,
                corner_col,
                extra,
                kind
            ),
            Self::SetCellText { row, col, text } => f
                .debug_struct("SetCellText")
                .field("row", row)
                .field("col", col)
                .field("text", &RedactedChars::of(text))
                .finish(),
            Self::BeginCellEdit {
                session,
                row,
                col,
                seen,
            } => f
                .debug_struct("BeginCellEdit")
                .field("session", session)
                .field("row", row)
                .field("col", col)
                .field("seen", &seen.as_deref().map(RedactedChars::of))
                .finish(),
            Self::CommitCellEdit { session, text } => f
                .debug_struct("CommitCellEdit")
                .field("session", session)
                .field("text", &RedactedChars::of(text))
                .finish(),
            Self::FillCellEdit {
                session,
                cells,
                text,
            } => f
                .debug_struct("FillCellEdit")
                .field("session", session)
                .field("cells", cells)
                .field("text", &RedactedChars::of(text))
                .finish(),
            Self::EndCellEdit { session } => fields!("EndCellEdit", session),
            Self::SetCellsBatch { cells } => f
                .debug_struct("SetCellsBatch")
                .field(
                    "cells",
                    &cells
                        .iter()
                        .map(|(pos, text)| (pos, RedactedChars::of(text)))
                        .collect::<Vec<_>>(),
                )
                .finish(),
            Self::CommitEdit => f.write_str("CommitEdit"),
            Self::SetCellStyle { patch } => fields!("SetCellStyle", patch),
            // A `LinkUrl` prints its length alone.
            Self::SetCellLink { link } => fields!("SetCellLink", link),
            Self::InsertRow { at } => fields!("InsertRow", at),
            Self::DeleteRow { at } => fields!("DeleteRow", at),
            Self::InsertColumn { at } => fields!("InsertColumn", at),
            Self::DeleteColumn { at } => fields!("DeleteColumn", at),
            Self::MoveRow { from, to } => fields!("MoveRow", from, to),
            Self::MoveColumn { from, to } => fields!("MoveColumn", from, to),
            Self::MergeCells { rect } => fields!("MergeCells", rect),
            Self::UnmergeCells { row, col } => fields!("UnmergeCells", row, col),
            Self::ResizeCol {
                version,
                sheet_id,
                col,
                width,
            } => fields!("ResizeCol", version, sheet_id, col, width),
            Self::ResizeRow {
                version,
                sheet_id,
                row,
                height,
            } => fields!("ResizeRow", version, sheet_id, row, height),
            Self::FitRow { sheet_id, row } => fields!("FitRow", sheet_id, row),
            Self::InsertRowAbove => f.write_str("InsertRowAbove"),
            Self::InsertRowBelow => f.write_str("InsertRowBelow"),
            Self::InsertColLeft => f.write_str("InsertColLeft"),
            Self::InsertColRight => f.write_str("InsertColRight"),
            Self::DeleteSelectedRows => f.write_str("DeleteSelectedRows"),
            Self::DeleteSelectedCols => f.write_str("DeleteSelectedCols"),
            Self::MergeSelection => f.write_str("MergeSelection"),
            Self::MergeSelectionLines { lines } => fields!("MergeSelectionLines", lines),
            Self::SizeSelection { size } => fields!("SizeSelection", size),
            Self::UnmergeActive => f.write_str("UnmergeActive"),
            Self::SortSelectionAsc => f.write_str("SortSelectionAsc"),
            Self::SortSelectionDesc => f.write_str("SortSelectionDesc"),
            Self::SortSheetAsc => f.write_str("SortSheetAsc"),
            Self::SortSheetDesc => f.write_str("SortSheetDesc"),
            Self::SortSelectionMulti { sort_keys, header } => {
                fields!("SortSelectionMulti", sort_keys, header)
            }
            Self::RequestActiveColumnValues => f.write_str("RequestActiveColumnValues"),
            Self::RequestSelectionStats => f.write_str("RequestSelectionStats"),
            Self::RequestSortRange => f.write_str("RequestSortRange"),
            Self::RequestUsedRange => f.write_str("RequestUsedRange"),
            Self::RequestColumnContent { col } => fields!("RequestColumnContent", col),
            Self::CopyRange(ticket) => f.debug_tuple("CopyRange").field(ticket).finish(),
            Self::CutRange(ticket) => f.debug_tuple("CutRange").field(ticket).finish(),
            Self::ApplyFilterToActiveColumn { kind } => {
                fields!("ApplyFilterToActiveColumn", kind)
            }
            Self::ClearActiveFilter => f.write_str("ClearActiveFilter"),
            Self::PasteRange {
                target_row,
                target_col,
                payload,
            } => fields!("PasteRange", target_row, target_col, payload),
            Self::PasteCut {
                ticket,
                target,
                payload,
            } => fields!("PasteCut", ticket, target, payload),
            Self::PasteText { text } => f
                .debug_struct("PasteText")
                .field("text", &RedactedChars::of(text))
                .finish(),
            Self::PasteClipboardAtActive { payload } => {
                fields!("PasteClipboardAtActive", payload)
            }
            Self::FillRange {
                sheet_id,
                src,
                dest,
                mode,
            } => fields!("FillRange", sheet_id, src, dest, mode),
            Self::FindNext { query, direction } => fields!("FindNext", query, direction),
            Self::ReplaceAll { query, replacement } => f
                .debug_struct("ReplaceAll")
                .field("query", query)
                .field("replacement", &RedactedChars::of(replacement))
                .finish(),
            Self::ReplaceOne { query, replacement } => f
                .debug_struct("ReplaceOne")
                .field("query", query)
                .field("replacement", &RedactedChars::of(replacement))
                .finish(),
            Self::Shows { layout } => fields!("Shows", layout),
            Self::Undo => f.write_str("Undo"),
            Self::Redo => f.write_str("Redo"),
            Self::DefineName { name, reference } => f
                .debug_struct("DefineName")
                .field("name", name)
                .field("reference", &RedactedChars::of(reference))
                .finish(),
            Self::DeleteName { name } => fields!("DeleteName", name),
            Self::ActivateSheet { sheet_id } => fields!("ActivateSheet", sheet_id),
            Self::CreateSheet { name } => fields!("CreateSheet", name),
            Self::RenameSheet { sheet_id, name } => fields!("RenameSheet", sheet_id, name),
            Self::SetDocumentLocale { locale } => fields!("SetDocumentLocale", locale),
            Self::SetPageSetup { sheet_id, patch } => fields!("SetPageSetup", sheet_id, patch),
            Self::Freeze(intent) => f.debug_tuple("Freeze").field(intent).finish(),
            Self::SetReaderLocale { reader } => fields!("SetReaderLocale", reader),
            Self::MoveSheet { sheet_id, to_index } => fields!("MoveSheet", sheet_id, to_index),
            Self::SortRange {
                sheet_id,
                rect,
                sort_col,
                order,
                header,
            } => fields!("SortRange", sheet_id, rect, sort_col, order, header),
            Self::DeleteSheet { sheet_id } => fields!("DeleteSheet", sheet_id),
            Self::SetSheetVisibility {
                sheet_id,
                visibility,
            } => fields!("SetSheetVisibility", sheet_id, visibility),
            Self::ApplyFilter {
                sheet_id,
                col,
                kind,
            } => fields!("ApplyFilter", sheet_id, col, kind),
            Self::ClearFilter { sheet_id } => fields!("ClearFilter", sheet_id),
            Self::Interop(command) => f.debug_tuple("Interop").field(command).finish(),
            Self::SaveFilterView {
                name,
                sheet_id,
                criterion,
            } => f
                .debug_struct("SaveFilterView")
                .field("name", &RedactedChars::of(name))
                .field("sheet_id", sheet_id)
                .field("criterion", criterion)
                .finish(),
            Self::OpenTemporaryView {
                sheet_id,
                criterion,
            } => fields!("OpenTemporaryView", sheet_id, criterion),
            Self::RenameFilterView { view_id, name } => f
                .debug_struct("RenameFilterView")
                .field("view_id", view_id)
                .field("name", &RedactedChars::of(name))
                .finish(),
            Self::ActivateFilterView { view_id } => fields!("ActivateFilterView", view_id),
            Self::LeaveFilterView { sheet_id } => fields!("LeaveFilterView", sheet_id),
            Self::DeleteFilterView { view_id } => fields!("DeleteFilterView", view_id),
            Self::RequestFilterViews { sheet_id } => fields!("RequestFilterViews", sheet_id),
            Self::RequestDataRules { scope } => fields!("RequestDataRules", scope),
            Self::RequestCellList => f.write_str("RequestCellList"),
            Self::SortRangeMulti {
                sheet_id,
                rect,
                sort_keys,
                header,
            } => fields!("SortRangeMulti", sheet_id, rect, sort_keys, header),
            Self::AddCondFormat {
                sheet_id,
                range,
                rule,
                style,
                priority,
            } => fields!("AddCondFormat", sheet_id, range, rule, style, priority),
            Self::UpdateCondFormat {
                sheet_id,
                id,
                range,
                rule,
                style,
                priority,
            } => fields!(
                "UpdateCondFormat",
                sheet_id,
                id,
                range,
                rule,
                style,
                priority
            ),
            Self::RemoveCondFormat { sheet_id, id } => fields!("RemoveCondFormat", sheet_id, id),
            Self::AddValidation {
                sheet_id,
                range,
                kind,
                on_invalid,
                message,
            } => f
                .debug_struct("AddValidation")
                .field("sheet_id", sheet_id)
                .field("range", range)
                .field("kind", kind)
                .field("on_invalid", on_invalid)
                .field("message", &RedactedChars::of(message))
                .finish(),
            Self::WriteValidation { form } => fields!("WriteValidation", form),
            Self::RemoveValidation { sheet_id, range } => {
                fields!("RemoveValidation", sheet_id, range)
            }
            Self::Protection(write) => f.debug_tuple("Protection").field(write).finish(),
            Self::AddComment { text, now } => f
                .debug_struct("AddComment")
                .field("text", &RedactedChars::of(text))
                .field("now", now)
                .finish(),
            Self::ReplyComment { thread, text, now } => f
                .debug_struct("ReplyComment")
                .field("thread", thread)
                .field("text", &RedactedChars::of(text))
                .field("now", now)
                .finish(),
            Self::SetCommentState { thread, state } => {
                fields!("SetCommentState", thread, state)
            }
            Self::DeleteComment { thread } => fields!("DeleteComment", thread),
        }
    }
}
