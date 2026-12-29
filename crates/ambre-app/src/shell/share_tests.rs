use super::*;
use leptos::mount::mount_to;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

/// `CHROME-749`: the dialog a press on Share opened closes once another device
/// moves the document to the trash.
#[wasm_bindgen_test]
async fn the_share_dialog_closes_when_its_document_goes_to_the_trash() {
    let mut page = crate::shell::trame_page::Page::open().await;
    page.press_on(".ambre-header-end .ambre-primary-button")
        .await;
    assert_eq!(page.all("dialog.ambre-share[open]").len(), 1);
    page.move_to_trash().await;
    let open = page.all("dialog.ambre-share[open]").len();
    if open > 0 {
        // The hold of an open modal outlives the page.
        page.close_dialog().await;
    }
    assert_eq!(open, 0, "the dialog covers the card of the trash");
}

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

/// `CHROME-747`: Close of the share dialog is plain beside Invite, which is
/// filled.
#[wasm_bindgen_test]
async fn close_is_plain_beside_the_action_of_a_dialog() {
    let _styled = crate::shell::walk::Styled::of(crate::shell::walk::Width::Desktop);
    let mut page = crate::shell::trame_page::Page::open().await;
    page.press_on(".ambre-header-end .ambre-primary-button")
        .await;
    let ground = |selector: &str| {
        let button = page.el(selector);
        let style = web_sys::window().unwrap().get_computed_style(&button);
        let style = style.unwrap().unwrap();
        style.get_property_value("background-color").unwrap()
    };
    let close = ground(".ambre-share-panel .ambre-dialog-actions button");
    assert_eq!(close, "rgba(0, 0, 0, 0)");
    assert_ne!(ground(".ambre-share-invite > button"), close);
    page.close_dialog().await;
}
