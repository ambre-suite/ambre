//! What a board does with an event of the browser: a file dropped or picked,
//! the clipboard, a field of its panel.

use super::page::{SQUARE, drag_at, files, raise_clip, texts, wait};
use super::toile_page::Page;
use ambre_bus::DocType;
use ambre_bus::interop::InteropRequest;
use ambre_chrome::commands::ModifierKeys;
use ambre_core::id::{Document, Id};
use ambre_toile::message::{
    DisplayGeom, PngScope, ToileCommand, ToileExport, ToileImport, ToileImportFormat,
};
use leptos::prelude::*;
use wasm_bindgen_test::wasm_bindgen_test;

/// `TOILE-IO-165`, `TOILE-IO-177`: a presentation dropped on the board leaves
/// for its reader with its format and the point of the drop. The browser may
/// name no type for the file.
#[wasm_bindgen_test]
async fn a_presentation_dropped_is_sent_with_the_point_of_the_drop() {
    let mut page = Page::open().await;
    for name in ["plan.pptx", "plan.odp"] {
        let mut points = Vec::new();
        for below in [100.0, 180.0] {
            assert!(drag_at("drop", below, &files(&[(name, "", b"a deck")])));
            page.settle_later().await;
            let mut acts = page.acts();
            let Some(ToileCommand::Interop(InteropRequest::Import(ToileImport {
                format,
                data,
                at,
            }))) = acts.pop()
            else {
                panic!("no import of {name}");
            };
            assert!(acts.is_empty(), "{name}: {acts:?}");
            assert_eq!(data.as_bytes(), b"a deck");
            assert_eq!(
                matches!(format, ToileImportFormat::Pptx),
                name == "plan.pptx"
            );
            assert_eq!(matches!(format, ToileImportFormat::Odp), name == "plan.odp");
            points.push(at);
        }
        let apart = points[1] - points[0];
        assert_eq!((apart.x, apart.y), (0.0, 80.0), "{name} at 100 %");
    }
}

/// `TOILE-IO-022`: an import that lands says what it brought.
#[wasm_bindgen_test]
async fn a_picture_dropped_lands_and_a_notice_says_so() {
    let mut page = Page::open().await;
    assert_eq!(page.elements().len(), 3);
    assert!(drag_at(
        "drop",
        100.0,
        &files(&[("a.png", "image/png", SQUARE)])
    ));
    page.settle_later().await;
    assert_eq!(page.elements().len(), 4);
    assert_eq!(texts(".ambre-toast-message"), ["Imported 1 element"]);
}

/// `TOILE-IO-200`: the frame choice of the PNG options asks for the image of
/// the one frame selected.
#[wasm_bindgen_test]
async fn the_png_options_export_the_frame_selected() {
    let mut page = Page::open().await;
    page.put_frame((-300.0, 100.0), (180.0, 160.0)).await;
    page.press_board((-290.0, 110.0)).await;
    page.press_on(".ambre-brand .ambre-header-menu-button")
        .await;
    page.press_on(".ambre-menu-export").await;
    page.press_labelled(".ambre-export-row", "PNG image").await;
    page.press_on("dialog[open] .ambre-select-trigger").await;
    page.press_labelled("dialog[open] .ambre-select-option", "The selected frame")
        .await;
    page.press_on("dialog[open] .ambre-options-export").await;
    let acts = page.acts();
    assert!(
        matches!(
            acts[..],
            [ToileCommand::Interop(InteropRequest::Export(
                ToileExport::Png(PngScope::Frame(_))
            ))]
        ),
        "{acts:?}"
    );
}

/// Put the document "Budget" of the user on the board, from the creation bar.
async fn embed_budget(page: &mut Page) -> Id<Document> {
    let budget = Id::<Document>::mint();
    page.docs.set(vec![crate::landing::DocItem {
        document_id: budget,
        doc_type: DocType::Trame,
        name: Some(ambre_core::Validated::parse("Budget").unwrap()),
        updated_at: None,
        member_count: ambre_core::Count::new(1),
        role: ambre_bus::Role::Owner,
        owner: None,
        expires_at: None,
    }]);
    page.press_on(".ambre-creation-menu [aria-label='Insert']")
        .await;
    page.press_labelled(
        ".ambre-creation-menu-list .ambre-menu-item",
        "Embed a document",
    )
    .await;
    page.press_labelled(".ambre-embed-docs button", "Budget")
        .await;
    budget
}

/// `TOILE-086`: the entry of the creation bar offers the other documents of
/// the user, and a press on one puts it on the board.
#[wasm_bindgen_test]
async fn the_creation_bar_puts_a_document_on_the_board() {
    let mut page = Page::open().await;
    let budget = embed_budget(&mut page).await;
    let elements = page.elements();
    assert_eq!(elements.len(), 4);
    assert!(elements.iter().any(|e| matches!(
        &e.geom,
        DisplayGeom::DocEmbed { document_id, .. } if *document_id == budget
    )));
}

/// `TOILE-UI-094`: a board left for the home closes its nested documents at
/// once, though the canvas of the home runs no frame. The board opened again
/// opens them again.
#[wasm_bindgen_test]
async fn a_board_left_for_the_home_closes_its_nested_documents() {
    let mut page = Page::open().await;
    let board = page.own_address();
    page.go_to(&board);
    let budget = embed_budget(&mut page).await;
    assert!(page.live.contains(&budget), "the board opened the document");
    assert_eq!(page.live.len(), 2);

    page.go_to("/");
    assert_eq!(page.live, []);

    page.go_to(&board);
    page.settle().await;
    assert!(page.live.contains(&budget), "the board is back");
    assert_eq!(page.live.len(), 2);
}

/// `TOILE-FEAT-119`: the Live switch of the control bar stops the broadcast of
/// the show, and a second press starts it again.
#[wasm_bindgen_test]
async fn the_live_switch_of_the_bar_stops_and_resumes_the_broadcast() {
    const LIVE: &str = ".ambre-presenter-broadcast";
    let mut page = Page::open().await;
    page.put_frame((-300.0, 100.0), (180.0, 160.0)).await;
    page.press_on(".ambre-present-go").await;
    let mut said = texts(LIVE);
    for _ in 0..2 {
        page.press_on(LIVE).await;
        said.extend(texts(LIVE));
    }
    assert_eq!(said, ["Live", "Private", "Live"]);
}

/// `UI-THREAD-010`, `TOILE-330`: the copy event of the browser takes the shape
/// selected and leaves it, and the cut event takes it away. Each paste event
/// lands what the last one took.
#[wasm_bindgen_test]
async fn the_copy_and_the_cut_events_take_the_shape_selected() {
    let mut page = Page::open().await;
    let data = web_sys::DataTransfer::new().unwrap();
    page.select_shapes(&[0]).await;
    let mut held = vec![page.elements().len()];
    for kind in ["copy", "paste", "cut", "paste"] {
        assert!(raise_clip(kind, &data), "{kind} was served");
        page.settle().await;
        held.push(page.elements().len());
    }
    assert_eq!(held, [3, 3, 4, 3, 4]);
}

/// `CHROME-164`, `CHROME-252`: in the panel of a selection, a swatch of the fill
/// and a stroke width typed restyle the shape selected and no other.
#[wasm_bindgen_test]
async fn a_fill_and_a_width_set_in_the_panel_restyle_the_shape_selected() {
    let mut page = Page::open().await;
    page.select_shapes(&[0]).await;
    page.press_on(".ambre-ctx-panel .ambre-swatch[aria-label='Sky']")
        .await;
    page.type_in(".ambre-ctx-panel input[aria-label='Stroke width']", "7")
        .await;
    // The panel gathers a burst of edits for 120 ms before it writes.
    wait(200).await;
    page.settle().await;
    let (_, sky) = ambre_toile::ui::panel::FILLS[1];
    let styled: Vec<bool> = page
        .elements()
        .iter()
        .map(|e| (e.style.fill, e.style.stroke_w.get()) == (Some(sky), 7.0))
        .collect();
    assert_eq!(styled.iter().filter(|s| **s).count(), 1, "{styled:?}");
}

/// `TOILE-UI-296`, `TOILE-UI-297`: a canvas the browser lays out anew asks for
/// what its new size shows. The middle of the view and the zoom stay.
#[wasm_bindgen_test]
async fn a_canvas_laid_out_anew_keeps_the_middle_and_the_zoom() {
    let mut page = Page::open().await;
    let before = page.shown.clone().unwrap().viewport;
    page.resize_canvas((640, 360)).await;
    let after = page.shown.clone().unwrap().viewport;
    assert_eq!((after.size.width, after.size.height), (640.0, 360.0));
    assert_ne!(before.size, after.size);
    assert_eq!((after.center, after.zoom), (before.center, before.zoom));
}

/// `TOILE-IO-128`: the PowerPoint export of an empty board gives no file, and
/// a notice says why.
#[wasm_bindgen_test]
async fn an_empty_board_exports_no_presentation_and_says_so() {
    let mut page = Page::open().await;
    page.select_shapes(&[0, 1, 2]).await;
    page.press_key("Delete", ModifierKeys::NONE).await;
    assert_eq!(page.elements().len(), 0);
    page.press_on(".ambre-brand .ambre-header-menu-button")
        .await;
    page.press_on(".ambre-menu-export").await;
    page.press_labelled(".ambre-export-row", "PowerPoint").await;
    assert_eq!(
        texts(".ambre-toast-message"),
        ["Export failed: the conversion stopped: there is nothing to convert"]
    );
}

/// `TOILE-UI-585`, `TOILE-UI-107`, `TOILE-UI-053`: the status bar starts with
/// the name of the application, then counts the board or the selection.
#[wasm_bindgen_test]
async fn the_status_bar_names_the_application_then_counts() {
    let mut page = Page::open().await;
    let band = || {
        let first = texts(".ambre-statusbar > :first-child");
        (first, texts(".statusbar-stats .stat")[0].clone())
    };
    let toile = vec!["Toile".to_owned()];
    assert_eq!(band(), (toile.clone(), "3 items".to_owned()));
    page.select_shapes(&[0, 1]).await;
    assert_eq!(band(), (toile, "2 selected".to_owned()));
}
