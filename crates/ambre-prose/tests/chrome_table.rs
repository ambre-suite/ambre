//! The table sections of the Prose context panel, mounted in headless
//! Chrome (`features/ambre-spec-prose-table-configuration.md section 4`).
//!
//! The chrome is wasm-only Leptos, so these tests run under
//! `wasm-bindgen-test-runner` in headless Chrome. On the host target the
//! whole file is empty.
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

/// The controls that leave the context panel, for the three applications.
#[path = "../../ambre-chrome/tests/support/panel_edge.rs"]
mod panel_edge;

use ambre_bus::app::grid::{CellPos, CellRect, Col, Row};
use ambre_core::index::Pos;
use ambre_core::{Count, PrintLength, Pt};
use ambre_prose::chrome::{self, ProseSignals};
use ambre_prose::message::{BlockId, TablePlace};
use ambre_prose::ui::panel::{self, TableFocus};
use ambre_prose::ui::table_write::{CellReading, CellScope, TableEdit, TableWrite};
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

/// The panel of the page, mounted with its head.
fn mount_panel(signals: ProseSignals) -> web_sys::Element {
    use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
    let prefs = PanelPrefs::new(DockSide::Right, PanelWidth::DEFAULT, Fold::Open);
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(target, move || {
        let content = chrome::prose_panel(signals);
        view! { <ContextPanel prefs=prefs title=content.title subtitle=content.subtitle sections=content.sections cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
    }));
    container
}

fn section_heads(root: &web_sys::Element) -> Vec<String> {
    let found = root
        .query_selector_all(".ambre-ctx-section-head > span")
        .unwrap();
    (0..found.length())
        .filter_map(|i| found.item(i)?.text_content())
        .collect()
}

/// The sections that show open, by their head.
fn open_heads(root: &web_sys::Element) -> Vec<String> {
    let found = root
        .query_selector_all(
            "[data-section]:not([data-folded=\"true\"]) .ambre-ctx-section-head > span",
        )
        .unwrap();
    (0..found.length())
        .filter_map(|i| found.item(i)?.text_content())
        .collect()
}

fn head_text(root: &web_sys::Element, selector: &str) -> String {
    root.query_selector(selector)
        .unwrap()
        .and_then(|e| e.text_content())
        .unwrap_or_default()
}

fn n(value: u32) -> Count<panel::GridCount> {
    Count::new(value)
}

/// The scope of the cell at row 1, column 0 of a table, and what it shows.
fn in_a_table(signals: ProseSignals, focus: TableFocus) -> CellScope {
    let at = CellPos::new(Pos::<Row>::new(1), Pos::<Col>::new(0));
    let scope = CellScope {
        table: BlockId::new(ambre_core::PeerId::new(1), ambre_core::OpCounter::new(7)),
        rect: CellRect::cell(at),
        region: None,
    };
    signals.table_focus.set(focus);
    signals.cell_scope.set(Some(scope));
    signals.cell_reading.set(Some(CellReading {
        fill: None,
        valign: ambre_core::CellVAlign::Top,
        padding: PrintLength::<Pt>::new(4.0),
        col_width: PrintLength::<Pt>::new(120.0),
        row_height: PrintLength::<Pt>::new(20.0),
        table_width: PrintLength::<Pt>::new(360.0),
        place: TablePlace::Left,
        header_rows: ambre_core::index::Len::<Row>::ZERO,
    }));
    scope
}

/// `PROSE-UI-472`: with the caret in a cell, the panel shows the sections
/// of a caret, then Cell. Rows and columns, Table and Page follow, folded.
#[wasm_bindgen_test]
async fn a_caret_in_a_cell_adds_cell_then_the_folded_table_sections() {
    let signals = ProseSignals::new();
    signals.caret.set(Some(Pos::new(1)));
    in_a_table(signals, TableFocus::Caret);
    let root = mount_panel(signals);
    leptos::task::tick().await;
    assert_eq!(
        section_heads(&root),
        [
            "Style",
            "Text",
            "Paragraph",
            "Actions",
            "Cell",
            "Rows and columns",
            "Table",
            "Page"
        ]
        .map(str::to_owned)
    );
    assert_eq!(
        open_heads(&root),
        ["Style", "Text", "Paragraph", "Cell"].map(str::to_owned)
    );
    assert_eq!(head_text(&root, ".ambre-ctx-title"), "Caret");
    root.remove();
}

/// `PROSE-UI-473`, `PROSE-UI-475`: over a selection of cells, Cell and Rows
/// and columns show open, then Table, Text and Paragraph folded. The head
/// reads `Cells` over the count of the selection. `CHROME-650`: the rows
/// and columns end on the Size group.
#[wasm_bindgen_test]
async fn a_selection_of_cells_opens_cell_and_rows_and_columns() {
    let signals = ProseSignals::new();
    in_a_table(
        signals,
        TableFocus::Cells {
            cells: n(4),
            rows: n(2),
            cols: n(2),
        },
    );
    let root = mount_panel(signals);
    leptos::task::tick().await;
    assert_eq!(
        section_heads(&root),
        ["Cell", "Rows and columns", "Table", "Text", "Paragraph"].map(str::to_owned)
    );
    assert_eq!(
        open_heads(&root),
        ["Cell", "Rows and columns"].map(str::to_owned)
    );
    assert_eq!(head_text(&root, ".ambre-ctx-title"), "Cells");
    assert_eq!(
        head_text(&root, ".ambre-ctx-subtitle"),
        "4 cells \u{b7} 2 rows, 2 columns"
    );
    assert_eq!(
        ambre_chrome::unreached_controls(&root),
        Vec::<String>::new()
    );
    // `CHROME-650`: the section ends on the Size group, a column width then
    // a row height. Distribute columns follows it, with no label.
    let list = root
        .query_selector_all(&format!(
            ".ambre-ctx-section[data-section=\"{}\"] .ambre-kit-label",
            panel::ROWS_COLS.as_str()
        ))
        .unwrap();
    let labels: Vec<String> = (0..list.length())
        .filter_map(|i| list.item(i))
        .filter_map(|l| l.text_content())
        .collect();
    assert!(
        labels.ends_with(&["Column width".to_owned(), "Row height".to_owned()]),
        "{labels:?}"
    );
    root.remove();
}

/// `PROSE-UI-474`, `PROSE-UI-475`: over a selected table, Table and Cell
/// show open, then Rows and columns, Text and Paragraph folded. The head
/// reads `Table` over its rows and columns.
#[wasm_bindgen_test]
async fn a_selected_table_opens_table_and_cell() {
    let signals = ProseSignals::new();
    in_a_table(
        signals,
        TableFocus::Table {
            rows: n(4),
            cols: n(3),
        },
    );
    let root = mount_panel(signals);
    leptos::task::tick().await;
    assert_eq!(
        section_heads(&root),
        ["Table", "Cell", "Rows and columns", "Text", "Paragraph"].map(str::to_owned)
    );
    assert_eq!(open_heads(&root), ["Table", "Cell"].map(str::to_owned));
    assert_eq!(head_text(&root, ".ambre-ctx-title"), "Table");
    assert_eq!(head_text(&root, ".ambre-ctx-subtitle"), "4 rows, 3 columns");
    assert_eq!(
        ambre_chrome::unreached_controls(&root),
        Vec::<String>::new()
    );
    root.remove();
}

/// `PROSE-UI-746`: the lengths of a table follow the measure of the document
/// while their section stays open.
#[wasm_bindgen_test]
async fn the_lengths_of_a_table_follow_the_measure_of_the_document() {
    use ambre_client_core::MeasureSystem;
    let cells = TableFocus::Cells {
        cells: n(4),
        rows: n(2),
        cols: n(2),
    };
    let table = TableFocus::Table {
        rows: n(4),
        cols: n(3),
    };
    for (focus, section, fields) in [(cells, panel::ROWS_COLS, 2), (table, panel::TABLE, 1)] {
        let signals = ProseSignals::new();
        in_a_table(signals, focus);
        let root = mount_panel(signals);
        for (measure, unit) in [
            (MeasureSystem::Metric, "cm"),
            (MeasureSystem::UsCustomary, "in"),
            (MeasureSystem::Metric, "cm"),
        ] {
            signals.ruler.update(|ruler| ruler.measure = measure);
            leptos::task::tick().await;
            let units = root
                .query_selector_all(&format!(
                    "[data-section=\"{}\"] .ambre-stepper-unit",
                    section.as_str()
                ))
                .unwrap();
            let units: Vec<String> = (0..units.length())
                .filter_map(|i| units.item(i)?.text_content())
                .collect();
            assert_eq!(units, vec![unit; fields], "{measure:?}");
        }
        root.remove();
    }
}

/// A control of a table section writes over the cells shown at its pick.
/// A command of a section lands where the view drains it.
#[wasm_bindgen_test]
async fn a_table_control_writes_over_the_cells_shown_at_its_pick() {
    let signals = ProseSignals::new();
    let scope = in_a_table(
        signals,
        TableFocus::Table {
            rows: n(2),
            cols: n(2),
        },
    );
    let root = mount_panel(signals);
    leptos::task::tick().await;
    let full: web_sys::HtmlElement = root
        .query_selector("button[aria-label=\"Full width\"]")
        .unwrap()
        .expect("the full width button")
        .dyn_into()
        .unwrap();
    full.click();
    assert_eq!(
        signals.table_write.get_untracked(),
        Some(TableWrite {
            scope,
            edit: TableEdit::Width(None),
        })
    );
    let delete: web_sys::HtmlElement = root
        .query_selector("button[aria-label=\"Delete table\"]")
        .unwrap()
        .expect("the delete of the table")
        .dyn_into()
        .unwrap();
    delete.click();
    assert_eq!(
        signals.format.get_untracked(),
        Some(ambre_prose::ui::commands::TABLE_DELETE)
    );
    root.remove();
}

/// `PROSE-UI-479`: the context menu over a cell lists the clipboard, then
/// the inserts and the deletes, merge and unmerge, the three selects and
/// Delete table.
#[wasm_bindgen_test]
fn the_menu_of_a_cell_lists_the_table_after_the_clipboard() {
    use ambre_chrome::{Availability, MenuEntry};
    use ambre_prose::ui::commands as c;
    let entries = chrome::cell_entries(chrome::MenuSelection::Caret, TableFocus::Caret, None);
    let items: Vec<_> = entries
        .iter()
        .filter_map(|e| match e {
            MenuEntry::Item(item) => Some((item.command(), item.availability())),
            _ => None,
        })
        .collect();
    let ids: Vec<_> = items.iter().map(|(id, _)| *id).collect();
    let mut expected = vec![c::CUT, c::COPY, c::PASTE];
    expected.extend(c::TABLE_CONTEXT_MENU);
    assert_eq!(ids, expected);
    assert_eq!(items[0].1, Availability::Disabled, "no text to cut");
    assert!(matches!(entries[3], MenuEntry::Separator));
    let words: Vec<_> = items[3..]
        .iter()
        .map(|(id, _)| ambre_commands::find(c::COMMANDS, *id).unwrap().title.en)
        .collect();
    assert_eq!(
        words,
        [
            "Insert a row above",
            "Insert a row below",
            "Insert a column to the left",
            "Insert a column to the right",
            "Delete row",
            "Delete column",
            "Merge cells",
            "Unmerge",
            "Select row",
            "Select column",
            "Select table",
            "Delete table",
        ]
    );
}

/// `PROSE-UI-575`: a press on each entry of a cell's menu that inserts,
/// deletes, merges or unmerges reports the command of that entry.
#[wasm_bindgen_test]
fn each_entry_of_the_cell_menu_reports_its_command() {
    use ambre_core::{Commands, Css, Point, Px, StaticKey};
    use ambre_prose::ui::commands as c;
    for id in [
        c::TABLE_INSERT_BELOW,
        c::TABLE_INSERT_RIGHT,
        c::TABLE_DELETE_ROWS,
        c::TABLE_DELETE_COLS,
        c::TABLE_DELETE,
        c::TABLE_MERGE,
        c::TABLE_UNMERGE,
    ] {
        let label = ambre_commands::find(c::COMMANDS, id).unwrap().title.en;
        let entries = RwSignal::new(chrome::cell_entries(
            chrome::MenuSelection::Caret,
            TableFocus::Caret,
            None,
        ));
        let at = Px::<Css>::new(10.0);
        let pos = RwSignal::new(Some(Point::new(at, at)));
        let fired = RwSignal::new(None::<StaticKey<Commands>>);
        let on_command = Callback::new(move |id| fired.set(Some(id)));
        let root = document().create_element("div").unwrap();
        document().body().unwrap().append_child(&root).unwrap();
        let target: web_sys::HtmlElement = root.clone().dyn_into().unwrap();
        StoredValue::new_local(mount_to(target, move || {
            view! { <ambre_chrome::ContextMenu pos=pos entries=entries on_command=on_command /> }
        }));
        let rows = root.query_selector_all(".ambre-ctx-item").unwrap();
        let row = (0..rows.length())
            .filter_map(|i| rows.item(i)?.dyn_into::<web_sys::HtmlElement>().ok())
            .find(|row| {
                let shown = row.query_selector(".ambre-ctx-label").unwrap();
                shown.and_then(|l| l.text_content()).as_deref() == Some(label)
            })
            .expect("a row of that label in the menu");
        row.click();
        assert_eq!(fired.get_untracked(), Some(id), "{label}");
        root.remove();
    }
}

/// The bar of the page, mounted.
fn mount_bar(signals: ProseSignals) -> web_sys::Element {
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(target, move || {
        view! { <chrome::ProseFormatBar signals=signals cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
    }));
    container
}

/// `PROSE-UI-478`: over a selection of cells, the bar reads Fill, Borders,
/// Merge, a separator, a row below, a column to the right and Delete row.
/// Each entry is a control the panel shows for the cells.
#[wasm_bindgen_test]
async fn the_bar_over_cells_reads_fill_borders_merge_then_the_lines() {
    let signals = ProseSignals::new();
    in_a_table(
        signals,
        TableFocus::Cells {
            cells: n(4),
            rows: n(2),
            cols: n(2),
        },
    );
    let bar = mount_bar(signals);
    leptos::task::tick().await;
    assert!(bar.query_selector(".ambre-format-bar").unwrap().is_none());
    signals.cell_bar.set(Some(ambre_core::Point::new(
        ambre_core::Px::<ambre_core::View>::new(200.0),
        ambre_core::Px::<ambre_core::View>::new(100.0),
    )));
    leptos::task::tick().await;
    let found = bar.query_selector_all("[data-reach]").unwrap();
    let reaches: Vec<String> = (0..found.length())
        .filter_map(|i| {
            found
                .item(i)?
                .dyn_into::<web_sys::Element>()
                .ok()?
                .get_attribute("data-reach")
        })
        .collect();
    let mut seen = reaches.clone();
    seen.dedup();
    let expected: Vec<String> = panel::PanelKind::Cells
        .bar()
        .iter()
        .map(|entry| entry.marker())
        .collect();
    assert_eq!(seen, expected);
    assert_eq!(
        bar.query_selector_all(".ambre-format-sep")
            .unwrap()
            .length(),
        1
    );

    let root = mount_panel(signals);
    leptos::task::tick().await;
    for entry in panel::PanelKind::Cells.bar() {
        let marker = entry.marker();
        assert!(
            root.query_selector(&format!("[data-reach=\"{marker}\"]"))
                .unwrap()
                .is_some(),
            "{marker} is a control of the panel"
        );
    }
    bar.remove();
    root.remove();
}

/// `PROSE-UI-480`: on a phone, a selection of cells raises the quick sheet
/// with the entries of the bar over them. A caret alone raises none, and
/// the text bar gives way to the sheet.
#[wasm_bindgen_test]
async fn a_selection_of_cells_raises_the_quick_sheet() {
    use ambre_chrome::{PanelContent, PhoneSheet, QuickSheet};
    let signals = ProseSignals::new();
    signals.caret.set(Some(Pos::new(1)));
    let content = PanelContent {
        title: Signal::stored("Cells".to_owned()),
        subtitle: Signal::stored("4 cells".to_owned()),
        sections: Signal::stored(Vec::new()),
        aside: None,
    };
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(target, move || {
        view! {
            <QuickSheet
                focus=chrome::quick_focus(signals)
                panel=signals.sheet
                content=content
                entries=Signal::stored(chrome::quick_entries())
                on_command=Callback::new(|_| {})
            />
            <chrome::ProseTextBar signals=signals />
        }
    }));
    leptos::task::tick().await;
    let sheet: web_sys::HtmlElement = container
        .query_selector(".ambre-quick-sheet")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    let hidden = |sheet: &web_sys::HtmlElement| {
        sheet.style().get_property_value("display").unwrap() == "none"
    };
    assert!(hidden(&sheet), "a caret raises no quick sheet");
    assert!(
        container
            .query_selector(".ambre-prose-text-bar")
            .unwrap()
            .is_some()
    );
    signals.cell_bar.set(Some(ambre_core::Point::new(
        ambre_core::Px::<ambre_core::View>::new(100.0),
        ambre_core::Px::<ambre_core::View>::new(100.0),
    )));
    leptos::task::tick().await;
    assert!(!hidden(&sheet));
    assert!(
        container
            .query_selector(".ambre-prose-text-bar")
            .unwrap()
            .is_none(),
        "the text bar gives way"
    );
    let found = sheet.query_selector_all("[data-reach]").unwrap();
    let reaches: Vec<String> = (0..found.length())
        .filter_map(|i| {
            found
                .item(i)?
                .dyn_into::<web_sys::Element>()
                .ok()?
                .get_attribute("data-reach")
        })
        .collect();
    let expected: Vec<String> = panel::PanelKind::Cells
        .bar()
        .iter()
        .map(|entry| entry.marker())
        .collect();
    assert_eq!(reaches, expected);
    assert_eq!(signals.sheet.get_untracked(), PhoneSheet::Closed);
    container.remove();
}

/// The shared parts a section of the panel draws, in order.
fn parts_of(root: &web_sys::Element, section: &str) -> Vec<String> {
    let section = root
        .query_selector(&format!(".ambre-ctx-section[data-section=\"{section}\"]"))
        .unwrap()
        .expect("the section");
    ambre_chrome::cell::cell_parts(&section)
}

/// `CHROME-651`, `CHROME-641`: the cell section draws the shared fill,
/// borders, two alignments and merge split button of the toolkit, in that
/// order. `CHROME-643`: the rows and columns section draws the shared Row
/// and Column groups, each with two inserts that read their direction, then
/// a trash.
#[wasm_bindgen_test]
async fn the_table_sections_draw_the_shared_cell_parts() {
    let signals = ProseSignals::new();
    in_a_table(
        signals,
        TableFocus::Cells {
            cells: n(4),
            rows: n(2),
            cols: n(2),
        },
    );
    let root = mount_panel(signals);
    leptos::task::tick().await;
    assert_eq!(
        parts_of(&root, panel::CELL.as_str()),
        [
            "fill",
            "borders",
            "border-colour",
            "border-line",
            "h-align",
            "v-align",
            "merge",
        ]
        .map(str::to_owned)
    );
    let split = root
        .query_selector("[data-cell-part=\"merge\"]")
        .unwrap()
        .expect("the merge");
    assert_eq!(
        split
            .query_selector_all(":scope > button")
            .unwrap()
            .length(),
        2,
        "the merge is a split button"
    );
    assert_eq!(
        parts_of(&root, panel::ROWS_COLS.as_str()),
        ["line-group", "line-group"].map(str::to_owned)
    );
    let groups = root
        .query_selector_all("[data-cell-part=\"line-group\"]")
        .unwrap();
    for (i, (caption, labels)) in [("Row", ["Above", "Below"]), ("Column", ["Left", "Right"])]
        .into_iter()
        .enumerate()
    {
        let group: web_sys::Element = groups
            .item(u32::try_from(i).unwrap())
            .unwrap()
            .dyn_into()
            .unwrap();
        let first = group.first_element_child().expect("the caption first");
        assert_eq!(first.text_content().as_deref(), Some(caption));
        let buttons = group.query_selector_all("button.ambre-action").unwrap();
        assert_eq!(buttons.length(), 3, "{caption}: two inserts and a trash");
        for (k, label) in labels.into_iter().enumerate() {
            let button: web_sys::Element = buttons
                .item(u32::try_from(k).unwrap())
                .unwrap()
                .dyn_into()
                .unwrap();
            let read = button
                .query_selector(".ambre-action-label")
                .unwrap()
                .and_then(|l| l.text_content());
            assert_eq!(read.as_deref(), Some(label));
        }
        let trash: web_sys::Element = buttons.item(2).unwrap().dyn_into().unwrap();
        assert!(trash.class_list().contains("ambre-action-icon"));
    }
    let cell = root
        .query_selector(&format!("[data-section=\"{}\"]", panel::CELL.as_str()))
        .unwrap()
        .expect("the cell section");
    // `CHROME-640`: the padding, which Prose alone declares, sits at the tail.
    assert_shared_rows_run_unbroken(&cell);
    assert_eq!(
        field_labels(&cell).last().map(String::as_str),
        Some("Padding")
    );
    // `CHROME-642`: a Prose cell offers four alignments, Justify last, and
    // declares no wrap.
    let aligns = cell
        .query_selector_all("[data-cell-part=\"h-align\"] [role=\"radio\"]")
        .unwrap();
    assert_eq!(aligns.length(), 4);
    let last: web_sys::Element = aligns.item(3).unwrap().dyn_into().unwrap();
    assert_eq!(last.get_attribute("aria-label").as_deref(), Some("Justify"));
    assert!(!field_labels(&cell).iter().any(|l| l.contains("Wrap")));
    root.remove();
}

/// The label of each field of `section`, in order.
fn field_labels(section: &web_sys::Element) -> Vec<String> {
    let fields = section
        .query_selector_all(".ambre-kit-field > .ambre-kit-label")
        .unwrap();
    (0..fields.length())
        .filter_map(|i| fields.item(i))
        .filter_map(|f| f.text_content())
        .collect()
}

/// `CHROME-640`: the fields of `section` that hold a shared cell part run
/// one after another, with no field of the application between two.
fn assert_shared_rows_run_unbroken(section: &web_sys::Element) {
    let fields = section.query_selector_all(".ambre-kit-field").unwrap();
    let shared: Vec<bool> = (0..fields.length())
        .filter_map(|i| fields.item(i))
        .filter_map(|f| f.dyn_into::<web_sys::Element>().ok())
        .map(|f| f.query_selector("[data-cell-part]").unwrap().is_some())
        .collect();
    let first = shared.iter().position(|s| *s).expect("a shared row");
    let last = shared.iter().rposition(|s| *s).expect("a shared row");
    assert!(
        shared[first..=last].iter().all(|s| *s),
        "a row of Prose sits between two shared rows: {:?}",
        field_labels(section)
    );
}

/// `CHROME-648`, `CHROME-649`: each pick of a shared cell control reaches
/// the page as one table edit. The edit names the property of its control,
/// and turns into one command.
#[wasm_bindgen_test]
async fn each_shared_cell_pick_reaches_the_page_as_one_table_edit() {
    use ambre_core::{BorderLine, BorderPen, BorderPreset, CellHAlign, CellVAlign};
    use ambre_prose::message::MergeMode;
    let signals = ProseSignals::new();
    let scope = in_a_table(
        signals,
        TableFocus::Cells {
            cells: n(4),
            rows: n(2),
            cols: n(2),
        },
    );
    let root = mount_panel(signals);
    leptos::task::tick().await;
    let press = |sel: &str| {
        root.query_selector(sel)
            .unwrap()
            .expect(sel)
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .click();
    };
    let mut written = Vec::new();
    let take = |written: &mut Vec<TableEdit>| {
        let write = signals.table_write.get_untracked().expect("one write");
        assert_eq!(write.scope, scope);
        assert!(write.command().is_some(), "{:?} is one command", write.edit);
        written.push(write.edit);
        signals.table_write.set(None);
    };
    press("[data-cell-part=\"h-align\"] [aria-label=\"Justify\"]");
    take(&mut written);
    press("[data-cell-part=\"v-align\"] [aria-label=\"Align middle\"]");
    take(&mut written);
    press("[data-cell-part=\"borders\"] > button");
    leptos::task::tick().await;
    press("[data-cell-part=\"borders\"] [aria-label=\"Bottom border\"]");
    take(&mut written);
    press("[data-cell-part=\"merge\"] > button:first-of-type");
    take(&mut written);
    press("[data-cell-part=\"merge\"] [aria-label=\"Merge options\"]");
    leptos::task::tick().await;
    press("[data-cell-part=\"merge\"] .ambre-split-item:nth-child(2)");
    take(&mut written);
    assert_eq!(
        written,
        [
            TableEdit::HAlign(CellHAlign::Justify),
            TableEdit::VAlign(CellVAlign::Middle),
            TableEdit::Borders {
                preset: BorderPreset::Bottom,
                pen: BorderPen {
                    line: BorderLine::Solid,
                    colour: None,
                },
            },
            TableEdit::Merge(MergeMode::All),
            TableEdit::Merge(MergeMode::Down),
        ]
    );
    root.remove();
}

/// `CHROME-720`: no control of the table sections leaves the panel sideways.
#[wasm_bindgen_test]
async fn no_row_of_the_table_sections_leaves_the_panel_sideways() {
    let cells = TableFocus::Cells {
        cells: n(4),
        rows: n(2),
        cols: n(2),
    };
    let table = TableFocus::Table {
        rows: n(4),
        cols: n(3),
    };
    let mut past = Vec::new();
    for (case, focus) in [
        ("a caret", TableFocus::Caret),
        ("cells", cells),
        ("a table", table),
    ] {
        let found = panel_edge::past_the_edge(case, move || {
            let signals = ProseSignals::new();
            in_a_table(signals, focus);
            chrome::prose_panel(signals)
        });
        past.extend(found.await);
    }
    assert!(past.is_empty(), "{}", past.join("\n"));
}
