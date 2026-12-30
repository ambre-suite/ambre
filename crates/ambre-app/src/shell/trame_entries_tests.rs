//! What each entry of a sheet does, from the press to the document.
//!
//! Each test starts from the real menu entry, button, field or chord. It ends
//! on what the workbook holds or on what the page shows.

use super::trame_page::{Page, cell, col_header, corner, row_header};
use ambre_bus::interop::InteropRequest;
use ambre_chrome::commands::ModifierKeys;
use ambre_core::{Point, Px};
use ambre_trame::message::{
    CellHAlign, CellVAlign, PageOrientation, PaperSize, PrintRange, RowFilter, Slant,
    Strikethrough, TrameCommand, TrameExport, Underline, Weight, Wrapping,
};
use leptos::prelude::*;
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const PRIMARY: ambre_core::Flags<ModifierKeys> = ModifierKeys::PRIMARY;
const COLUMN: &[(u32, u32, &str)] = &[(0, 0, "3"), (1, 0, "1"), (2, 0, "2")];

/// `TRAME-UI-085` and `TRAME-UI-090`: the entries of each menu, in order.
#[wasm_bindgen_test]
async fn each_scope_opens_its_own_entries() {
    let mut page = Page::open().await;
    page.right_press(cell(1, 1)).await;
    assert_eq!(
        page.menu(),
        [
            "Cut",
            "Copy",
            "Paste",
            "Paste as plain text",
            "Paste values",
            "Paste formulas",
            "Paste formats",
            "Paste rows as columns",
            "Insert a row above",
            "Insert a row below",
            "Insert a column to the left",
            "Delete row",
            "Delete column",
            "Sort A to Z",
            "Sort Z to A",
            "Filter the column",
            "Merge cells",
            "Insert a chart",
            "Insert a picture",
            "Data validation...",
            "Conditional formatting...",
            "Protect cells...",
            "Name the cells...",
            "Remove duplicate rows...",
            "Split the text into columns...",
            "Comment",
        ]
    );
    let sorts = [
        "Sort A to Z",
        "Sort Z to A",
        "Sort sheet by column (asc)",
        "Sort sheet by column (desc)",
        "Sort range...",
    ];
    page.right_press(col_header(1)).await;
    let menu = page.menu();
    assert_eq!(
        menu[..3],
        [
            "Insert a column to the left",
            "Insert a column to the right",
            "Delete column"
        ]
    );
    assert_eq!(menu[3..8], sorts);
    assert_eq!(
        menu[8..],
        [
            "Filter the column",
            "Freeze up to this column",
            "Unfreeze rows and columns"
        ]
    );
    page.right_press(row_header(1)).await;
    let menu = page.menu();
    assert_eq!(
        menu[..3],
        ["Insert a row above", "Insert a row below", "Delete row"]
    );
    assert_eq!(menu[3..8], sorts);
    assert_eq!(
        menu[8..],
        ["Freeze up to this row", "Unfreeze rows and columns"]
    );
    page.right_press(corner()).await;
    assert_eq!(page.menu(), sorts[2..4]);
}

/// `TRAME-UI-087`: one command leaves the menu, the palette, the panel and
/// the chord.
#[wasm_bindgen_test]
async fn an_entry_sends_one_command_from_each_way_in() {
    let mut page = Page::with(COLUMN).await;
    let mut from = Vec::new();
    page.select_range((0, 0), (2, 0)).await;
    page.writes();
    page.choose_at(cell(1, 0), "Sort A to Z").await;
    from.push(page.writes());
    page.choose_in_palette("Sort A to Z").await;
    from.push(page.writes());
    page.press_on(".ambre-action[aria-label='Sort A to Z']")
        .await;
    from.push(page.writes());
    page.press_key("s", ModifierKeys::ALT).await;
    from.push(page.writes());
    for sent in from {
        assert!(
            matches!(sent.as_slice(), [TrameCommand::SortSelectionAsc]),
            "{sent:?}"
        );
    }
}

/// `TRAME-FEAT-013`: the two sorts of the range, from the menu of a cell and
/// from the menu of a column header. `TRAME-004`: the sorts of the sheet, from
/// the corner.
#[wasm_bindgen_test]
async fn each_sort_entry_orders_its_rows() {
    for (entry, column) in [
        ("Sort A to Z", ["1", "2", "3"]),
        ("Sort Z to A", ["3", "2", "1"]),
    ] {
        let mut page = Page::with(COLUMN).await;
        page.select_range((0, 0), (2, 0)).await;
        page.choose_at(cell(1, 0), entry).await;
        assert_eq!(page.column(0, 3), column, "{entry} on a cell");
        let mut page = Page::with(COLUMN).await;
        page.choose_at(col_header(0), entry).await;
        assert_eq!(page.column(0, 3), column, "{entry} on a header");
    }
    for (entry, column, beside) in [
        (
            "Sort sheet by column (asc)",
            ["1", "2", "3"],
            ["b", "c", "a"],
        ),
        (
            "Sort sheet by column (desc)",
            ["3", "2", "1"],
            ["a", "c", "b"],
        ),
    ] {
        let mut page = Page::with(&[
            (0, 0, "3"),
            (1, 0, "1"),
            (2, 0, "2"),
            (0, 1, "a"),
            (1, 1, "b"),
            (2, 1, "c"),
        ])
        .await;
        page.choose_at(corner(), entry).await;
        assert_eq!(page.column(0, 3), column, "{entry}");
        assert_eq!(page.column(1, 3), beside, "each row travels whole");
    }
}

/// The sheet the sort dialog opens on: a title row, then a tie in column A.
const TABLE: &[(u32, u32, &str)] = &[
    (0, 0, "9"),
    (0, 1, "z"),
    (1, 0, "2"),
    (1, 1, "a"),
    (2, 0, "1"),
    (2, 1, "a"),
    (3, 0, "1"),
    (3, 1, "b"),
];

/// `TRAME-FEAT-011` and `TRAME-179`: the dialog, from its entry to the sorted
/// rows. The second level breaks the tie the first one leaves, and the title
/// row stays.
#[wasm_bindgen_test]
async fn the_sort_dialog_orders_by_each_level_under_the_header() {
    let mut page = Page::with(TABLE).await;
    page.select_range((0, 0), (3, 1)).await;
    page.choose_in_palette("Sort range...").await;
    assert_eq!(
        page.texts(".ambre-sort-col [role=option]"),
        ["Column A", "Column B"]
    );
    assert!(page.el(".ambre-sort-remove").has_attribute("disabled"));
    page.press_on(".ambre-sort-add").await;
    assert!(
        page.el(".ambre-sort-add").has_attribute("disabled"),
        "both are used"
    );
    page.press_on(".ambre-sort-level:last-child .ambre-sort-dir [role=option]:last-child")
        .await;
    page.press_on(".ambre-sort-header-toggle input").await;
    page.press_on(".ambre-sort-apply").await;
    assert_eq!(page.column(0, 4), ["9", "1", "1", "2"]);
    assert_eq!(page.column(1, 4), ["z", "b", "a", "a"]);
    // The toggle is off at each opening.
    page.choose_in_palette("Sort range...").await;
    let toggle: web_sys::HtmlInputElement =
        wasm_bindgen::JsCast::unchecked_into(page.el(".ambre-sort-header-toggle input"));
    assert!(!toggle.checked());
}

/// `TRAME-UI-101`: the column picker of the dialog lists the columns of a cell
/// range, and those of the used width for whole rows.
#[wasm_bindgen_test]
async fn the_sort_dialog_offers_the_columns_the_sort_orders() {
    let mut page = Page::with(&[(0, 0, "1"), (0, 1, "2"), (1, 2, "3")]).await;
    page.select_range((0, 1), (1, 2)).await;
    page.choose_in_palette("Sort range...").await;
    assert_eq!(
        page.texts(".ambre-sort-col [role=option]"),
        ["Column B", "Column C"]
    );
    page.press_on(".ambre-sort-cancel").await;
    page.drag_pointer(row_header(0), row_header(1)).await;
    page.choose_at(row_header(0), "Sort range...").await;
    assert_eq!(
        page.texts(".ambre-sort-col [role=option]"),
        ["Column A", "Column B", "Column C"]
    );
}

/// `TRAME-FEAT-045` and `TRAME-FEAT-038`: the filter, from its entry to the
/// hidden rows, then from the button of the header row, and back.
#[wasm_bindgen_test]
async fn the_filter_entries_hide_rows_and_show_them_again() {
    let mut page = Page::with(&[(0, 0, "head"), (1, 0, "a"), (2, 0, "b"), (3, 0, "c")]).await;
    let hidden = |page: &mut Page| -> Vec<bool> {
        (0..4)
            .map(|row| {
                page.cell(row, 0)
                    .is_some_and(|c| c.is_filtered == RowFilter::Filtered)
            })
            .collect()
    };
    page.choose_at(cell(1, 0), "Filter the column").await;
    page.press_labelled(".ambre-filter-popover .mode", "By values")
        .await;
    let boxes = page.texts(".ambre-filter-value");
    let at = boxes
        .iter()
        .position(|v| v == "b")
        .unwrap_or_else(|| panic!("{boxes:?}"));
    page.all(".ambre-filter-value input")[at].click();
    page.settle().await;
    page.press_labelled(".ambre-filter-popover button", "For everyone")
        .await;
    assert_eq!(hidden(&mut page), [false, false, true, false]);
    // The button of the header row opens the same popover.
    assert!(page.all(".ambre-filter-popover").is_empty());
    page.press_point(Point::new(cell(0, 0).x + Px::new(36.0), cell(0, 0).y))
        .await;
    assert_eq!(page.range(), "A1");
    assert_eq!(page.all(".ambre-filter-popover").len(), 1);
    page.press_labelled(".ambre-filter-popover button", "Cancel")
        .await;
    // A filtered sheet offers to remove the filter in place of the filter.
    page.right_press(cell(1, 0)).await;
    let menu = page.menu();
    assert!(!menu.iter().any(|e| e == "Filter the column"), "{menu:?}");
    page.press_entry("Remove filter").await;
    assert_eq!(hidden(&mut page), [false; 4]);
}

/// `TRAME-130` and `TRAME-135`: merge and unmerge, from the menu of a cell and
/// from the button of the panel. `TRAME-318`: each line, from its arrow.
#[wasm_bindgen_test]
async fn the_merge_entries_merge_and_split() {
    let span = |page: &mut Page, row, col| {
        let cell = page.cell(row, col).and_then(|c| c.merge_span);
        cell.map(|s| (s.rows.get(), s.cols.get()))
    };
    let mut page = Page::with(&[(0, 0, "a")]).await;
    page.select_range((0, 0), (1, 1)).await;
    page.choose_at(cell(1, 1), "Merge cells").await;
    assert_eq!(span(&mut page, 0, 0), Some((2, 2)));
    page.choose_at(cell(0, 0), "Unmerge").await;
    assert_eq!(span(&mut page, 0, 0), None);
    assert_eq!(page.range(), "A1:B2", "the freed cells are selected");
    page.press_on(".ambre-icon-button[aria-label='Merge cells']")
        .await;
    assert_eq!(span(&mut page, 0, 0), Some((2, 2)));
    for (entry, spans) in [
        ("Merge horizontally", [Some((1, 2)), Some((1, 2))]),
        ("Merge vertically", [Some((2, 1)), None]),
    ] {
        let mut page = Page::with(&[(0, 0, "a")]).await;
        page.select_range((0, 0), (1, 1)).await;
        page.press_on(".ambre-icon-button[aria-label='Merge options']")
            .await;
        page.press_labelled("[role=menuitem]", entry).await;
        let found = [span(&mut page, 0, 0), span(&mut page, 1, 0)];
        assert_eq!(found, spans, "{entry}");
    }
}

/// `TRAME-UI-302`: each style control of the panel writes its own attribute
/// on the selected cells, and no other one.
#[wasm_bindgen_test]
async fn each_style_control_writes_its_own_attribute() {
    let mut page = Page::with(&[(0, 0, "a"), (0, 1, "b")]).await;
    let toggles = ["Bold", "Italic", "Underline", "Strikethrough"];
    for label in toggles {
        page.select_range((0, 0), (0, 1)).await;
        page.press_on(&format!(".ambre-icon-button[aria-label='{label}']"))
            .await;
    }
    for col in 0..2 {
        let cell = page.cell(0, col).expect("a styled cell");
        assert_eq!(cell.bold, Weight::Bold);
        assert_eq!(cell.italic, Slant::Italic);
        assert_eq!(cell.underline, Underline::Underlined);
        assert_eq!(cell.strikethrough, Strikethrough::Struck);
        assert_eq!(cell.wrap, Wrapping::default());
        assert_eq!((cell.fg, cell.bg), (None, None));
    }
    for label in ["Align right", "Align middle"] {
        page.press_on(&format!(".ambre-icon-button[aria-label='{label}']"))
            .await;
    }
    page.press_on(".ambre-icon-button[aria-label='Text wrapping']")
        .await;
    page.press_labelled(".ambre-split-item", "Wrap").await;
    page.press_labelled(".ambre-select-option", "Monospace")
        .await;
    page.press_labelled(".ambre-select-option", "18").await;
    for (label, swatch) in [("Text colour", 9), ("Fill colour", 12)] {
        page.press_on(&format!(".ambre-icon-button[aria-label='{label}']"))
            .await;
        page.all(".ambre-color-popover button[aria-pressed]")[swatch].click();
        page.settle().await;
    }
    let cell = page.cell(0, 0).expect("a styled cell");
    assert_eq!(cell.h_align, CellHAlign::Right);
    assert_eq!(cell.v_align, CellVAlign::Middle);
    assert_eq!(cell.wrap, Wrapping::Wrap);
    assert!(cell.font.is_some() && cell.size.is_some());
    assert!(
        cell.fg.is_some() && cell.bg.is_some() && cell.fg != cell.bg,
        "{:?} on {:?}",
        cell.fg,
        cell.bg
    );
    assert_eq!(cell.bold, Weight::Bold, "the earlier attributes stay");
    page.press_on(".ambre-icon-button[aria-label='Fill colour']")
        .await;
    page.press_on(".ambre-color-popover .reset").await;
    assert_eq!(page.cell(0, 0).expect("a styled cell").bg, None);
}

/// `TRAME-099` and `TRAME-190`: each preset of the list of borders draws the edges it names.
#[wasm_bindgen_test]
async fn each_border_preset_draws_the_edges_it_names() {
    // The four edges of the top-left and of the bottom-right cell of a block
    // of two by two: top, right, bottom, left.
    for (preset, first, last) in [
        ("All borders", "trbl", "trbl"),
        ("Inner borders", "rb", "tl"),
        ("Outer borders", "tl", "rb"),
        ("Top border", "t", ""),
        ("Bottom border", "", "b"),
        ("Left border", "l", ""),
        ("Right border", "", "r"),
    ] {
        let mut page = Page::open().await;
        page.select_range((0, 0), (1, 1)).await;
        page.press_on(".ambre-icon-button[aria-label='Borders']")
            .await;
        page.press_on(&format!(".ambre-borders-popover [aria-label='{preset}']"))
            .await;
        assert_eq!(edges(&mut page, 0), first, "{preset} on A1");
        assert_eq!(edges(&mut page, 1), last, "{preset} on B2");
        page.press_on(".ambre-icon-button[aria-label='Borders']")
            .await;
        page.press_on(".ambre-borders-popover [aria-label='Clear borders']")
            .await;
        assert_eq!(edges(&mut page, 0), "", "cleared");
    }
}

fn edges(page: &mut Page, at: u32) -> String {
    let Some(cell) = page.cell(at, at) else {
        return String::new();
    };
    let b = &cell.borders;
    [("t", b.top), ("r", b.right), ("b", b.bottom), ("l", b.left)]
        .iter()
        .filter(|(_, edge)| edge.is_some())
        .map(|(name, _)| *name)
        .collect()
}

/// `TRAME-157`, `TRAME-105`, `TRAME-104`, `TRAME-331` to `TRAME-333` and
/// `TRAME-336`: the number controls of the panel, from the press to the text
/// of the cell.
#[wasm_bindgen_test]
async fn the_number_controls_change_what_the_cell_shows() {
    let mut page = Page::with(&[(0, 0, "1234.6")]).await;
    let control = |label: &str| format!(".ambre-icon-button[aria-label='{label}']");
    let off = |page: &Page, label: &str| page.el(&control(label)).has_attribute("disabled");
    page.press_point(cell(0, 0)).await;
    assert!(!off(&page, "More decimals"), "a number in General");
    page.press_on(&control("More decimals")).await;
    assert_eq!(page.text(0, 0), "1234.60", "General turns to Number");
    page.press_on(&control("Fewer decimals")).await;
    page.press_on(&control("Fewer decimals")).await;
    assert_eq!(page.text(0, 0), "1235");
    let pressed = |page: &Page| {
        page.el(&control("Group thousands"))
            .get_attribute("aria-pressed")
    };
    assert_eq!(pressed(&page).as_deref(), Some("false"));
    page.press_on(&control("Group thousands")).await;
    assert_eq!(pressed(&page).as_deref(), Some("true"), "the cell groups");
    page.press_labelled(".ambre-select-option", "Percent").await;
    assert!(page.text(0, 0).ends_with('%'), "{}", page.text(0, 0));
    page.press_labelled(".ambre-select-option", "Text").await;
    for label in ["More decimals", "Fewer decimals", "Group thousands"] {
        assert!(off(&page, label), "{label} on a text format");
    }
}

/// `TRAME-UI-330`, `TRAME-UI-331`: a pattern shows its result on the active
/// cell at each key, and only Apply writes it.
#[wasm_bindgen_test]
async fn a_typed_pattern_shows_its_result_then_formats_the_cell() {
    const FIELD: &str = ".ambre-trame-pattern";
    const RESULT: &str = ".ambre-trame-pattern-result";
    const ROW: &str = ".ambre-trame-pattern-row button";
    let mut page = Page::with(&[(0, 0, "1234.5"), (1, 0, "n/a")]).await;
    page.press_point(cell(0, 0)).await;
    // `TRAME-UI-385`: the form waits behind the last row of the list.
    assert!(page.all(FIELD).is_empty(), "no form before the choice");
    page.press_labelled(".ambre-select-option", "Your own pattern")
        .await;
    assert_eq!(page.texts(RESULT), ["Type a pattern to see the result."]);
    page.writes();
    page.type_in(FIELD, "0.00\" kg\"").await;
    assert_eq!(page.texts(RESULT), ["A1 shows 1234.50 kg"]);
    page.type_in(FIELD, "0.00\" kg").await;
    assert_eq!(
        page.texts(RESULT),
        ["A quote is open. Close the text with \"."]
    );
    assert!(
        page.el(".ambre-trame-pattern-row .ambre-btn-primary")
            .has_attribute("disabled")
    );
    page.press_labelled(ROW, "Brackets below zero").await;
    assert_eq!(page.texts(RESULT), ["A1 shows 1,235"]);
    assert!(page.writes().is_empty(), "nothing is written before Apply");
    page.press_labelled(ROW, "Apply").await;
    assert_eq!(page.text(0, 0), "1,235");
    page.press_point(cell(1, 0)).await;
    page.press_labelled(".ambre-select-option", "Your own pattern")
        .await;
    page.press_labelled(ROW, "Percent").await;
    assert_eq!(
        page.texts(RESULT),
        ["A2 shows n/a. This cell holds text, so the pattern changes nothing."]
    );
    page.press_point(cell(0, 0)).await;
    page.press_labelled(ROW, "General").await;
    assert_eq!(page.text(0, 0), "1234.5");
    assert!(page.all(FIELD).is_empty(), "a cell with no format");
}

/// `CHROME-181`, `TRAME-UI-225`, then `TRAME-FEAT-058`, `TRAME-FEAT-061`, `TRAME-FEAT-066`,
/// `TRAME-FEAT-063` and `TRAME-FEAT-064`: a thread, from the entry Comment to
/// its deletion.
#[wasm_bindgen_test]
async fn a_thread_lives_from_its_entry_to_its_deletion() {
    const FIELD: &str = ".ambre-trame-comment-field";
    let mut page = Page::with(&[(1, 0, "a")]).await;
    let focused = |page: &Page| page.el(FIELD).matches(":focus").unwrap_or(false);
    page.choose_in_palette("Comment").await;
    page.settle_later().await;
    assert!(focused(&page), "the palette leads to the field");
    page.press_point(cell(0, 0)).await;
    page.el(".ambre-input").focus().unwrap();
    page.press_on(".ambre-creation-bar [aria-label='Comment']")
        .await;
    page.settle_later().await;
    assert!(focused(&page), "the creation bar leads to the field");
    page.press_point(cell(0, 0)).await;
    page.el(".ambre-input").focus().unwrap();
    page.choose_at(cell(1, 0), "Comment").await;
    page.settle_later().await;
    assert!(focused(&page), "the menu leads to the field");
    page.type_in(FIELD, "check this").await;
    let field = page.el(FIELD);
    page.press_key_on(&field, "Enter", NONE).await;
    assert_eq!(page.texts(".ambre-trame-comment-text"), ["check this"]);
    page.press_on(".ambre-trame-comment-state").await;
    assert_eq!(page.all("[data-resolved]").len(), 1, "resolved");
    page.type_in(".ambre-trame-comment-answer", "done").await;
    let answer = page.el(".ambre-trame-comment-answer");
    page.press_key_on(&answer, "Enter", NONE).await;
    assert_eq!(
        page.texts(".ambre-trame-comment-text"),
        ["check this", "done"]
    );
    assert!(page.all("[data-resolved]").is_empty(), "a reply reopens it");
    page.press_on(".ambre-trame-comment-delete").await;
    assert!(page.all(".ambre-trame-comment-thread").is_empty());
    assert_eq!(page.text(1, 0), "a");
}

/// `TRAME-UI-341`, `TRAME-UI-342`, `TRAME-UI-343`: from Comment, the author
/// corrects their reply, and it says so. A blank text cannot be saved, and
/// Escape gives the correction up.
#[wasm_bindgen_test]
async fn the_author_corrects_their_reply() {
    const TEXT: &str = ".ambre-trame-comment-text";
    const FIELD: &str = ".ambre-trame-comment-correction";
    const EDIT: &str = ".ambre-trame-comment-edit";
    const EDITED: &str = ".ambre-trame-comment-edited";
    let mut page = Page::with(&[(1, 0, "a")]).await;
    page.press_point(cell(1, 0)).await;
    page.choose_in_palette("Comment").await;
    page.settle_later().await;
    page.type_in(".ambre-trame-comment-field", "tipo").await;
    let new = page.el(".ambre-trame-comment-field");
    page.press_key_on(&new, "Enter", NONE).await;
    assert!(page.all(EDITED).is_empty());

    page.press_on(EDIT).await;
    assert!(page.el(FIELD).matches(":focus").unwrap());
    page.type_in(FIELD, " ").await;
    assert!(
        page.el(".ambre-trame-comment-save")
            .has_attribute("disabled")
    );
    let field = page.el(FIELD);
    page.press_key_on(&field, "Escape", NONE).await;
    assert_eq!(page.texts(TEXT), ["tipo"]);
    page.settle_later().await;
    assert!(page.el(EDIT).matches(":focus").unwrap());

    page.press_on(EDIT).await;
    page.type_in(FIELD, "typo").await;
    let field = page.el(FIELD);
    page.press_key_on(&field, "Enter", NONE).await;
    assert_eq!(page.texts(TEXT), ["typo"]);
    assert_eq!(page.texts(EDITED), ["edited"]);
    assert_eq!(page.text(1, 0), "a");
}

/// `TRAME-UI-227` and `TRAME-FEAT-078`: the Link field of the panel sets a
/// link, refuses a text that is none, and Remove link takes it off.
#[wasm_bindgen_test]
async fn a_link_is_set_in_its_field_and_removed_from_the_menu() {
    const FIELD: &str = "input[aria-label='Link']";
    let mut page = Page::with(&[(0, 0, "site")]).await;
    let link = |page: &mut Page| {
        let cell = page.cell(0, 0).and_then(|c| c.link);
        cell.map(|l| l.as_str().to_owned())
    };
    page.press_point(cell(0, 0)).await;
    page.type_in(FIELD, "not an address").await;
    assert_eq!(link(&mut page), None);
    assert!(page.el(FIELD).has_attribute("aria-invalid"));
    page.type_in(FIELD, "https://example.org/").await;
    assert_eq!(link(&mut page).as_deref(), Some("https://example.org/"));
    page.choose_at(cell(0, 0), "Remove link").await;
    assert_eq!(link(&mut page), None);
    assert_eq!(page.text(0, 0), "site");
}

/// `TRAME-UI-303`: a clipboard chord stays with the browser, and the events
/// it raises copy, cut and paste the cells.
#[wasm_bindgen_test]
async fn the_clipboard_chords_ride_the_events_of_the_browser() {
    let mut page = Page::with(&[(0, 0, "a"), (0, 1, "b")]).await;
    let grid = page.el(".ambre-input");
    for (key, mods) in [
        ("c", PRIMARY),
        ("x", PRIMARY),
        ("v", PRIMARY),
        ("Insert", PRIMARY),
        ("Insert", ModifierKeys::SHIFT),
        ("Delete", ModifierKeys::SHIFT),
    ] {
        let took = page.press_key_on(&grid, key, mods).await;
        assert!(!took, "{key} never reached the browser");
    }
    assert!(page.writes().is_empty(), "a chord was decoded");
    let data = web_sys::DataTransfer::new().unwrap();
    page.select_range((0, 0), (0, 1)).await;
    assert!(page.raise_clip("copy", &data).await);
    page.press_point(cell(3, 0)).await;
    assert!(page.raise_clip("paste", &data).await);
    assert_eq!((page.text(3, 0), page.text(3, 1)), ("a".into(), "b".into()));
    assert_eq!(page.range(), "A4:B4", "the pasted block is selected");
    page.press_point(cell(0, 0)).await;
    assert!(page.raise_clip("cut", &data).await);
    page.press_point(cell(5, 0)).await;
    page.raise_clip("paste", &data).await;
    assert_eq!(
        (page.text(5, 0), page.text(0, 0)),
        ("a".into(), String::new())
    );
}

/// `TRAME-UI-174`: `Ctrl+Shift+V` pastes the text of a copied formula, and a
/// plain `Ctrl+V` pastes the formula.
#[wasm_bindgen_test]
async fn the_plain_paste_chord_lands_the_text() {
    let mut page = Page::with(&[(0, 0, "=1+1")]).await;
    let raw = |page: &mut Page, row| page.cell(row, 0).map(|c| c.raw).unwrap_or_default();
    let data = web_sys::DataTransfer::new().unwrap();
    page.press_point(cell(0, 0)).await;
    page.raise_clip("copy", &data).await;
    data.set_data("text/plain", "2").unwrap();
    page.press_point(cell(2, 0)).await;
    page.press_key("V", PRIMARY.with(ModifierKeys::SHIFT)).await;
    page.raise_clip("paste", &data).await;
    assert_eq!(raw(&mut page, 2), "2");
    page.press_point(cell(4, 0)).await;
    page.press_key("v", PRIMARY).await;
    page.raise_clip("paste", &data).await;
    assert_eq!(raw(&mut page, 4), "=1+1");
}

/// `TRAME-UI-390` to `TRAME-UI-393`: each special paste of the menu brings
/// its own part of the copied cells, and the palette reaches the same entries.
#[wasm_bindgen_test]
async fn each_special_paste_brings_its_own_part() {
    use crate::host::ClipboardFormat;
    use ambre_core::Weight;
    let mut page = Page::with(&[(0, 0, "4"), (0, 1, "=A1*2")]).await;
    page.select_range((0, 0), (0, 1)).await;
    page.press_key("b", PRIMARY).await;
    let data = web_sys::DataTransfer::new().unwrap();
    assert!(page.raise_clip("copy", &data).await);
    // The read itself needs a permission, which no script gives. The token
    // of the copy proves the clipboard still holds the cells of this page.
    let clipboard = web_sys::window().unwrap().navigator().clipboard();
    let token = data.get_data(ClipboardFormat::AmbreToken.mime()).unwrap();
    js_sys::Function::new_with_args(
        "clipboard, token, kind",
        "clipboard.read = () => Promise.resolve([new ClipboardItem({
           'text/plain': new Blob(['4\\t8'], { type: 'text/plain' }),
           [kind]: new Blob([token], { type: kind }) })]);",
    )
    .call3(
        &wasm_bindgen::JsValue::NULL,
        &clipboard,
        &token.into(),
        &ClipboardFormat::WebAmbreToken.mime().into(),
    )
    .unwrap();
    let mut seen = Vec::new();
    for (row, label) in [
        (2, "Paste values"),
        (4, "Paste formulas"),
        (6, "Paste formats"),
    ] {
        page.choose_at(cell(row, 0), label).await;
        page.settle_later().await;
        let end = page.cell(row, 1);
        seen.push((label, end.map(|c| (c.raw, c.bold == Weight::Bold))));
    }
    page.press_point(cell(8, 0)).await;
    page.choose_in_palette("Paste rows as columns").await;
    page.settle_later().await;
    let turned = page.cell(9, 0).map(|c| (c.raw, c.bold == Weight::Bold));
    js_sys::Reflect::delete_property(&clipboard, &"read".into()).unwrap();
    assert_eq!(
        seen,
        [
            ("Paste values", Some(("8".into(), false))),
            ("Paste formulas", Some(("=A5*2".into(), false))),
            ("Paste formats", Some((String::new(), true))),
        ]
    );
    assert_eq!(turned, Some(("=A9*2".into(), true)));
    assert_eq!(
        page.text(9, 0),
        "8",
        "the turned formula reads its new cell"
    );
}

/// `TRAME-UI-397`, `TRAME-UI-398`: the keys and the entry of the palette each
/// go to the edge of the block, one jump at a time.
#[wasm_bindgen_test]
async fn the_jumps_reach_the_edge_of_the_block() {
    let mut page = Page::with(&[(0, 0, "1"), (1, 0, "2"), (2, 0, "3"), (400, 0, "4")]).await;
    page.press_point(cell(0, 0)).await;
    page.press_key("ArrowDown", PRIMARY).await;
    assert_eq!(page.range(), "A3");
    page.press_key("ArrowDown", PRIMARY).await;
    assert_eq!(page.range(), "A401", "a row the page never loaded");
    page.press_key("ArrowUp", ModifierKeys::PRIMARY_SHIFT).await;
    assert_eq!(page.range(), "A3:A401");
    page.press_key("Home", PRIMARY).await;
    page.choose_in_palette("Go to the edge of the block, down")
        .await;
    page.settle_later().await;
    assert_eq!(page.range(), "A3");
}

/// `TRAME-UI-029`: each freeze entry, and the entry that takes the bands off.
#[wasm_bindgen_test]
async fn the_freeze_entries_store_the_pane() {
    let mut page = Page::with(COLUMN).await;
    page.choose_at(row_header(1), "Freeze up to this row").await;
    assert_eq!(page.frozen(), (2, 0));
    page.choose_at(col_header(0), "Freeze up to this column")
        .await;
    assert_eq!(page.frozen(), (2, 1));
    page.choose_at(col_header(3), "Unfreeze").await;
    assert_eq!(page.frozen(), (0, 0));
}

/// `ZOOM-007`: Zoom to selection, from the palette and from the menu of the
/// zoom. `TRAME-UI-100`: a step of that menu scales the cells, so a press
/// lands on the cell the reader sees there.
#[wasm_bindgen_test]
async fn the_zoom_entries_scale_the_grid() {
    let mut page = Page::open().await;
    let zoom = |page: &Page| page.trame.zoom.get_untracked().get();
    page.select_range((1, 1), (2, 2)).await;
    page.choose_in_palette("Zoom to selection").await;
    let framed = zoom(&page);
    assert!(framed > 1.5, "two rows fill the grid, not {framed}");
    assert_eq!(page.range(), "B2:C3");
    page.press_on(".statusbar-zoom-btn").await;
    page.press_labelled(".statusbar-zoom-item", "200%").await;
    assert!((zoom(&page) - 2.0).abs() < 1e-6);
    page.press_key("Home", PRIMARY).await;
    let at = cell(1, 1);
    page.press_point(Point::new(at.x * 2.0, at.y * 2.0)).await;
    assert_eq!(page.range(), "B2");
    page.press_on(".statusbar-zoom-btn").await;
    page.press_labelled(".statusbar-zoom-item", "100%").await;
    page.select_range((0, 0), (0, 1)).await;
    page.press_on(".statusbar-zoom-btn").await;
    page.press_labelled(".statusbar-zoom-item", "Zoom to selection")
        .await;
    assert!(zoom(&page) > 1.5, "the menu frames the range");
}

/// `TRAME-087`: each insert of the menus lands beside the cell the user is on.
/// `TRAME-081`: each delete takes the line away.
#[wasm_bindgen_test]
async fn the_line_entries_insert_and_delete_beside_the_cell() {
    let rows: &[(u32, u32, &str)] = &[(0, 0, "a"), (1, 0, "b"), (2, 0, "c")];
    for (entry, column, selected) in [
        ("Insert a row above", ["a", "", "b", "c"], "A2"),
        ("Insert a row below", ["a", "b", "", "c"], "A2"),
        ("Delete row", ["a", "c", "", ""], "A2"),
    ] {
        let mut page = Page::with(rows).await;
        page.choose_at(cell(1, 0), entry).await;
        assert_eq!(page.column(0, 4), column, "{entry}");
        assert_eq!(page.range(), selected, "{entry}");
    }
    let cols: &[(u32, u32, &str)] = &[(0, 0, "a"), (0, 1, "b"), (0, 2, "c")];
    for (entry, line) in [
        ("Insert a column to the left", ["a", "", "b", "c"]),
        ("Insert a column to the right", ["a", "b", "", "c"]),
        ("Delete column", ["a", "c", "", ""]),
    ] {
        let mut page = Page::with(cols).await;
        page.choose_at(col_header(1), entry).await;
        let found: Vec<String> = (0..4).map(|col| page.text(0, col)).collect();
        assert_eq!(found, line, "{entry}");
    }
}

/// `TRAME-374`: over two rows, the entry of an insert names two lines and adds
/// two.
#[wasm_bindgen_test]
async fn an_insert_over_two_rows_adds_two() {
    let mut page = Page::with(&[(0, 0, "a"), (1, 0, "b"), (2, 0, "c")]).await;
    page.select_range((1, 0), (2, 0)).await;
    page.choose_at(cell(1, 0), "Insert 2 rows above").await;
    assert_eq!(page.column(0, 5), ["a", "", "", "b", "c"]);
}

/// `TRAME-083`: a drag of a selected header moves its line with its values.
#[wasm_bindgen_test]
async fn a_drag_of_a_header_moves_its_line() {
    let mut page = Page::with(&[(0, 0, "a"), (0, 1, "b"), (0, 2, "c"), (1, 0, "d")]).await;
    page.press_point(col_header(0)).await;
    page.drag_pointer(
        col_header(0),
        Point::new(col_header(2).x + Px::new(30.0), col_header(2).y),
    )
    .await;
    let line: Vec<String> = (0..3).map(|col| page.text(0, col)).collect();
    assert_eq!(line, ["b", "c", "a"]);
    assert_eq!(page.text(1, 2), "d", "the whole column moved");
    page.press_point(row_header(0)).await;
    page.drag_pointer(
        row_header(0),
        Point::new(row_header(1).x, row_header(1).y + Px::new(9.0)),
    )
    .await;
    assert_eq!(page.column(2, 2), ["d", "a"]);
}

/// `TRAME-288`: undo and redo, from their chords and from the Ambre menu.
/// `TRAME-UI-053`: a value filled with `Ctrl+Enter` is one step.
#[wasm_bindgen_test]
async fn undo_and_redo_walk_the_edits_from_each_way_in() {
    let mut page = Page::open().await;
    page.select_range((0, 0), (1, 1)).await;
    page.type_in(".ambre-input", "x").await;
    page.press_key("Enter", PRIMARY).await;
    let filled = |page: &mut Page| (page.text(0, 0), page.text(1, 1));
    let (full, empty) = (("x".to_owned(), "x".to_owned()), Default::default());
    assert_eq!(filled(&mut page), full);
    page.press_key("z", PRIMARY).await;
    assert_eq!(filled(&mut page), empty, "one step takes the fill back");
    page.press_key("Z", PRIMARY.with(ModifierKeys::SHIFT)).await;
    assert_eq!(filled(&mut page), full);
    for (entry, shown) in [("Undo", &empty), ("Redo", &full)] {
        page.choose_in_palette(entry).await;
        assert_eq!(&filled(&mut page), shown, "{entry} in the palette");
    }
}

/// `CHROME-713`: Undo and Redo of the header walk the edits of the workbook.
/// Each is off while the history holds no step for it, and a reader has none.
#[wasm_bindgen_test]
async fn undo_and_redo_of_the_header_walk_the_workbook() {
    const UNDO: &str = ".ambre-header-history [aria-label='Undo']";
    const REDO: &str = ".ambre-header-history [aria-label='Redo']";
    let mut page = Page::open().await;
    let off = |page: &Page, selector: &str| page.el(selector).has_attribute("disabled");
    assert!(off(&page, UNDO) && off(&page, REDO), "a fresh workbook");
    page.type_in(".ambre-input", "x").await;
    page.press_key("Enter", NONE).await;
    assert_eq!(page.text(0, 0), "x");
    assert!(!off(&page, UNDO));
    page.press_on(UNDO).await;
    assert_eq!(page.text(0, 0), "");
    assert!(off(&page, UNDO) && !off(&page, REDO));
    page.press_on(REDO).await;
    assert_eq!(page.text(0, 0), "x");
    page.give_role(ambre_bus::Role::Viewer).await;
    assert!(page.all(".ambre-header-history").is_empty(), "a reader");
}

/// `TRAME-UI-155`, `TRAME-UI-169`, `TRAME-UI-161`, `TRAME-UI-171`,
/// `TRAME-UI-165` and `TRAME-UI-092`: the formula bar, from its keys to the
/// workbook.
#[wasm_bindgen_test]
async fn the_formula_bar_edits_from_its_own_keys() {
    const BAR: &str = "#ambre-formula-input";
    let mut page = Page::open().await;
    let focused = |page: &Page| page.el(BAR).matches(":focus").unwrap_or(false);
    page.type_in(BAR, "one").await;
    assert!(focused(&page), "typing keeps the focus in the bar");
    let bar = page.el(BAR);
    page.press_key_on(&bar, "Enter", NONE).await;
    assert_eq!((page.text(0, 0), page.range()), ("one".into(), "A2".into()));
    page.type_in(BAR, "two").await;
    page.press_key_on(&bar, "Tab", NONE).await;
    assert_eq!((page.text(1, 0), page.range()), ("two".into(), "B2".into()));
    page.press_point(cell(0, 0)).await;
    page.type_in(BAR, "dropped").await;
    page.press_key_on(&bar, "Escape", NONE).await;
    assert_eq!(page.text(0, 0), "one");
    assert_eq!(page.trame.formula_text.get_untracked(), "one");
    page.select_range((4, 0), (5, 0)).await;
    page.type_in(BAR, "all").await;
    page.press_key_on(&bar, "Enter", PRIMARY).await;
    assert_eq!(
        (page.text(4, 0), page.text(5, 0)),
        ("all".into(), "all".into())
    );
}

/// `TRAME-165`, `TRAME-073`, `TRAME-344`, `TRAME-345`, `TRAME-347` and `TRAME-163`: the tabs
/// of the strip.
#[wasm_bindgen_test]
async fn the_tabs_open_move_hide_and_go() {
    let mut page = Page::with(&[(0, 0, "first")]).await;
    let tabs = |page: &Page| page.texts(".statusbar-tabs .tab");
    page.press_on(".tab-add").await;
    page.press_on(".tab-add").await;
    assert_eq!(tabs(&page), ["Sheet1", "Sheet2", "Sheet3"]);
    page.press_labelled(".statusbar-tabs .tab", "Sheet2").await;
    assert_eq!(page.texts(".tab.active"), ["Sheet2"]);
    assert_eq!(page.text(0, 0), "", "another sheet");
    let strip = page.all(".statusbar-tabs .tab");
    page.drop_on(&strip[2], &strip[0]).await;
    assert_eq!(tabs(&page), ["Sheet3", "Sheet1", "Sheet2"]);
    page.tab_menu("Sheet3", "Hide").await;
    assert_eq!(tabs(&page), ["Sheet1", "Sheet2"]);
    page.tab_menu("Sheet2", "Delete").await;
    assert_eq!(tabs(&page), ["Sheet1"]);
    let toasts = page.all(".ambre-toast").len();
    page.tab_menu("Sheet1", "Hide").await;
    assert_eq!(tabs(&page), ["Sheet1"], "the last shown tab stays");
    assert!(
        page.all(".ambre-toast").len() > toasts,
        "and the page says why"
    );
    page.tab_menu("Sheet1", "Show Sheet3").await;
    assert_eq!(tabs(&page), ["Sheet3", "Sheet1"], "back at its place");
    assert_eq!(page.texts(".tab.active"), ["Sheet3"]);
    page.tab_menu("Sheet1", "Delete").await;
    let toasts = page.all(".ambre-toast").len();
    page.tab_menu("Sheet3", "Delete").await;
    assert_eq!(tabs(&page), ["Sheet3"], "the last sheet stays");
    assert!(
        page.all(".ambre-toast").len() > toasts,
        "and the page says why"
    );
}

/// `TRAME-UI-107`: the band sums a selection of numbers, and shows nothing
/// over texts.
#[wasm_bindgen_test]
async fn the_band_sums_the_selection() {
    let mut page = Page::with(&[(0, 0, "3"), (1, 0, "1"), (0, 1, "a"), (1, 1, "b")]).await;
    page.select_range((0, 0), (1, 0)).await;
    assert_eq!(page.texts(".statusbar-stats .stat"), ["Sum 4", "Average 2"]);
    page.select_range((0, 1), (1, 1)).await;
    assert!(page.texts(".statusbar-stats .stat").is_empty());
}

/// `TRAME-IO-131`: each export entry of the Ambre menu and of the palette asks
/// for its own format.
#[wasm_bindgen_test]
async fn each_export_entry_asks_for_its_format() {
    let mut page = Page::with(&[(0, 0, "a"), (1, 1, "b")]).await;
    let asked = |page: &mut Page| {
        let sent = page.writes();
        let [TrameCommand::Interop(InteropRequest::Export(export))] = sent.as_slice() else {
            panic!("one export, not {sent:?}");
        };
        export.clone()
    };
    for (row, palette) in [
        ("Microsoft Excel", "Export Excel workbook"),
        ("Comma-separated", "Export CSV"),
        ("OpenDocument", "Export OpenDocument spreadsheet"),
        ("Selection as PDF", "Export selection as PDF"),
    ] {
        page.select_range((0, 0), (1, 1)).await;
        page.writes();
        page.press_on(".ambre-brand .ambre-header-menu-button")
            .await;
        page.press_on(".ambre-menu-export").await;
        page.press_labelled(".ambre-export-row", row).await;
        let from_menu = asked(&mut page);
        page.choose_in_palette(palette).await;
        let from_palette = asked(&mut page);
        for export in [from_menu, from_palette] {
            let right = match &export {
                TrameExport::Csv { .. } => row.starts_with("Comma"),
                TrameExport::Xlsx => row.starts_with("Microsoft"),
                TrameExport::Ods => row.starts_with("Open"),
                TrameExport::Pdf(pdf) => {
                    row.starts_with("Selection") && pdf.range == PrintRange::Selection
                }
                _ => false,
            };
            assert!(right, "{row} asked {export:?}");
        }
    }
    // The PDF of the used range asks its options first.
    page.choose_in_palette("Export PDF").await;
    assert!(page.writes().is_empty(), "the dialog asks first");
    page.press_on(".ambre-options-export").await;
    let TrameExport::Pdf(pdf) = asked(&mut page) else {
        panic!("a PDF")
    };
    assert_eq!(pdf.range, PrintRange::UsedRange);
    page.choose_in_palette("Save to a file").await;
    assert!(matches!(asked(&mut page), TrameExport::Ambre));
}

/// `TRAME-IO-131`: each import entry opens the picker of its format, and asks
/// for the import of the file picked.
#[wasm_bindgen_test]
async fn each_import_entry_opens_its_picker_and_sends_the_file() {
    const XLSX: &[u8] = include_bytes!("../../../ambre-xlsx/tests/fixtures/generated/trame.xlsx");
    const ODS: &[u8] = include_bytes!("../../../ambre-xlsx/tests/fixtures/generated/trame.ods");
    for (entry, bytes, extension) in [
        ("Import CSV", b"n,m\n1,2\n".as_slice(), ".csv"),
        ("Import Excel workbook", XLSX, ".xlsx"),
        ("Import OpenDocument spreadsheet", ODS, ".ods"),
        ("Import a file...", b"n,m\n1,2\n".as_slice(), ".csv"),
    ] {
        let mut page = Page::open().await;
        let picker = super::page::Picker::answering(bytes);
        page.choose_in_palette(entry).await;
        page.settle_later().await;
        let accept = picker.accept();
        assert!(accept.contains(extension), "{entry} accepts {accept:?}");
        let sent = page.writes();
        assert!(
            matches!(
                sent.first(),
                Some(TrameCommand::Interop(InteropRequest::Import(_)))
            ),
            "{entry} sent {} commands",
            sent.len()
        );
    }
}

/// `TRAME-IO-087`: each page setup row of the palette stores its field of the
/// active sheet, and one undo takes it back.
#[wasm_bindgen_test]
async fn each_page_setup_row_of_the_palette_stores_its_field() {
    let mut page = Page::open().await;
    let setup = |page: &Page| {
        let sheet = page.trame.sheet_setup.get_untracked();
        sheet.map(|s| s.page).unwrap_or_default()
    };
    let before = setup(&page);
    assert_eq!(before.orientation, PageOrientation::Portrait);
    page.choose_in_palette("Page setup: landscape").await;
    assert_eq!(setup(&page).orientation, PageOrientation::Landscape);
    page.press_key("z", PRIMARY).await;
    assert_eq!(setup(&page), before);
    for (row, paper) in [
        ("A3 paper", PaperSize::A3),
        ("Letter paper", PaperSize::Letter),
        ("Legal paper", PaperSize::Legal),
        ("A4 paper", PaperSize::A4),
    ] {
        page.choose_in_palette(&format!("Page setup: {row}")).await;
        assert_eq!(setup(&page).paper, paper, "{row}");
    }
    let mut margins = Vec::new();
    for row in ["wide margins", "narrow margins", "normal margins"] {
        page.choose_in_palette(&format!("Page setup: {row}")).await;
        margins.push(setup(&page).margins.top.get());
    }
    assert!(
        margins[0] > margins[2] && margins[2] > margins[1],
        "{margins:?}"
    );
    page.choose_in_palette("Page setup: landscape").await;
    page.choose_in_palette("Page setup: portrait").await;
    assert_eq!(setup(&page).orientation, PageOrientation::Portrait);
}

/// `TRAME-UI-295`: a validation, a conditional format and a filter view are
/// each set and taken back by the controls of the page. So is a scale
/// (`TRAME-UI-345`).
#[wasm_bindgen_test]
async fn each_data_rule_leaves_by_the_button_of_its_section() {
    const RULE_FIELD: &str = "[data-section=\"trame.validation\"] input.ambre-kit-text";
    const REMOVE: &str = "[aria-label=\"Remove the rule\"]";
    const LINE: &str = ".ambre-trame-rule";
    const NAME: &str = "[aria-label=\"Name of the view\"]";
    let mut page = Page::with(&[(0, 0, "head"), (1, 0, "a"), (2, 0, "b")]).await;
    page.choose_at(cell(1, 0), "Data validation...").await;
    page.settle_later().await;
    page.type_in(RULE_FIELD, "a, b").await;
    page.press_on("[aria-label=\"Save the rule\"]").await;
    assert_eq!(page.all(REMOVE).len(), 1, "the rule is stored");
    page.press_on(REMOVE).await;
    assert!(page.all(REMOVE).is_empty(), "the rule is gone");

    page.choose_at(cell(1, 0), "Conditional formatting...")
        .await;
    page.settle_later().await;
    const VALUE: &str = "[data-section=\"trame.cond_formats\"] input[aria-label=\"Value\"]";
    const ADD: &str = "[data-section=\"trame.cond_formats\"] .ambre-trame-protect-add";
    const SAVE: &str = "[aria-label=\"Save the format\"]";
    for value in ["3", "4"] {
        page.press_on(ADD).await;
        page.type_in(VALUE, value).await;
        // `TRAME-UI-386`: the form ends on words.
        let ends =
            page.texts("[data-section=\"trame.cond_formats\"] .ambre-trame-form-actions button");
        assert_eq!(ends, ["Save", "Cancel"]);
        page.press_on(SAVE).await;
    }
    let lines = |page: &Page| page.texts("[data-rule] .ambre-trame-name-go > span");
    let both = lines(&page);
    assert_eq!(both.len(), 2, "the formats are stored: {both:?}");
    // The last goes first, and its other arrow takes the focus (`TRAME-UI-318`).
    page.all(".ambre-trame-rule-up")[1].click();
    page.settle().await;
    let moved = lines(&page);
    assert_eq!([&moved[0], &moved[1]], [&both[1], &both[0]]);
    page.settle_later().await;
    let held = document().active_element().map(|e| e.class_name());
    let held = held.unwrap_or_default();
    assert!(held.contains("ambre-trame-rule-down"), "the focus: {held}");
    // A press opens the first in its place (`TRAME-UI-316`).
    page.press_on("[data-rule] .ambre-trame-name-go").await;
    page.type_in(VALUE, "5").await;
    page.press_on(SAVE).await;
    let changed = lines(&page);
    assert!(changed[0].contains('5'), "changed in place: {changed:?}");
    assert_eq!(changed[1], both[0]);
    page.press_on("[aria-label=\"Remove the format\"]").await;
    assert_eq!(page.all(LINE).len(), 1, "one format left");
    page.press_on("[aria-label=\"Remove the format\"]").await;
    assert!(page.all(LINE).is_empty(), "the format is gone");

    // A scale takes its colours in the place of a style (`TRAME-UI-345`).
    const FORM: &str = "[data-section=\"trame.cond_formats\"]";
    page.press_on(ADD).await;
    page.press_on(&format!(
        "{FORM} .ambre-select-trigger[aria-label=\"New conditional format\"]"
    ))
    .await;
    page.press_labelled(
        &format!("{FORM} .ambre-select-option"),
        "Scale of three colours",
    )
    .await;
    assert!(
        page.all(&format!("{FORM} [aria-label=\"Style\"]"))
            .is_empty()
    );
    assert_eq!(page.all(&format!("{FORM} .ambre-trame-cf-custom")).len(), 3);
    page.press_on(SAVE).await;
    let scale = lines(&page);
    assert!(scale[0].starts_with("Scale of three colours"), "{scale:?}");
    page.press_on("[aria-label=\"Remove the format\"]").await;

    page.choose_at(cell(1, 0), "Filter the column").await;
    page.press_labelled(".ambre-filter-popover .mode", "By values")
        .await;
    page.press_labelled(".ambre-filter-popover button", "For everyone")
        .await;
    page.type_in(NAME, "Mine").await;
    let field = page.el(NAME);
    page.press_key_on(&field, "Enter", NONE).await;
    assert_eq!(page.all(LINE).len(), 1, "the view is stored");
    page.press_on("[aria-label=\"Delete the view\"]").await;
    assert!(page.all(LINE).is_empty(), "the view is gone");
}

/// `TRAME-UI-328`, `TRAME-UI-244`, `TRAME-UI-329`: a filter for this user
/// alone writes nothing until it is saved for everyone, and the saved view
/// takes another name. A reader gets the first gesture alone.
#[wasm_bindgen_test]
async fn a_user_filters_for_their_eyes_alone() {
    const FILTER: &str = ".ambre-filter-popover";
    const BAR: &str = ".ambre-trame-view-bar";
    const NOTE: &str = ".ambre-trame-view-note";
    let mut page = Page::with(&[(0, 0, "head"), (1, 0, "a"), (2, 0, "b")]).await;
    page.choose_at(cell(1, 0), "Filter the column").await;
    page.writes();
    page.press_labelled(".ambre-filter-popover button", "Only for me")
        .await;
    assert!(page.all(FILTER).is_empty(), "the popover closed");
    assert_eq!(page.all(BAR).len(), 1, "the bar names the view");
    assert_eq!(page.texts(NOTE), ["Nobody else sees this filter."]);
    let sent = page.writes();
    assert!(sent.iter().all(|c| !c.is_mutating()), "{sent:?}");

    page.press_on(".ambre-trame-view-save").await;
    assert_eq!(page.texts(".ambre-trame-view-name"), ["View 1"]);
    assert_eq!(page.texts(NOTE), ["Open for you alone."]);
    assert!(page.all(".ambre-trame-view-save").is_empty(), "saved once");
    page.press_on(".ambre-trame-view-leave").await;
    assert!(page.all(BAR).is_empty(), "the view is left");
    page.press_on("[aria-label=\"Rename the view\"]").await;
    let field = "[aria-label=\"New name of the view\"]";
    page.type_in(field, "Late only").await;
    let input = page.el(field);
    page.press_key_on(&input, "Enter", NONE).await;
    assert_eq!(
        page.texts(".ambre-trame-views .ambre-trame-rule > span"),
        ["Late only"]
    );

    page.give_role(ambre_bus::Role::Viewer).await;
    page.choose_in_palette("Filter the column").await;
    let offered = page.texts(".ambre-filter-actions button");
    assert_eq!(offered, ["Only for me", "Cancel"]);
    page.press_labelled(".ambre-filter-popover button", "Only for me")
        .await;
    assert_eq!(page.all(BAR).len(), 1, "a reader has a view");
    assert!(page.all(".ambre-trame-view-save").is_empty());
}

/// `CHROME-745`: Conditional formatting... from the palette brings its section
/// into view, with the keyboard focus on it.
#[wasm_bindgen_test]
async fn a_command_that_opens_a_section_shows_it() {
    let _styled = crate::shell::walk::Styled::whole(crate::shell::walk::Width::Desktop).await;
    let mut page = Page::with(&[(0, 0, "3"), (1, 0, "4")]).await;
    page.select_range((0, 0), (1, 0)).await;
    page.choose_in_palette("Conditional formatting...").await;
    page.settle_later().await;
    let head = page.el("[data-section=\"trame.cond_formats\"] .ambre-ctx-section-head");
    let list = page.el(".ambre-ctx-sections").get_bounding_client_rect();
    let at = head.get_bounding_client_rect();
    assert!(
        at.top() >= list.top() - 1.0 && at.bottom() <= list.bottom() + 1.0,
        "the head stands at {} in {}..{}",
        at.top(),
        list.top(),
        list.bottom()
    );
    let focused = document().active_element();
    assert!(
        head.is_same_node(focused.as_deref()),
        "the head has the focus"
    );
}

/// `TRAME-UI-382`: on a phone, the bar of a view shows in a row of its own, in
/// an edit and out of one. Its name, its note and its buttons stay inside.
#[wasm_bindgen_test]
async fn the_bar_of_a_view_fits_a_phone() {
    let _styled = crate::shell::walk::Styled::whole(crate::shell::walk::Width::Phone).await;
    let mut page = Page::with(&[(0, 0, "head"), (1, 0, "a"), (2, 0, "b")]).await;
    let holds = |page: &Page, when: &str| {
        let bar = page.el(".ambre-trame-view-bar").get_bounding_client_rect();
        let grid = page.el(".ambre-content").get_bounding_client_rect();
        let across = page.el(".ambre-shell").get_bounding_client_rect();
        assert!(bar.height() > 0.0, "{when}: the bar shows");
        assert_eq!(bar.width(), across.width(), "{when}: a row of its own");
        assert_eq!(bar.bottom(), grid.top(), "{when}: over the grid");
        for part in page.all(".ambre-trame-view-bar > *") {
            let at = part.get_bounding_client_rect();
            let inside = at.left() >= bar.left() && at.right() <= bar.right();
            assert!(
                inside,
                "{when}: {} ends at {}",
                part.class_name(),
                at.right()
            );
        }
    };
    const PHONE: &str = "390px";
    let shell = page.el(".ambre-shell");
    shell.style().set_property("width", PHONE).unwrap();
    page.choose_at(cell(1, 0), "Filter the column").await;
    page.press_labelled(".ambre-filter-popover button", "Only for me")
        .await;
    holds(&page, "a view of one's own");
    page.press_key("F2", NONE).await;
    holds(&page, "in an edit");
    page.press_on(".ambre-trame-view-save").await;
    assert_eq!(page.all(".ambre-trame-view-anchor").len(), 1, "it is open");
    holds(&page, "a saved view");
    page.press_on(".ambre-trame-view-leave").await;
    assert!(page.all(".ambre-trame-view-bar").is_empty());
}

/// `TRAME-UI-419`, `TRAME-UI-415`, `TRAME-461`: from the menu of a cell, the
/// section shows the rows that go. Each box shows its result, and the button
/// removes them. A row that repeats the title is not one of them.
#[wasm_bindgen_test]
async fn the_duplicate_rows_go_from_their_button() {
    const SECTION: &str = "[data-section=\"trame.duplicates\"]";
    let rows = [
        (0, 0, "Name"),
        (0, 1, "Mail"),
        (1, 0, "Lea"),
        (1, 1, "a"),
        (2, 0, "LEA"),
        (2, 1, "a"),
        (3, 0, "Noe"),
        (3, 1, "b"),
        (4, 0, "noe"),
        (4, 1, "c"),
        (5, 0, "Name"),
        (5, 1, "d"),
    ];
    let mut page = Page::with(&rows).await;
    page.choose_at(cell(1, 0), "Remove duplicate rows...").await;
    page.settle_later().await;
    let status = format!("{SECTION} [role=status]");
    let button = format!("{SECTION} .ambre-btn-primary");
    assert_eq!(page.texts(&button), ["Remove 1 row"]);
    assert_eq!(
        page.texts(&format!("{SECTION} .ambre-trame-columns span")),
        ["Name", "Mail"]
    );
    page.all(&format!("{SECTION} .ambre-trame-columns input"))[1].click();
    page.settle().await;
    assert_eq!(page.texts(&button), ["Remove 2 rows"]);
    assert_eq!(page.text(2, 0), "LEA", "nothing is written yet");
    page.press_on(&button).await;
    // The title is no row to compare: the last row reads as it does, and stays.
    let names: Vec<String> = (0..5).map(|row| page.text(row, 0)).collect();
    assert_eq!(names, ["Name", "Lea", "Noe", "Name", ""]);
    assert_eq!(page.texts(&status), ["2 rows removed, 3 left."]);
    assert!(page.el(&button).has_attribute("disabled"));
}

/// `TRAME-UI-419`, `TRAME-UI-418`, `TRAME-465`: from the palette, the section
/// splits the texts on the separator they hold most often. Its button names the
/// filled cell in the way.
#[wasm_bindgen_test]
async fn a_text_splits_from_its_button() {
    const SECTION: &str = "[data-section=\"trame.split\"]";
    let rows = [(0, 0, "Lea,Paris;75"), (1, 0, "Noe,Lyon"), (1, 1, "held")];
    let mut page = Page::with(&rows).await;
    page.select_range((0, 0), (1, 0)).await;
    page.choose_in_palette("Split the text into columns...")
        .await;
    page.settle_later().await;
    let button = format!("{SECTION} .ambre-btn-primary");
    assert_eq!(page.texts(&button), ["Replace 1 cell"]);
    assert_eq!(page.text(1, 1), "held", "nothing is written yet");
    page.press_on(&button).await;
    let first: Vec<String> = (0..2).map(|col| page.text(0, col)).collect();
    let second: Vec<String> = (0..2).map(|col| page.text(1, col)).collect();
    assert_eq!(
        (first, second),
        (
            vec!["Lea".to_owned(), "Paris;75".to_owned()],
            vec!["Noe".to_owned(), "Lyon".to_owned()],
        )
    );
}
