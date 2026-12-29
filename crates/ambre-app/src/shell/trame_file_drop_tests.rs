use super::super::page::{SQUARE, drag_at, files};
use super::super::trame_page::Page;
use ambre_bus::Role;
use ambre_core::index::Pos;
use ambre_trame::message::{FloatingWrite, PictureSpot, TrameCommand};
use wasm_bindgen_test::wasm_bindgen_test;

/// The pictures the page sent, each gesture its place and how many files.
fn sent(page: &Page) -> Vec<(PictureSpot, usize)> {
    let of = |command: &TrameCommand| match command {
        TrameCommand::Floating {
            write: FloatingWrite::AddPictures { at, files },
            ..
        } => Some((*at, files.len())),
        _ => None,
    };
    page.sent.iter().filter_map(of).collect()
}

/// `TRAME-UI-413`: the pictures dropped on the grid go to the cell under the
/// pointer, in one gesture. A file manager may name no media type.
#[wasm_bindgen_test]
async fn a_picture_dropped_on_the_grid_reaches_the_view() {
    let mut page = Page::open().await;
    let data = files(&[("a.png", "image/png", SQUARE), ("b.PNG", "", SQUARE)]);
    assert!(drag_at("dragover", 100.0, &data));
    assert!(drag_at("drop", 100.0, &data));
    page.settle_later().await;
    let [(at, 2)] = sent(&page)[..] else {
        panic!("one gesture of two pictures: {:?}", page.sent);
    };
    // 300 pixels across and 100 down, past the headers of 40 and 26.
    assert_eq!((at.cell.row, at.cell.col), (Pos::new(2), Pos::new(2)));
    assert!(page.texts(".ambre-toast").is_empty());
}

/// `TRAME-UI-413`: a file of another kind lands nothing and says why. A
/// reader drops nothing.
#[wasm_bindgen_test]
async fn a_drop_the_sheet_cannot_take_says_why() {
    let mut page = Page::open().await;
    let data = files(&[("film.mov", "video/quicktime", b"abc")]);
    assert!(drag_at("drop", 100.0, &data));
    page.settle_later().await;
    assert!(sent(&page).is_empty());
    let told = page.texts(".ambre-toast");
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("PNG or JPEG"), "{told:?}");

    let mut page = Page::open().await;
    page.give_role(Role::Viewer).await;
    let data = files(&[("a.png", "image/png", SQUARE)]);
    assert!(drag_at("drop", 100.0, &data));
    page.settle_later().await;
    assert!(sent(&page).is_empty());
}

/// `TRAME-UI-409`: a picture copied from another program goes to the active
/// cell. With a text beside it, the text goes to the cells.
#[wasm_bindgen_test]
async fn a_copied_picture_is_pasted_on_the_active_cell() {
    for (text, pasted) in [(None, 1), (Some("12"), 0)] {
        let mut page = Page::open().await;
        let data = files(&[("image.png", "image/png", SQUARE)]);
        if let Some(text) = text {
            data.set_data("text/plain", text).unwrap();
        }
        assert!(page.raise_clip("paste", &data).await);
        page.settle_later().await;
        let taken = |command: &&TrameCommand| {
            matches!(
                command,
                TrameCommand::Floating {
                    write: FloatingWrite::PastePicture { .. },
                    ..
                }
            )
        };
        let count = page.sent.iter().filter(taken).count();
        assert_eq!(count, pasted, "beside {text:?}: {:?}", page.sent);
    }
}
