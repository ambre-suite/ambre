use super::*;
use leptos::mount::mount_to;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

/// `SYNC-245`: the dialog shows the link of the last invite of the
/// document it is on, with a copy button, and none for another document.
#[wasm_bindgen_test]
async fn the_dialog_shows_the_last_invite_link_of_its_document() {
    let document_id = Id::<Document>::mint();
    let link = RwSignal::new(None::<InviteLink>);
    let current_doc = RwSignal::new(Some(document_id));
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(target, move || {
        view! { <ShareInviteLink link=link current_doc=current_doc /> }
    }));
    let shown = |root: &web_sys::Element| {
        root.query_selector(".ambre-share-link-input")
            .unwrap()
            .map(|e| e.dyn_into::<web_sys::HtmlInputElement>().unwrap().value())
    };
    assert_eq!(shown(&container), None, "no invite, no link");

    let pin = |byte| FixedBytes::<InviterPin>::from_array([byte; 32]);
    link.set(Some(InviteLink {
        document_id: Id::<Document>::mint(),
        inviter: pin(1),
    }));
    leptos::task::tick().await;
    assert_eq!(shown(&container), None, "the link of another document");

    for byte in [2, 3] {
        link.set(Some(InviteLink {
            document_id,
            inviter: pin(byte),
        }));
        leptos::task::tick().await;
        let address = shown(&container).expect("the link of this document");
        assert!(
            address.ends_with(&crate::route::invite_fragment(&pin(byte))),
            "{address}"
        );
        assert!(
            container
                .query_selector(".ambre-share-link-copy")
                .unwrap()
                .is_some()
        );
    }
    container.remove();
}
