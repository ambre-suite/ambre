use super::*;
use crate::host::{MurmureView, THREAD_CANVAS};
use ambre_bus::{Instant, PageLoad};
use ambre_canvas::ThemeControl;
use ambre_chrome::commands::KeyChar;
use ambre_core::Px;
use wasm_bindgen_test::wasm_bindgen_test;

/// The size of a region, in its view pixels.
fn view_size(width: f32, height: f32) -> ambre_core::Size<ambre_core::Px<ambre_core::View>> {
    ambre_core::Size::new(
        ambre_core::Px::<ambre_core::View>::new(width),
        ambre_core::Px::<ambre_core::View>::new(height),
    )
}

/// A box in the page, taken out when the test ends, even on a failed
/// assertion, so no canvas outlives its test.
struct Mounted(web_sys::HtmlElement);

impl Drop for Mounted {
    fn drop(&mut self) {
        self.0.remove();
    }
}

/// A box of `width` x `height` holding the thread's canvas, in the page.
fn thread_cell(width: u32, height: u32) -> (Mounted, HtmlCanvasElement) {
    let document = web_sys::window().and_then(|w| w.document()).unwrap();
    // A test that panicked never dropped its cell: a wasm panic does not
    // unwind. Its canvas would hold the id, and every later test would bind
    // it. So each test starts from a page with none.
    while let Some(stale) = document.get_element_by_id(THREAD_CANVAS.as_str()) {
        match stale.parent_element() {
            Some(cell) => cell.remove(),
            None => stale.remove(),
        }
    }
    let cell: web_sys::HtmlElement = document.create_element("div").unwrap().dyn_into().unwrap();
    resize(&cell, width, height);
    let canvas: HtmlCanvasElement = document
        .create_element("canvas")
        .unwrap()
        .dyn_into()
        .unwrap();
    canvas.set_id(THREAD_CANVAS.as_str());
    canvas
        .set_attribute("style", "display:block;width:100%;height:100%")
        .unwrap();
    cell.append_child(&canvas).unwrap();
    document.body().unwrap().append_child(&cell).unwrap();
    (Mounted(cell), canvas)
}

fn resize(cell: &web_sys::HtmlElement, width: u32, height: u32) {
    let style = format!("width:{width}px;height:{height}px");
    cell.set_attribute("style", &style).unwrap();
}

/// The content canvas's view: a Murmure page, which names the thread.
fn page() -> AppView {
    AppView::Murmure(MurmureView::new(
        None,
        None,
        ambre_canvas::BusyPublisher::new(),
        crate::host::page_reads(
            ambre_murmure::chrome::MurmureRelay::new(),
            TextInput::detached(),
            std::rc::Rc::new(|_| {}),
        ),
        ambre_core::Size::new(Px::new(300), Px::new(200)),
        ThemeControl::default(),
    ))
}

/// A host around [`page`], whose notices reach `notices`.
pub(in crate::host) fn frame_host(notices: ambre_canvas::NoticePublisher) -> FrameHost {
    host_of(page(), notices)
}

/// A host of `view`, with no GPU.
pub(in crate::host) fn host_of(view: AppView, notices: ambre_canvas::NoticePublisher) -> FrameHost {
    let slots = ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<1>();
    let (_pastes, paste_rx) = ambre_bus::conduit::local(slots);
    let (to_logic, _from_ui) = ambre_bus::conduit::local(slots);
    FrameHost::new(
        view,
        web_sys::window().unwrap().performance().unwrap(),
        None,
        ambre_bus::ClipToken::draw([1; 16]),
        PasteWiring {
            from_button: paste_rx,
            notices,
            files: Rc::new(|_, _| ()),
        },
        crate::outbox::ShellOutbox::new(to_logic),
    )
}

fn murmure(view: &AppView) -> &MurmureView {
    match view {
        AppView::Murmure(v) => v,
        _ => panic!("a Murmure view"),
    }
}

async fn sleep(ms: i32) {
    let wait = js_sys::Promise::new(&mut |resolve, _| {
        let _ = web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
    });
    let _ = wasm_bindgen_futures::JsFuture::from(wait).await;
}

/// A pointer at canvas `(x, y)`, as the host hands it over.
fn pointer(x: f64, y: f64) -> ambre_core::Point<ambre_core::Px<ambre_core::View>> {
    ambre_core::Point::new(
        ambre_core::Px::<ambre_core::View>::new(x as f32),
        ambre_core::Px::<ambre_core::View>::new(y as f32),
    )
}

/// The thread is a canvas of its own, sized by its own cell (the Murmure
/// message list spec). Its input reaches its own view alone, and it follows its cell
/// when the cell resizes.
#[wasm_bindgen_test]
async fn the_thread_is_a_canvas_of_its_own_sized_by_its_cell() {
    let (cell, canvas) = thread_cell(160, 90);
    let page = page();
    let mut cells = Cells::default();
    cells.sync(&page);
    let bound = &cells.bound[&THREAD_CANVAS];
    assert_eq!(murmure(&bound.view.borrow()).size(), view_size(160.0, 90.0));
    assert_ne!(
        (canvas.width(), canvas.height()),
        (300, 150),
        "the backing store fits the cell, not the default"
    );

    let first = Rc::clone(&bound.view);
    cells.sync(&page);
    assert!(
        Rc::ptr_eq(&first, &cells.bound[&THREAD_CANVAS].view),
        "bound once"
    );

    let moved = web_sys::PointerEvent::new("pointermove").unwrap();
    canvas.dispatch_event(&moved).unwrap();
    assert!(
        murmure(&first.borrow()).hover().is_some(),
        "the cell's own view"
    );
    assert!(murmure(&page).hover().is_none(), "not the page's");

    resize(&cell.0, 200, 120);
    sleep(50).await;
    assert_eq!(murmure(&first.borrow()).size(), view_size(200.0, 120.0));
}

/// A finger on a cell holds its list rather than pointing at it, and a
/// mouse still points.
#[wasm_bindgen_test]
fn a_finger_on_a_cell_holds_its_list_and_points_at_nothing() {
    let (_cell, canvas) = thread_cell(160, 90);
    let page = page();
    let mut cells = Cells::default();
    cells.sync(&page);
    let view = Rc::clone(&cells.bound[&THREAD_CANVAS].view);
    let finger = |kind: &str| {
        let init = web_sys::PointerEventInit::new();
        init.set_pointer_type("touch");
        web_sys::PointerEvent::new_with_event_init_dict(kind, &init).unwrap()
    };

    canvas.dispatch_event(&finger("pointerdown")).unwrap();
    assert!(murmure(&view.borrow()).finger_down());
    canvas.dispatch_event(&finger("pointermove")).unwrap();
    assert!(murmure(&view.borrow()).hover().is_none(), "no hover");
    canvas.dispatch_event(&finger("pointerup")).unwrap();
    assert!(!murmure(&view.borrow()).finger_down());

    canvas.dispatch_event(&finger("pointerdown")).unwrap();
    canvas.dispatch_event(&finger("pointercancel")).unwrap();
    assert!(!murmure(&view.borrow()).finger_down(), "cancelled");

    let mouse = web_sys::PointerEvent::new("pointermove").unwrap();
    canvas.dispatch_event(&mouse).unwrap();
    assert!(murmure(&view.borrow()).hover().is_some(), "a mouse points");
}

/// A key on the thread's canvas reaches its own view, and one it took
/// goes no further, so the channel never hears it. A key it leaves still
/// reaches the page (the Murmure message list spec).
#[wasm_bindgen_test]
fn a_key_on_a_cell_reaches_its_view_and_not_the_page() {
    let (_cell, canvas) = thread_cell(160, 90);
    let page = page();
    let mut cells = Cells::default();
    cells.sync(&page);
    // The body hears a key before the document, whose listeners other
    // tests leave behind: the probe reads the key as the cell left it.
    let body = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.body())
        .unwrap();
    let heard = Rc::new(std::cell::Cell::new(None));
    let sink = Rc::clone(&heard);
    let listener = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
        sink.set(Some(event.default_prevented()));
    });
    let callback = listener.as_ref().unchecked_ref();
    body.add_event_listener_with_callback("keydown", callback)
        .unwrap();
    let press = |key: &str| {
        heard.set(None);
        let init = web_sys::KeyboardEventInit::new();
        init.set_key(key);
        init.set_bubbles(true);
        init.set_cancelable(true);
        let event =
            web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
        canvas.dispatch_event(&event).unwrap();
        event.default_prevented()
    };

    assert!(press("PageUp"), "the thread took the key");
    assert_eq!(heard.get(), None, "the page never heard it");
    assert!(press("ArrowUp"));
    assert_eq!(heard.get(), None, "nor this one");
    press("a");
    assert_eq!(
        heard.get(),
        Some(false),
        "a key the thread leaves reaches the page"
    );
    body.remove_event_listener_with_callback("keydown", callback)
        .unwrap();
}

/// One frame of `view` on a recording surface. No face is shipped to the
/// test, so the text shapes with no width: the host tier holds the bytes.
fn paint(view: &mut MurmureView) {
    let mut font_cx = ambre_canvas::fonts::font_context_from_bytes(Vec::new());
    let mut cache = ambre_canvas::TextCache::new();
    let mut surface = ambre_draw::testing::RecordingSurface::new();
    view.update();
    view.plan_repaint(Instant::<PageLoad>::new(0.0), ambre_canvas::HudTick::Idle);
    view.paint_content(&mut surface, &mut font_cx, &mut cache, None);
}

/// A press on a cell's text starts a drag the cell keeps, and a copy on
/// its canvas writes the selected text. With nothing selected, the copy
/// is the browser's (the Murmure message list spec).
#[wasm_bindgen_test]
fn a_copy_on_a_cell_writes_the_text_it_selects() {
    let (_cell, canvas) = thread_cell(300, 200);
    let (mut view, _events) = ambre_murmure::ui::testing::channel_of(
        &["hello", "world"],
        ambre_core::Size::new(Px::new(300), Px::new(200)),
    );
    paint(&mut view);
    let size = size_backing_store(&canvas).unwrap();
    let typist = Rc::default();
    let bound = Bound::bind(
        THREAD_CANVAS,
        canvas.clone(),
        size,
        AppView::Murmure(view),
        &typist,
    )
    .unwrap();
    let copy = || {
        let init = web_sys::ClipboardEventInit::new();
        init.set_cancelable(true);
        init.set_clipboard_data(Some(&web_sys::DataTransfer::new().unwrap()));
        let event = web_sys::ClipboardEvent::new_with_event_init_dict("copy", &init).unwrap();
        canvas.dispatch_event(&event).unwrap();
        let text = event.clipboard_data().unwrap().get_data("text/plain");
        (event.default_prevented(), text.unwrap_or_default())
    };
    assert_eq!(copy(), (false, String::new()), "nothing selected");

    let down = web_sys::PointerEvent::new("pointerdown").unwrap();
    canvas.dispatch_event(&down).unwrap();
    assert!(murmure(&bound.view.borrow()).drags_text(), "a drag begins");
    let up = web_sys::PointerEvent::new("pointerup").unwrap();
    canvas.dispatch_event(&up).unwrap();

    let rows = {
        let mut view = bound.view.borrow_mut();
        let AppView::Murmure(v) = &mut *view else {
            panic!("a Murmure view")
        };
        paint(v);
        v.last_painted().unwrap().rows
    };
    let [first, .., last] = rows.as_slice() else {
        panic!("two rows: {rows:?}");
    };
    let (top, bottom) = (first.bounds.top.get(), last.bounds.bottom.get());
    let mut view = bound.view.borrow_mut();
    for input in [
        InputEvent::PointerDown {
            at: pointer(0.0, f64::from(top)),
            button: ambre_canvas::PointerButton::Primary,
            mods: ModifierKeys::NONE,
        },
        InputEvent::PointerMove {
            at: pointer(299.0, f64::from(bottom - 1.0)),
        },
    ] {
        let _ = view.handle_input(&input);
    }
    let AppView::Murmure(v) = &mut *view else {
        panic!("a Murmure view")
    };
    paint(v);
    drop(view);
    let (prevented, text) = copy();
    assert!(prevented, "the cell wrote the clipboard");
    assert!(
        text.starts_with("Ada, t\n") && text.ends_with("world"),
        "{text}"
    );
    let cut = bound.view.borrow_mut().clipboard_write(ClipboardWrite::Cut);
    assert!(
        matches!(cut, ambre_bus::CopyOutcome::Nothing),
        "a cut leaves read-only text"
    );
}

/// A point in the field of `view`, a view `height` pixels tall.
fn field_of(view: &MurmureView, height: f64) -> (f64, f64) {
    (40.0, height - f64::from(view.composer().band().get()) / 2.0)
}

/// `CANVAS-076`: the text pipe writes into the cell whose field took the
/// keys, and the content view's field lets them go. A press on the
/// content canvas, or its field taking the keys again, takes the pipe
/// back.
#[wasm_bindgen_test]
fn the_pipe_writes_into_the_cell_whose_field_took_the_keys() {
    let (_cell, canvas) = thread_cell(300, 200);
    let (mut thread, _thread_events) = ambre_murmure::ui::testing::channel_of(
        &["hello"],
        ambre_core::Size::new(Px::new(300), Px::new(200)),
    );
    paint(&mut thread);
    let (x, y) = field_of(&thread, 200.0);
    let (mut channel, _channel_events) = ambre_murmure::ui::testing::channel_of(
        &["hi"],
        ambre_core::Size::new(Px::new(300), Px::new(200)),
    );
    paint(&mut channel);
    let mut content = AppView::Murmure(channel);
    let press_content = |content: &mut AppView| {
        let (cx, cy) = match content {
            AppView::Murmure(v) => field_of(v, 200.0),
            _ => panic!("a Murmure view"),
        };
        let _ = content.handle_input(&InputEvent::PointerDown {
            at: pointer(cx, cy),
            button: ambre_canvas::PointerButton::Primary,
            mods: ModifierKeys::NONE,
        });
    };
    let mut cells = Cells::default();
    let size = size_backing_store(&canvas).unwrap();
    let bound = Bound::bind(
        THREAD_CANVAS,
        canvas.clone(),
        size,
        AppView::Murmure(thread),
        &cells.typist,
    )
    .unwrap();
    let view = Rc::clone(&bound.view);
    cells.bound.insert(THREAD_CANVAS, bound);
    let typed = InputEvent::Text {
        text: "yo".to_owned(),
    };

    press_content(&mut content);
    cells.settle(&mut content);
    assert!(content.takes_text(), "the content's field holds the keys");
    assert_eq!(cells.route(&typed), None, "no cell holds the pipe");

    let rect = canvas.get_bounding_client_rect();
    let init = web_sys::PointerEventInit::new();
    init.set_client_x((rect.left() + x) as i32);
    init.set_client_y((rect.top() + y) as i32);
    let down = web_sys::PointerEvent::new_with_event_init_dict("pointerdown", &init).unwrap();
    canvas.dispatch_event(&down).unwrap();
    assert!(cells.typist().is_some(), "the cell's field took the keys");
    cells.settle(&mut content);
    assert!(!content.takes_text(), "the content's field let them go");
    assert_eq!(
        cells.route(&typed),
        Some(Consumed::Yes),
        "the cell takes the text"
    );
    let key = InputEvent::Key {
        key: Key::Char(KeyChar::A),
        mods: ModifierKeys::NONE,
    };
    assert!(cells.route(&key).is_some(), "and the keys");

    press_content(&mut content);
    cells.settle(&mut content);
    assert!(cells.typist().is_none(), "the content's field took it back");
    assert!(!view.borrow().takes_text(), "the cell's field let go");

    canvas.dispatch_event(&down).unwrap();
    assert!(cells.typist().is_some());
    let press = InputEvent::PointerDown {
        at: pointer(10.0, 10.0),
        button: ambre_canvas::PointerButton::Primary,
        mods: ModifierKeys::NONE,
    };
    assert_eq!(cells.route(&press), None, "the press is the content's");
    assert!(cells.typist().is_none(), "a press on the content takes it");
    assert!(!view.borrow().takes_text());
}

/// `CANVAS-070`: a cell plans its frame apart from the page. A frame
/// before its GPU is up spends no plan. Its first plan repaints in full,
/// an idle one reuses its layers, and a resize of its cell repaints it
/// alone.
#[wasm_bindgen_test]
async fn a_cell_plans_its_frame_apart_from_the_page() {
    let (cell, _canvas) = thread_cell(120, 80);
    let mut page = page();
    let mut cells = Cells::default();
    cells.sync(&page);
    let bound = cells.bound.get_mut(&THREAD_CANVAS).unwrap();
    assert!(
        bound.render(Instant::<PageLoad>::new(0.0)).is_none(),
        "no GPU yet"
    );

    let plan = |bound: &Bound, now: Instant<PageLoad>| {
        plan_frame(
            &mut bound.view.borrow_mut(),
            bound.size.get(),
            Relayout::Kept,
            now,
        )
        .content
    };
    assert!(matches!(
        plan(bound, Instant::<PageLoad>::new(0.0)),
        ContentRepaint::Full
    ));
    assert!(matches!(
        plan(bound, Instant::<PageLoad>::new(16.0)),
        ContentRepaint::Reuse
    ));
    assert!(
        matches!(
            page.plan_repaint(Instant::<PageLoad>::new(16.0), ambre_canvas::HudTick::Idle)
                .content,
            ContentRepaint::Full
        ),
        "the page keeps its own plan"
    );

    resize(&cell.0, 140, 80);
    sleep(50).await;
    let bound = &cells.bound[&THREAD_CANVAS];
    assert!(matches!(
        plan(bound, Instant::<PageLoad>::new(32.0)),
        ContentRepaint::Full
    ));
    assert!(matches!(
        page.plan_repaint(Instant::<PageLoad>::new(32.0), ambre_canvas::HudTick::Idle)
            .content,
        ContentRepaint::Reuse
    ));
    assert_eq!(
        bound.size.get().logical(),
        ambre_core::Size::new(Px::new(140), Px::new(80))
    );
}

/// A canvas that left the page drops its cell, and one that replaced it
/// binds a fresh cell. A canvas with no box binds none until it shows.
#[wasm_bindgen_test]
async fn a_cell_follows_its_canvas_in_and_out_of_the_page() {
    let page = page();
    let mut cells = Cells::default();
    let (hidden, _) = thread_cell(0, 0);
    cells.sync(&page);
    assert!(cells.bound.is_empty(), "a canvas with no box");
    drop(hidden);

    let (cell, canvas) = thread_cell(100, 60);
    cells.sync(&page);
    let first = Rc::clone(&cells.bound[&THREAD_CANVAS].view);
    let document = web_sys::window().and_then(|w| w.document()).unwrap();
    let fresh: HtmlCanvasElement = document
        .create_element("canvas")
        .unwrap()
        .dyn_into()
        .unwrap();
    fresh
        .set_attribute("style", "display:block;width:100%;height:100%")
        .unwrap();
    canvas.remove();
    fresh.set_id(THREAD_CANVAS.as_str());
    cell.0.append_child(&fresh).unwrap();
    cells.sync(&page);
    assert!(
        !Rc::ptr_eq(&first, &cells.bound[&THREAD_CANVAS].view),
        "rebound"
    );

    drop(cell);
    cells.sync(&page);
    assert!(cells.bound.is_empty(), "the canvas left");
}

/// `CANVAS-095`: a resize and a restored context leave the content
/// canvas owing a present, whatever its next plan. Neither needs a GPU
/// to take the mark.
#[wasm_bindgen_test]
fn a_resized_or_restored_page_owes_a_present() {
    let (_cell, canvas) = thread_cell(120, 80);
    let size = size_backing_store(&canvas).unwrap();
    let mut host = frame_host(ambre_canvas::NoticePublisher::new());
    assert_eq!(host.shown(), Shown::Stale, "nothing reached the canvas");
    host.presented();
    host.resize(size);
    assert_eq!(host.shown(), Shown::Stale, "a resize owes a present");
    host.presented();
    host.notify_context_restored(size);
    assert_eq!(host.shown(), Shown::Stale, "a restore owes a present");
}

/// `CANVAS-095`: a measure of a cell leaves its canvas owing a present
/// until one reaches it, and an idle frame leaves it current.
#[wasm_bindgen_test]
async fn a_measured_cell_owes_a_present_until_one_reaches_it() {
    let (cell, _canvas) = thread_cell(120, 80);
    let page = page();
    let mut cells = Cells::default();
    cells.sync(&page);
    let mut tick = 0.0;
    let mut frame = |cells: &mut Cells| {
        tick += 16.0;
        cells
            .bound
            .get_mut(&THREAD_CANVAS)
            .unwrap()
            .render(Instant::<PageLoad>::new(tick))
    };
    let mut up = false;
    for _ in 0..250 {
        if frame(&mut cells).is_some() {
            up = true;
            break;
        }
        sleep(20).await;
    }
    assert!(up, "the cell's GPU never came up");
    let shown = |cells: &Cells| cells.bound[&THREAD_CANVAS].shown.get();
    assert_eq!(shown(&cells), Shown::Current, "the first frame presented");
    let _ = frame(&mut cells);
    assert_eq!(shown(&cells), Shown::Current, "an idle frame");

    resize(&cell.0, 140, 80);
    sleep(50).await;
    assert_eq!(shown(&cells), Shown::Stale, "a measure owes a present");
    let _ = frame(&mut cells);
    assert_eq!(shown(&cells), Shown::Current, "the present reached it");
}

/// `CANVAS-120`: the pointer that leaves a canvas is an event of its own, so
/// the view takes away what it showed under it.
#[wasm_bindgen_test]
fn a_pointer_that_leaves_says_so() {
    let left = web_sys::PointerEvent::new("pointerleave").unwrap();
    let said = super::pointer_input(&left, pointer(0.0, 0.0));
    assert!(matches!(said, Some(InputEvent::PointerLeave)));
}
