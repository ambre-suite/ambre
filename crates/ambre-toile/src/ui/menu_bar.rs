// ambre-toile/src/ui/menu_bar.rs
// ============================================================================
// The board commands that no context-menu entry carries (`toile-menus`).
// They are undo, redo, the zoom actions, the pointer mode, the panels, the
// presentation entry point, the file and the links. A menu bar once laid them out, and it
// left the board (`CHROME-160`). Each command now lives in its home region
// (`ambre-spec-shell.md` section 2), and the command palette reaches every
// one of them.
//
// The Ambre menu holds the file and the history, and the status bar holds the
// zoom. The avatar menu holds the pointer mode, and the context panel the
// rest.
//
// Kept in the always-compiled `ui` module (not the wasm-only `chrome`) so it is
// host-unit-tested, exactly like `ui::menu`, `ui::palette` and `ui::find`.
//
// The context ids live in `ui::menu`. An id is minted once and shared by every
// trigger, so the palette's "Group" and a right-click "Group" are the very
// same command.
// ============================================================================

use crate::message::{PngScope, ToileCommand, ToileExport};
use ambre_core::{Commands, StaticKey};

// -- Command identities (beyond the context menu) -----------------------------
// The clipboard / grouping / z-order / lock / select-all ids live in `ui::menu`;
// these are the ids no context-menu entry carries.

/// Undo the last board mutation (-> `ToileCommand::Undo`).
pub const UNDO: StaticKey<Commands> = StaticKey::<Commands>::new("toile.edit.undo");
/// Redo the last undone mutation (-> `ToileCommand::Redo`).
pub const REDO: StaticKey<Commands> = StaticKey::<Commands>::new("toile.edit.redo");
/// Zoom in one notch about the viewport center (local transform, `toile-menus`).
pub const ZOOM_IN: StaticKey<Commands> = StaticKey::<Commands>::new("toile.view.zoom_in");
/// Zoom out one notch about the viewport center.
pub const ZOOM_OUT: StaticKey<Commands> = StaticKey::<Commands>::new("toile.view.zoom_out");
/// Reset the zoom to 100% (the `%` readout click).
pub const ZOOM_RESET: StaticKey<Commands> = StaticKey::<Commands>::new("toile.view.zoom_reset");
/// Fit the whole board into the viewport (Fit).
pub const ZOOM_FIT: StaticKey<Commands> = StaticKey::<Commands>::new("toile.view.zoom_fit");
/// Fit the current selection into the viewport (Zoom-to-selection).
pub const ZOOM_TO_SELECTION: StaticKey<Commands> =
    StaticKey::<Commands>::new("toile.view.zoom_to_selection");
/// Wheel navigation preference, all view-local: `Auto` detects the device
/// per event, `Mouse` makes the wheel zoom, `Trackpad` makes it pan (Ctrl/pinch
/// still zooms).
pub const POINTER_AUTO: StaticKey<Commands> = StaticKey::<Commands>::new("toile.view.pointer_auto");
pub const POINTER_MOUSE: StaticKey<Commands> =
    StaticKey::<Commands>::new("toile.view.pointer_mouse");
pub const POINTER_TRACKPAD: StaticKey<Commands> =
    StaticKey::<Commands>::new("toile.view.pointer_trackpad");
/// Show or hide the grid for this user alone (`TOILE-UI-025`). View-local:
/// it writes nothing, and a hidden grid holds back the snap.
pub const GRID: StaticKey<Commands> = StaticKey::<Commands>::new("toile.view.grid");
/// Turn the snap of the board off or on for this user alone (`CHROME-277`).
/// View-local, like [`GRID`]: it writes nothing, and the panel writes the
/// snap of the board.
pub const SNAP: StaticKey<Commands> = StaticKey::<Commands>::new("toile.view.snap");
/// Open the comments panel on the whole board (`toile-comments` section 4). A
/// UI-only intent: the panel is chrome, and the board keeps no open flag.
pub const COMMENTS: StaticKey<Commands> = StaticKey::<Commands>::new("toile.view.comments");
/// Enter presentation mode (the deck panel of `toile-presentation`). A stub
/// here: the panel is owned by that feature, not this surface.
pub const PRESENT: StaticKey<Commands> = StaticKey::<Commands>::new("toile.present.start");
/// Start the show on the slide of the selected frame (`TOILE-UI-468`). The
/// view resolves the selection, so this id emits no command of its own.
pub const PRESENT_FROM: StaticKey<Commands> = StaticKey::<Commands>::new("toile.present.from");
/// Start the show with the presenter view in a window of its own
/// (`TOILE-UI-487`). The view resolves it.
pub const PRESENT_VIEW: StaticKey<Commands> = StaticKey::<Commands>::new("toile.present.view");
/// Turn whether the next show starts live, as the switch in the menu of
/// Present does (`TOILE-UI-583`). A phone draws no such menu. The page
/// resolves it, since it alone holds the choice.
pub const PRESENT_LIVE: StaticKey<Commands> = StaticKey::<Commands>::new("toile.present.live");
/// Open the deck panel: the surface that adds a frame to the presentation,
/// reorders it and removes it (`TOILE-FEAT-026`). A UI-only intent, like
/// [`COMMENTS`]: the panel is chrome, and the board keeps no open flag.
pub const DECK: StaticKey<Commands> = StaticKey::<Commands>::new("toile.present.deck");
/// Bring a file onto the board through a picker (`TOILE-IO-020`). A UI-only
/// intent: the launcher owns the file dialog, and the board learns of the file
/// only once its bytes are read.
pub const IMPORT_FILE: StaticKey<Commands> = StaticKey::<Commands>::new("toile.file.import");
/// Put a web page on the board (`TOILE-087`). A UI-only intent: the shell owns
/// the dialog that takes the address. The board learns of it only once the
/// address has passed its rule.
pub const EMBED_WEB: StaticKey<Commands> = StaticKey::<Commands>::new("toile.file.embed_web");
/// Put another Ambre document on the board (`TOILE-086`). A UI-only intent for
/// the same reason: only the launcher knows which documents this user may open,
/// so only it can offer the list.
pub const EMBED_DOC: StaticKey<Commands> = StaticKey::<Commands>::new("toile.file.embed_doc");
/// Put a picture on the board through a picker of pictures alone
/// (`CHROME-290`). A UI-only intent, like [`IMPORT_FILE`]: the board learns of
/// the picture only once its bytes are read, and places it as an import.
pub const INSERT_PICTURE: StaticKey<Commands> = StaticKey::<Commands>::new("toile.insert.picture");
/// Add a slide after the current one (`TOILE-UI-551`). The view resolves the
/// current slide from the selection, so this id emits no command of its own.
pub const NEW_SLIDE: StaticKey<Commands> = StaticKey::<Commands>::new("toile.insert.slide");
/// Put a chart in the middle of the view (`TOILE-UI-613`). The view knows its
/// own middle, so this id emits no command of its own.
pub const INSERT_CHART: StaticKey<Commands> = StaticKey::<Commands>::new("toile.insert.chart");
/// Copy the selected chart as a picture (`CHART-048`).
pub const COPY_CHART_PICTURE: StaticKey<Commands> =
    StaticKey::<Commands>::new("toile.chart.copy_picture");
/// Save the selected chart as a picture (`CHART-048`).
pub const SAVE_CHART_PICTURE: StaticKey<Commands> =
    StaticKey::<Commands>::new("toile.chart.save_picture");
/// The two pictures of a chart, in the order the panel and the menu show them.
pub const CHART_PICTURES: [StaticKey<Commands>; 2] = [COPY_CHART_PICTURE, SAVE_CHART_PICTURE];
/// Put a link on the selected element (`TOILE-066`). A UI-only intent: the
/// shell owns the chooser, because two of the three targets are things only it
/// can offer. Those are an address it validates like an embed's, and the
/// documents this user may open.
pub const LINK_SET: StaticKey<Commands> = StaticKey::<Commands>::new("toile.object.link_set");
/// Take the link off the selected element (`TOILE-066`). Resolves through the
/// same intent as the chooser, carrying no target.
pub const LINK_CLEAR: StaticKey<Commands> = StaticKey::<Commands>::new("toile.object.link_clear");
/// Take the board out as an SVG document (`TOILE-IO-021`). Resolves to a board
/// command: the Logic thread holds the board and serializes it.
pub const EXPORT_SVG: StaticKey<Commands> = StaticKey::<Commands>::new("toile.file.export_svg");
/// Take the whole board out as a PNG image (`toile-import-export`). Resolves
/// to a board command: the Logic thread records the page, and the converter
/// thread rasterizes it (`TOILE-IO-017`).
pub const EXPORT_PNG: StaticKey<Commands> = StaticKey::<Commands>::new("toile.file.export_png");
/// Take the deck out as a PDF, one page per slide (`TOILE-IO-029`). Resolves to
/// a board command, like [`EXPORT_SVG`], but the render walk runs on the Logic
/// thread rather than in the board's own state. The pages are drawn, not
/// serialized, and the base font faces live there.
pub const EXPORT_PDF: StaticKey<Commands> = StaticKey::<Commands>::new("toile.file.export_pdf");
/// Take the deck out as a PowerPoint file, one slide per slide
/// (`TOILE-IO-126`). Resolves to a board command: the board maps itself onto
/// the deck, and the Office converter module writes the package.
pub const EXPORT_PPTX: StaticKey<Commands> = StaticKey::<Commands>::new("toile.file.export_pptx");
/// Take the board out as a showcase page, readable by anyone who holds the
/// file (`TOILE-IO-138`). Resolves to a board command, like [`EXPORT_SVG`].
/// The page leaves the encryption boundary, so its label says so before the
/// click (`TOILE-IO-096`).
pub const EXPORT_SHOWCASE: StaticKey<Commands> =
    StaticKey::<Commands>::new("toile.file.export_showcase");
/// Write the whole board to a native `.ambre` file (`ambre-spec-docfile.md`).
/// Unlike the two exports above it drops nothing: the payload **is** the
/// document (`DOCFILE-001`). Unlike them it is also plaintext, which is why its
/// own label says so (`DOCFILE-009`). Resolves to a board command the Logic
/// thread serves, because the container's header carries the document's identity
/// and the board does not know it.
pub const SAVE_FILE: StaticKey<Commands> = StaticKey::<Commands>::new("toile.file.save_file");
/// Write the whole board to a native `.ambre` file **sealed under a
/// passphrase** (`ambre-spec-docfile.md section 5`). The same file as
/// [`SAVE_FILE`], encrypted. A UI-only intent, because the user types the
/// passphrase into a dialog the launcher owns and no `StaticKey<Commands>` carries it.
pub const SAVE_SEALED_FILE: StaticKey<Commands> =
    StaticKey::<Commands>::new("toile.file.save_sealed_file");

/// Every id this module introduces (not shared with `ui::menu`). Used by the
/// view to recognise the ids it must resolve locally, and by tests.
pub const MENU_BAR_COMMANDS: &[StaticKey<Commands>] = &[
    UNDO,
    REDO,
    ZOOM_IN,
    ZOOM_OUT,
    ZOOM_RESET,
    ZOOM_FIT,
    ZOOM_TO_SELECTION,
    POINTER_AUTO,
    POINTER_MOUSE,
    POINTER_TRACKPAD,
    GRID,
    SNAP,
    COMMENTS,
    PRESENT,
    DECK,
    IMPORT_FILE,
    EMBED_WEB,
    EMBED_DOC,
    INSERT_PICTURE,
    NEW_SLIDE,
    INSERT_CHART,
    COPY_CHART_PICTURE,
    SAVE_CHART_PICTURE,
    LINK_SET,
    LINK_CLEAR,
    EXPORT_SVG,
    EXPORT_PNG,
    EXPORT_PDF,
    EXPORT_PPTX,
    EXPORT_SHOWCASE,
    SAVE_FILE,
    SAVE_SEALED_FILE,
];

/// The direct board command an id of this module emits, if any. Undo / Redo and the
/// presentation entry point resolve to a `ToileCommand` independent of the
/// selection or local transform. The zoom ids are local-transform intents and
/// return `None` (serviced by the view). Pure, so the wiring is host-tested.
pub fn menu_bar_edit(id: StaticKey<Commands>) -> Option<ToileCommand> {
    match id {
        UNDO => Some(ToileCommand::Undo),
        REDO => Some(ToileCommand::Redo),
        // Enter presentation (focus) mode; the presenter overlay / playback
        // controls of toile-presentation will layer on the resulting
        // PresentModeChanged signal later.
        PRESENT => Some(ToileCommand::EnterPresent),
        // The board is on the Logic thread, so the serialization is too. The
        // bytes come back as an event the view hands to the browser
        // (`TOILE-IO-085`).
        EXPORT_SVG => Some(ToileCommand::export(ToileExport::Svg)),
        EXPORT_PNG => Some(ToileCommand::export(ToileExport::Png(PngScope::Board))),
        EXPORT_PDF => Some(ToileCommand::export(ToileExport::Pdf)),
        EXPORT_PPTX => Some(ToileCommand::export(ToileExport::Pptx)),
        EXPORT_SHOWCASE => Some(ToileCommand::export(ToileExport::Showcase)),
        SAVE_FILE => Some(ToileCommand::export(ToileExport::Ambre)),
        _ => None,
    }
}

/// What the row `PDF (.pdf)...` asks before it writes the file
/// (`CHROME-303`, `TOILE-IO-198`). The deck decides each page, so the dialog
/// states what the file holds and asks nothing (`TOILE-IO-039`,
/// `TOILE-IO-040`, `TOILE-IO-043`).
#[must_use]
pub fn pdf_options() -> ambre_commands::options::OptionsAsk<ToileCommand> {
    ambre_commands::options::OptionsAsk {
        title: ambre_commands::words!("Export as PDF"),
        notes: vec![
            ambre_commands::words!(
                "The file holds one page per slide, in the order of the presentation."
            ),
            ambre_commands::words!("A board with no slide prints on one page."),
        ],
        questions: ambre_core::index::IdxVec::new(),
        build: Box::new(|_| Some(ToileCommand::export(ToileExport::Pdf))),
    }
}

/// What a PNG export takes out of the board, as its options dialog offers
/// it (`TOILE-IO-199`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PngChoice {
    /// Every element of the board, inside a margin.
    Board,
    /// The frame selected alone, as its own entry takes it out.
    Frame,
}

/// The choice of the whole board, which the options dialog of the PNG export
/// always offers first.
const PNG_BOARD: ambre_commands::options::Choice<PngChoice> = ambre_commands::options::Choice {
    value: PngChoice::Board,
    words: ambre_commands::words!("The whole board"),
};

/// The scopes the options dialog of the PNG export offers over one lone
/// frame: the board first, then the frame (`TOILE-IO-199`).
pub const PNG_SCOPES: &[ambre_commands::options::Choice<PngChoice>] = &[
    PNG_BOARD,
    ambre_commands::options::Choice {
        value: PngChoice::Frame,
        words: ambre_commands::words!("The selected frame"),
    },
];

/// The scope the options dialog of the PNG export offers when the selection
/// is no lone frame: the board alone (`TOILE-IO-201`).
pub const PNG_BOARD_ALONE: &[ambre_commands::options::Choice<PngChoice>] = &[PNG_BOARD];

/// What the row `PNG image (.png)...` asks before it writes the file
/// (`CHROME-303`, `TOILE-IO-199`): the whole board, or the frame selected
/// alone. The view alone knows the selection. So `frame` takes the frame out
/// through the path of the frame's own entry, and answers the command the
/// shell sends, if any. `frame` is `None` when the selection is no lone
/// frame: the dialog then offers the board alone, so Export always sends
/// an export (`TOILE-IO-201`).
#[must_use]
pub fn png_options(
    frame: Option<Box<dyn Fn() -> Option<ToileCommand>>>,
) -> ambre_commands::options::OptionsAsk<ToileCommand> {
    use ambre_commands::options::{Choice, OptionsAsk, Question, Questions};
    let scopes = if frame.is_some() {
        PNG_SCOPES
    } else {
        PNG_BOARD_ALONE
    };
    OptionsAsk {
        title: ambre_commands::words!("Export as a PNG image"),
        notes: vec![ambre_commands::words!(
            "The image draws two pixels per unit of the board."
        )],
        questions: [Question::of(ambre_commands::words!("Image of"), scopes)]
            .into_iter()
            .collect(),
        build: Box::new(move |answers| {
            match Choice::chosen(
                scopes,
                answers.pick(ambre_core::index::Pos::<Questions>::ZERO),
            )? {
                PngChoice::Board => Some(ToileCommand::export(ToileExport::Png(PngScope::Board))),
                PngChoice::Frame => frame.as_ref().and_then(|f| f()),
            }
        }),
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "menu_bar_tests.rs"]
mod tests;
