//! How the bus classes a command: whether it mutates the document, the
//! traffic class it travels in, and the converter family it loads.

use crate::message::*;

impl ambre_bus::Mutation for TrameCommand {
    fn is_mutating(&self) -> bool {
        TrameCommand::is_mutating(self)
    }

    /// The viewport fetch and the selection aggregates are lossy: the grid
    /// re-offers the first (`BUS-024`) and clears the band of the second
    /// (`TRAME-UI-136`). Every other command carries intent. The match is
    /// exhaustive, so a new command does not build until it is classed.
    fn traffic(&self) -> ambre_bus::Traffic {
        match self {
            Self::ScrollViewport { .. }
            | Self::RequestSelectionStats
            | Self::RequestDataRules { .. } => ambre_bus::Traffic::Lossy,
            Self::SetActiveCell { .. }
            | Self::Shows { .. }
            | Self::BeginCellEdit { .. }
            | Self::CommitCellEdit { .. }
            | Self::FillCellEdit { .. }
            | Self::EndCellEdit { .. }
            | Self::SetCellsBatch { .. }
            | Self::ClearSelection
            | Self::CommitEdit
            | Self::SetCellStyle { .. }
            | Self::ToggleCellStyle { .. }
            | Self::SetCellLink { .. }
            | Self::MoveRow { .. }
            | Self::MoveColumn { .. }
            | Self::ResizeCol { .. }
            | Self::ResizeRow { .. }
            | Self::FitRow { .. }
            | Self::InsertRowAbove
            | Self::InsertRowBelow
            | Self::InsertColLeft
            | Self::InsertColRight
            | Self::DeleteSelectedRows
            | Self::DeleteSelectedCols
            | Self::MergeSelection
            | Self::MergeSelectionLines { .. }
            | Self::SizeSelection { .. }
            | Self::UnmergeActive
            | Self::SortSelectionAsc
            | Self::SortSelectionDesc
            | Self::SortSheetAsc
            | Self::SortSheetDesc
            | Self::SortSelectionMulti { .. }
            | Self::RequestActiveColumnValues
            | Self::RequestSortRange
            | Self::RequestUsedRange
            | Self::RequestContentEnd { .. }
            | Self::RequestColumnContent { .. }
            | Self::WantPictures(_)
            | Self::CopyRange(_)
            | Self::CopyChart(..)
            | Self::CutRange(_)
            | Self::ApplyFilterToActiveColumn { .. }
            | Self::ClearActiveFilter
            | Self::PasteRange { .. }
            | Self::PastePart { .. }
            | Self::PasteCut { .. }
            | Self::FillRange { .. }
            | Self::FindNext { .. }
            | Self::ReplaceAll { .. }
            | Self::ReplaceOne { .. }
            | Self::Undo
            | Self::Redo
            | Self::DefineName { .. }
            | Self::RenameName { .. }
            | Self::DeleteName { .. }
            | Self::CountNameUses { .. }
            | Self::TryPattern { .. }
            | Self::GoTo(_)
            | Self::ActivateSheet { .. }
            | Self::CreateSheet { .. }
            | Self::RenameSheet { .. }
            | Self::SetDocumentLocale { .. }
            | Self::SeedDocumentLocale { .. }
            | Self::SetPageSetup { .. }
            | Self::Freeze(_)
            | Self::SetReaderLocale { .. }
            | Self::SetLanguage { .. }
            | Self::MoveSheet { .. }
            | Self::DeleteSheet { .. }
            | Self::SetSheetVisibility { .. }
            | Self::Interop(_)
            | Self::SaveFilterView { .. }
            | Self::ActivateFilterView { .. }
            | Self::OpenTemporaryView { .. }
            | Self::LeaveFilterView { .. }
            | Self::RenameFilterView { .. }
            | Self::DeleteFilterView { .. }
            | Self::RequestFilterViews { .. }
            | Self::RequestCellList
            | Self::AddCondFormat { .. }
            | Self::UpdateCondFormat { .. }
            | Self::MoveCondFormat { .. }
            | Self::RemoveCondFormat { .. }
            | Self::WriteValidation { .. }
            | Self::RemoveValidation { .. }
            | Self::Protection(_)
            | Self::Floating { .. }
            | Self::InsertPictures(_)
            | Self::Pivot { .. }
            | Self::TryTidy(_)
            | Self::Tidy { .. }
            | Self::RequestPivotSource
            | Self::RequestPivotLabels { .. }
            | Self::AddComment { .. }
            | Self::ReplyComment { .. }
            | Self::EditReply { .. }
            | Self::SetCommentState { .. }
            | Self::DeleteComment { .. } => ambre_bus::Traffic::Lossless,
        }
    }
}

impl TrameCommand {
    /// The family of the converter module the command reads or writes a
    /// file through, if any. The Logic thread loads the module on the first
    /// such command (`ambre-spec-architecture.md section 2`, the converter
    /// modules).
    pub fn converter_family(&self) -> Option<ambre_core::ConverterFamily> {
        use ambre_bus::interop::InteropRequest::{Export, Import};
        match self {
            Self::Interop(Import(TrameImport::Csv(_)) | Export(TrameExport::Csv { .. })) => {
                Some(ambre_core::ConverterFamily::Tables)
            }
            Self::Interop(
                Import(TrameImport::Xlsx(_) | TrameImport::Ods(_))
                | Export(TrameExport::Xlsx | TrameExport::Ods),
            ) => Some(ambre_core::ConverterFamily::Office),
            Self::Interop(Export(TrameExport::Pdf(_) | TrameExport::Picture(_))) => {
                Some(ambre_core::ConverterFamily::Pdf)
            }
            // The page of a paste holds its picture in its markup.
            Self::Floating {
                write: crate::message::FloatingWrite::PastePicture { .. },
                ..
            } => Some(ambre_core::ConverterFamily::Markup),
            _ => None,
        }
    }

    /// Whether a running PDF export may keep running across this command
    /// (`TRAME-IO-076`). A scroll and a selection change no page. Any other
    /// command may change the cells, the sheet shown or how a value reads, so
    /// the export lands whole before it.
    #[must_use]
    pub fn lets_print_run(&self) -> bool {
        matches!(
            self,
            Self::ScrollViewport { .. }
                | Self::SetActiveCell { .. }
                | Self::Shows { .. }
                | Self::WantPictures(_)
        )
    }

    /// Whether this command can change the sheet's shared CRDT state (`architecture`).
    ///
    /// Only the commands documented above as local-only or read-only are listed here;
    /// everything else is treated as mutating. That is the safe direction for a UX gate. A
    /// new variant left unclassified is withheld from a viewer rather than wrongly offered,
    /// and the server rejects the write regardless.
    pub fn is_mutating(&self) -> bool {
        !matches!(
            self,
            // Local view state: selection and scrolling are never persisted
            // (`trame-selection`), and switching sheet or opening a filter
            // view only rebuilds derived caches. Saving, renaming and deleting
            // a view write the workbook, so they are not listed.
            Self::ScrollViewport { .. }
                | Self::SetActiveCell { .. }
                | Self::Shows { .. }
                | Self::ActivateSheet { .. }
                | Self::GoTo(_)
                | Self::CountNameUses { .. }
                | Self::TryPattern { .. }
                | Self::ActivateFilterView { .. }
                | Self::OpenTemporaryView { .. }
                | Self::LeaveFilterView { .. }
                | Self::RequestFilterViews { .. }
                | Self::RequestDataRules { .. }
                | Self::RequestCellList
                // The reader's half lives on the device (`LOCALE-017`).
                | Self::SetReaderLocale { .. }
                | Self::SetLanguage { .. }
                // Read-only queries: they reply with data, emit no CRDT delta.
                | Self::RequestActiveColumnValues
                | Self::RequestSelectionStats
                | Self::RequestSortRange
                | Self::TryTidy(_)
                | Self::RequestPivotSource
                | Self::RequestPivotLabels { .. }
                | Self::RequestUsedRange
                | Self::RequestContentEnd { .. }
                | Self::RequestColumnContent { .. }
                | Self::WantPictures(_)
                | Self::CopyRange(_)
                | Self::CopyChart(..)
                | Self::CutRange(_)
                | Self::FindNext { .. }
                // It releases the pin of a session, and writes nothing.
                | Self::EndCellEdit { .. }
        ) && match self {
            // An import writes and an export reads (`INTEROP-005`,
            // `INTEROP-006`).
            Self::Interop(command) => command.is_mutating(),
            _ => true,
        }
    }
}
