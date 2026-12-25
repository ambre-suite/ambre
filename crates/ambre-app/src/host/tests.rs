use super::{
    ClipboardFormat, FrameHost, Published, WebTypes, base64_decode, base64_encode, clipboard_item,
    publish, publish_item,
};
use ambre_core::{ClipboardBytes, Instant, PageLoad, Payload};
use std::cell::RefCell;
use std::collections::VecDeque;
use wasm_bindgen::JsValue;
use wasm_bindgen_test::wasm_bindgen_test;

/// `CANVAS-011`: the loop keeps ticking while the frame draws nothing, so an
/// event queued meanwhile is drained on the next frame. It starts only once
/// the GPU bootstrap hands over its token (`CANVAS-004`).
#[wasm_bindgen_test]
async fn the_loop_ticks_while_the_content_is_static() {
    use std::cell::Cell;
    use std::rc::Rc;
    let document = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let canvas: web_sys::HtmlCanvasElement =
        wasm_bindgen::JsCast::dyn_into(document.create_element("canvas").expect("a canvas"))
            .expect("a canvas element");
    let (settled, _gpu) =
        ambre_canvas::bootstrap_gpu(canvas, ambre_canvas::SurfaceSize::UNSIZED).await;
    let ticks = Rc::new(Cell::new(0u32));
    let seen = Rc::clone(&ticks);
    // A frame with nothing to draw: it only counts.
    ambre_canvas::start_raf_loop(move |_| seen.set(seen.get() + 1), settled);
    let wait = js_sys::Promise::new(&mut |resolve, _| {
        let _ = web_sys::window()
            .expect("a window")
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 300);
    });
    let _ = wasm_bindgen_futures::JsFuture::from(wait).await;
    assert!(ticks.get() >= 3, "{} ticks in 300 ms", ticks.get());
}

/// A key aimed at a control inside an open dialog stays with the dialog.
/// So an arrow key on a sort dialog button cannot move the selection
/// behind it. The same button outside a dialog, and the pipe, still reach
/// the view.
#[wasm_bindgen_test]
fn a_key_inside_an_open_dialog_stays_there() {
    use wasm_bindgen::JsCast;
    let document = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let body = document.body().expect("a body");
    let make = |tag: &str| document.create_element(tag).expect("an element");
    let pipe: web_sys::HtmlTextAreaElement = make("textarea").dyn_into().expect("a textarea");
    let dialog: web_sys::HtmlDialogElement = make("dialog").dyn_into().expect("a dialog");
    let inside = make("button");
    let outside = make("button");
    dialog.append_child(&inside).expect("append");
    for node in [pipe.as_ref(), dialog.as_ref(), outside.as_ref()] {
        body.append_child(node).expect("append");
    }
    assert!(!super::is_other_editable(&inside, &pipe), "closed");
    dialog.show_modal().expect("a modal");
    assert!(super::is_other_editable(&inside, &pipe), "open");
    assert!(!super::is_other_editable(&outside, &pipe));
    assert!(!super::is_other_editable(&pipe, &pipe));
    dialog.close();
    for node in [pipe.as_ref(), dialog.as_ref(), outside.as_ref()] {
        body.remove_child(node).expect("remove");
    }
}

/// A key aimed at an entry of an open menu stays with the menu. An arrow that moves the menu focus then moves no selection
/// behind it. The same entry outside a menu still reaches the view.
#[wasm_bindgen_test]
fn a_key_inside_an_open_menu_stays_there() {
    use wasm_bindgen::JsCast;
    let document = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let body = document.body().expect("a body");
    let make = |tag: &str| document.create_element(tag).expect("an element");
    let pipe: web_sys::HtmlTextAreaElement = make("textarea").dyn_into().expect("a textarea");
    let menu = make("ul");
    menu.set_attribute("role", "menu").expect("a role");
    let entry = make("li");
    let loose = make("li");
    menu.append_child(&entry).expect("append");
    for node in [pipe.as_ref(), menu.as_ref(), loose.as_ref()] {
        body.append_child(node).expect("append");
    }
    assert!(super::is_other_editable(&entry, &pipe), "an entry");
    assert!(super::is_other_editable(&menu, &pipe), "the menu");
    assert!(!super::is_other_editable(&loose, &pipe), "outside a menu");
    for node in [pipe.as_ref(), menu.as_ref(), loose.as_ref()] {
        body.remove_child(node).expect("remove");
    }
}

#[wasm_bindgen_test]
fn base64_roundtrips() {
    for bytes in [
        Vec::new(),
        vec![0u8],
        vec![1, 2, 3, 4, 5],
        vec![0, 255, 128, 64, 32, 16, 8],
    ] {
        let bytes = Payload::<ClipboardBytes>::new(bytes);
        assert_eq!(base64_decode(&base64_encode(&bytes)), Some(bytes));
    }
}

#[wasm_bindgen_test]
fn base64_decode_rejects_malformed() {
    assert_eq!(base64_decode("!!!not base64!!!"), None);
}

/// `UI-THREAD-081`, audit `W412`: a private payload past the bound decodes
/// to nothing. Its length is read before any decode. A payload at the bound
/// decodes whole.
#[wasm_bindgen_test]
fn a_private_payload_past_the_bound_decodes_to_nothing() {
    let cap = super::clipboard::CLIPBOARD_MAX_BYTES.to_usize();
    let at = Payload::<ClipboardBytes>::new(vec![7_u8; cap - cap % 3]);
    assert_eq!(
        base64_decode(&base64_encode(&at)).map(|b| b.len()),
        Some(at.len())
    );
    assert_eq!(base64_decode(&"A".repeat((cap / 3 + 1) * 4)), None);
}

#[wasm_bindgen_test]
fn tick_fps_needs_two_samples() {
    let mut times = VecDeque::new();
    let mut fps = ambre_core::FrameRate::new(-1.0);
    FrameHost::tick_fps(&mut times, &mut fps, Instant::<PageLoad>::new(0.0));
    // A single sample cannot establish a rate.
    assert_eq!(fps, ambre_core::FrameRate::ZERO);
}

#[wasm_bindgen_test]
fn tick_fps_computes_rate_over_window() {
    let mut times = VecDeque::new();
    let mut fps = ambre_core::FrameRate::ZERO;
    // 60 frames spaced 1/60 s over (just under) a second -> ~60 FPS.
    for i in 0..60 {
        FrameHost::tick_fps(
            &mut times,
            &mut fps,
            Instant::<PageLoad>::new(i as f64 * 1000.0 / 60.0),
        );
    }
    let fps = fps.get();
    assert!((fps - 60.0).abs() < 1.0, "expected ~60 fps, got {fps}");
}

/// `CANVAS-035` and `CANVAS-045`: the watch queries the density it starts
/// on, so it fires when that density is left. Each change runs the resize
/// once and leaves a fresh query armed, and the spent one stays silent.
#[wasm_bindgen_test]
fn a_density_change_resizes_and_rearms_the_watch() {
    use ambre_canvas::DensityWatch;
    use std::cell::Cell;
    use std::rc::Rc;
    let resized = Rc::new(Cell::new(0));
    let count = Rc::clone(&resized);
    let watch = DensityWatch::arm(Rc::new(move || count.set(count.get() + 1)));
    let change = || web_sys::Event::new("change").expect("an event");

    let first = watch.armed().expect("a watch is armed");
    assert!(first.media().contains("dppx"), "{}", first.media());
    assert!(first.matches(), "the query holds the current density");
    first.dispatch_event(&change()).expect("dispatched");
    assert_eq!(resized.get(), 1, "one change, one resize");

    let second = watch.armed().expect("re-armed");
    assert!(second != first, "a fresh query");
    first.dispatch_event(&change()).expect("dispatched");
    assert_eq!(resized.get(), 1, "the spent query stays silent");
    second.dispatch_event(&change()).expect("dispatched");
    assert_eq!(resized.get(), 2, "the fresh query fires in turn");
}

/// Read an item back the way the Paste button does.
async fn read_back(
    item: &web_sys::ClipboardItem,
) -> (ambre_bus::ClipboardBlob, Option<ambre_bus::ClipToken>) {
    let items: wasm_bindgen::JsValue = js_sys::Array::of1(item).into();
    let read = js_sys::Promise::resolve(&items);
    crate::platform::read_clipboard_blob(read)
        .await
        .expect("the item reads back")
}

/// `UI-THREAD-090`: the Paste button reads a picture alone as the event does,
/// and leaves one that a text comes with.
#[wasm_bindgen_test]
async fn the_paste_button_reads_a_picture_alone() {
    let blob = |kind: &str, bytes: &[u8]| {
        let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes));
        let options = web_sys::BlobPropertyBag::new();
        options.set_type(kind);
        web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options).expect("a blob")
    };
    let picture = "<img src=\"data:;base64,BAUG\">";
    for (text, html) in [("", Some(picture.to_owned())), ("a cell", None)] {
        let entries = js_sys::Object::new();
        for (kind, bytes) in [
            ("image/png", &[4u8, 5, 6][..]),
            ("text/plain", text.as_bytes()),
        ] {
            js_sys::Reflect::set(&entries, &kind.into(), &blob(kind, bytes)).expect("set");
        }
        let item = web_sys::ClipboardItem::new_with_record_from_str_to_blob_promise(&entries)
            .expect("an item");
        let (read, token) = read_back(&item).await;
        assert_eq!((read.text.as_str(), read.html), (text, html));
        assert_eq!(token, None);
    }
}

fn types(item: &web_sys::ClipboardItem) -> Vec<String> {
    let mut types: Vec<String> = item.types().iter().filter_map(|t| t.as_string()).collect();
    types.sort();
    types
}

/// `UI-THREAD-006` and `UI-THREAD-023`: where the browser takes the `web `
/// types, the asynchronous item carries the mirror, the HTML, the private
/// bytes and the token. Read back, each holds what the copy published.
#[wasm_bindgen_test]
async fn the_asynchronous_item_carries_everything_the_copy_published() {
    let bytes = [1u8, 2, 3];
    let blob = ambre_bus::ClipboardBlob {
        text: "a\tb".to_owned(),
        html: Some("<p>a</p>".to_owned()),
        ambre: Some(ambre_core::Payload::<ambre_core::ClipboardBytes>::new(
            bytes.to_vec(),
        )),
        ..ambre_bus::ClipboardBlob::default()
    };
    let Published { item, web } = publish_item(
        &blob,
        &ambre_bus::ClipToken::new("ambre-1".to_owned()).unwrap(),
        clipboard_item,
    )
    .expect("an item");
    assert_eq!(web, WebTypes::Carried, "Chrome takes the `web ` types");
    assert_eq!(
        types(&item),
        vec![
            ClipboardFormat::Html.mime(),
            ClipboardFormat::PlainText.mime(),
            ClipboardFormat::WebAmbre.mime(),
            ClipboardFormat::WebAmbreToken.mime(),
        ]
    );
    let (blob, token) = read_back(&item).await;
    assert_eq!(blob.text, "a\tb");
    assert_eq!(
        blob.html.as_deref(),
        Some("<!--ambre-token:ambre-1--><p>a</p>"),
        "a paste event reads the token there"
    );
    assert_eq!(
        blob.ambre
            .as_ref()
            .map(ambre_core::Payload::<ambre_core::ClipboardBytes>::as_bytes),
        Some(&bytes[..])
    );
    assert_eq!(
        token.as_ref().map(ambre_bus::ClipToken::as_str),
        Some("ambre-1")
    );
}

/// `UI-THREAD-055`: where the browser refuses the `web ` types, the second
/// attempt still publishes the mirror and the HTML, the token in the HTML.
#[wasm_bindgen_test]
async fn a_browser_refusing_the_web_types_still_gets_the_mirror_and_the_html() {
    let refusing = |entries: &[(ClipboardFormat, Option<&str>)]| {
        let web = entries
            .iter()
            .any(|(kind, value)| value.is_some() && kind.mime().starts_with("web "));
        if web { None } else { clipboard_item(entries) }
    };
    let blob = ambre_bus::ClipboardBlob {
        text: "a".to_owned(),
        html: Some("<p>a</p>".to_owned()),
        ambre: Some(ambre_core::Payload::<ambre_core::ClipboardBytes>::new(
            vec![1, 2, 3],
        )),
        ..ambre_bus::ClipboardBlob::default()
    };
    let Published { item, web } = publish_item(
        &blob,
        &ambre_bus::ClipToken::new("ambre-2".to_owned()).unwrap(),
        refusing,
    )
    .expect("the second attempt");
    assert_eq!(web, WebTypes::Dropped);
    assert_eq!(
        types(&item),
        vec![
            ClipboardFormat::Html.mime(),
            ClipboardFormat::PlainText.mime()
        ]
    );
    let (blob, token) = read_back(&item).await;
    assert_eq!(blob.text, "a");
    assert_eq!(blob.ambre, None);
    assert_eq!(
        token.as_ref().map(ambre_bus::ClipToken::as_str),
        Some("ambre-2"),
        "the token rides in the HTML"
    );
}

/// `UI-THREAD-057`: a copy that writes no HTML, as Toile's, still carries its
/// token in an HTML comment. The browser may take the `web ` types or not.
#[wasm_bindgen_test]
async fn a_copy_without_html_still_carries_its_token_in_the_html() {
    let blob = ambre_bus::ClipboardBlob::default();
    let token = ambre_bus::ClipToken::new("ambre-4".to_owned()).unwrap();
    for refused in [false, true] {
        let build = |entries: &[(ClipboardFormat, Option<&str>)]| {
            let web = entries
                .iter()
                .any(|(kind, _)| kind.mime().starts_with("web "));
            if web && refused {
                None
            } else {
                clipboard_item(entries)
            }
        };
        let Published { item, .. } = publish_item(&blob, &token, build).expect("an item");
        let (blob, _) = read_back(&item).await;
        let html = blob.html.expect("the marked HTML");
        assert_eq!(
            ambre_bus::ClipboardBlob::html_token(&html),
            Some(token.clone())
        );
    }
}

/// `UI-THREAD-055`: Firefox 153 ESR builds an item with the `web ` types and
/// refuses them at the write. The copy then writes the mirror and the HTML,
/// the token in the HTML.
#[wasm_bindgen_test]
async fn a_write_refusing_the_web_types_still_publishes_the_mirror_and_the_html() {
    let attempts = RefCell::new(Vec::new());
    let write = |item: web_sys::ClipboardItem| {
        let web = types(&item).iter().any(|kind| kind.starts_with("web "));
        attempts.borrow_mut().push(item);
        let answer = if web {
            js_sys::Promise::reject(&"NotAllowedError".into())
        } else {
            js_sys::Promise::resolve(&JsValue::UNDEFINED)
        };
        wasm_bindgen_futures::JsFuture::from(answer)
    };
    let blob = ambre_bus::ClipboardBlob {
        text: "a".to_owned(),
        html: Some("<p>a</p>".to_owned()),
        ambre: Some(ambre_core::Payload::<ambre_core::ClipboardBytes>::new(
            vec![1, 2, 3],
        )),
        ..ambre_bus::ClipboardBlob::default()
    };
    let token = ambre_bus::ClipToken::new("ambre-3".to_owned()).unwrap();
    let landed = publish(
        &blob,
        ambre_bus::CopyTurn::First,
        &token,
        clipboard_item,
        write,
    )
    .await;
    assert_eq!(landed, Some(WebTypes::Dropped));
    let attempts = attempts.into_inner();
    assert_eq!(attempts.len(), 2, "one refused write, then one more");
    assert_eq!(
        types(&attempts[1]),
        vec![
            ClipboardFormat::Html.mime(),
            ClipboardFormat::PlainText.mime()
        ]
    );
    let (blob, token) = read_back(&attempts[1]).await;
    assert_eq!(blob.text, "a");
    assert_eq!(
        token.as_ref().map(ambre_bus::ClipToken::as_str),
        Some("ambre-3"),
        "the token rides in the HTML"
    );
}

/// `UI-THREAD-089`: a refused write of an answer that completes a copy is not
/// tried again without the `web ` types. The clipboard would lose the private
/// bytes of the first answer. A browser with no such type gets no write.
#[wasm_bindgen_test]
async fn a_refused_completion_leaves_the_first_answer_whole() {
    for refuses_at_build in [false, true] {
        let attempts = std::cell::Cell::new(0);
        let write = |_: web_sys::ClipboardItem| {
            attempts.set(attempts.get() + 1);
            let answer = js_sys::Promise::reject(&"NotAllowedError".into());
            wasm_bindgen_futures::JsFuture::from(answer)
        };
        let build = |entries: &[(ClipboardFormat, Option<&str>)]| {
            let web = entries
                .iter()
                .any(|(kind, _)| kind.mime().starts_with("web "));
            if web && refuses_at_build {
                None
            } else {
                clipboard_item(entries)
            }
        };
        let landed = publish(
            &ambre_bus::ClipboardBlob::default(),
            ambre_bus::CopyTurn::Completed,
            &ambre_bus::ClipToken::new("ambre-5".to_owned()).unwrap(),
            build,
            write,
        )
        .await;
        assert_eq!(landed, None);
        assert_eq!(attempts.get(), i32::from(!refuses_at_build));
    }
}

#[wasm_bindgen_test]
fn tick_fps_evicts_samples_older_than_one_second() {
    let mut times = VecDeque::new();
    let mut fps = ambre_core::FrameRate::ZERO;
    FrameHost::tick_fps(&mut times, &mut fps, Instant::<PageLoad>::new(0.0));
    FrameHost::tick_fps(&mut times, &mut fps, Instant::<PageLoad>::new(5000.0)); // 5 s later
    // The 0.0 sample is > 1 s old and must be evicted, leaving one sample.
    assert_eq!(times.len(), 1);
    assert_eq!(fps, ambre_core::FrameRate::ZERO);
}
