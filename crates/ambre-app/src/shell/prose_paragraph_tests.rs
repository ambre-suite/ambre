//! The settings of a paragraph in the context panel, from the control to the
//! document.

use super::prose_page::{Page, append};
use ambre_chrome::commands::ModifierKeys;
use ambre_core::{PrintLength, Pt};
use ambre_prose::message::{
    BlockId, BlockInit, HeadingLevel, KeepTogether, KeepWithNext, LineHeight, LoneLines,
    ProseCommand, SameStyleGap, StyleCommand, StyleEdit, TabAlignment, TabLeader,
};
use wasm_bindgen::JsCast as _;
use wasm_bindgen_test::wasm_bindgen_test;

const NONE: ambre_core::Flags<ModifierKeys> = ModifierKeys::NONE;
const PRIMARY: ambre_core::Flags<ModifierKeys> = ModifierKeys::PRIMARY;
const SHIFT: ambre_core::Flags<ModifierKeys> = ModifierKeys::SHIFT;
/// What the head of the closed fold says it hides.
const HIDDEN: &str = ".ambre-prose-more > summary > small";
const CHECKS: &str = ".ambre-prose-check > label";

/// Two paragraphs, with the caret in the first one that holds text.
async fn two() -> (Page, [BlockId; 2]) {
    let mut page = Page::with(&["one two", "three"]).await;
    page.press_key("Home", PRIMARY).await;
    page.press_key("ArrowDown", NONE).await;
    let blocks = page.state.root_blocks();
    (page, [blocks[1], blocks[2]])
}

/// The check box named `label`, on, off or mixed.
fn check(page: &Page, label: &str) -> (bool, bool) {
    let row = page.all(CHECKS).into_iter().find(|row| {
        let text = row.text_content();
        text.is_some_and(|text| text.trim() == label)
    });
    let input = row.and_then(|row| row.query_selector("input").ok().flatten());
    let input: web_sys::HtmlInputElement = input.expect("a check box").unchecked_into();
    (input.checked(), input.indeterminate())
}

fn points(at: f32) -> PrintLength<Pt> {
    PrintLength::<Pt>::new(at)
}

/// `PROSE-UI-718`, `PROSE-UI-722`: Exactly and At least show the height in
/// points, which the field sets. The cross gives the spacing back to the style.
#[wasm_bindgen_test]
async fn a_fixed_line_height_takes_its_points() {
    const HEIGHT: &str = ".ambre-ctx-panel [aria-label='Height of a line']";
    let (mut page, [block, _]) = two().await;
    let height = |page: &Page| page.state.paragraph_style_of(&block).line_height;
    assert_eq!(page.count(HEIGHT), 0);
    page.choose("Line spacing", "Exactly").await;
    assert!(matches!(height(&page), Some(LineHeight::Exact(_))));
    page.type_in(HEIGHT, "20").await;
    assert_eq!(height(&page), Some(LineHeight::Exact(points(20.0))));
    page.choose("Line spacing", "At least").await;
    assert_eq!(height(&page), Some(LineHeight::AtLeast(points(20.0))));
    page.press_control("Clear: Line spacing").await;
    assert_eq!(height(&page), None);
    assert_eq!(page.count(HEIGHT), 0);
    assert_eq!(page.count(".ambre-prose-set button"), 0);
    page.press_key("z", PRIMARY).await;
    assert_eq!(height(&page), Some(LineHeight::AtLeast(points(20.0))));
}

/// `PROSE-UI-720`, `PROSE-UI-719`: each check box sets its choice on every
/// paragraph of the selection. A mixed one shows a dash, and the head of the
/// fold names what is set.
#[wasm_bindgen_test]
async fn the_check_boxes_set_the_page_breaks() {
    let (mut page, [first, second]) = two().await;
    let style = |page: &Page, block| page.state.paragraph_style_of(&block);
    assert_eq!(page.texts(HIDDEN), [""]);
    page.press_labelled(CHECKS, "Keep with the next paragraph")
        .await;
    assert_eq!(
        style(&page, first).keep_with_next,
        Some(KeepWithNext::WithNext)
    );
    assert_eq!(style(&page, second).keep_with_next, None);
    assert_eq!(page.texts(HIDDEN), ["Kept with next"]);
    page.press_key("ArrowDown", SHIFT).await;
    page.press_key("ArrowRight", SHIFT).await;
    assert_eq!(check(&page, "Keep with the next paragraph"), (false, true));
    assert_eq!(page.texts(HIDDEN), ["Mixed page breaks"]);
    page.press_labelled(CHECKS, "Keep with the next paragraph")
        .await;
    page.press_labelled(CHECKS, "Keep the lines together").await;
    page.press_labelled(CHECKS, "Avoid lone lines").await;
    for block in [first, second] {
        let style = style(&page, block);
        assert_eq!(style.keep_with_next, Some(KeepWithNext::WithNext));
        assert_eq!(style.keep_together, Some(KeepTogether::Together));
        assert_eq!(style.lone_lines, Some(LoneLines::Allowed));
    }
    let named = "Kept with next, Lines together, Lone lines allowed";
    assert_eq!(page.texts(HIDDEN), [named]);
    page.press_control("Clear: Avoid lone lines").await;
    assert_eq!(style(&page, first).lone_lines, None);
    assert_eq!(check(&page, "Avoid lone lines"), (true, false));
}

/// `PROSE-UI-753`: the check box closes the space toward a neighbour of the
/// same style. The head of the fold names it, and its cross gives it back.
#[wasm_bindgen_test]
async fn the_check_box_closes_the_space_in_one_style() {
    const LABEL: &str = "No space between paragraphs of the same style";
    let (mut page, [block, _]) = two().await;
    let gap = |page: &Page| page.state.paragraph_style_of(&block).same_style_gap;
    page.press_labelled(CHECKS, LABEL).await;
    assert_eq!(gap(&page), Some(SameStyleGap::Closed));
    assert_eq!(page.texts(HIDDEN), ["Close in the same style"]);
    page.press_labelled(CHECKS, LABEL).await;
    assert_eq!(gap(&page), Some(SameStyleGap::Kept));
    page.press_control(&format!("Clear: {LABEL}")).await;
    assert_eq!(gap(&page), None);
}

/// `PROSE-UI-721`: a stop is added, moved, aligned, given a leader and removed
/// from the panel, each as one change of the paragraph of the caret.
#[wasm_bindgen_test]
async fn a_tab_stop_is_set_from_the_panel() {
    const AT: &str = ".ambre-ctx-panel [aria-label='Position of the tab stop']";
    let (mut page, [block, _]) = two().await;
    let stops = |page: &Page| page.state.tab_stops_of(&block);
    page.press_labelled(".ambre-ctx-panel button", "Add a tab stop")
        .await;
    assert_eq!(stops(&page).len(), 1);
    page.type_in(AT, "10").await;
    page.choose("Alignment of the tab stop", "Right").await;
    for (label, leader) in [
        ("Dashes", TabLeader::Dashed),
        ("Line", TabLeader::Line),
        ("Dots", TabLeader::Dotted),
    ] {
        page.choose("Leader of the tab stop", label).await;
        assert_eq!(stops(&page)[0].leader, leader);
    }
    let held = stops(&page);
    let [stop] = held.as_slice() else {
        panic!("one stop, moved in place: {held:?}");
    };
    assert_eq!(stop.alignment, TabAlignment::Right);
    let centimetres = f64::from(stop.position.get()) / 72.0 * 2.54;
    assert!((centimetres - 10.0).abs() < 0.01, "{centimetres}");
    assert_eq!(page.texts(HIDDEN), ["1 tab stop"]);
    page.press_labelled(".ambre-ctx-panel button", "Add a tab stop")
        .await;
    assert_eq!((page.count(AT), stops(&page).len()), (2, 2));
    page.press_control("Remove the tab stop").await;
    assert_eq!(stops(&page).len(), 1);
    assert_ne!(stops(&page), held, "the first one went");
}

/// `PROSE-UI-722`, `PROSE-STYLE-052`: in the edit view of a style, the cross of
/// a field gives it back to the parent. A style shows no tab stop.
#[wasm_bindgen_test]
async fn the_cross_of_a_style_gives_a_value_back_to_its_parent() {
    let mut page = Page::of(|state| {
        let level = HeadingLevel::H1;
        append(state, BlockInit::Heading { level }, "A heading");
    })
    .await;
    page.press_key("End", PRIMARY).await;
    page.choose_in_palette("Edit style").await;
    assert_eq!(page.count(".ambre-prose-stop-add"), 0);
    page.press_control("Italic").await;
    page.press_control("Clear: Style").await;
    page.sent.clear();
    page.press_labelled(CHECKS, "Keep with the next paragraph")
        .await;
    assert_eq!(check(&page, "Keep with the next paragraph"), (true, false));
    assert_eq!(page.count(".ambre-prose-check button"), 1);
    page.press_control("Clear: Keep with the next paragraph")
        .await;
    assert_eq!(check(&page, "Keep with the next paragraph"), (false, false));
    assert_eq!(page.count(".ambre-prose-check button"), 0);
    let reset = |command: &&ProseCommand| {
        let ProseCommand::Style(StyleCommand::EditStyle { edit, .. }) = command else {
            return false;
        };
        matches!(edit, StyleEdit::Reset(_))
    };
    assert_eq!(page.sent.iter().filter(reset).count(), 1);
}

/// `PROSE-UI-294`: the style list gives a paragraph each of the six levels.
#[wasm_bindgen_test]
async fn the_style_list_gives_the_six_headings() {
    use ambre_prose::message::{ParagraphKind, ProseCommand as C};
    let (mut page, _) = two().await;
    page.sent.clear();
    for level in 1..=6 {
        page.choose("Style", &format!("Heading {level}")).await;
    }
    let levels = page.sent.iter().filter_map(|command| match command {
        C::SetSelectionKind {
            kind: ParagraphKind::Heading(level),
            ..
        } => Some(*level),
        _ => None,
    });
    use HeadingLevel::{H1, H2, H3, H4, H5, H6};
    assert_eq!(levels.collect::<Vec<_>>(), [H1, H2, H3, H4, H5, H6]);
}

/// `PROSE-FEAT-400`: the list of borders draws the inner ones of the selected
/// cells.
#[wasm_bindgen_test]
async fn the_inner_borders_are_drawn_from_the_panel() {
    use ambre_core::BorderPreset;
    use ambre_core::index::Len;
    let mut page = Page::of(|state| {
        let after_id = state.root_blocks().last().copied();
        let _ = state.handle_command(ProseCommand::InsertTable {
            parent_id: None,
            after_id,
            rows: Len::new(2),
            cols: Len::new(2),
        });
    })
    .await;
    page.press_key("End", PRIMARY).await;
    page.choose_in_palette("Select table").await;
    page.sent.clear();
    page.press_on(".ambre-ctx-panel .ambre-icon-button[aria-label='Borders']")
        .await;
    page.press_on(".ambre-borders-popover [aria-label='Inner borders']")
        .await;
    let drawn = page.sent.iter().filter_map(|command| match command {
        ProseCommand::DrawTableBorders(borders) => Some(borders.preset),
        _ => None,
    });
    assert_eq!(drawn.collect::<Vec<_>>(), [BorderPreset::Inner]);
}
