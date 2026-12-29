//! The Style and the Styles sections of the Prose context panel, mounted in
//! headless Chrome (`features/ambre-spec-prose-style-management.md section 4`).
//!
//! The chrome is wasm-only Leptos, so these tests run under
//! `wasm-bindgen-test-runner` in headless Chrome (`just test-wasm`).
//! On the host target the whole file is empty.
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_chrome::commands::Reach;
use ambre_prose::chrome::{self, ProseSignals};
use ambre_prose::logic::document::sheet::StyleKind;
use ambre_prose::message::{SelectionValues, StyleChoice, StyleId};
use ambre_prose::ui::commands::{
    BOLD, DELETE_STYLE, EDIT_STYLE, NEW_STYLE, RENAME_STYLE, SHOW_FORMAT_SOURCE, UPDATE_STYLE,
};
use ambre_prose::ui::panel::{TextSelected, TextValue};
use ambre_prose::ui::style_list::{STYLES, StylePanel};
use ambre_prose::ui::toolbar::ToolbarState;
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

/// Mount the page's context panel over `signals`, and return the container.
fn mount_panel(signals: ProseSignals) -> web_sys::Element {
    use ambre_chrome::{ContextPanel, DockSide, Fold, PanelPrefs, PanelWidth};
    let prefs = PanelPrefs::new(DockSide::Right, PanelWidth::DEFAULT, Fold::Open);
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(target, move || {
        let content = chrome::prose_panel(signals);
        view! { <ContextPanel prefs=prefs title=content.title sections=content.sections cover=RwSignal::new(ambre_client_core::cover::Cover::default()) /> }
    }));
    container
}

/// Two styles of the document: a paragraph style and a character style.
fn styles() -> Vec<StyleChoice> {
    vec![
        StyleChoice {
            id: StyleId::new("u:1".to_owned()),
            name: ambre_core::Redacted::new("Lead".to_owned()),
            kind: StyleKind::Paragraph,
        },
        StyleChoice {
            id: StyleId::new("u:2".to_owned()),
            name: ambre_core::Redacted::new("Strong".to_owned()),
            kind: StyleKind::Character,
        },
    ]
}

/// The panel over `held`, with the reading that lists [`styles`].
fn signals_over(held: TextSelected) -> ProseSignals {
    let signals = ProseSignals::new();
    signals.toolbar.set(ToolbarState {
        anchor: None,
        active: None,
        values: Some(SelectionValues {
            styles: styles(),
            ..SelectionValues::default()
        }),
        held,
        picture: None,
        contents: None,
        copying: ambre_prose::ui::format_copy::FormatCopy::Off,
    });
    signals
}

fn reaches(root: &web_sys::Element, id: ambre_core::StaticKey<ambre_core::Commands>) -> bool {
    let reach = Reach::Command(id);
    ambre_chrome::reach_markers(root)
        .iter()
        .any(|m| reach.matches_marker(m))
}

/// `PROSE-STYLE-015`: over a selection, the Style section shows the style
/// list, then New style, Update to match and Edit style.
#[wasm_bindgen_test]
async fn the_style_section_shows_the_list_then_its_actions() {
    let signals = signals_over(TextSelected::Held);
    let root = mount_panel(signals);
    leptos::task::tick().await;
    let section = root
        .query_selector("[data-section=\"prose.paragraph_style\"]")
        .unwrap()
        .expect("the Style section shows");
    let head = section
        .query_selector(".ambre-ctx-section-head > span")
        .unwrap()
        .and_then(|h| h.text_content());
    assert_eq!(head.as_deref(), Some("Style"));
    assert!(
        section
            .query_selector(".ambre-select-trigger")
            .unwrap()
            .is_some(),
        "the style list"
    );
    assert!(
        [NEW_STYLE, UPDATE_STYLE, EDIT_STYLE]
            .into_iter()
            .all(|id| reaches(&section, id))
    );
    assert!(ambre_chrome::unreached_controls(&root).is_empty());
    root.remove();
}

/// `PROSE-STYLE-016`: with nothing in focus, the Styles section shows one
/// row per live style, each with Rename and Delete.
#[wasm_bindgen_test]
async fn the_styles_section_shows_one_row_per_style() {
    let signals = signals_over(TextSelected::Empty);
    let root = mount_panel(signals);
    leptos::task::tick().await;
    let section = root
        .query_selector(&format!("[data-section=\"{}\"]", STYLES.as_str()))
        .unwrap()
        .expect("the Styles section shows");
    let rows = section
        .query_selector_all(".ambre-prose-style-row")
        .unwrap();
    assert_eq!(rows.length(), 2);
    let first: web_sys::Element = rows.item(0).unwrap().dyn_into().unwrap();
    assert_eq!(
        first.get_attribute("aria-label").as_deref(),
        Some("Lead, paragraph style")
    );
    assert!(reaches(&first, RENAME_STYLE) && reaches(&first, DELETE_STYLE));
    root.remove();
}

/// Press `key` on the first row of the Styles section.
fn press_on_first_row(root: &web_sys::Element, key: &str) {
    let row = root
        .query_selector(".ambre-prose-style-row")
        .unwrap()
        .unwrap();
    let init = web_sys::KeyboardEventInit::new();
    init.set_key(key);
    init.set_bubbles(true);
    let event =
        web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
    row.dispatch_event(&event).unwrap();
}

/// `PROSE-STYLE-062`: F2 on a row opens the name of its style in a field.
#[wasm_bindgen_test]
async fn f2_on_a_row_opens_its_name_in_a_field() {
    let signals = signals_over(TextSelected::Empty);
    let root = mount_panel(signals);
    leptos::task::tick().await;
    press_on_first_row(&root, "F2");
    leptos::task::tick().await;
    assert_eq!(
        signals.style_panel.get_untracked(),
        StylePanel::Rename(StyleId::new("u:1".to_owned()))
    );
    assert!(
        root.query_selector(".ambre-prose-style-name")
            .unwrap()
            .is_some(),
        "the name field shows"
    );
    root.remove();
}

/// `PROSE-STYLE-069`: the Delete key on a row deletes its style.
#[wasm_bindgen_test]
async fn the_delete_key_on_a_row_deletes_its_style() {
    let signals = signals_over(TextSelected::Empty);
    let root = mount_panel(signals);
    leptos::task::tick().await;
    press_on_first_row(&root, "Delete");
    let write = signals.text_write.get_untracked().map(|w| w.value);
    assert_eq!(
        write,
        Some(TextValue::DeleteStyle(StyleId::new("u:1".to_owned())))
    );
    root.remove();
}

/// The palette's New style opens the name field of the panel, with the kind
/// the selection infers.
#[wasm_bindgen_test]
async fn the_palette_opens_the_name_field_of_a_new_style() {
    let signals = signals_over(TextSelected::Held);
    let root = mount_panel(signals);
    leptos::task::tick().await;
    signals.style_ask.set(Some(NEW_STYLE));
    leptos::task::tick().await;
    assert_eq!(
        signals.style_panel.get_untracked(),
        StylePanel::New(StyleKind::Paragraph)
    );
    assert_eq!(signals.style_ask.get_untracked(), None, "the ask is taken");
    root.remove();
}

/// The heads of the sections the panel shows, in order.
fn section_heads(root: &web_sys::Element) -> Vec<String> {
    let found = root
        .query_selector_all(".ambre-ctx-section-head > span")
        .unwrap();
    (0..found.length())
        .filter_map(|i| found.item(i)?.text_content())
        .collect()
}

/// Edit style replaces the sections of the panel with the General, Text and
/// Paragraph groups of the style, and asks for its values. A control of the
/// view writes into the style, one field at a time (`PROSE-STYLE-051`).
#[wasm_bindgen_test]
async fn edit_style_opens_the_edit_view_and_its_controls_write_into_the_style() {
    use ambre_prose::message::{ActiveMarks, StyleEdit, StyleShown};
    let signals = signals_over(TextSelected::Held);
    let lead = StyleId::new("u:1".to_owned());
    signals.toolbar.update(|bar| {
        if let Some(values) = bar.values.as_mut() {
            values.named = ambre_chrome::commands::Reading::Uniform(Some(lead.clone()));
        }
    });
    let root = mount_panel(signals);
    leptos::task::tick().await;
    signals.style_ask.set(Some(EDIT_STYLE));
    leptos::task::tick().await;
    assert_eq!(
        signals.style_panel.get_untracked(),
        StylePanel::Edit(lead.clone())
    );
    assert_eq!(
        signals.text_write.get_untracked().map(|w| w.value),
        Some(TextValue::ReadStyle(lead.clone())),
        "the view asks for the values of the style"
    );
    signals.text_write.set(None);
    signals.style_values.set(Some(StyleShown {
        style: lead.clone(),
        kind: StyleKind::Paragraph,
        parent: None,
        next: None,
        stored: Some(lead.clone()),
        marks: ActiveMarks::default(),
        sources: Vec::new(),
    }));
    leptos::task::tick().await;
    assert_eq!(
        section_heads(&root),
        ["General", "Text", "Paragraph"].map(str::to_owned)
    );
    let bold = Reach::Command(BOLD).marker();
    let button: web_sys::HtmlElement = root
        .query_selector(&format!("[data-reach=\"{bold}\"]"))
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    button.click();
    assert_eq!(
        signals.text_write.get_untracked().map(|w| w.value),
        Some(TextValue::EditStyle {
            style: lead,
            edit: StyleEdit::SetMark {
                key: ambre_prose::logic::document::mark::MarkRoot::Bold.key(),
                value: None,
            },
        })
    );
    assert_eq!(
        signals.format.get_untracked(),
        None,
        "no selection is formatted"
    );
    assert!(ambre_chrome::unreached_controls(&root).is_empty());
    root.remove();
}

/// `PROSE-STYLE-018`: the edit view of an edited built-in offers Reset to
/// built-in where another style offers Delete. A built-in no one edited
/// offers neither.
#[wasm_bindgen_test]
async fn an_edited_built_in_offers_reset_where_a_style_offers_delete() {
    use ambre_prose::message::{ActiveMarks, StyleShown};
    let signals = signals_over(TextSelected::Held);
    let heading = StyleId::new("heading-1".to_owned());
    let root = mount_panel(signals);
    signals.style_panel.set(StylePanel::Edit(heading.clone()));
    let words = |root: &web_sys::Element| {
        let reach = Reach::Command(DELETE_STYLE).marker();
        root.query_selector(&format!("[data-reach=\"{reach}\"] .ambre-action-label"))
            .unwrap()
            .and_then(|label| label.text_content())
    };
    for (stored, expected) in [
        (
            Some(StyleId::new("o:heading-1".to_owned())),
            Some("Reset to built-in"),
        ),
        (None, None),
    ] {
        signals.style_values.set(Some(StyleShown {
            style: heading.clone(),
            kind: StyleKind::Paragraph,
            parent: None,
            next: None,
            stored,
            marks: ActiveMarks::default(),
            sources: Vec::new(),
        }));
        leptos::task::tick().await;
        assert_eq!(words(&root).as_deref(), expected);
    }
    root.remove();
}

/// `PROSE-STYLE-085`: Based on reads None for a style with no parent, and the
/// name of the parent of any other.
#[wasm_bindgen_test]
async fn a_style_with_no_parent_is_based_on_none() {
    use ambre_prose::message::{ActiveMarks, StyleShown};
    let heading = StyleId::new("heading-1".to_owned());
    let signals = signals_over(TextSelected::Held);
    let root = mount_panel(signals);
    signals.style_panel.set(StylePanel::Edit(heading.clone()));
    for (parent, expected) in [
        (None, "None"),
        (Some(StyleId::new("body".to_owned())), "Body"),
    ] {
        signals.style_values.set(Some(StyleShown {
            style: heading.clone(),
            kind: StyleKind::Paragraph,
            parent,
            next: None,
            stored: None,
            marks: ActiveMarks::default(),
            sources: Vec::new(),
        }));
        leptos::task::tick().await;
        let field = root
            .query_selector("button[aria-label='Based on']")
            .unwrap()
            .and_then(|field| field.text_content());
        assert_eq!(field.as_deref(), Some(expected));
    }
    root.remove();
}

/// `PROSE-STYLE-059`: Update to match reads disabled while the first block
/// of the selection sets nothing over its style.
#[wasm_bindgen_test]
async fn update_to_match_reads_disabled_with_nothing_to_match() {
    let signals = signals_over(TextSelected::Held);
    let root = mount_panel(signals);
    leptos::task::tick().await;
    let update = || {
        let reach = Reach::Command(UPDATE_STYLE).marker();
        root.query_selector(&format!("[data-reach=\"{reach}\"]"))
            .unwrap()
            .unwrap()
    };
    assert!(update().has_attribute("disabled"), "nothing to match");
    signals.toolbar.update(|bar| {
        if let Some(values) = bar.values.as_mut() {
            values.matchable = ambre_core::Availability::Enabled;
        }
    });
    leptos::task::tick().await;
    assert!(!update().has_attribute("disabled"));
    root.remove();
}

/// `PROSE-STYLE-049`: a name the command would refuse writes nothing, and
/// the field says why under it.
#[wasm_bindgen_test]
async fn a_taken_name_stays_in_the_field_with_its_reason() {
    let signals = signals_over(TextSelected::Held);
    let root = mount_panel(signals);
    leptos::task::tick().await;
    signals
        .style_panel
        .set(StylePanel::New(StyleKind::Paragraph));
    leptos::task::tick().await;
    let input: web_sys::HtmlInputElement = root
        .query_selector(".ambre-prose-style-name")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    input.set_value("lead");
    let init = web_sys::KeyboardEventInit::new();
    init.set_key("Enter");
    init.set_bubbles(true);
    let enter =
        web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
    input.dispatch_event(&enter).unwrap();
    leptos::task::tick().await;
    assert_eq!(
        signals.text_write.get_untracked(),
        None,
        "nothing is written"
    );
    assert_eq!(
        signals.style_panel.get_untracked(),
        StylePanel::New(StyleKind::Paragraph),
        "the field stays open"
    );
    let reason = root
        .query_selector(".ambre-prose-style-error")
        .unwrap()
        .and_then(|p| p.text_content());
    assert_eq!(reason.as_deref(), Some("Another style has this name."));
    root.remove();
}

/// A reading of the first character: a direct bold, and a space after that
/// Body gives Lead.
fn source_rows() -> Vec<ambre_prose::message::SourceRow> {
    use ambre_prose::message::{
        MarkKey, ParagraphField, ParagraphStyle, SourceLevel, SourceProperty, SourceRow,
        SourceValue,
    };
    vec![
        SourceRow {
            property: SourceProperty::Mark(MarkKey::new("b".to_owned())),
            value: SourceValue::Mark(None),
            level: SourceLevel::Direct,
        },
        SourceRow {
            property: SourceProperty::Paragraph(ParagraphField::SpaceAfter),
            value: SourceValue::Paragraph(ParagraphStyle {
                space_after: Some(ambre_core::PrintLength::<ambre_core::Pt>::new(9.0)),
                ..ParagraphStyle::default()
            }),
            level: SourceLevel::ParagraphStyle {
                style: StyleId::new("u:1".to_owned()),
                giver: Some(StyleId::new("body".to_owned())),
            },
        },
    ]
}

/// The panel over a selection whose reading carries [`source_rows`].
fn signals_with_source() -> ProseSignals {
    let signals = signals_over(TextSelected::Held);
    signals.toolbar.update(|bar| {
        bar.active = Some(ambre_prose::message::ActiveMarks {
            source: source_rows(),
            ..ambre_prose::message::ActiveMarks::default()
        });
    });
    signals
}

fn source_section(root: &web_sys::Element) -> web_sys::Element {
    root.query_selector("[data-section=\"prose.format_source\"]")
        .unwrap()
        .expect("the Format source section shows")
}

/// `PROSE-STYLE-019`, `PROSE-STYLE-020`, `PROSE-STYLE-022`: a folded Format
/// source section closes the panel. Each row is a row of a table, which
/// speaks its property, its value and its level. A parent that gives a
/// property follows the style the text names.
#[wasm_bindgen_test]
async fn the_format_source_closes_the_panel_folded_with_one_row_per_property() {
    let signals = signals_with_source();
    let root = mount_panel(signals);
    leptos::task::tick().await;
    assert_eq!(
        section_heads(&root).last().map(String::as_str),
        Some("Format source")
    );
    let section = source_section(&root);
    assert_eq!(
        section.get_attribute("data-folded").as_deref(),
        Some("true")
    );
    let table = section
        .query_selector("[role=table]")
        .unwrap()
        .expect("a table");
    let rows = table.query_selector_all("[role=row]").unwrap();
    let spoken: Vec<_> = (0..rows.length())
        .filter_map(|i| {
            rows.item(i)?
                .dyn_into::<web_sys::Element>()
                .ok()?
                .get_attribute("aria-label")
        })
        .collect();
    assert_eq!(
        spoken,
        ["Bold: on, Direct", "Space after: 9 pt, Lead from Body"]
    );
    assert!(ambre_chrome::unreached_controls(&root).is_empty());
    root.remove();
}

/// `PROSE-STYLE-023`: the palette's Show the format source opens the panel
/// on the section, unfolded.
#[wasm_bindgen_test]
async fn the_palette_unfolds_the_format_source() {
    let signals = signals_with_source();
    let root = mount_panel(signals);
    leptos::task::tick().await;
    assert!(reaches(&root, SHOW_FORMAT_SOURCE));
    signals.style_ask.set(Some(SHOW_FORMAT_SOURCE));
    leptos::task::tick().await;
    assert_eq!(
        source_section(&root)
            .get_attribute("data-folded")
            .as_deref(),
        Some("false")
    );
    root.remove();
}

/// `PROSE-STYLE-075`: the direct row alone carries a clear, which asks to
/// take that property off the selection.
#[wasm_bindgen_test]
async fn the_clear_of_a_direct_row_asks_to_take_its_property_off() {
    let signals = signals_with_source();
    let root = mount_panel(signals);
    leptos::task::tick().await;
    let section = source_section(&root);
    let clears = section
        .query_selector_all("button.ambre-prose-source-clear")
        .unwrap();
    assert_eq!(clears.length(), 1, "the direct row alone");
    clears
        .item(0)
        .unwrap()
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .click();
    leptos::task::tick().await;
    assert_eq!(
        signals.text_write.get_untracked().map(|w| w.value),
        Some(TextValue::ClearSource(vec![
            ambre_prose::message::SourceProperty::Mark(ambre_prose::message::MarkKey::new(
                "b".to_owned()
            ))
        ]))
    );
    root.remove();
}

/// `PROSE-STYLE-066`: a deletion shows a notice that names the style and the
/// count it restyles. Its Undo asks to restore the entry the deletion marked.
#[wasm_bindgen_test]
async fn a_deletion_shows_a_notice_whose_undo_restores_the_style() {
    use ambre_prose::message::{ProseEvent, StyleGone};
    let signals = signals_over(TextSelected::Empty);
    let toasts = ambre_chrome::Toasts::new();
    let gone = StyleGone {
        style: StyleId::new("u:1".to_owned()),
        stored: StyleId::new("u:1".to_owned()),
        name: Some(ambre_core::Opaque::new("Lead".to_owned())),
        restyled: ambre_core::Count::new(2),
    };
    chrome::offer_undo(
        &toasts,
        signals,
        &ambre_bus::UiEvent::<ProseEvent>::Viewport {
            document_id: ambre_core::id::Id::<ambre_core::id::Document>::mint(),
            event: ProseEvent::StyleDeleted(Box::new(gone)),
        },
    );
    let root = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&root).unwrap();
    let target: web_sys::HtmlElement = root.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(target, move || {
        view! { <ambre_chrome::ToastHost toasts=toasts /> }
    }));
    let toast = root
        .query_selector(".ambre-toast")
        .unwrap()
        .expect("the notice");
    let text = toast.text_content().unwrap_or_default();
    assert!(
        text.contains("\u{201c}Lead\u{201d} deleted. 2 paragraphs"),
        "{text}"
    );
    toast
        .query_selector("button.ambre-toast-action")
        .unwrap()
        .expect("Undo")
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .click();
    assert_eq!(
        signals.text_write.get_untracked().map(|w| w.value),
        Some(TextValue::RestoreStyle(StyleId::new("u:1".to_owned())))
    );
    root.remove();
}

/// `PROSE-STYLE-083`: a style the document lost closes its edit view. The
/// edit view of another style stays open.
#[wasm_bindgen_test]
fn a_lost_style_closes_its_edit_view() {
    use ambre_prose::message::ProseEvent;
    let signals = signals_over(TextSelected::Held);
    let open = StylePanel::Edit(StyleId::new("u:1".to_owned()));
    signals.style_panel.set(open.clone());
    let lose = |style: &str| {
        signals.mirror_event(&ambre_bus::UiEvent::<ProseEvent>::Viewport {
            document_id: ambre_core::id::Id::<ambre_core::id::Document>::mint(),
            event: ProseEvent::StyleLost(StyleId::new(style.to_owned())),
        });
    };
    lose("u:2");
    assert_eq!(signals.style_panel.get_untracked(), open);
    lose("u:1");
    assert_eq!(signals.style_panel.get_untracked(), StylePanel::Closed);
}

/// `PROSE-STYLE-079`: an edit view that closes with no write waiting tells
/// the Logic thread to stop reading its style.
#[wasm_bindgen_test]
async fn a_closed_edit_view_stops_reading_its_style() {
    let signals = signals_over(TextSelected::Held);
    let root = mount_panel(signals);
    leptos::task::tick().await;
    signals
        .style_panel
        .set(StylePanel::Edit(StyleId::new("u:1".to_owned())));
    leptos::task::tick().await;
    signals.text_write.set(None);
    signals.style_panel.set(StylePanel::Closed);
    leptos::task::tick().await;
    assert_eq!(
        signals.text_write.get_untracked().map(|w| w.value),
        Some(TextValue::StopReadingStyle)
    );
    root.remove();
}

/// `PROSE-STYLE-017`: in the edit view, a field the style does not set reads
/// faint, after the name of what gives it. A field it sets reads in the ink.
#[wasm_bindgen_test]
async fn an_inherited_field_reads_faint_with_its_source() {
    use ambre_prose::message::{
        ActiveMarks, ParagraphField, SourceLevel, SourceProperty, SourceRow, SourceValue,
        StyleShown,
    };
    let signals = signals_over(TextSelected::Held);
    let root = mount_panel(signals);
    leptos::task::tick().await;
    let lead = StyleId::new("u:1".to_owned());
    signals.style_panel.set(StylePanel::Edit(lead.clone()));
    signals.style_values.set(Some(StyleShown {
        style: lead.clone(),
        kind: StyleKind::Paragraph,
        parent: Some(StyleId::new("body".to_owned())),
        next: None,
        stored: Some(lead.clone()),
        marks: ActiveMarks::default(),
        sources: vec![
            SourceRow {
                property: SourceProperty::Paragraph(ParagraphField::Align),
                value: SourceValue::Default,
                level: SourceLevel::ParagraphStyle {
                    style: lead.clone(),
                    giver: None,
                },
            },
            SourceRow {
                property: SourceProperty::Paragraph(ParagraphField::LineHeight),
                value: SourceValue::Default,
                level: SourceLevel::ParagraphStyle {
                    style: lead,
                    giver: Some(StyleId::new("body".to_owned())),
                },
            },
        ],
    }));
    leptos::task::tick().await;
    let field = |label: &str| {
        let found = root.query_selector_all(".ambre-kit-field").unwrap();
        (0..found.length())
            .filter_map(|i| found.item(i)?.dyn_into::<web_sys::Element>().ok())
            .find(|f| {
                f.query_selector(".ambre-kit-label")
                    .unwrap()
                    .and_then(|l| l.first_child()?.text_content())
                    .as_deref()
                    == Some(label)
            })
            .expect("the field shows")
    };
    let from = |f: &web_sys::Element| {
        f.query_selector(".ambre-kit-from")
            .unwrap()
            .and_then(|s| s.text_content())
    };
    let align = field("Alignment");
    assert_eq!(
        align.get_attribute("data-inherited"),
        None,
        "the style sets it"
    );
    let spacing = field("Line spacing");
    assert_eq!(
        spacing.get_attribute("data-inherited").as_deref(),
        Some("true")
    );
    assert_eq!(from(&spacing).as_deref(), Some("Body"));
    assert_eq!(from(&field("Font")).as_deref(), Some("Document default"));
    root.remove();
}

/// `PROSE-STYLE-012`: the style list draws each name in the look of its
/// style: its weight, its slant, its size and its ink.
#[wasm_bindgen_test]
async fn the_style_list_draws_each_name_in_its_style() {
    use ambre_prose::message::StyleLook;
    let signals = ProseSignals::new();
    signals.toolbar.set(ToolbarState {
        anchor: None,
        active: None,
        values: Some(SelectionValues {
            styles: styles(),
            looks: vec![StyleLook {
                style: StyleId::new("u:1".to_owned()),
                family: None,
                size: ambre_core::FontSize::new(14.0).unwrap(),
                weight: ambre_core::Weight::Bold,
                slant: ambre_core::Slant::Italic,
                ink: Some(ambre_core::Rgba::from_bits(0xff00_00ff)),
            }],
            ..SelectionValues::default()
        }),
        held: TextSelected::Held,
        picture: None,
        contents: None,
        copying: ambre_prose::ui::format_copy::FormatCopy::Off,
    });
    let root = mount_panel(signals);
    leptos::task::tick().await;
    let options = root.query_selector_all(".ambre-select-option").unwrap();
    let lead: web_sys::HtmlElement = (0..options.length())
        .filter_map(|i| options.item(i)?.dyn_into::<web_sys::HtmlElement>().ok())
        .find(|o| o.text_content().is_some_and(|t| t.starts_with("Lead")))
        .expect("the row of Lead");
    let style = lead.style();
    assert_eq!(style.get_property_value("font-weight").unwrap(), "700");
    assert_eq!(style.get_property_value("font-style").unwrap(), "italic");
    let size = style.get_property_value("font-size").unwrap();
    // The browser reads 14 pt as 18.6667 px.
    assert!(
        size.starts_with("clamp(") && size.contains("18.6667px"),
        "{size}"
    );
    assert_eq!(style.get_property_value("color").unwrap(), "rgb(255, 0, 0)");
    root.remove();
}
