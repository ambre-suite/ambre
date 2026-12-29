//! What each entry of a board does, from the press to the board.
//!
//! Each test starts from the real control, menu entry or key. It ends on what
//! the board shows, or on the file it asks for.

use super::page::{Picker, texts};
use super::toile_page::{Page, middle};
use ambre_bus::interop::InteropRequest;
use ambre_chrome::commands::ModifierKeys;
use ambre_core::ThreadState;
use ambre_draw::Rect;
use ambre_toile::message::{
    CommentAnchor, DisplayElement, DisplayGeom, LinkTarget, ToileCommand, ToileExport,
};
use leptos::prelude::*;
use wasm_bindgen_test::wasm_bindgen_test;

/// A place that shows an entry of the board.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    Menu,
    Panel,
    Bar,
    Palette,
}
use Place::{Bar, Menu, Palette, Panel};

/// Press the entry `label` at `place`, over the selected rectangles `picked`.
async fn run(page: &mut Page, place: Place, picked: &[usize], label: &str) {
    match place {
        Menu => page.choose_over(picked[0], label).await,
        Panel => {
            let button = format!(".ambre-action[aria-label='{label}']");
            page.press_on(&button).await;
        }
        Bar => {
            let button = format!(".ambre-selbar [aria-label='{label}']");
            page.press_on(&button).await;
        }
        Palette => page.choose_in_palette(label).await,
    }
}

/// `TOILE-UI-575`: each entry that changes a selection does so from each place
/// that shows it. One undo gives the board back.
#[wasm_bindgen_test]
async fn each_entry_acts_from_each_place_that_shows_it() {
    let everywhere: &[Place] = &[Menu, Panel, Bar, Palette];
    let no_bar: &[Place] = &[Menu, Panel, Palette];
    let no_menu: &[Place] = &[Panel, Palette];
    let cases: [(&[usize], &str, &str, &[Place]); 8] = [
        (&[0, 1], "Duplicate", "abcAB", everywhere),
        (&[0, 1], "Delete", "c", everywhere),
        (&[0], "Bring to front", "bca", everywhere),
        (&[2], "Send to back", "cab", no_bar),
        (&[0], "Bring forward", "bac", no_menu),
        (&[2], "Send backward", "acb", no_menu),
        (&[0, 1], "Group", "a+b+c", no_bar),
        (&[0, 1], "Lock", "a*b*c", everywhere),
    ];
    let mut page = Page::open().await;
    for (picked, label, after, places) in cases {
        for &place in places {
            page.select_shapes(picked).await;
            run(&mut page, place, picked, label).await;
            assert_eq!(page.board(), after, "{label} in {place:?}");
            page.press_key("z", ModifierKeys::PRIMARY).await;
            assert_eq!(page.board(), "abc", "one undo of {label} in {place:?}");
        }
    }
}

/// `TOILE-UI-575`: Ungroup and Unlock give the board back, from each place
/// that shows them.
#[wasm_bindgen_test]
async fn a_group_and_a_lock_come_off_from_each_place_that_shows_it() {
    let cases: [(&str, &str, &str, &[Place]); 2] = [
        ("Group", "a+b+c", "Ungroup", &[Menu, Panel, Palette]),
        ("Lock", "a*b*c", "Unlock", &[Menu, Panel, Bar, Palette]),
    ];
    let mut page = Page::open().await;
    for (act, held, back, places) in cases {
        for &place in places {
            page.select_shapes(&[0, 1]).await;
            run(&mut page, Palette, &[0, 1], act).await;
            assert_eq!(page.board(), held);
            run(&mut page, place, &[0, 1], back).await;
            assert_eq!(page.board(), "abc", "{back} in {place:?}");
        }
    }
}

/// `TOILE-UI-575`: each alignment puts one edge or the centre of the three
/// rectangles on one line, and each distribution leaves equal gaps.
#[wasm_bindgen_test]
async fn each_alignment_acts_from_each_place_that_shows_it() {
    type Line = fn(Rect) -> f64;
    let cases: [(&str, Line); 6] = [
        ("Align left", |r| r.x0),
        ("Align horizontal centres", |r| r.center().x),
        ("Align right", |r| r.x1),
        ("Align top", |r| r.y0),
        ("Align vertical centres", |r| r.center().y),
        ("Align bottom", |r| r.y1),
    ];
    let mut page = Page::open().await;
    let boxes = |page: &Page| -> Vec<Rect> { page.elements().iter().map(|e| e.bounds).collect() };
    let start = boxes(&page);
    for place in [Menu, Panel, Palette] {
        for (label, line) in cases {
            page.select_shapes(&[0, 1, 2]).await;
            run(&mut page, place, &[0], label).await;
            let lines: Vec<f64> = boxes(&page).into_iter().map(line).collect();
            assert_eq!(lines, [lines[0]; 3], "{label} in {place:?}");
            page.press_key("z", ModifierKeys::PRIMARY).await;
            assert_eq!(boxes(&page), start, "one undo of {label}");
        }
        for (label, span) in [
            (
                "Distribute horizontally",
                (|r| (r.x0, r.x1)) as fn(Rect) -> (f64, f64),
            ),
            ("Distribute vertically", |r| (r.y0, r.y1)),
        ] {
            page.select_shapes(&[0, 1, 2]).await;
            run(&mut page, place, &[0], label).await;
            let mut spans: Vec<_> = boxes(&page).into_iter().map(span).collect();
            spans.sort_by(|a, b| a.0.total_cmp(&b.0));
            let gaps = [spans[1].0 - spans[0].1, spans[2].0 - spans[1].1];
            assert!((gaps[0] - gaps[1]).abs() < 1e-9, "{label}: {gaps:?}");
            assert_ne!(boxes(&page), start, "{label} in {place:?}");
            page.press_key("z", ModifierKeys::PRIMARY).await;
        }
    }
}

/// `TOILE-UI-081`, `TOILE-UI-300`, `TOILE-FEAT-067`: an emoji of the palette
/// lands on each selected element, and the same entry takes it off each.
#[wasm_bindgen_test]
async fn a_reaction_lands_on_the_selection_and_comes_off() {
    let mut page = Page::open().await;
    let on = |page: &Page| page.shown.as_ref().map_or(0, |shown| shown.reactions.len());
    for emoji in [
        "React: thumbs up",
        "React: heart",
        "React: check",
        "React: celebrate",
    ] {
        page.select_shapes(&[0, 1]).await;
        page.choose_in_palette(emoji).await;
        assert_eq!(on(&page), 2, "{emoji}");
        page.choose_in_palette(emoji).await;
        assert_eq!(on(&page), 0, "{emoji} a second time");
    }
}

/// `TOILE-UI-575`: Undo and Redo of the palette walk the edits of the board.
#[wasm_bindgen_test]
async fn undo_and_redo_of_the_palette_walk_the_edits() {
    let mut page = Page::open().await;
    page.select_shapes(&[0]).await;
    page.choose_in_palette("Delete").await;
    assert_eq!(page.board(), "bc");
    page.choose_in_palette("Undo").await;
    assert_eq!(page.board(), "abc");
    page.choose_in_palette("Redo").await;
    assert_eq!(page.board(), "bc");
}

/// `CHROME-713`: Undo and Redo of the header walk the edits of the board. Each
/// is off while the history holds no step for it.
#[wasm_bindgen_test]
async fn undo_and_redo_of_the_header_walk_the_board() {
    const UNDO: &str = ".ambre-header-history [aria-label='Undo']";
    const REDO: &str = ".ambre-header-history [aria-label='Redo']";
    let mut page = Page::open().await;
    let off = |selector: &str| super::page::el(selector).has_attribute("disabled");
    page.select_shapes(&[0]).await;
    page.choose_in_palette("Delete").await;
    assert!(!off(UNDO) && off(REDO));
    page.press_on(UNDO).await;
    assert_eq!(page.board(), "abc");
    assert!(!off(REDO));
    page.press_on(REDO).await;
    assert_eq!(page.board(), "bc");
    assert!(off(REDO));
}

/// The one file the page asked for since the last call.
fn asked(page: &mut Page) -> ToileExport {
    let acts = page.acts();
    let [ToileCommand::Interop(InteropRequest::Export(export))] = acts.as_slice() else {
        panic!("one export, not {acts:?}");
    };
    export.clone()
}

/// `TOILE-IO-021`, `TOILE-IO-018`, `TOILE-IO-126`, `TOILE-IO-192`,
/// `TOILE-IO-029`: each entry of the Export menu asks for its own file, and the
/// board stays as it is. An entry with options asks them first.
#[wasm_bindgen_test]
async fn each_export_entry_asks_for_its_file() {
    let mut page = Page::open().await;
    for (row, palette, kind) in [
        ("SVG image", "Export as SVG", "Svg"),
        ("PowerPoint", "Export deck as PowerPoint", "Pptx"),
        ("Showcase page", "Export a showcase page", "Showcase"),
        ("PNG image", "Export board as PNG", "Png(Board)"),
        ("PDF", "Export deck as PDF", "Pdf"),
    ] {
        for from_menu in [true, false] {
            if from_menu {
                page.press_on(".ambre-brand .ambre-header-menu-button")
                    .await;
                page.press_on(".ambre-menu-export").await;
                page.press_labelled(".ambre-export-row", row).await;
            } else {
                page.choose_in_palette(palette).await;
            }
            if kind.starts_with('P') && kind != "Pptx" {
                assert!(page.acts().is_empty(), "{row} asks its options first");
                page.press_on("dialog[open] .ambre-options-export").await;
            }
            assert_eq!(format!("{:?}", asked(&mut page)), kind);
        }
    }
    assert_eq!(page.board(), "abc");
}

/// `TOILE-IO-085`: the save entry of the palette asks for the native file. The
/// answer reaches the user, and the board stays.
#[wasm_bindgen_test]
async fn the_save_entry_asks_for_the_native_file() {
    let mut page = Page::open().await;
    page.choose_in_palette("Save to a file").await;
    assert_eq!(format!("{:?}", asked(&mut page)), "Ambre");
    page.choose_in_palette("Export as SVG").await;
    let told = texts(".ambre-toast-message");
    assert!(told.iter().any(|t| t == "Exported board.svg"), "{told:?}");
    assert_eq!(page.board(), "abc");
}

/// `TOILE-IO-098`: the import entry opens the picker on the formats the board
/// reads, and the file it answers reaches the board.
#[wasm_bindgen_test]
async fn the_import_entry_sends_the_file_of_its_picker() {
    let picture = b"<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'><rect width='9' height='9'/></svg>";
    for from_menu in [true, false] {
        let mut page = Page::open().await;
        let picker = Picker::named("shape.svg", picture);
        if from_menu {
            page.press_on(".ambre-brand .ambre-header-menu-button")
                .await;
            page.press_on(".ambre-menu-import").await;
        } else {
            page.choose_in_palette("Import a file...").await;
        }
        page.settle_later().await;
        assert!(picker.accept().contains(".svg"), "{}", picker.accept());
        let acts = page.acts();
        assert!(
            matches!(&acts[..], [ToileCommand::Interop(InteropRequest::Import(file))]
                if file.data.as_bytes() == picture),
            "{acts:?}"
        );
    }
}

/// `TOILE-UI-157`, `TOILE-UI-158`: the zoom entries of the status bar and of
/// the palette move the camera, and write nothing.
#[wasm_bindgen_test]
async fn the_zoom_entries_move_the_camera() {
    let mut page = Page::open().await;
    let zoom = |page: &Page| page.toile.zoom.get_untracked().get();
    page.press_on(".statusbar-zoom-btn").await;
    page.press_labelled(".statusbar-zoom-item", "200%").await;
    assert_eq!(zoom(&page), 2.0);
    page.choose_in_palette("Zoom out").await;
    assert!(zoom(&page) < 2.0);
    page.choose_in_palette("Zoom in").await;
    assert_eq!(zoom(&page), 2.0);
    page.choose_in_palette("Zoom to 100%").await;
    assert_eq!(zoom(&page), 1.0);
    page.press_on(".statusbar-zoom-btn").await;
    page.press_labelled(".statusbar-zoom-item", "Fit to window")
        .await;
    let fit = zoom(&page);
    assert_ne!(fit, 1.0);
    page.select_shapes(&[]).await;
    page.choose_in_palette("Zoom to 100%").await;
    page.select_shapes(&[0]).await;
    page.choose_in_palette("Zoom to selection").await;
    assert!(zoom(&page) > fit, "one rectangle fills more");
    assert!(page.acts().is_empty(), "a zoom writes nothing");
}

/// `TOILE-UI-107`, `TOILE-UI-053`, `TOILE-UI-106`: the band counts the board,
/// then the selection a press makes, with its box.
#[wasm_bindgen_test]
async fn the_band_follows_the_selection() {
    let mut page = Page::open().await;
    page.select_shapes(&[]).await;
    assert_eq!(texts(".statusbar-stats .stat"), ["3 items"]);
    page.select_shapes(&[0, 1]).await;
    let [count, bounds] = &texts(".statusbar-stats .stat")[..] else {
        panic!("a count and a box");
    };
    assert_eq!(count, "2 selected");
    assert!(
        bounds.contains("-275") && bounds.contains("300"),
        "{bounds}"
    );
}

/// `TOILE-087`: the dialog of the creation bar and of the palette places the
/// page it was given.
#[wasm_bindgen_test]
async fn the_web_dialog_places_its_page() {
    for from_bar in [true, false] {
        let mut page = Page::open().await;
        if from_bar {
            page.press_labelled(".ambre-menu-item", "Embed a web page...")
                .await;
        } else {
            page.choose_in_palette("Embed a web page...").await;
        }
        page.type_in("dialog[open] input[type=url]", "example.com")
            .await;
        page.press_labelled("dialog[open] button", "Embed").await;
        let placed = page.elements().into_iter().any(|e| match e.geom {
            DisplayGeom::Embed(Some(address)) => address.as_str() == "https://example.com",
            _ => false,
        });
        assert!(placed, "from the bar: {from_bar}");
    }
}

/// `TOILE-066`: the link dialog links the selected element, and the remove
/// entry takes the link off. Each is one undo.
#[wasm_bindgen_test]
async fn the_link_entries_set_and_clear_a_link() {
    let mut page = Page::open().await;
    let link = |page: &Page| page.elements()[0].link.clone();
    page.select_shapes(&[0]).await;
    page.choose_in_palette("Link...").await;
    page.type_in("dialog[open] input[type=url]", "example.com")
        .await;
    page.press_labelled("dialog[open] button", "Link").await;
    assert!(
        matches!(link(&page), Some(LinkTarget::Url(_))),
        "{:?}",
        link(&page)
    );
    page.choose_in_palette("Remove link").await;
    assert!(link(&page).is_none());
    page.press_key("z", ModifierKeys::PRIMARY).await;
    assert!(link(&page).is_some(), "one undo of the removal");
    page.press_key("z", ModifierKeys::PRIMARY).await;
    assert!(link(&page).is_none(), "one undo of the link");
}

/// `TOILE-IO-098`: a file of a type no converter reads is refused by name, and
/// nothing reaches the board.
#[wasm_bindgen_test]
async fn a_file_of_a_type_the_board_cannot_read_is_refused_by_name() {
    let mut page = Page::open().await;
    let _picker = Picker::named("song.mp3", b"ID3");
    page.choose_in_palette("Import a file...").await;
    page.settle_later().await;
    let told = texts(".ambre-toast-message");
    assert_eq!(told, ["The board cannot read song.mp3"]);
    assert!(page.acts().is_empty());
}

/// `TOILE-IO-225`: the picker offers a presentation and a JSON export, and the
/// board takes each from a browser that names no type for it.
#[wasm_bindgen_test]
async fn a_file_the_browser_names_no_type_for_is_read_by_its_extension() {
    for name in ["deck.pptx", "deck.ODP", "board.json", "shape.svg"] {
        let mut page = Page::open().await;
        let _picker = Picker::named(name, b"content");
        page.choose_in_palette("Import a file...").await;
        page.settle_later().await;
        assert_eq!(page.acts().len(), 1, "{name}");
    }
}

/// `TOILE-UI-576`: the comments of the board open from its panel and from the
/// palette, and opening them writes nothing.
#[wasm_bindgen_test]
async fn the_comments_open_from_the_panel_and_the_palette() {
    for from_panel in [true, false] {
        let mut page = Page::open().await;
        page.select_shapes(&[]).await;
        let open = |page: &Page| page.toile.comments.panel.get_untracked().is_open();
        assert!(!open(&page));
        if from_panel {
            page.press_labelled(".ambre-ctx-section button", "Comments")
                .await;
        } else {
            page.choose_in_palette("Comments").await;
        }
        assert!(open(&page), "from the panel: {from_panel}");
        assert!(page.acts().is_empty());
    }
}

/// `TOILE-UI-042`, `TOILE-UI-307`, `TOILE-FEAT-070`: a press of the comment tool
/// opens the composer, and the post leaves an open thread. A press on its pin
/// opens it (`TOILE-UI-082`). The toggle resolves it and reopens it
/// (`TOILE-FEAT-015`). A press on its row brings its anchor to the middle of the
/// view (`TOILE-UI-309`).
#[wasm_bindgen_test]
async fn a_comment_is_dropped_opened_resolved_and_found_again() {
    /// The centre of a pin, from its anchor.
    const PIN: (f64, f64) = (10.0, -10.0);
    let at = (240.0, 180.0);
    let mut page = Page::open().await;
    page.press_key("m", ModifierKeys::NONE).await;
    page.press_board(at).await;
    assert!(page.acts().is_empty(), "the drop writes nothing");
    page.type_in(".ambre-comment-composer-input", "Why here?")
        .await;
    page.press_on(".ambre-comment-composer-post").await;
    let threads = |page: &Page| page.toile.comments.list.get_untracked();
    let thread = threads(&page).pop().expect("a thread");
    assert_eq!(thread.anchor, CommentAnchor::Point(at.into()));
    assert_eq!(
        (thread.preview.as_str(), thread.resolved),
        ("Why here?", ThreadState::Open)
    );

    let opened = |page: &Page| page.toile.comments.open.get_untracked().map(|t| t.id);
    let close = ".ambre-comments-close";
    page.press_key("v", ModifierKeys::NONE).await;
    if page.toile.comments.panel.get_untracked().is_open() {
        page.press_on(close).await;
    }
    assert_eq!(opened(&page), None);
    page.press_board((at.0 + PIN.0, at.1 + PIN.1)).await;
    assert_eq!(opened(&page), Some(thread.id.clone()), "a press on the pin");

    for state in [ThreadState::Resolved, ThreadState::Open] {
        page.press_on(".ambre-comments-resolve").await;
        assert_eq!(threads(&page)[0].resolved, state);
    }

    page.press_on(".ambre-comments-row-btn").await;
    page.settle_later().await;
    page.press_on(close).await;
    page.press_board(PIN).await;
    assert_eq!(opened(&page), Some(thread.id), "the pin in the middle");
}

/// `TOILE-UI-213`: the arrow tool released over the empty board writes nothing.
/// Released over a second rectangle, it links the two.
#[wasm_bindgen_test]
async fn an_arrow_needs_a_second_element() {
    let mut page = Page::open().await;
    for (end, links) in [((0.0, 300.0), 0), (middle(1), 1)] {
        page.press_key("a", ModifierKeys::NONE).await;
        page.drag_board(middle(0), end).await;
        let made = page.acts();
        let arrows = made
            .iter()
            .filter(|c| matches!(c, ToileCommand::CreateConnector { .. }));
        assert_eq!((arrows.count(), made.len()), (links, links), "{made:?}");
    }
}

/// `TOILE-254`: a press on the title of a frame selects it and
/// writes nothing. `TOILE-261`: two presses open its editor on the title, and
/// what a user types there becomes the name of the frame.
#[wasm_bindgen_test]
async fn the_title_of_a_frame_selects_it_and_renames_it() {
    let mut page = Page::open().await;
    page.put_frame((-300.0, 100.0), (400.0, 200.0)).await;
    page.select_shapes(&[]).await;
    let title = (-260.0, 92.0);
    page.press_board(title).await;
    let head = texts(".ambre-ctx-head");
    assert!(head[0].contains("Frame"), "{head:?}");
    assert!(page.acts().is_empty(), "the press writes nothing");
    page.double_press(title).await;
    page.press_key("a", ModifierKeys::PRIMARY).await;
    page.type_in(".ambre-input", "Agenda").await;
    page.press_key("Escape", ModifierKeys::NONE).await;
    let named = |e: &DisplayElement| matches!(&e.geom, DisplayGeom::Frame(t) if t == "Agenda");
    assert!(page.elements().iter().any(named), "{:?}", page.acts());
}

/// `TOILE-099`: "Add to frame", in the menu of a rectangle a frame lies under,
/// makes it a member. One undo takes it out.
#[wasm_bindgen_test]
async fn the_menu_adds_a_shape_to_the_frame_under_it() {
    let mut page = Page::open().await;
    page.put_frame((-300.0, -100.0), (180.0, 160.0)).await;
    let held = |page: &Page| page.elements().iter().filter(|e| e.frame.is_some()).count();
    assert_eq!(held(&page), 0, "a new frame takes nothing");
    // The frame came last, so it lies over the rectangle until it goes back.
    page.press_board((-290.0, -90.0)).await;
    page.press_key("[", ModifierKeys::PRIMARY.with(ModifierKeys::SHIFT))
        .await;
    page.select_shapes(&[0]).await;
    page.choose_over(0, "Add to frame").await;
    assert_eq!(held(&page), 1);
    page.press_key("z", ModifierKeys::PRIMARY).await;
    assert_eq!(held(&page), 0);
}

/// `TOILE-UI-502`: Bold of the panel, with two texts selected and no editor,
/// reaches each whole text. One undo takes both back.
#[wasm_bindgen_test]
async fn bold_of_the_panel_reaches_each_selected_text() {
    let mut page = Page::open().await;
    for index in [0, 1] {
        page.double_press(middle(index)).await;
        page.type_in(".ambre-input", "one").await;
        page.press_key("Escape", ModifierKeys::NONE).await;
    }
    let bold = |page: &Page| {
        let elements = page.elements();
        let of = |e: &&DisplayElement| e.style.font.weight.is_bold();
        elements.iter().filter(of).count()
    };
    assert_eq!(bold(&page), 0);
    page.select_shapes(&[0, 1]).await;
    page.press_on(".ambre-ctx-panel [aria-label='Bold']").await;
    assert_eq!(bold(&page), 2);
    page.press_key("z", ModifierKeys::PRIMARY).await;
    assert_eq!(bold(&page), 0, "one undo");
}

/// `CHROME-704`: a press on the entry of the Ambre menu opens the find panel
/// of a board, which replaces nothing.
#[wasm_bindgen_test]
async fn the_ambre_menu_opens_the_find_panel_of_a_board() {
    let mut page = Page::open().await;
    page.press_on(".ambre-brand .ambre-header-menu-button")
        .await;
    assert_eq!(texts(".ambre-menu-find"), ["Find...Ctrl+F"]);
    page.press_on(".ambre-menu-find").await;
    assert_eq!(texts(".ambre-find-panel").len(), 1);
}

/// `CHROME-718`, `CHROME-719`: the find row of the palette comes last, under
/// the commands that match. A press on it opens the panel on the typed text.
#[wasm_bindgen_test]
async fn the_palette_finds_a_typed_text_on_the_board() {
    let mut page = Page::open().await;
    page.double_press(middle(1)).await;
    page.type_in(".ambre-input", "present day").await;
    page.press_key("Escape", ModifierKeys::NONE).await;
    page.press_key("k", ModifierKeys::PRIMARY).await;
    page.type_in(".ambre-palette-query", "present").await;
    let rows = texts(".ambre-palette-row");
    assert!(rows.len() > 1, "{rows:?}");
    let row = "Find \u{201c}present\u{201d} in the document";
    assert_eq!(rows.last().map(String::as_str), Some(row));
    page.press_labelled(".ambre-palette-row", row).await;
    assert_eq!(texts(".ambre-find-count"), ["1 of 1"]);
}

/// `TOILE-UI-583`: the palette row of the Live switch says the choice it
/// holds, and a press turns it. The next show then starts on that choice.
#[wasm_bindgen_test]
async fn present_live_of_the_palette_sets_the_next_show() {
    let mut page = Page::open().await;
    page.put_frame((-300.0, -100.0), (180.0, 160.0)).await;
    page.choose_in_palette("Start presentation").await;
    assert_eq!(texts(".ambre-presenter-broadcast"), ["Live"]);
    page.press_on(".ambre-presenter-exit").await;
    page.choose_in_palette("Present live: on").await;
    page.press_key("k", ModifierKeys::PRIMARY).await;
    let rows = texts(".ambre-palette-row");
    assert!(rows.iter().any(|r| r.starts_with("Present live: off")));
    page.press_labelled(".ambre-palette-row", "Start presentation")
        .await;
    assert_eq!(texts(".ambre-presenter-broadcast"), ["Private"]);
}

/// `TOILE-UI-434`: a press on the snap toggle of the status bar turns the snap,
/// and a second press turns it back. Neither writes the board.
#[wasm_bindgen_test]
async fn the_snap_toggle_of_the_status_bar_acts_for_this_user_alone() {
    let mut page = Page::open().await;
    page.acts();
    let toggle = ".statusbar-toggle";
    let pressed = || {
        let toggles = super::page::all(toggle).into_iter();
        let mut snap = toggles.filter(|t| t.text_content().unwrap_or_default().contains("Snap"));
        snap.next().unwrap().get_attribute("aria-pressed")
    };
    let before = pressed();
    page.press_labelled(toggle, "Snap").await;
    let turned = pressed();
    assert_ne!(turned, before);
    page.press_labelled(toggle, "Snap").await;
    assert_eq!(pressed(), before);
    assert_ne!(turned, None, "the toggle says its state");
    assert!(page.acts().is_empty(), "the board keeps nothing of it");
}

/// `TOILE-UI-595`: in the text of a shape, Ctrl with Backspace and with Delete
/// each take a word, and Option does on a Mac. The shape stays on the board.
#[wasm_bindgen_test]
async fn ctrl_or_option_takes_a_word_in_the_text_of_a_shape() {
    for held in [ModifierKeys::PRIMARY, ModifierKeys::ALT] {
        let mut page = Page::open().await;
        page.load_letters().await;
        page.double_press(middle(0)).await;
        page.type_in(".ambre-input", "one two three").await;
        page.press_key("Backspace", held).await;
        page.press_key("Home", ModifierKeys::NONE).await;
        page.press_key("Delete", held).await;
        page.press_key("Escape", ModifierKeys::NONE).await;
        let first = page.elements().into_iter().next().expect("a shape");
        let DisplayGeom::Rect(body) = first.geom else {
            panic!("a rectangle");
        };
        assert_eq!(body.text(), " two ", "{held:?}");
        assert_eq!(page.board(), "abc");
    }
}
