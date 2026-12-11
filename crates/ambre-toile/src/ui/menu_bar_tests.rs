use super::*;
use crate::ui::menu;
use ambre_bus::interop::InteropRequest;
use ambre_commands::Home;

/// `TOILE-IO-198`: the row `PDF (.pdf)...` states what the
/// file holds, asks nothing, and sends the deck export.
#[test]
fn the_pdf_options_state_the_pages_and_send_the_deck() {
    let ask = pdf_options();
    assert!(ask.questions.is_empty());
    assert!(
        ask.notes
            .iter()
            .any(|n| n.en.contains("one page per slide"))
    );
    assert_eq!(
        format!("{:?}", ask.default_command()),
        format!("{:?}", menu_bar_edit(EXPORT_PDF))
    );
}

/// The rule the owner replaced. The row `PNG image (.png)...` offers
/// the whole board first, then the frame selected alone. The board
/// sends the board export, and the frame takes the path it is given.
#[test]
fn the_png_options_offer_the_board_then_the_frame() {
    use ambre_commands::options::Answers;
    use ambre_core::index::Pos;
    let ask = png_options(Some(Box::new(|| Some(ToileCommand::Undo))));
    let labels: Vec<&str> = ask
        .questions
        .iter()
        .flat_map(|q| q.choices.iter().map(|w| w.en))
        .collect();
    assert_eq!(labels, ["The whole board", "The selected frame"]);
    assert_eq!(
        format!("{:?}", ask.default_command()),
        format!("{:?}", menu_bar_edit(EXPORT_PNG))
    );
    let mut answers = Answers::first(&ask.questions);
    answers.set(Pos::ZERO, Pos::new(1));
    assert!(matches!((ask.build)(&answers), Some(ToileCommand::Undo)));
}

/// `TOILE-IO-201`: with no lone frame selected, the dialog offers the
/// whole board alone, and its default answer sends the board export.
#[test]
fn with_no_lone_frame_the_png_options_offer_the_board_alone() {
    let ask = png_options(None);
    let labels: Vec<&str> = ask
        .questions
        .iter()
        .flat_map(|q| q.choices.iter().map(|w| w.en))
        .collect();
    assert_eq!(labels, ["The whole board"]);
    assert_eq!(
        format!("{:?}", ask.default_command()),
        format!("{:?}", menu_bar_edit(EXPORT_PNG))
    );
    assert!(ask.default_command().is_some(), "Export sends the board");
}

/// The home region the board's table gives `id`, or `None` for an id it
/// does not describe.
fn home_of(id: StaticKey<Commands>) -> Option<Home> {
    ambre_commands::find(crate::ui::commands::COMMANDS, id).map(|c| c.home)
}

/// `TOILE-UI-122`: the board homes commands in the Ambre menu and in the
/// avatar menu, so neither header menu of a board opens empty.
#[test]
fn the_board_homes_commands_in_the_ambre_and_avatar_menus() {
    for region in [Home::AmbreMenu, Home::AvatarMenu] {
        assert!(
            crate::ui::commands::COMMANDS
                .iter()
                .any(|c| c.home == region),
            "the board homes nothing in {region:?}"
        );
    }
}

/// `TOILE-UI-418` (`ambre-spec-docfile.md section 4`): the save gesture
/// exists, it lives in the Ambre menu, and it resolves to the board command
/// the Logic thread serves.
#[test]
fn the_ambre_menu_offers_the_native_file_and_resolves_it() {
    assert_eq!(home_of(SAVE_FILE), Some(Home::AmbreMenu));
    assert_eq!(home_of(SAVE_SEALED_FILE), Some(Home::AmbreMenu));
    assert!(matches!(
        menu_bar_edit(SAVE_FILE),
        Some(ToileCommand::Interop(InteropRequest::Export(
            ToileExport::Ambre
        )))
    ));
}

/// `TOILE-UI-018`: no two ids this module introduces are equal.
#[test]
fn menu_bar_ids_are_distinct() {
    let mut ids: Vec<&str> = MENU_BAR_COMMANDS.iter().map(|c| c.as_str()).collect();
    ids.sort_unstable();
    let len = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), len, "duplicate command id");
}

/// `TOILE-UI-121`: no id this module introduces is also a context-menu
/// id. A command both surfaces reach reuses the context constant. It is
/// one command reached two ways, never a second id with the same name.
#[test]
fn no_bar_id_is_also_a_context_id() {
    for id in MENU_BAR_COMMANDS {
        assert!(
            !menu::COMMANDS.iter().any(|c| c.as_str() == id.as_str()),
            "{id:?} is declared by both surfaces"
        );
    }
}

/// `TOILE-UI-123`: the five zoom actions live in the status bar, beside
/// the zoom chip that shows the percentage.
#[test]
fn the_zoom_actions_home_in_the_status_bar() {
    for id in [ZOOM_IN, ZOOM_OUT, ZOOM_RESET, ZOOM_FIT, ZOOM_TO_SELECTION] {
        assert_eq!(home_of(id), Some(Home::StatusBar), "{id:?}");
    }
}

/// `TOILE-UI-124`, `TOILE-UI-364`: undo and redo live in the Ambre menu,
/// and cut, copy and paste in the context menu under the context menu's
/// own ids. Select all is a command of the context panel.
#[test]
fn undo_and_redo_home_in_the_ambre_menu_and_the_clipboard_in_the_context_menu() {
    assert_eq!(home_of(UNDO), Some(Home::AmbreMenu));
    assert_eq!(home_of(REDO), Some(Home::AmbreMenu));
    for id in [menu::CUT, menu::COPY, menu::PASTE] {
        assert_eq!(home_of(id), Some(Home::ContextMenu), "{id:?}");
    }
    assert_eq!(home_of(menu::SELECT_ALL), Some(Home::ContextPanel));
}

/// `TOILE-UI-155`: the presentation entry asks for presentation mode with
/// focus.
#[test]
fn present_entry_emits_enter_present() {
    // `ToileCommand` is not `PartialEq`, so match on the shape instead.
    assert!(matches!(
        menu_bar_edit(PRESENT),
        Some(ToileCommand::EnterPresent {
            focus: PresentFocus::Focus
        })
    ));
}

#[test]
fn undo_redo_map_to_edits() {
    assert!(matches!(menu_bar_edit(UNDO), Some(ToileCommand::Undo)));
    assert!(matches!(menu_bar_edit(REDO), Some(ToileCommand::Redo)));
}

#[test]
fn zoom_ids_are_view_local() {
    for id in [ZOOM_IN, ZOOM_OUT, ZOOM_RESET, ZOOM_FIT, ZOOM_TO_SELECTION] {
        assert!(menu_bar_edit(id).is_none(), "{id:?} should be view-local");
    }
}

/// The exports are board commands, not view-local intents: the document
/// lives on the Logic thread, and so does everything that serializes it.
/// Each lives in the Ambre menu. The PowerPoint entry is the gesture of
/// `TOILE-IO-126`.
#[test]
fn the_exports_home_in_the_ambre_menu_and_resolve_to_board_commands() {
    for id in [EXPORT_SVG, EXPORT_PNG, EXPORT_PDF, EXPORT_PPTX] {
        assert_eq!(home_of(id), Some(Home::AmbreMenu), "{id:?}");
    }
    assert!(matches!(
        menu_bar_edit(EXPORT_PPTX),
        Some(ToileCommand::Interop(InteropRequest::Export(
            ToileExport::Pptx
        )))
    ));
    assert!(matches!(
        menu_bar_edit(EXPORT_SVG),
        Some(ToileCommand::Interop(InteropRequest::Export(
            ToileExport::Svg
        )))
    ));
    assert!(matches!(
        menu_bar_edit(EXPORT_PDF),
        Some(ToileCommand::Interop(InteropRequest::Export(
            ToileExport::Pdf
        )))
    ));
}

/// `TOILE-IO-104`, `TOILE-IO-191`: an export reads the board and writes
/// nothing, so the role gate must let a read-only viewer take a copy out.
#[test]
fn exports_are_not_mutating() {
    assert!(!ToileCommand::export(ToileExport::Svg).is_mutating());
    assert!(!ToileCommand::export(ToileExport::Pdf).is_mutating());
    assert!(!ToileCommand::export(ToileExport::Pptx).is_mutating());
    assert!(!ToileCommand::export(ToileExport::Showcase).is_mutating());
    assert!(!ToileCommand::export(ToileExport::Png(PngScope::Board)).is_mutating());
}

/// `TOILE-IO-096`: the Ambre menu offers the showcase page, and the entry
/// resolves to its own board command, never to another export's.
#[test]
fn the_ambre_menu_offers_the_showcase_page_as_its_own_gesture() {
    assert_eq!(home_of(EXPORT_SHOWCASE), Some(Home::AmbreMenu));
    assert!(matches!(
        menu_bar_edit(EXPORT_SHOWCASE),
        Some(ToileCommand::Interop(InteropRequest::Export(
            ToileExport::Showcase
        )))
    ));
}

/// `TOILE-IO-192`: the Ambre menu offers the board's image, and the entry
/// resolves to the board command the Logic thread serves.
#[test]
fn the_ambre_menu_offers_the_board_as_png() {
    assert_eq!(home_of(EXPORT_PNG), Some(Home::AmbreMenu));
    assert!(matches!(
        menu_bar_edit(EXPORT_PNG),
        Some(ToileCommand::Interop(InteropRequest::Export(
            ToileExport::Png(PngScope::Board)
        )))
    ));
}

/// The two placement entries are UI-only intents (`TOILE-086`,
/// `TOILE-087`). The shell owns the dialog, and the board is handed the
/// answer, an address or a document, never the gesture. Each inserts an
/// object, so it lives in the creation bar.
#[test]
fn the_placement_entries_are_shell_intents() {
    for id in [EMBED_WEB, EMBED_DOC] {
        assert_eq!(home_of(id), Some(Home::CreationBar), "{id:?}");
        assert!(
            menu_bar_edit(id).is_none(),
            "{id:?} must resolve in the shell, not to a board command"
        );
    }
}

/// `TOILE-UI-417`: the link chooser is a shell intent for the same reason
/// the embed entries are: the shell owns the dialog. Clearing is not -- it
/// names no target, so the view sends it straight to the board. Both act
/// on the selection, so both live in the context panel.
#[test]
fn the_link_entries_home_in_the_context_panel() {
    assert_eq!(home_of(LINK_SET), Some(Home::ContextPanel));
    assert_eq!(home_of(LINK_CLEAR), Some(Home::ContextPanel));
    assert!(
        menu_bar_edit(LINK_SET).is_none(),
        "the chooser resolves in the shell"
    );
    assert!(
        menu_bar_edit(LINK_CLEAR).is_none(),
        "clearing needs the selection, which an id does not carry"
    );
}

/// `TOILE-UI-125`: the group, z-order and lock commands live in the
/// context panel, under the ids the context menu emits.
#[test]
fn the_group_order_and_lock_commands_home_in_the_context_panel() {
    for id in [
        menu::GROUP,
        menu::UNGROUP,
        menu::BRING_FRONT,
        menu::FORWARD,
        menu::BACKWARD,
        menu::SEND_BACK,
        menu::LOCK,
        menu::UNLOCK,
    ] {
        assert_eq!(home_of(id), Some(Home::ContextPanel), "{id:?}");
    }
}

/// `TOILE-UI-355`, `TOILE-UI-375`: the six alignments and the two
/// distributions live in the context panel. Each resolves against the
/// selection rather than to a direct board command.
#[test]
fn the_align_entries_home_in_the_context_panel() {
    for id in [
        menu::ALIGN_LEFT,
        menu::ALIGN_HCENTER,
        menu::ALIGN_RIGHT,
        menu::ALIGN_TOP,
        menu::ALIGN_VCENTER,
        menu::ALIGN_BOTTOM,
        menu::DISTRIBUTE_H,
        menu::DISTRIBUTE_V,
    ] {
        assert_eq!(home_of(id), Some(Home::ContextPanel), "{id:?}");
        assert!(
            menu_bar_edit(id).is_none(),
            "{id:?} needs the selection an id does not carry"
        );
    }
}
