use super::*;
use wasm_bindgen_test::wasm_bindgen_test;

/// A transfer of one file per name, as the browser hands a drop one.
pub(crate) fn dropped(names: &[&str]) -> web_sys::DataTransfer {
    let data = web_sys::DataTransfer::new().expect("a transfer");
    for name in names {
        let parts = js_sys::Array::of1(&"abc".into());
        let file = web_sys::File::new_with_str_sequence(&parts, name).expect("a file");
        data.items().add_with_file(&file).expect("added");
    }
    data
}

/// Raise the drag event `kind` with `data` on `target`. Answers whether its
/// default was prevented.
pub(crate) fn drag(target: &web_sys::Element, kind: &str, data: &web_sys::DataTransfer) -> bool {
    let init = web_sys::DragEventInit::new();
    init.set_data_transfer(Some(data));
    init.set_bubbles(true);
    init.set_cancelable(true);
    let ev = web_sys::DragEvent::new_with_event_init_dict(kind, &init).expect("a drag event");
    target.dispatch_event(&ev).expect("dispatched");
    ev.default_prevented()
}

/// Wait `ms` milliseconds.
async fn pause(ms: i32) {
    let wait = js_sys::Promise::new(&mut |resolve, _| {
        let _ = web_sys::window()
            .expect("a window")
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
    });
    let _ = wasm_bindgen_futures::JsFuture::from(wait).await;
}

/// The files the relay holds for `region`, once the page read `count`.
async fn read_files(
    relay: ambre_murmure::chrome::MurmureRelay,
    region: ambre_murmure::Region,
    count: usize,
) -> Vec<(
    ambre_murmure::ui::composer::DraftOf,
    ambre_murmure::ui::uploads::PickedFile,
)> {
    let mut taken = Vec::new();
    for _ in 0..100 {
        taken.extend(relay.take_files(region));
        if taken.len() >= count {
            break;
        }
        pause(10).await;
    }
    taken
}

/// A file dropped on the panel of a thread joins its draft. One
/// dropped on the content region joins that of the channel. The panel
/// mounts after the listeners. A drop beside both uploads nothing, and
/// never leaves the page. A text dragged keeps its default.
///
/// A file joins the draft shown at the drop, though the pane
/// changed while the page read it.
#[wasm_bindgen_test]
async fn a_dropped_file_joins_the_draft_of_the_region_under_it() {
    use ambre_murmure::ui::composer::DraftOf;
    use ambre_murmure::{MessageRef, MurmurePane, Region};
    let relay = ambre_murmure::chrome::MurmureRelay::new();
    let channel = Id::<ambre_core::id::Channel>::mint();
    let root = MessageRef {
        segment: Id::<ambre_core::id::Segment>::mint(),
        message: Id::<ambre_core::id::Message>::mint(),
    };
    relay.pane.set(MurmurePane::Thread { channel, root });
    install_murmure_file_drop(relay);
    let document = leptos::prelude::document();
    let region = |class: &str| {
        let cell = document.create_element("div").expect("a cell");
        cell.set_class_name(class);
        let canvas = document.create_element("canvas").expect("a canvas");
        cell.append_child(&canvas).expect("attached");
        document
            .body()
            .expect("a body")
            .append_child(&cell)
            .expect("attached");
        (cell, canvas)
    };
    let (panel, thread) = region("ambre-panel");
    let (content, talk) = region("ambre-content");
    let (aside, off) = region("aside");

    let data = dropped(&["a.png", "b.pdf"]);
    assert!(drag(&thread, "dragover", &data), "the drop is taken");
    assert!(drag(&thread, "drop", &data));
    relay.pane.set(MurmurePane::Channel { channel, at: None });
    let taken = read_files(relay, Region::Thread, 2).await;
    let names: Vec<_> = taken
        .iter()
        .map(|(of, file)| (*of, file.name.as_str()))
        .collect();
    let of = DraftOf::Thread(channel, root.message);
    assert_eq!(names, [(of, "a.png"), (of, "b.pdf")]);

    assert!(drag(&talk, "drop", &dropped(&["c.png"])));
    let next = Id::<ambre_core::id::Channel>::mint();
    relay.pane.set(MurmurePane::Channel {
        channel: next,
        at: None,
    });
    let taken = read_files(relay, Region::Channel, 1).await;
    assert_eq!(taken[0].0, DraftOf::Channel(channel));

    assert!(drag(&off, "drop", &dropped(&["d.png"])));
    let text = web_sys::DataTransfer::new().expect("a transfer");
    text.set_data("text/plain", "words").expect("set");
    assert!(!drag(&talk, "dragover", &text) && !drag(&talk, "drop", &text));
    pause(50).await;
    for region in [Region::Channel, Region::Thread] {
        assert!(relay.take_files(region).is_empty());
    }
    for cell in [panel, content, aside] {
        cell.remove();
    }
}

/// A file over the bound is refused before the page reads a
/// byte of it. The file here only claims its size, so a read would pass.
#[wasm_bindgen_test]
async fn a_file_over_the_bound_is_not_read() {
    use ambre_murmure::ui::uploads::{FILE_MAX, Unread};
    use ambre_murmure::{MurmurePane, Region};
    let relay = ambre_murmure::chrome::MurmureRelay::new();
    let channel = Id::<ambre_core::id::Channel>::mint();
    relay.pane.set(MurmurePane::Channel { channel, at: None });
    let sized = |name: &str, size: u64| {
        let parts = js_sys::Array::of1(&"abc".into());
        let file = web_sys::File::new_with_str_sequence(&parts, name).expect("a file");
        let own = js_sys::Object::new();
        js_sys::Reflect::set(&own, &"value".into(), &(size as f64).into()).expect("set");
        js_sys::Object::define_property(&file, &"size".into(), &own);
        file
    };
    let files = vec![
        sized("film.mov", FILE_MAX.get() + 1),
        sized("a.png", FILE_MAX.get()),
    ];
    hand_files(relay, Region::Channel, files);
    let taken = read_files(relay, Region::Channel, 2).await;
    assert_eq!(taken[0].1.data, Err(Unread::TooLarge));
    assert!(taken[1].1.data.is_ok(), "the bound itself passes");
}
