//! Wasm tier: the face of an avatar follows the book of pictures of the page
//! (`ambre-spec-profile.md` section 3).
#![cfg(target_arch = "wasm32")]
#![expect(
    clippy::unwrap_used,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_chrome::{Avatar, AvatarBook, HeldPicture};
use ambre_core::id::{Id, User};
use ambre_core::{DisplayName, Rgb, Validated};
use leptos::mount::mount_to;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

/// An avatar of `user` under a page that provides `book`.
fn mount_avatar(book: AvatarBook, user: Id<User>) -> web_sys::Element {
    let document = web_sys::window().unwrap().document().unwrap();
    let container = document.create_element("div").unwrap();
    document.body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(target, move || {
        provide_context(book);
        let name = Validated::<DisplayName>::parse("Ada Lovelace").unwrap();
        view! { <Avatar name=name color=Rgb::from_channels(0xc9, 0xa2, 0x27) user=Some(user) /> }
    }));
    container
}

/// The source of the picture the face shows, if it shows one.
fn shown(root: &web_sys::Element) -> Option<String> {
    root.query_selector(".ambre-avatar img.ambre-avatar-picture")
        .unwrap()
        .and_then(|img| img.get_attribute("src"))
}

/// `PROFILE-006`: the face shows the picture the book holds for its user,
/// and the initials again once the book drops it. A picture held for another
/// user changes nothing.
#[wasm_bindgen_test]
async fn a_face_shows_the_held_picture_and_the_initials_once_dropped() {
    let (book, ada) = (AvatarBook::new(), Id::<User>::mint());
    let root = mount_avatar(book, ada);
    let face = root.query_selector(".ambre-avatar").unwrap().unwrap();
    assert_eq!(shown(&root), None);
    assert_eq!(face.text_content().unwrap().trim(), "AL");

    let picture = |source: &str| HeldPicture {
        avatar: Id::mint(),
        source: Validated::parse(source.to_owned()).unwrap(),
    };
    book.hold(Id::mint(), picture("blob:http://localhost/other"));
    leptos::task::tick().await;
    assert_eq!(shown(&root), None);

    book.hold(ada, picture("blob:http://localhost/ada"));
    leptos::task::tick().await;
    assert_eq!(shown(&root).as_deref(), Some("blob:http://localhost/ada"));

    book.drop_picture(ada);
    leptos::task::tick().await;
    assert_eq!(shown(&root), None);
    assert_eq!(face.text_content().unwrap().trim(), "AL");
}

/// A face rendered with no book on the page shows the initials.
#[wasm_bindgen_test]
fn a_face_with_no_book_shows_the_initials() {
    let document = web_sys::window().unwrap().document().unwrap();
    let container = document.create_element("div").unwrap();
    document.body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(target, move || {
        let name = Validated::<DisplayName>::parse("Grace").unwrap();
        view! { <Avatar name=name color=Rgb::from_channels(1, 2, 3) user=Some(Id::<User>::mint()) /> }
    }));
    assert_eq!(shown(&container), None);
    assert_eq!(container.text_content().unwrap().trim(), "GR");
}
