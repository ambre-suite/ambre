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

/// `CHROME-755`: on the page of a document this build does not read, a key
/// that writes changes nothing. One notice says the words of the card, and the
/// role that falls with the refusal says none.
#[wasm_bindgen_test]
async fn the_page_of_a_document_not_read_answers_a_key_with_its_card() {
    use ambre_chrome::commands::ModifierKeys;
    let mut page = crate::shell::trame_page::Page::open().await;
    page.sent.clear();
    page.refuse_document(ambre_core::SchemaRefusal::Newer).await;
    assert!(page.texts(".ambre-toast").is_empty(), "the card says it");
    for _ in 0..2 {
        page.press_key("b", ModifierKeys::PRIMARY).await;
    }
    let told = page.texts(".ambre-toast");
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("needs a newer Ambre"), "{told:?}");
    assert!(page.sent.is_empty(), "{:?}", page.sent);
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
