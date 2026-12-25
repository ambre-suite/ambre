use super::*;
use crate::host::prose::{ProseSignals, ProseWiring};
use ambre_bus::conduit::{ChannelSlots, local};
use ambre_bus::{Feed, Port};
use ambre_canvas::theme::{Theme, ThemeControl};
use ambre_canvas::{BusyPublisher, NoticePublisher, TextInput};
use ambre_core::id::{Document, Id};
use ambre_core::{Bounded, Px, Size};
use ambre_prose::message::{BlockId, HeadingEntry, HeadingLevel};
use ambre_prose::ui::headings::HeadingsList;
use leptos::prelude::*;
use wasm_bindgen_test::wasm_bindgen_test;

/// `PROSE-UI-552`, `PROSE-UI-557`, `PROSE-UI-560`, `PROSE-UI-562`: the view
/// shows the headings it holds, beside the canvas. A press that asks for the
/// caret gives the page the keyboard focus, and one that shows a heading alone
/// leaves the focus.
#[wasm_bindgen_test]
fn the_view_shows_the_headings_and_takes_the_focus_for_the_caret_alone() {
    let document = web_sys::window().unwrap().document().unwrap();
    let cell = document.create_element("div").unwrap();
    cell.set_class_name("ambre-body");
    document.body().unwrap().append_child(&cell).unwrap();
    let (to_logic, _queue) = local(Bounded::<ChannelSlots>::of::<4>());
    let (_to_ui, from_logic) = local(Bounded::<ChannelSlots>::of::<4>());
    let pipe = TextInput::create(&document, &cell);
    let signals = ProseSignals::new();
    let mut view = ProseView::new(
        Id::<Document>::mint(),
        Size::new(Px::new(800), Px::new(600)),
        ProseWiring {
            to_logic: Port::direct(to_logic),
            from_logic: Feed::direct(from_logic),
            text_input: pipe.clone(),
            theme_ctl: ThemeControl::new(Theme::Dark),
            figures: RwSignal::new(None),
            zoom: RwSignal::new(ambre_core::Scale::ONE),
            annotations: signals,
            busy_pub: BusyPublisher::new(),
            notices: NoticePublisher::new(),
        },
    );
    let block_id = BlockId::new(ambre_core::PeerId::new(1), ambre_core::OpCounter::new(0));
    view.state.headings.entries = vec![HeadingEntry {
        block_id,
        placed: block_id,
        level: HeadingLevel::H1,
        text: "Plan".to_owned(),
    }];
    let focused = || {
        document
            .active_element()
            .is_some_and(|el| el.is_same_node(Some(pipe.element())))
    };
    for (ask, focuses) in [
        (HeadingAsk::Show(block_id), false),
        (HeadingAsk::Go(block_id), true),
        (HeadingAsk::Page, true),
    ] {
        let _ = pipe.element().blur();
        view.headings.ask = Some(ask);
        view.sync_headings();
        assert_eq!(view.headings.ask, None, "{ask:?} is taken");
        assert_eq!(focused(), focuses, "{ask:?}");
        assert_eq!(view.state.cursor.is_some(), focuses, "{ask:?}");
    }
    let rows = || {
        let rows = cell.query_selector_all(".ambre-headings li").unwrap();
        (0..rows.length())
            .filter_map(|at| rows.item(at)?.text_content())
            .collect::<Vec<_>>()
    };
    assert!(rows().is_empty(), "the list starts closed");
    signals.headings_list.set(HeadingsList::Open);
    view.sync_headings();
    assert_eq!(rows(), ["Plan"]);
    drop(view);
    assert!(rows().is_empty(), "the list leaves with the view");
    cell.remove();
}
