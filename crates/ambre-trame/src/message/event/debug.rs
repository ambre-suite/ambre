//! The `Debug` form of an event, which names each variant and redacts the
//! document content it carries.

use crate::TrameEvent;

// A cell value, a validation message and a protection note are the author's,
// and print their length alone. A refusal names a sheet through a
// `SheetName`, whose `Debug` prints its length alone.
impl std::fmt::Debug for TrameEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use ambre_core::RedactedChars;
        macro_rules! fields {
            ($name:literal $(, $field:ident)*) => {
                f.debug_struct($name)$(.field(stringify!($field), $field))*.finish()
            };
        }
        macro_rules! at_cell {
            ($name:literal, $version:expr, $row:expr, $col:expr, $label:literal, $text:expr) => {
                f.debug_struct($name)
                    .field("version", $version)
                    .field("row", $row)
                    .field("col", $col)
                    .field($label, &RedactedChars::of($text))
                    .finish()
            };
        }
        match self {
            Self::ViewportData {
                version,
                row_start,
                col_start,
                cells,
                col_widths,
                row_heights,
                frozen,
                filtered,
            } => fields!(
                "ViewportData",
                version,
                row_start,
                col_start,
                cells,
                col_widths,
                row_heights,
                frozen,
                filtered
            ),
            Self::StyleApplied {
                style,
                bold,
                italic,
                merged,
                numeric,
                link,
                list,
            } => fields!(
                "StyleApplied",
                style,
                bold,
                italic,
                merged,
                numeric,
                link,
                list
            ),
            Self::DataReset => f.write_str("DataReset"),
            Self::CellsChanged { version, range } => fields!("CellsChanged", version, range),
            Self::SelectRange { rect } => fields!("SelectRange", rect),
            Self::Picture(ticket, picture) => f
                .debug_tuple("Picture")
                .field(ticket)
                .field(picture)
                .finish(),
            Self::Names(names) => f.debug_tuple("Names").field(names).finish(),
            Self::NameUses { name, formulas } => fields!("NameUses", name, formulas),
            Self::PatternTried(answer) => f.debug_tuple("PatternTried").field(answer).finish(),
            Self::MergeRejected { at } => fields!("MergeRejected", at),
            Self::SheetComments(threads) => f.debug_tuple("SheetComments").field(threads).finish(),
            Self::RemoteCursors { cursors } => fields!("RemoteCursors", cursors),
            Self::MergeConflictDetected {
                master_row,
                master_col,
                covered_row,
                covered_col,
            } => fields!(
                "MergeConflictDetected",
                master_row,
                master_col,
                covered_row,
                covered_col
            ),
            Self::UndoState { undo, redo } => fields!("UndoState", undo, redo),
            Self::SheetList {
                sheets,
                hidden,
                active,
                page,
                frozen,
                editing,
            } => fields!("SheetList", sheets, hidden, active, page, frozen, editing),
            Self::LocaleState { document, reader } => fields!("LocaleState", document, reader),
            Self::Error { refusal } => fields!("Error", refusal),
            Self::LinesMoved {
                from,
                to,
                rows,
                cols,
            } => fields!("LinesMoved", from, to, rows, cols),
            Self::EditTargetGone { session, text } => f
                .debug_struct("EditTargetGone")
                .field("session", session)
                .field("text", &text.as_deref().map(RedactedChars::of))
                .finish(),
            Self::EditSeedStale { session, text } => f
                .debug_struct("EditSeedStale")
                .field("session", session)
                .field("text", &RedactedChars::of(text))
                .finish(),
            Self::UndecodableRecords => f.write_str("UndecodableRecords"),
            Self::SortComplete => f.write_str("SortComplete"),
            Self::SortRange { r1, c1, r2, c2 } => fields!("SortRange", r1, c1, r2, c2),
            Self::UsedRange { range } => fields!("UsedRange", range),
            Self::ContentEnd { from, mode, at } => fields!("ContentEnd", from, mode, at),
            Self::ColumnContent { col, cells } => fields!("ColumnContent", col, cells),
            Self::FilterApplied {
                hidden_row_count,
                col,
            } => fields!("FilterApplied", hidden_row_count, col),
            Self::ColumnValues { col, values } => f
                .debug_struct("ColumnValues")
                .field("col", col)
                .field(
                    "values",
                    &values
                        .iter()
                        .map(|text| RedactedChars::of(text))
                        .collect::<Vec<_>>(),
                )
                .finish(),
            Self::SelectionStats { count, numbers } => fields!("SelectionStats", count, numbers),
            Self::FilterCleared => f.write_str("FilterCleared"),
            Self::FindResult { matches, active } => fields!("FindResult", matches, active),
            Self::ReplaceDone { replaced } => fields!("ReplaceDone", replaced),
            Self::PasteRejected => f.write_str("PasteRejected"),
            Self::Clipboard(ticket, payload) => f
                .debug_tuple("Clipboard")
                .field(ticket)
                .field(payload)
                .finish(),
            Self::FilterViewSaved { view_id } => fields!("FilterViewSaved", view_id),
            Self::DataRules {
                sheet_id,
                selection,
                validation,
                cond_formats,
                protections,
                list_arrow,
            } => fields!(
                "DataRules",
                sheet_id,
                selection,
                validation,
                cond_formats,
                protections,
                list_arrow
            ),
            // A value of the list is cell content: its count alone prints.
            Self::CellList {
                row, col, values, ..
            } => f
                .debug_struct("CellList")
                .field("row", row)
                .field("col", col)
                .field("values", &values.len())
                .finish(),
            // The titles, the labels and the figures are document content.
            Self::Floating(sheet) => f
                .debug_struct("Floating")
                .field("order", &sheet.order)
                .field("changed", &sheet.changed.len())
                .field("made", &sheet.made)
                .finish(),
            Self::MediaShown { address, shown } => fields!("MediaShown", address, shown),
            // The titles and the labels are document content, and their types
            // print none.
            Self::Pivots(sheet) => f.debug_tuple("Pivots").field(sheet).finish(),
            Self::PivotLabels(labels) => f.debug_tuple("PivotLabels").field(labels).finish(),
            Self::Tidy(view) => f.debug_tuple("Tidy").field(view).finish(),
            Self::Tidied(done) => f.debug_tuple("Tidied").field(done).finish(),
            Self::PivotProposed(source) => f.debug_tuple("PivotProposed").field(source).finish(),
            Self::FilterViews {
                sheet_id,
                views,
                active,
                temporary,
            } => fields!("FilterViews", sheet_id, views, active, temporary),
            Self::CondFormatsUpdated { version } => fields!("CondFormatsUpdated", version),
            Self::ValidationError {
                version,
                row,
                col,
                message,
            } => at_cell!("ValidationError", version, row, col, "message", message),
            Self::ValidationWarning {
                tone,
                version,
                row,
                col,
                message,
            } => f
                .debug_struct("ValidationWarning")
                .field("tone", tone)
                .field("version", version)
                .field("row", row)
                .field("col", col)
                .field("message", &RedactedChars::of(message))
                .finish(),
            Self::ProtectionDenied {
                version,
                row,
                col,
                range,
                left,
                author,
                description,
            } => f
                .debug_struct("ProtectionDenied")
                .field("version", version)
                .field("row", row)
                .field("col", col)
                .field("range", range)
                .field("left", left)
                .field("author", &author.is_some())
                .field("description", &RedactedChars::of(description))
                .finish(),
            Self::Interop(event) => f.debug_tuple("Interop").field(event).finish(),
            Self::ProtectionViolationWarning {
                row,
                col,
                range,
                from_user_id,
                description,
            } => f
                .debug_struct("ProtectionViolationWarning")
                .field("row", row)
                .field("col", col)
                .field("range", range)
                .field("from_user_id", from_user_id)
                .field("description", &RedactedChars::of(description))
                .finish(),
        }
    }
}
