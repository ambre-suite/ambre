use ambre_core::id::Channel;
use ambre_murmure::MurmurePane;
use leptos::prelude::Set;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

use super::*;

/// The time reads in the browser's own language and time zone, hours
/// and minutes (`MURMURE-418`).
#[wasm_bindgen_test]
fn the_time_reads_in_the_readers_language_and_zone() {
    let ms = 1_700_000_000_000.0;
    let options = js_sys::Object::new();
    for key in ["hour", "minute"] {
        js_sys::Reflect::set(&options, &key.into(), &"2-digit".into()).unwrap();
    }
    let date = js_sys::Date::new(&JsValue::from_f64(ms));
    let expected: String = date
        .to_locale_time_string_with_options("default", &options)
        .into();
    let written = LocalTime::new().format(Instant::<Authored>::new(ms as u64));
    assert_eq!(written, expected);
    assert!(written.chars().any(|c| c.is_ascii_digit()));
}

/// An announcement is the text of the content's live region, and the
/// focus stays on what held it (`MURMURE-208`, `MURMURE-209`).
#[wasm_bindgen_test]
fn an_announcement_writes_the_live_region_and_leaves_the_focus() {
    let document = web_sys::window().unwrap().document().unwrap();
    let body = document.body().unwrap();
    let cell = document.create_element("div").unwrap();
    body.append_child(&cell).unwrap();
    let button: web_sys::HtmlElement = document.create_element("button").unwrap().unchecked_into();
    body.append_child(&button).unwrap();
    button.focus().unwrap();
    let reads = page_reads(
        MurmureRelay::new(),
        TextInput::create(&document, &cell),
        Rc::new(|_| {}),
    );
    (reads.announce)("Ada, 10:42: hello");
    let live = cell.query_selector(".ambre-a11y-live").unwrap().unwrap();
    assert_eq!(live.text_content().as_deref(), Some("Ada, 10:42: hello"));
    assert_eq!(live.get_attribute("aria-live").as_deref(), Some("polite"));
    let focused = document.active_element().unwrap();
    assert!(
        focused.is_same_node(Some(&button)),
        "the focus did not move"
    );
    cell.remove();
    button.remove();
}

/// The page reads the pane the shell shows now, and the same clock.
#[wasm_bindgen_test]
fn the_page_reads_follow_the_relay() {
    let relay = MurmureRelay::new();
    let reads = page_reads(relay, TextInput::detached(), Rc::new(|_| {}));
    assert_eq!((reads.pane)(), MurmurePane::ChannelList);
    relay.pane.set(MurmurePane::Members {
        channel: Id::<Channel>::mint(),
    });
    assert!(matches!((reads.pane)(), MurmurePane::Members { .. }));
    (reads.open)(MurmurePane::ChannelList);
    assert_eq!(relay.pane.get_untracked(), MurmurePane::ChannelList);
    let ts = Instant::<Authored>::new(1_700_000_000_000);
    assert_eq!((reads.time_of)(ts), LocalTime::new().format(ts));
}

/// `MURMURE-567`: a clicked link opens in a fresh tab with no opener and
/// no referrer. The page's own `open` is swapped for a recorder, so the
/// test opens no tab.
#[wasm_bindgen_test]
fn a_clicked_link_opens_in_a_fresh_tab_with_no_opener() {
    let window = web_sys::window().expect("a window");
    let key = JsValue::from_str("open");
    let original = js_sys::Reflect::get(&window, &key).expect("window.open");
    let recorder = js_sys::Function::new_with_args(
        "url, target, features",
        "globalThis.__murmureOpened = [url, target, features]; return null;",
    );
    js_sys::Reflect::set(&window, &key, &recorder).expect("a writable open");
    let reads = page_reads(MurmureRelay::new(), TextInput::detached(), Rc::new(|_| {}));
    (reads.open_link)(&"https://ambre.dev/a".into());
    js_sys::Reflect::set(&window, &key, &original).expect("open restored");
    let opened = js_sys::Reflect::get(&window, &"__murmureOpened".into()).expect("a record");
    let opened: Vec<String> = js_sys::Array::from(&opened)
        .iter()
        .filter_map(|v| v.as_string())
        .collect();
    assert_eq!(
        opened,
        ["https://ambre.dev/a", "_blank", "noopener,noreferrer"]
    );
}

/// A fetched raster image opens in a fresh tab from a blob address, with
/// no opener. An SVG never opens, since its script would run in this
/// page's origin.
#[wasm_bindgen_test]
fn a_fetched_image_opens_in_a_tab_and_an_svg_never_does() {
    let window = web_sys::window().expect("a window");
    let key = JsValue::from_str("open");
    let original = js_sys::Reflect::get(&window, &key).expect("window.open");
    let recorder = js_sys::Function::new_with_args(
        "url, target, features",
        "(globalThis.__murmureFiles ||= []).push([url, target, features]); return null;",
    );
    js_sys::Reflect::set(&window, &key, &recorder).expect("a writable open");
    let file = |media_type: &str| Attachment {
        media_ref: ambre_core::Validated::<ambre_bus::ContentHash>::parse("0".repeat(64))
            .expect("an address"),
        name: "a".to_owned(),
        media_type: ambre_core::MediaType::from(media_type),
        size: ambre_core::Count::<ambre_core::Octets>::new(1),
    };
    save_file(&file("image/png"), vec![1].into());
    js_sys::Reflect::set(&window, &key, &original).expect("open restored");
    let opened = js_sys::Reflect::get(&window, &"__murmureFiles".into()).expect("a record");
    let opened: Vec<Vec<String>> = js_sys::Array::from(&opened)
        .iter()
        .map(|call| {
            js_sys::Array::from(&call)
                .iter()
                .filter_map(|v| v.as_string())
                .collect()
        })
        .collect();
    let [call] = opened.as_slice() else {
        panic!("one tab, got {opened:?}");
    };
    assert!(call[0].starts_with("blob:"), "a blob address: {}", call[0]);
    assert_eq!(call[1..], ["_blank", "noopener,noreferrer"]);
    assert_eq!(opens_as(&file("image/svg+xml").media_type), None);
}
