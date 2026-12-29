use super::*;
use ambre_canvas::NoticePublisher;
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_test::*;

/// The clipboard of the page, whose writes a test holds and answers.
struct HeldClipboard {
    clipboard: web_sys::Clipboard,
    /// `held.items` lists the items written, and `held.refuses` refuses them.
    held: js_sys::Object,
}

impl HeldClipboard {
    fn new() -> Self {
        let window = web_sys::window().expect("a window");
        let clipboard = window.navigator().clipboard();
        let held = js_sys::Object::new();
        // As a browser does: the write ends once the bytes are in.
        let write = js_sys::Function::new_with_args(
            "items",
            "this.held.items = (this.held.items || []).concat(items); \
             if (this.held.refuses) return Promise.reject(new Error('refused')); \
             return items[0].getType('image/png').then(() => {});",
        );
        js_sys::Reflect::set(&clipboard, &"held".into(), &held).expect("set");
        js_sys::Reflect::set(&clipboard, &"write".into(), &write).expect("set");
        Self { clipboard, held }
    }

    fn refuse(&self) {
        js_sys::Reflect::set(&self.held, &"refuses".into(), &JsValue::TRUE).expect("set");
    }

    fn items(&self) -> Vec<web_sys::ClipboardItem> {
        let items = js_sys::Reflect::get(&self.held, &"items".into()).expect("read");
        if items.is_undefined() {
            return Vec::new();
        }
        let items: js_sys::Array = items.unchecked_into();
        items.iter().map(JsCast::unchecked_into).collect()
    }
}

impl Drop for HeldClipboard {
    fn drop(&mut self) {
        for name in ["held", "write"] {
            let _ = js_sys::Reflect::delete_property(&self.clipboard, &name.into());
        }
    }
}

/// Let every promise that is settled run its answers.
async fn settled() {
    let wait = js_sys::Promise::new(&mut |resolve, _| {
        let window = web_sys::window().expect("a window");
        let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 20);
    });
    JsFuture::from(wait).await.expect("the timer");
}

async fn bytes_of(item: &web_sys::ClipboardItem) -> Vec<u8> {
    let blob = JsFuture::from(item.get_type("image/png")).await;
    let blob: web_sys::Blob = blob.expect("the PNG").unchecked_into();
    let buffer = JsFuture::from(blob.array_buffer()).await.expect("read");
    js_sys::Uint8Array::new(&buffer).to_vec()
}

fn png() -> Option<Payload<FileBytes>> {
    Some(Payload::new(vec![4, 5, 6]))
}

/// `UI-THREAD-095`: the write starts at the gesture, before a byte exists, and
/// takes the bytes of its own copy alone.
#[wasm_bindgen_test]
async fn the_write_starts_before_the_picture_exists() {
    let held = HeldClipboard::new();
    let notices = NoticePublisher::new();
    let mut awaited = AwaitedPicture::default();
    let (first, second) = (CopyTicket::FIRST, CopyTicket::FIRST.next());
    awaited.take(PictureStep::Asked(first), &notices);
    assert_eq!(held.items().len(), 1, "the clipboard opened at once");
    awaited.take(PictureStep::Asked(second), &notices);
    // The answer to the first copy is not the picture of the second.
    let stale = Some(Payload::new(vec![9]));
    awaited.take(PictureStep::Answered(first, stale), &notices);
    settled().await;
    assert!(notices.take().is_empty(), "nothing is copied yet");
    awaited.take(PictureStep::Answered(second, png()), &notices);
    settled().await;
    let items = held.items();
    assert_eq!(items.len(), 2);
    assert_eq!(bytes_of(&items[1]).await, [4, 5, 6]);
    assert_eq!(notices.take(), ["Picture copied"]);
}

/// `UI-THREAD-095`: a write the browser refuses is said, and a picture nobody
/// drew leaves its own message to the view.
#[wasm_bindgen_test]
async fn a_copy_that_fails_says_why_once() {
    let held = HeldClipboard::new();
    let notices = NoticePublisher::new();
    let mut awaited = AwaitedPicture::default();
    awaited.take(PictureStep::Asked(CopyTicket::FIRST), &notices);
    awaited.take(PictureStep::Answered(CopyTicket::FIRST, None), &notices);
    settled().await;
    assert!(notices.take().is_empty());
    held.refuse();
    awaited.take(PictureStep::Asked(CopyTicket::FIRST), &notices);
    awaited.take(PictureStep::Answered(CopyTicket::FIRST, png()), &notices);
    settled().await;
    let said = notices.take();
    assert!(
        said.len() == 1 && said[0].contains("no access to the clipboard"),
        "{said:?}"
    );
}
