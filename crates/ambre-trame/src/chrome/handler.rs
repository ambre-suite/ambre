// ambre-trame/src/chrome/handler.rs
// ============================================================================
// Trame's command handler (`ARCH-018`): what each Trame `StaticKey<Commands>` means.
//
// The shell resolves a trigger to an id and asks here. The panels Trame owns
// -- find and replace, the filter popover -- open from here, through their
// signals. What reaches the shell is only what the shell performs: a command
// for the sheet, the palette, the sealed-save prompt, the clipboard, a picker.
// ============================================================================

use crate::message::TrameCommand;
use ambre_chrome::commands::{CellsPart, ClipboardWrite, PasteForm};
use ambre_chrome::{
    CommandHandler, FileAccept, FilePick, FindAsk, FindMode, FindPort, KeyRoute, ShellAction,
};
use ambre_core::index::Pos;
use ambre_core::{Commands, StaticKey};
use ambre_core::{Css, Point, Px, View};
use leptos::prelude::*;

use super::commands::{
    ADD_SHEET, BOLD, COMMENT, COPY, CUT, FILTER_COLUMN, FIND, IMPORT, IMPORT_CSV, IMPORT_ODS,
    IMPORT_XLSX, INSERT_FUNCTION, ITALIC, OPEN_LINK, PALETTE, PASTE, PASTE_FORMATS, PASTE_FORMULAS,
    PASTE_PLAIN, PASTE_TURNED, PASTE_VALUES, REPLACE, SAVE_SEALED_FILE, SORT_RANGE_ASC,
    SORT_RANGE_DESC, SORT_RANGE_MULTI, ZOOM_TO_SELECTION, command_to_app,
};
use super::popovers::FilterPopoverState;
use super::style::StyleState;

/// The command a user must be able to run to drop a picture on the grid.
#[must_use]
pub const fn drop_command() -> StaticKey<Commands> {
    crate::ui::commands::INSERT_PICTURE
}

/// The signals Trame's commands open its panels through. Each is `Copy`, so
/// the handler is too.
#[derive(Clone, Copy)]
pub struct TrameHandler {
    /// The find and replace panel.
    pub find: FindPort,
    /// The filter popover, anchored under the active column.
    pub filter_popover: RwSignal<Option<FilterPopoverState>>,
    /// The popover's distinct values, refilled by the Logic thread's reply.
    pub filter_values: RwSignal<Vec<String>>,
    /// The active cell's style, which the bold and italic toggles flip.
    pub style: StyleState,
    /// Where the view last drew the active cell, on the canvas.
    pub anchor: RwSignal<Option<Point<Px<View>>>>,
    /// A command the grid view performs itself, a zoom to the selection
    /// (`ZOOM-007`). The view takes it on its next frame; nothing reaches the
    /// Logic thread but the cull of the new view (`ZOOM-001`).
    pub view_cmd: RwSignal<Option<StaticKey<Commands>>>,
    /// The sheet tabs, in strip order. Add a sheet names the new sheet after
    /// their count, as the `+` of the strip does (`CHROME-457`).
    pub sheets: RwSignal<Vec<crate::message::SheetTab>>,
    /// The data sections the cell menu opens, and the filter views the
    /// palette saves and leaves (`TRAME-UI-234`).
    pub data: super::data_panel::DataSignals,
}

impl TrameHandler {
    /// Open the filter popover under the active column, and return the request
    /// for that column's values (`trame-shared-filter`). The menu entry and
    /// the in-canvas filter button both come here, so they share one path.
    pub fn open_filter(&self) -> TrameCommand {
        let at = client_anchor(self.anchor.get_untracked());
        // `col` is provisional; the ColumnValues reply carries the real one.
        self.filter_popover.set(Some(FilterPopoverState {
            col: Pos::<ambre_bus::Col>::ZERO,
            at,
        }));
        self.filter_values.set(Vec::new());
        TrameCommand::RequestActiveColumnValues
    }

    /// Ask the values of the active list cell, whose dropdown opens at `at`
    /// on the canvas when they come (`TRAME-UI-247`). The arrow of the cell
    /// and Alt+Down both come here.
    pub fn open_cell_list(&self, at: Point<Px<View>>) -> TrameCommand {
        let at = client_anchor(Some(at));
        self.data
            .list
            .try_update(|list| list.ask(at))
            .unwrap_or(TrameCommand::RequestCellList)
    }
}

impl CommandHandler for TrameHandler {
    type Command = TrameCommand;

    fn on_command(&self, id: StaticKey<Commands>) -> Vec<ShellAction<TrameCommand>> {
        let action = match id {
            PALETTE => ShellAction::OpenPalette,
            SAVE_SEALED_FILE => ShellAction::OpenSealedSave,
            FIND => {
                self.find.open(FindMode::Find, None);
                return Vec::new();
            }
            REPLACE => {
                self.find.open(FindMode::Replace, None);
                return Vec::new();
            }
            // The panel shows the comments of the active cell, and its field
            // takes the focus (`TRAME-UI-225`).
            COMMENT => {
                self.data.open(COMMENT);
                super::comments::focus_new_comment();
                return Vec::new();
            }
            // Each opens its section in the panel, empty when the selection
            // holds no rule (`TRAME-UI-234`).
            crate::ui::commands::DATA_VALIDATION
            | crate::ui::commands::COND_FORMAT
            | crate::ui::commands::PROTECT
            | crate::ui::commands::NAME_CELLS => {
                self.data.open(id);
                return Vec::new();
            }
            // The section opens, and the sheet shows what the tool would do
            // (`TRAME-UI-419`).
            crate::ui::commands::REMOVE_DUPLICATES | crate::ui::commands::SPLIT_TEXT => {
                self.data.open(id);
                match crate::ui::data_tools::tool_of(id) {
                    Some(tool) => ShellAction::Send(crate::ui::tidy_form_state::first_ask(tool)),
                    None => return Vec::new(),
                }
            }
            // The section asks for the source and the place, then makes it.
            crate::ui::commands::INSERT_PIVOT => {
                self.data
                    .tell_pivot(crate::ui::pivot_form_state::Msg::InsertPressed);
                ambre_chrome::show_panel();
                return Vec::new();
            }
            // The palette saves what the sheet shows under the next free
            // name, and leaves the view open (`TRAME-UI-238`).
            crate::ui::commands::FILTER_VIEW_SAVE => {
                let command = self
                    .data
                    .views
                    .with_untracked(|v| v.save(&crate::ui::data_forms::next_view_name(&v.views)));
                match command {
                    Some(command) => ShellAction::Send(command),
                    None => return Vec::new(),
                }
            }
            crate::ui::commands::FILTER_VIEW_LEAVE => {
                match self.data.views.with_untracked(|v| v.sheet_id.clone()) {
                    Some(sheet_id) => ShellAction::Send(TrameCommand::LeaveFilterView { sheet_id }),
                    None => return Vec::new(),
                }
            }
            // The grid opens the editor on the active cell, seeded with the
            // sign a formula starts with (`CHROME-181`).
            // The view knows the link of the active cell, and hands it to the
            // host opener (`TRAME-UI-228`).
            ZOOM_TO_SELECTION | INSERT_FUNCTION | OPEN_LINK => {
                self.view_cmd.set(Some(id));
                return Vec::new();
            }
            // The view holds the cursor.
            id if crate::ui::block_jumps::of_command(id).is_some() => {
                self.view_cmd.set(Some(id));
                return Vec::new();
            }
            // The view holds the charts, the pictures and the selected one.
            id if crate::ui::chart_commands::runs_on_objects(id) => {
                self.view_cmd.set(Some(id));
                return Vec::new();
            }
            // A band selection has no extent the canvas knows, so the sort
            // dialog opens on the Logic thread's `SortRange` reply.
            SORT_RANGE_MULTI => ShellAction::Send(TrameCommand::RequestSortRange),
            // The row asks its options first (`CHROME-303`, `TRAME-IO-099`).
            crate::ui::commands::EXPORT_PDF => {
                ShellAction::AskOptions(crate::ui::commands::pdf_options())
            }
            FILTER_COLUMN => ShellAction::Send(self.open_filter()),
            ADD_SHEET => ShellAction::Send(
                self.sheets
                    .with_untracked(|tabs| crate::ui::commands::add_sheet_command(tabs)),
            ),
            COPY => ShellAction::Copy(ClipboardWrite::Copy),
            CUT => ShellAction::Copy(ClipboardWrite::Cut),
            PASTE => ShellAction::Paste(PasteForm::Rich),
            // The host drops the typed payload and the token (`TRAME-UI-174`).
            PASTE_PLAIN => ShellAction::Paste(PasteForm::Plain),
            PASTE_VALUES => ShellAction::Paste(PasteForm::Cells(CellsPart::Values)),
            PASTE_FORMULAS => ShellAction::Paste(PasteForm::Cells(CellsPart::Formulas)),
            PASTE_FORMATS => ShellAction::Paste(PasteForm::Cells(CellsPart::Formats)),
            PASTE_TURNED => ShellAction::Paste(PasteForm::Cells(CellsPart::Turned)),
            // The picture stands on the active cell, which the Logic thread
            // knows.
            crate::ui::commands::INSERT_PICTURE => ShellAction::PickFile(FilePick {
                accept: FileAccept::Picture,
                unreadable: ambre_commands::tr!("Could not read the picture"),
                read: Box::new(|data| TrameCommand::InsertPictures(vec![data])),
            }),
            // One picker takes every format, and the bytes name theirs
            // (`CHROME-298`, `CHROME-299`).
            IMPORT => ShellAction::PickFile(FilePick {
                accept: FileAccept::Spreadsheet,
                unreadable: ambre_commands::tr!("Could not read the file"),
                read: Box::new(|data| {
                    let sniffed = ambre_client_core::interop::sniff(&data);
                    TrameCommand::Interop(ambre_bus::interop::InteropRequest::Import(
                        crate::message::TrameImport::of(data, sniffed),
                    ))
                }),
            }),
            // The CSV becomes a new sheet, converted on the client
            // (`trame-import-export`).
            IMPORT_CSV => ShellAction::PickFile(FilePick {
                accept: FileAccept::Csv,
                unreadable: ambre_commands::tr!("Could not read the CSV file"),
                read: Box::new(|data| {
                    TrameCommand::import_csv(crate::message::CsvImport {
                        data,
                        delimiter: None,
                        header: crate::message::HeaderRow::Absent,
                        target_sheet_id: None,
                        start_row: Pos::<ambre_bus::Row>::ZERO,
                        start_col: Pos::<ambre_bus::Col>::ZERO,
                    })
                }),
            }),
            // Each sheet of the workbook becomes a new sheet, converted on
            // the client (`trame-import-export`).
            IMPORT_XLSX => ShellAction::PickFile(FilePick {
                accept: FileAccept::Excel,
                unreadable: ambre_commands::tr!("Could not read the Excel file"),
                read: Box::new(|data| {
                    TrameCommand::Interop(ambre_bus::interop::InteropRequest::Import(
                        crate::message::TrameImport::Xlsx(crate::message::WorkbookImport { data }),
                    ))
                }),
            }),
            // The same workbook an Excel file of the same content lands as
            // (`TRAME-IO-029`).
            IMPORT_ODS => ShellAction::PickFile(FilePick {
                accept: FileAccept::OpenDocumentSpreadsheet,
                unreadable: ambre_commands::tr!("Could not read the OpenDocument spreadsheet"),
                read: Box::new(|data| {
                    TrameCommand::Interop(ambre_bus::interop::InteropRequest::Import(
                        crate::message::TrameImport::Ods(crate::message::WorkbookImport { data }),
                    ))
                }),
            }),
            _ => match command_to_app(id) {
                Some(command) => ShellAction::Send(command),
                None => {
                    tracing::warn!("no Trame command for {id:?}");
                    return Vec::new();
                }
            },
        };
        vec![action]
    }

    fn on_key(
        &self,
        id: StaticKey<Commands>,
        target: ambre_chrome::KeyTarget,
    ) -> KeyRoute<TrameCommand> {
        // The grid ran the chord already, and a text field moves its caret by a
        // word (`TRAME-UI-399`).
        if crate::ui::block_jumps::of_command(id).is_some() {
            return KeyRoute::Yield;
        }
        if target == ambre_chrome::KeyTarget::TextField {
            match id {
                // `Alt+S` types a character on some keyboards, so a text field
                // keeps it (`CHROME-458`).
                SORT_RANGE_ASC | SORT_RANGE_DESC => return KeyRoute::Yield,
                // A field of the chrome holds plain text. The browser gets no
                // key either: Firefox opens its bookmarks (`TRAME-UI-294`).
                BOLD | ITALIC => return KeyRoute::Run(Vec::new()),
                _ => {}
            }
        }
        // One path, so no chord ends where its entry runs (`TRAME-UI-290`).
        // The keymap binds no clipboard chord: the browser services them.
        KeyRoute::Run(self.on_command(id))
    }

    fn find(&self) -> Option<FindPort> {
        Some(self.find)
    }

    fn on_find(&self, ask: FindAsk) -> Option<TrameCommand> {
        Some(super::find::command(ask))
    }

    fn sealed_save(
        &self,
        passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
    ) -> Option<TrameCommand> {
        // The passphrase goes into the command and nowhere else (`ARCH-004`).
        Some(TrameCommand::export(
            crate::message::TrameExport::AmbreSealed { passphrase },
        ))
    }
}

/// Convert a canvas-relative anchor into client space, by adding the canvas's
/// offset in the viewport. With no anchor, the canvas's top-left.
pub(super) fn client_anchor(anchor: Option<Point<Px<View>>>) -> Point<Px<Css>> {
    let origin = document()
        .get_element_by_id("ambre-canvas")
        .map(|c| {
            let r = c.get_bounding_client_rect();
            // The DOM measures in `f64`; a CSS pixel is an `f32`.
            Point::new(
                Px::<Css>::new(r.left() as f32),
                Px::<Css>::new(r.top() as f32),
            )
        })
        .unwrap_or_default();
    anchor.unwrap_or_default().on_page(origin)
}
