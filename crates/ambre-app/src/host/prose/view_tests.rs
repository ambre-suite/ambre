use super::super::input::closes_page_setup;
use super::*;
use ambre_bus::LogicCommand;
use ambre_canvas::InputEvent;
use ambre_chrome::commands::ModifierKeys;
use ambre_core::Count;
use ambre_core::index::Len;
use ambre_core::{Px, Size};
use ambre_prose::message::{Graphemes, Page, Paragraphs, Words};
use ambre_prose::ui::input::ProseKey;
use wasm_bindgen::prelude::*;
use wasm_bindgen_test::wasm_bindgen_test;

/// A pointer at canvas `(x, y)`, as the host hands it over.
fn pointer(x: f64, y: f64) -> ambre_core::Point<ambre_core::Px<ambre_core::View>> {
    ambre_core::Point::new(
        ambre_core::Px::<ambre_core::View>::new(x as f32),
        ambre_core::Px::<ambre_core::View>::new(y as f32),
    )
}

/// `PROSE-UI-325`: a typed character, Escape or a press closes Page
/// setup...; an arrow key or a chord does not.
#[wasm_bindgen_test]
fn a_typed_character_or_escape_closes_page_setup() {
    let none = ModifierKeys::NONE;
    assert!(closes_page_setup(&ProseInput::Text("a".to_owned())));
    assert!(closes_page_setup(&ProseInput::Key {
        key: ProseKey::Escape,
        mods: none,
    }));
    assert!(!closes_page_setup(&ProseInput::Key {
        key: ProseKey::Left,
        mods: none,
    }));
    assert!(!closes_page_setup(&ProseInput::Release));
}

/// `CHROME-102`: a press in the page gives the keyboard focus to the pipe,
/// so the next keystroke reaches the document.
///
/// `PROSE-UI-565`: a press before the first layout hits nothing, and is
/// consumed all the same. Left to the browser, it moves the focus to the
/// canvas right after.
///
/// `CHROME-703`: the pipe that took the focus at the opening asks for no
/// on-screen keyboard. A tap in the page asks for it.
#[wasm_bindgen_test]
fn a_press_in_the_page_focuses_the_pipe() {
    let document = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let cell = document.create_element("div").expect("a cell");
    document
        .body()
        .expect("a body")
        .append_child(&cell)
        .expect("attached");
    let (to_logic, _queue) = ambre_bus::conduit::local(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<4>());
    let (_to_ui, from_logic) = ambre_bus::conduit::local(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<4>());
    let pipe = TextInput::create(&document, &cell);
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
            annotations: ProseSignals::new(),
            busy_pub: BusyPublisher::new(),
            notices: NoticePublisher::new(),
        },
    );
    if let Some(body) = document.body() {
        let _ = body.focus();
    }
    assert!(!view.shows_content());
    let consumed = view.handle_input(&InputEvent::PointerDown {
        at: pointer(300.0, 200.0),
        button: ambre_canvas::PointerButton::Primary,
        mods: ModifierKeys::NONE,
    });
    assert_eq!(consumed, ambre_draw::Consumed::Yes);
    let focused = document.active_element().expect("a focused element");
    assert!(
        focused.is_same_node(Some(pipe.element())),
        "{}",
        focused.tag_name()
    );

    let keyboard = || {
        let focused = document.active_element().expect("a focused element");
        assert!(focused.is_same_node(Some(pipe.element())));
        focused.get_attribute("inputmode")
    };
    assert_eq!(keyboard(), None);
    let _ = pipe.element().blur();
    pipe.focus_quietly();
    assert_eq!(keyboard().as_deref(), Some("none"));
    for phase in [crate::host::TouchPhase::Down, crate::host::TouchPhase::Up] {
        let now = Instant::<PageLoad>::new(1_000.0);
        let _ = view.touch(phase, pointer(300.0, 200.0), now);
    }
    assert_eq!(keyboard(), None);
    cell.remove();
}

/// `ZOOM-003`, `ZOOM-004`, `PROSE-UI-128`: a wheel held with `Ctrl` over
/// the page zooms it, and the document point under the pointer stays
/// there. The event is consumed, so the browser does not zoom the tab.
#[wasm_bindgen_test]
fn a_ctrl_wheel_zooms_the_page_about_the_pointer() {
    use ambre_prose::logic::layout::geometry::PageBox;
    use ambre_prose::logic::layout::part::PartLayout;
    use ambre_prose::logic::layout::pass::PageLayout;
    use ambre_prose::ui::column::{DocPos, PageColumn};
    let document = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let cell = document.create_element("div").expect("a cell");
    document
        .body()
        .expect("a body")
        .append_child(&cell)
        .expect("attached");
    let (to_logic, _queue) = ambre_bus::conduit::local(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<4>());
    let (_to_ui, from_logic) = ambre_bus::conduit::local(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<4>());
    let mut view = ProseView::new(
        Id::<Document>::mint(),
        Size::new(Px::new(800), Px::new(600)),
        ProseWiring {
            to_logic: Port::direct(to_logic),
            from_logic: Feed::direct(from_logic),
            text_input: TextInput::create(&document, &cell),
            theme_ctl: ThemeControl::new(Theme::Dark),
            figures: RwSignal::new(None),
            zoom: RwSignal::new(ambre_core::Scale::ONE),
            annotations: ProseSignals::new(),
            busy_pub: BusyPublisher::new(),
            notices: NoticePublisher::new(),
        },
    );
    view.state.column = PageColumn::of(&PageLayout {
        first_part: PartLayout::on(PageBox {
            // Wider than the canvas at every factor the notches reach, so no
            // recentring moves the point sideways (`PROSE-UI-026`).
            page_width: Px::new(1000.0),
            page_height: Px::new(800.0),
            ..PageBox::default()
        }),
        page_count: Len::<Page>::new(40),
        ..PageLayout::default()
    });
    view.state.viewport.scroll_y = Px::new(5_000.0);
    let at = pointer(420.0, 310.0);
    let _ = view.handle_input(&InputEvent::PointerMove { at });
    let DocPos::OnPage {
        page,
        x_in_page,
        y_in_page,
    } = view.state.column.screen_to_doc(&view.state.viewport, at)
    else {
        panic!("the pointer is over a page");
    };
    let notch = |dy: f64| InputEvent::Wheel {
        delta: ambre_canvas::WheelDelta::pixels(ambre_core::Vector::new(
            ambre_canvas::WheelAmount::new(0.0),
            ambre_canvas::WheelAmount::new(dy),
        )),
        mods: ModifierKeys::PRIMARY,
    };
    for dy in [-120.0, -120.0, -60.0, 120.0, -200.0] {
        assert!(
            view.handle_input(&notch(dy)).is_yes(),
            "the browser must not zoom the tab"
        );
        let now = view
            .state
            .column
            .doc_to_screen(&view.state.viewport, page, x_in_page, y_in_page);
        assert!(
            (now.y - at.y).get().abs() < 0.5,
            "{:?} drifted to {:?}",
            at.y,
            now.y
        );
        assert!(
            (now.x - at.x).get().abs() < 0.5,
            "{:?} drifted to {:?}",
            at.x,
            now.x
        );
    }
    assert!(
        view.state.viewport.zoom.get() > 1.0,
        "a wheel away from the reader zooms in"
    );
    assert!(view.dirty, "the zoomed page repaints");
    cell.remove();
}

/// `BUS-022`: the page takes no input while its outbox holds a command, and
/// takes it again once the queue drains.
#[wasm_bindgen_test]
fn a_busy_page_takes_no_input() {
    let document = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let cell = document.create_element("div").expect("a cell");
    document
        .body()
        .expect("a body")
        .append_child(&cell)
        .expect("attached");
    let (to_logic, queue) = ambre_bus::conduit::local(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<1>());
    let (_to_ui, from_logic) = ambre_bus::conduit::local(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<4>());
    let document_id = Id::<Document>::mint();
    let mut view = ProseView::new(
        document_id,
        Size::new(Px::new(800), Px::new(600)),
        ProseWiring {
            to_logic: Port::direct(to_logic),
            from_logic: Feed::direct(from_logic),
            text_input: TextInput::create(&document, &cell),
            theme_ctl: ThemeControl::new(Theme::Dark),
            figures: RwSignal::new(None),
            zoom: RwSignal::new(ambre_core::Scale::ONE),
            annotations: ProseSignals::new(),
            busy_pub: BusyPublisher::new(),
            notices: NoticePublisher::new(),
        },
    );
    let open = || LogicCommand::OpenDocument {
        document_id,
        doc_type: ambre_bus::DocType::Prose,
    };
    for _ in 0..2 {
        let _ = view.outbox.send(open());
    }
    assert!(view.outbox.is_busy());
    let wheel = InputEvent::Wheel {
        delta: ambre_canvas::WheelDelta::pixels(ambre_core::Vector::new(
            ambre_canvas::WheelAmount::new(0.0),
            ambre_canvas::WheelAmount::new(40.0),
        )),
        mods: ModifierKeys::NONE,
    };
    view.dirty = false;
    assert!(
        view.handle_input(&wheel).is_yes(),
        "the refusal consumes the event"
    );
    assert!(!view.dirty, "the busy page scrolled");
    queue.try_iter().for_each(drop);
    assert!(matches!(view.outbox.flush(), SendOutcome::Sent));
    assert!(view.handle_input(&wheel).is_yes());
    assert!(view.dirty, "the drained page takes input again");
    cell.remove();
}

/// `PROSE-FEAT-040`: the page's count reaches the status bar slot every
/// application shares, as its five figures, after one frame.
#[wasm_bindgen_test]
async fn the_page_count_reaches_the_shared_status_slot() {
    use crate::shell::prose_status::ProseFigures;
    use leptos::mount::mount_to;
    use leptos::wasm_bindgen::JsCast;

    let document = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let cell = document.create_element("div").expect("a cell");
    let slot = document.create_element("div").expect("a slot");
    let body = document.body().expect("a body");
    body.append_child(&cell).expect("attached");
    body.append_child(&slot).expect("attached");
    let figures = RwSignal::new(None);
    let zoom = RwSignal::new(ambre_core::Scale::ONE);
    let target: web_sys::HtmlElement = slot.clone().dyn_into().expect("an element");
    StoredValue::new_local(mount_to(
        target,
        move || view! { <ProseFigures figures=figures zoom=zoom signals=ProseSignals::new() /> },
    ));

    let (to_logic, _queue) = ambre_bus::conduit::local(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<4>());
    let (_to_ui, from_logic) = ambre_bus::conduit::local(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<4>());
    let mut view = ProseView::new(
        Id::<Document>::mint(),
        Size::new(Px::new(800), Px::new(600)),
        ProseWiring {
            to_logic: Port::direct(to_logic),
            from_logic: Feed::direct(from_logic),
            text_input: TextInput::create(&document, &cell),
            theme_ctl: ThemeControl::new(Theme::Dark),
            figures,
            zoom,
            annotations: ProseSignals::new(),
            busy_pub: BusyPublisher::new(),
            notices: NoticePublisher::new(),
        },
    );
    // The count as the page state holds it once the Logic thread's event
    // is applied. Decoding that event is Prose's own, and tested there.
    view.state.word_count = WordCount {
        words: Count::<Words>::new(12),
        characters: Count::<Graphemes>::new(60),
        characters_with_spaces: Count::<Graphemes>::new(71),
        paragraphs: Count::<Paragraphs>::new(1),
        pages: Len::<Page>::new(2),
    };
    view.update();
    leptos::task::tick().await;

    let stats = slot.query_selector_all(".stat").expect("a query");
    let shown: Vec<String> = (0..stats.length())
        .filter_map(|i| stats.item(i))
        .filter_map(|n| n.text_content())
        .collect();
    assert_eq!(shown, ["12 words", "71 characters", "page 1 of 2"]);
    cell.remove();
    slot.remove();
}

/// `CHROME-206`, `PROSE-UI-250`: the Prose band ends on the shared zoom
/// chip. A preset picked there zooms the page, and a zoom key moves the
/// chip. The ruler and the page breaks toggles come before it
/// (`PROSE-UI-297`), and its menu offers Fit to window (`PROSE-UI-298`).
#[wasm_bindgen_test]
async fn the_zoom_chip_closes_the_band_and_zooms_the_page() {
    use crate::shell::prose_status::ProseFigures;
    use leptos::mount::mount_to;
    use leptos::wasm_bindgen::JsCast;

    let document = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let cell = document.create_element("div").expect("a cell");
    let slot = document.create_element("div").expect("a slot");
    let body = document.body().expect("a body");
    body.append_child(&cell).expect("attached");
    body.append_child(&slot).expect("attached");
    let figures = RwSignal::new(None);
    let zoom = RwSignal::new(ambre_core::Scale::ONE);
    let target: web_sys::HtmlElement = slot.clone().dyn_into().expect("an element");
    let signals = ProseSignals::new();
    StoredValue::new_local(mount_to(
        target,
        move || view! { <ProseFigures figures=figures zoom=zoom signals=signals /> },
    ));
    let last = slot.last_element_child().expect("a band child");
    assert!(
        last.class_list().contains("statusbar-zoom"),
        "the band ends on `{}`",
        last.class_name()
    );

    // The icon's SVG carries whitespace text nodes, so a toggle's label
    // is read from its own element and from the accessible name, not the
    // button.
    let label = |toggle: &web_sys::HtmlElement| -> (Option<String>, Option<String>) {
        (
            toggle
                .query_selector(":scope > span")
                .ok()
                .flatten()
                .and_then(|span| span.text_content()),
            toggle.get_attribute("aria-label"),
        )
    };
    // `CHROME-272`, `PROSE-UI-284`, `PROSE-UI-307`: the ruler toggle is
    // labelled, shows the ruler hidden by default, and a press shows the
    // ruler of this user alone.
    let ruler: web_sys::HtmlElement = slot
        .query_selector(".statusbar-toggle[aria-label='Ruler']")
        .ok()
        .flatten()
        .and_then(|el| el.dyn_into().ok())
        .expect("a ruler toggle");
    assert_eq!(
        label(&ruler),
        (Some("Ruler".to_owned()), Some("Ruler".to_owned()))
    );
    assert_eq!(
        ruler.get_attribute("aria-pressed").as_deref(),
        Some("false"),
        "the ruler is hidden by default"
    );
    ruler.click();
    leptos::task::tick().await;
    assert_eq!(
        signals.ruler_shown.get_untracked(),
        ambre_prose::ui::ruler::RulerShown::Shown
    );
    assert_eq!(ruler.get_attribute("aria-pressed").as_deref(), Some("true"));

    // `CHROME-275`, `PROSE-UI-297`: the Page breaks toggle follows the
    // ruler, shows the breaks pressed, and a press hides them for this
    // user alone.
    let toggles = slot
        .query_selector_all(".statusbar-toggle")
        .expect("a query");
    let breaks: web_sys::HtmlElement = toggles
        .item(2)
        .and_then(|n| n.dyn_into().ok())
        .expect("a page breaks toggle");
    assert_eq!(
        label(&breaks),
        (
            Some("Page breaks".to_owned()),
            Some("Page breaks".to_owned())
        )
    );
    assert_eq!(
        breaks.get_attribute("aria-pressed").as_deref(),
        Some("true")
    );
    breaks.click();
    leptos::task::tick().await;
    assert_eq!(
        signals.page_breaks.get_untracked(),
        ambre_prose::ui::column::PageBreaks::Hidden
    );
    assert_eq!(
        breaks.get_attribute("aria-pressed").as_deref(),
        Some("false")
    );

    // `PROSE-UI-440`, `PROSE-UI-442`: the Formatting marks toggle follows
    // Page breaks, shows the marks hidden by default, and a press shows them
    // for this user alone.
    let marks: web_sys::HtmlElement = toggles
        .item(3)
        .and_then(|n| n.dyn_into().ok())
        .expect("a formatting marks toggle");
    assert_eq!(
        label(&marks),
        (
            Some("Formatting marks".to_owned()),
            Some("Formatting marks".to_owned())
        )
    );
    assert_eq!(
        marks.get_attribute("aria-pressed").as_deref(),
        Some("false")
    );
    marks.click();
    leptos::task::tick().await;
    assert_eq!(
        signals.formatting_marks.get_untracked(),
        ambre_client_core::FormattingMarks::Shown
    );
    assert_eq!(marks.get_attribute("aria-pressed").as_deref(), Some("true"));

    let (to_logic, _queue) = ambre_bus::conduit::local(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<4>());
    let (_to_ui, from_logic) = ambre_bus::conduit::local(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<4>());
    let mut view = ProseView::new(
        Id::<Document>::mint(),
        Size::new(Px::new(800), Px::new(600)),
        ProseWiring {
            to_logic: Port::direct(to_logic),
            from_logic: Feed::direct(from_logic),
            text_input: TextInput::create(&document, &cell),
            theme_ctl: ThemeControl::new(Theme::Dark),
            figures,
            zoom,
            annotations: ProseSignals::new(),
            busy_pub: BusyPublisher::new(),
            notices: NoticePublisher::new(),
        },
    );
    let click = |selector: &str| {
        slot.query_selector(selector)
            .ok()
            .flatten()
            .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok())
            .expect("a control")
            .click();
    };
    click(".statusbar-zoom-btn");
    leptos::task::tick().await;
    let items = slot
        .query_selector_all(".statusbar-zoom-item")
        .expect("a query");
    let two_hundred = (0..items.length())
        .filter_map(|i| items.item(i))
        .filter_map(|n| n.dyn_into::<web_sys::HtmlElement>().ok())
        .find(|el| el.text_content().as_deref() == Some("200%"))
        .expect("a 200% preset");
    // `CHROME-271`, `PROSE-UI-298`: the page offers Fit to window under
    // its ladder, with its chord `Ctrl+Alt+0` (`CHROME-387`), and its
    // note names its range. A press hands the row's id to the signal the
    // view drains.
    let fit: web_sys::HtmlElement = slot
        .query_selector(".statusbar-zoom-fit")
        .ok()
        .flatten()
        .and_then(|el| el.dyn_into().ok())
        .expect("a fit row");
    assert!(
        fit.text_content()
            .is_some_and(|text| text.starts_with("Fit to window")),
        "{:?}",
        fit.text_content()
    );
    assert_eq!(
        fit.get_attribute("aria-keyshortcuts").as_deref(),
        Some("Ctrl+Alt+0")
    );
    assert!(
        fit.query_selector(".ambre-kbd, kbd")
            .ok()
            .flatten()
            .is_some()
    );
    assert_eq!(
        slot.query_selector(".statusbar-zoom-note")
            .ok()
            .flatten()
            .and_then(|el| el.text_content())
            .as_deref(),
        Some("The same ladder of steps everywhere; Prose shows only 25% to 400%.")
    );
    view.dirty = false;
    two_hundred.click();
    view.update();
    assert_eq!(view.state.viewport.zoom.get(), 2.0);
    assert!(view.dirty, "the zoomed page repaints");
    click(".statusbar-zoom-btn");
    leptos::task::tick().await;
    click(".statusbar-zoom-fit");
    assert_eq!(
        signals.format.get_untracked(),
        Some(ambre_prose::ui::commands::FIT_WINDOW)
    );
    // The view drains the row as view state: no command leaves, and a
    // page with no layout yet keeps its zoom.
    view.annotations
        .format
        .set(Some(ambre_prose::ui::commands::FIT_WINDOW));
    view.update();
    assert_eq!(view.annotations.format.get_untracked(), None);
    assert_eq!(view.state.viewport.zoom.get(), 2.0);

    let _ = view.handle_input(&InputEvent::Key {
        key: ambre_chrome::commands::Key::Char(ambre_chrome::commands::KeyChar::new('0')),
        mods: ModifierKeys::PRIMARY,
    });
    view.update();
    leptos::task::tick().await;
    assert_eq!(zoom.get_untracked().get(), 1.0);
    // The view takes the page breaks of its signal, and sends nothing.
    view.annotations
        .page_breaks
        .set(ambre_prose::ui::column::PageBreaks::Hidden);
    view.update();
    assert_eq!(
        view.state.page_breaks,
        ambre_prose::ui::column::PageBreaks::Hidden
    );
    let shown = slot
        .query_selector(".statusbar-zoom-btn")
        .ok()
        .flatten()
        .and_then(|el| el.text_content());
    assert_eq!(shown.as_deref(), Some("100%"));
    cell.remove();
    slot.remove();
}

/// A page of `document_id` with text selected, the queue it sends its
/// commands on, and the one it reads its answers from.
fn page_with_a_selection(
    document_id: Id<Document>,
) -> (
    ProseView,
    ambre_bus::conduit::Receiver<LogicCommand<ProseCommand>>,
    ambre_bus::conduit::Sender<UiEvent<ProseEvent>>,
) {
    let document = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    // Out of the body, where the pipe would outlive the test and read the
    // keys of another.
    let cell = document.create_element("div").expect("a cell");
    let slots = ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<8>();
    let (to_logic, commands) = ambre_bus::conduit::local(slots);
    let (answers, from_logic) = ambre_bus::conduit::local(slots);
    let mut view = ProseView::new(
        document_id,
        Size::new(Px::new(800), Px::new(600)),
        ProseWiring {
            to_logic: Port::direct(to_logic),
            from_logic: Feed::direct(from_logic),
            text_input: TextInput::create(&document, &cell),
            theme_ctl: ThemeControl::new(Theme::Dark),
            figures: RwSignal::new(None),
            zoom: RwSignal::new(ambre_core::Scale::ONE),
            annotations: ProseSignals::new(),
            busy_pub: BusyPublisher::new(),
            notices: NoticePublisher::new(),
        },
    );
    let block_id = ambre_prose::message::BlockId::new(
        ambre_core::PeerId::new(1),
        ambre_core::OpCounter::new(0),
    );
    let at = ambre_core::index::Pos::<ambre_prose::message::DocChar>::new;
    view.state.cursor = Some(ambre_prose::message::CursorPosition {
        block_id,
        offset: at(3),
        anchor: Some((block_id, at(0))),
    });
    (view, commands, answers)
}

/// The ticket of the last copy the page asked for.
fn copy_asked(
    commands: &ambre_bus::conduit::Receiver<LogicCommand<ProseCommand>>,
) -> ambre_bus::CopyTicket {
    commands
        .try_iter()
        .filter_map(|sent| match sent {
            LogicCommand::App {
                command: ProseCommand::CopyRange { ticket, .. },
                ..
            } => Some(ticket),
            _ => None,
        })
        .last()
        .expect("a copy left")
}

fn copied(
    document_id: Id<Document>,
    ticket: ambre_bus::CopyTicket,
    text: &str,
) -> UiEvent<ProseEvent> {
    UiEvent::Viewport {
        document_id,
        event: ProseEvent::Clipboard {
            ticket,
            text: text.to_owned(),
            html: String::new(),
            payload: ambre_core::Payload::default(),
        },
    }
}

/// `UI-THREAD-086`: the answer to a copy reaches the view after it moved to
/// another document.
#[wasm_bindgen_test]
fn a_copy_answered_after_a_document_switch_is_kept() {
    let left = Id::<Document>::mint();
    let (mut view, commands, answers) = page_with_a_selection(left);
    let _ = view.clipboard_write(crate::host::ClipboardWrite::Copy);
    let ticket = copy_asked(&commands);
    view.set_document(Id::<Document>::mint());
    assert!(answers.try_send(copied(left, ticket, "copied")).is_ok());
    view.update();
    let kept = view.poll_clipboard().map(|blob| blob.text);
    assert_eq!(kept.as_deref(), Some("copied"));
}

/// `UI-THREAD-087`: two copies in a row. The answer to the
/// first one leaves the host refusing a paste. The answer to the second one
/// ends the wait, and a paste inserts the second copy.
#[wasm_bindgen_test]
fn the_answer_to_an_earlier_copy_does_not_end_the_wait() {
    use crate::host::pipe::CopyAnswer;
    let document_id = Id::<Document>::mint();
    let (view, commands, answers) = page_with_a_selection(document_id);
    let mut host = crate::host::cell::tests::host_of(
        crate::host::AppView::Prose(view),
        NoticePublisher::new(),
    );
    let mut ask = || {
        let outcome = host.clipboard_write(crate::host::ClipboardWrite::Copy);
        assert_eq!(outcome, ambre_bus::CopyOutcome::Deferred);
        copy_asked(&commands)
    };
    let (first, second) = (ask(), ask());
    let mut answer = |ticket, text| {
        assert!(answers.try_send(copied(document_id, ticket, text)).is_ok());
        host.render(ambre_core::Instant::<ambre_core::PageLoad>::new(0.0));
        host.copy_answer()
    };
    assert_eq!(answer(first, "first"), CopyAnswer::Awaited);
    assert_eq!(answer(second, "second"), CopyAnswer::Kept);
    commands.try_iter().for_each(drop);
    host.paste_clipboard(
        ambre_bus::ClipboardBlob::default(),
        ambre_bus::PasteSource::Own,
    );
    let pasted = commands.try_iter().find_map(|sent| match sent {
        LogicCommand::App {
            command: ProseCommand::Paste { text, .. },
            ..
        } => Some(text),
        _ => None,
    });
    assert_eq!(pasted.as_deref(), Some("second"));
}

/// Records each asynchronous clipboard write of the page until it drops, by
/// the private bytes and the token of its item. Each one lands.
struct FakeWrite {
    clipboard: web_sys::Clipboard,
    items: std::rc::Rc<std::cell::RefCell<Vec<web_sys::ClipboardItem>>>,
    _write: Closure<dyn FnMut(js_sys::Array) -> js_sys::Promise>,
}

impl FakeWrite {
    fn new() -> Self {
        let clipboard = crate::platform::async_clipboard().expect("the clipboard API");
        let items = std::rc::Rc::<std::cell::RefCell<Vec<_>>>::default();
        let kept = std::rc::Rc::clone(&items);
        let write = Closure::<dyn FnMut(js_sys::Array) -> js_sys::Promise>::new(
            move |written: js_sys::Array| {
                kept.borrow_mut().push(written.get(0).unchecked_into());
                js_sys::Promise::resolve(&JsValue::UNDEFINED)
            },
        );
        js_sys::Reflect::set(&clipboard, &"write".into(), write.as_ref()).expect("replaced");
        Self {
            clipboard,
            items,
            _write: write,
        }
    }

    /// The token each write carries in its HTML, once the writes under way
    /// were made.
    async fn tokens(&self) -> Vec<Option<ambre_bus::ClipToken>> {
        for _ in 0..5 {
            let turn = js_sys::Promise::resolve(&JsValue::UNDEFINED);
            let _ = wasm_bindgen_futures::JsFuture::from(turn).await;
        }
        let mut tokens = Vec::new();
        for item in self.items.take() {
            let list = js_sys::Promise::resolve(&JsValue::from(js_sys::Array::of1(&item)));
            let read = crate::platform::read_clipboard_blob(list).await;
            let html = read.and_then(|(blob, _)| blob.html).unwrap_or_default();
            tokens.push(ambre_bus::ClipboardBlob::html_token(&html));
        }
        tokens
    }
}

impl Drop for FakeWrite {
    fn drop(&mut self) {
        let _ = js_sys::Reflect::delete_property(&self.clipboard, &"write".into());
    }
}

/// `UI-THREAD-088`: a copy answered twice is written again under its token
/// while the clipboard still holds it. After a copy in a field of the page, or
/// once the window lost the focus, the second answer writes nothing. A paste in
/// this tab still takes it.
#[wasm_bindgen_test]
async fn a_late_answer_never_overwrites_a_newer_copy() {
    // Chrome alone takes the private types a second answer adds.
    let private =
        crate::host::clipboard_item(&[(crate::host::ClipboardFormat::WebAmbre, Some("x"))])
            .is_some();
    let window = web_sys::window().expect("a window");
    let document = window.document().expect("a document");
    let field = document.create_element("input").expect("a field");
    let body = document.body().expect("a body");
    body.append_child(&field).expect("attached");
    let raise = |target: &web_sys::EventTarget, name: &str| {
        let event = web_sys::Event::new(name).expect("an event");
        let _ = target.dispatch_event(&event);
    };
    type Meanwhile<'a> = &'a dyn Fn();
    let cases: [(Meanwhile<'_>, bool); 6] = [
        (&|| {}, true),
        (&|| raise(&field, "focus"), true),
        (&|| raise(&field, "copy"), false),
        (&|| raise(&field, "cut"), false),
        (&|| raise(&window, "blur"), false),
        (
            &|| {
                raise(&window, "blur");
                raise(&window, "focus");
            },
            false,
        ),
    ];
    let writes = FakeWrite::new();
    // The write of an earlier test may still be under way.
    writes.tokens().await;
    for (case, (meanwhile, again)) in cases.into_iter().enumerate() {
        let document_id = Id::<Document>::mint();
        let (view, commands, answers) = page_with_a_selection(document_id);
        let mut host = crate::host::cell::tests::host_of(
            crate::host::AppView::Prose(view),
            NoticePublisher::new(),
        );
        host.claim.watch(&window);
        let _ = host.clipboard_write(crate::host::ClipboardWrite::Copy);
        let ticket = copy_asked(&commands);
        let mut answer = |text| {
            assert!(answers.try_send(copied(document_id, ticket, text)).is_ok());
            host.render(ambre_core::Instant::<ambre_core::PageLoad>::new(0.0));
        };
        answer("address");
        let first = writes.tokens().await;
        assert_eq!(first.len(), 1, "case {case}: the first answer is written");
        meanwhile();
        answer("file");
        let second = writes.tokens().await;
        assert_eq!(second.len(), usize::from(again && private), "case {case}");
        assert!(
            second
                .iter()
                .all(|token| *token == first[0] && token.is_some())
        );
        commands.try_iter().for_each(drop);
        host.paste_clipboard(
            ambre_bus::ClipboardBlob::default(),
            ambre_bus::PasteSource::Own,
        );
        let pasted = commands.try_iter().find_map(|sent| match sent {
            LogicCommand::App {
                command: ProseCommand::Paste { text, .. },
                ..
            } => Some(text),
            _ => None,
        });
        assert_eq!(pasted.as_deref(), Some("file"), "case {case}");
    }
    field.remove();
}

/// The writes that left, the syncs and the reads apart.
fn edits_sent(
    commands: &ambre_bus::conduit::Receiver<LogicCommand<ProseCommand>>,
) -> Vec<ProseCommand> {
    commands
        .try_iter()
        .filter_map(|sent| match sent {
            LogicCommand::App {
                command: ProseCommand::Sync { .. } | ProseCommand::ReadMarks { .. },
                ..
            } => None,
            LogicCommand::App { command, .. } => Some(command),
            _ => None,
        })
        .collect()
}

/// `PROSE-UI-500`: a press of Insert, then a letter before the next frame.
/// The table leaves first and the letter waits for its first cell, so no
/// letter lands in the paragraph above.
#[wasm_bindgen_test]
fn a_letter_after_a_table_pick_waits_for_the_table() {
    use ambre_prose::ui::table_picker::TablePick;
    let (mut view, commands, _answers) = page_with_a_selection(Id::<Document>::mint());
    if let Some(cursor) = view.state.cursor.as_mut() {
        cursor.anchor = None;
    }
    view.state.open_table_picker();
    view.annotations
        .table_pick
        .set(Some(TablePick::Size(Len::new(2), Len::new(4))));
    let consumed = view.handle_input(&InputEvent::Text {
        text: "a".to_owned(),
    });
    assert!(consumed.is_yes());
    let sent = edits_sent(&commands);
    let [ProseCommand::PickTable { rows, cols, .. }] = &sent[..] else {
        panic!("the table alone, got {sent:?}");
    };
    assert_eq!((rows.get(), cols.get()), (2, 4));
    assert_eq!(view.annotations.table_pick.get_untracked(), None);
}

/// `PROSE-UI-501`: Enter in the page with the size picker drawn inserts the
/// table of the size it shows, and splits no paragraph. The page then holds
/// the focus.
#[wasm_bindgen_test]
fn enter_in_the_page_takes_the_size_the_picker_shows() {
    let (mut view, commands, _answers) = page_with_a_selection(Id::<Document>::mint());
    if let Some(cursor) = view.state.cursor.as_mut() {
        cursor.anchor = None;
    }
    view.state.open_table_picker();
    view.annotations
        .picker_size
        .set(Some((Len::new(5), Len::new(2))));
    let consumed = view.handle_input(&InputEvent::Key {
        key: ambre_chrome::commands::Key::Enter,
        mods: ModifierKeys::NONE,
    });
    assert!(consumed.is_yes());
    view.update();
    let sent = edits_sent(&commands);
    let [ProseCommand::PickTable { rows, cols, .. }] = &sent[..] else {
        panic!("the table alone, got {sent:?}");
    };
    assert_eq!((rows.get(), cols.get()), (5, 2));
    assert_eq!(view.state.table_picker, None, "the picker closes");
}

/// `PROSE-UI-502`: a structural command a control asked for, then a letter
/// before the next frame. The command leaves alone, and the letter waits for
/// its answer. A command that moves no block holds nothing.
#[wasm_bindgen_test]
fn a_letter_after_a_command_of_a_control_waits_for_it() {
    use ambre_bus::app::grid::{CellPos, CellRect};
    use ambre_core::index::Pos;
    use ambre_prose::message::{LineAxis, LineSide};
    use ambre_prose::ui::commands as ids;
    use ambre_prose::ui::table_write::{CellScope, TableEdit, TableWrite};

    let table = |edit| {
        move |view: &ProseView| {
            let block = ambre_prose::message::BlockId::new(
                ambre_core::PeerId::new(1),
                ambre_core::OpCounter::new(9),
            );
            let cell = CellPos::new(Pos::new(0), Pos::new(0));
            view.annotations.table_write.set(Some(TableWrite {
                scope: CellScope {
                    table: block,
                    rect: CellRect {
                        top_left: cell,
                        bottom_right: cell,
                    },
                    region: Some(block),
                },
                edit,
            }));
        }
    };
    let format = |id| move |view: &ProseView| view.annotations.format.set(Some(id));
    type Ask = Box<dyn Fn(&ProseView)>;
    let holds: [(&str, Ask); 10] = [
        ("Undo", Box::new(format(ids::UNDO))),
        ("Redo", Box::new(format(ids::REDO))),
        ("InsertBlock", Box::new(format(ids::INSERT_TEXT))),
        ("InsertBlock", Box::new(format(ids::INSERT_SEPARATOR))),
        ("DeleteTable", Box::new(table(TableEdit::DeleteTable))),
        (
            "DeleteTableLines",
            Box::new(table(TableEdit::Delete(LineAxis::Rows))),
        ),
        (
            "InsertTableLines",
            Box::new(table(TableEdit::Insert(LineSide::Below))),
        ),
        (
            "MergeTableCells",
            Box::new(table(TableEdit::Merge(
                ambre_prose::message::MergeMode::All,
            ))),
        ),
        ("UnmergeTableCell", Box::new(table(TableEdit::Unmerge))),
        ("ClearTableCells", Box::new(table(TableEdit::Clear))),
    ];
    let sent_after = |ask: &Ask| {
        let (mut view, commands, _answers) = page_with_a_selection(Id::<Document>::mint());
        if let Some(cursor) = view.state.cursor.as_mut() {
            cursor.anchor = None;
        }
        ask(&view);
        let consumed = view.handle_input(&InputEvent::Text {
            text: "a".to_owned(),
        });
        assert!(consumed.is_yes());
        view.update();
        edits_sent(&commands)
    };
    let mut early = Vec::new();
    for (name, ask) in &holds {
        let sent = sent_after(ask);
        let alone = matches!(&sent[..], [one] if format!("{one:?}").starts_with(name));
        if !alone {
            early.push(format!("{name}: {sent:?}"));
        }
    }
    assert!(early.is_empty(), "{}", early.join("\n"));
    let width: Ask = Box::new(table(TableEdit::Width(None)));
    let sent = sent_after(&width);
    assert!(
        matches!(
            &sent[..],
            [
                ProseCommand::SetTableWidth { .. },
                ProseCommand::InsertText { .. }
            ]
        ),
        "{sent:?}"
    );
}

/// `CANVAS-119`: an answer that lands behind a modal, such as the palette,
/// reaches what the reasons of a command read, with no frame.
#[wasm_bindgen_test]
fn an_answer_behind_a_modal_reaches_the_reasons() {
    use ambre_prose::message::EditMode;
    let document = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let cell = document.create_element("div").expect("a cell");
    let slots = ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<4>;
    let (to_logic, _queue) = ambre_bus::conduit::local(slots());
    let (to_ui, from_logic) = ambre_bus::conduit::local(slots());
    let document_id = Id::<Document>::mint();
    let annotations = ProseSignals::new();
    let mut view = ProseView::new(
        document_id,
        Size::new(Px::new(800), Px::new(600)),
        ProseWiring {
            to_logic: Port::direct(to_logic),
            from_logic: Feed::direct(from_logic),
            text_input: TextInput::create(&document, &cell),
            theme_ctl: ThemeControl::new(Theme::Dark),
            figures: RwSignal::new(None),
            zoom: RwSignal::new(ambre_core::Scale::ONE),
            annotations,
            busy_pub: BusyPublisher::new(),
            notices: NoticePublisher::new(),
        },
    );
    assert_eq!(annotations.place.get_untracked().mode, EditMode::Editing);
    let sent = to_ui.try_send(UiEvent::Viewport {
        document_id,
        event: ambre_prose::message::ProseEvent::SuggestionsUpdated {
            mode: EditMode::Suggesting,
            suggestions: Vec::new(),
        },
    });
    assert!(sent.is_ok());
    view.hear();
    assert_eq!(annotations.place.get_untracked().mode, EditMode::Suggesting);
}
