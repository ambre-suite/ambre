//! What a board does with a file, from the drop or the press to its end.

use super::page::{SQUARE, drag_at, files, texts};
use super::toile_page::Page;
use ambre_bus::DocType;
use ambre_bus::interop::InteropRequest;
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

/// `TOILE-086`: the entry of the creation bar offers the other documents of
/// the user, and a press on one puts it on the board.
#[wasm_bindgen_test]
async fn the_creation_bar_puts_a_document_on_the_board() {
    let mut page = Page::open().await;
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
    let elements = page.elements();
    assert_eq!(elements.len(), 4);
    assert!(elements.iter().any(|e| matches!(
        &e.geom,
        DisplayGeom::DocEmbed { document_id, .. } if *document_id == budget
    )));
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
