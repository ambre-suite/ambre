use ambre_core::index::Pos;
use ambre_core::{Doc, Px, View};

use crate::logic::outcome::block_id;
use crate::message::{CursorPosition, DocChar, Page};
use crate::ui::column::PageBreaks;
use crate::ui::state::ProseUiState;
use crate::ui::tests::laid_out;

/// A view of a document of several pages on a canvas that holds a page.
fn pages() -> ProseUiState {
    let (_, shaped) = laid_out(160, 60);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    assert!(ui.column.page_count.get() > 4, "several pages");
    ui
}

/// Put the caret at the start of the last block that starts on `page`.
fn caret_low_on(ui: &mut ProseUiState, page: u32) {
    let block = ui
        .shaped
        .layout
        .blocks
        .iter()
        .filter(|block| block.page_start == Pos::<Page>::new(page))
        .max_by(|a, b| a.y_in_page.get().total_cmp(&b.y_in_page.get()))
        .expect("a block on the page")
        .block_id;
    ui.cursor = Some(CursorPosition {
        block_id: block_id(block),
        offset: Pos::<DocChar>::ZERO,
        anchor: None,
    });
}

/// `PROSE-UI-427`: the caret on the canvas names its page, even while the
/// next page takes more of the canvas. Once the caret is scrolled off, the
/// page that takes the most of the canvas wins. Of two pages that take as
/// much, the earlier one wins. No layout, no page.
#[test]
fn the_page_in_view_holds_the_caret_or_takes_the_most_of_the_canvas() {
    assert_eq!(ProseUiState::default().page_in_view(), None, "no layout");
    let mut ui = pages();
    assert_eq!(ui.page_in_view(), Some(Pos::<Page>::new(0)), "the top");

    // The caret low on the third page, the canvas just above it: the
    // fourth page takes most of the canvas, the caret names the third.
    caret_low_on(&mut ui, 2);
    let (top, _) = ui.caret_span().expect("a caret");
    ui.viewport.scroll_y = top - Px::<Doc>::new(10.0);
    let third = ui.column.page_top_y(Pos::<Page>::new(2)) + ui.column.page_height(Pos::ZERO);
    assert!(
        third - ui.viewport.scroll_y < ui.viewport.visible_height() * 0.5,
        "the fourth page takes the most of the canvas"
    );
    assert_eq!(ui.page_in_view(), Some(Pos::<Page>::new(2)), "the caret");

    // Scrolled past the caret, the page that fills the canvas wins.
    ui.viewport.scroll_y = ui.column.page_top_y(Pos::<Page>::new(4));
    assert_eq!(
        ui.page_in_view(),
        Some(Pos::<Page>::new(4)),
        "no caret shown"
    );
    ui.cursor = None;
    ui.viewport.scroll_y = top - Px::<Doc>::new(10.0);
    assert_eq!(ui.page_in_view(), Some(Pos::<Page>::new(3)), "the most");

    // The gutter in the middle of the canvas: two equal shares.
    let height = ui.viewport.visible_height();
    let seam = ui.column.page_top_y(Pos::<Page>::new(1)) + ui.column.page_height(Pos::ZERO);
    ui.viewport.scroll_y = seam - (height - ui.column.gutter) * 0.5;
    assert_eq!(ui.page_in_view(), Some(Pos::<Page>::new(1)), "the earlier");
}

/// `PROSE-UI-428`: while the sheets stand apart, the label names the page
/// in view by its bare number. It follows a scroll and a caret move.
/// Hidden page breaks, a canvas that reads a flow and a view with no
/// layout show none.
#[test]
fn the_label_names_the_page_in_view_while_the_sheets_stand_apart() {
    assert_eq!(ProseUiState::default().page_label(), None, "no layout");
    let mut ui = pages();
    let count = ui.column.page_count.get();
    let label = ui.page_label().expect("a label");
    assert_eq!(label.text(), "1", "the bare number");
    assert_eq!(
        label.spoken(),
        format!("Page 1 of {count}"),
        "what is heard"
    );
    assert_eq!(
        (label.canvas_width, label.canvas_height),
        (Px::<View>::new(1200.0), Px::<View>::new(900.0)),
        "the corner it rests in"
    );

    ui.viewport.scroll_y = ui.column.page_top_y(Pos::<Page>::new(2));
    let text = ui.page_label().map(|label| label.text());
    assert_eq!(text.as_deref(), Some("3"), "a scroll");
    caret_low_on(&mut ui, 1);
    let (top, _) = ui.caret_span().expect("a caret");
    ui.viewport.scroll_y = top - Px::<Doc>::new(10.0);
    let text = ui.page_label().map(|label| label.text());
    assert_eq!(text.as_deref(), Some("2"), "a caret move");

    let _ = ui.set_page_breaks(PageBreaks::Hidden);
    assert_eq!(ui.page_label(), None, "the sheets touch");
    let _ = ui.set_page_breaks(PageBreaks::Shown);
    assert!(ui.page_label().is_some(), "the breaks shown again");

    ui.resize(Px::<View>::new(370.0), Px::<View>::new(700.0));
    assert_eq!(ui.page_label(), None, "a flow");
}
