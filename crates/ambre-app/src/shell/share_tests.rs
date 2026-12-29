use super::*;
use leptos::mount::mount_to;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

fn member(byte: u8, role: Role) -> MemberInfo {
    MemberInfo {
        user_id: Id::from_bytes([byte; 16]),
        display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse(format!(
            "member {byte}"
        ))
        .unwrap(),
        email: ambre_bus::Email::new(format!("m{byte}@example.com")),
        role,
        standing: MemberStanding::Verified,
        consent: ambre_bus::Consent::Accepted,
        avatar: None,
    }
}

/// Mount the list for a document owned by member 1, with `me` signed in,
/// and hand back the root and every command a row sent.
fn mount(me: u8) -> (web_sys::Element, RwSignal<Vec<RestCommand>>, Id<Document>) {
    mount_members(
        me,
        RwSignal::new(vec![member(1, Role::Owner), member(2, Role::Editor)]),
    )
}

/// [`mount`], over the list `members`.
fn mount_members(
    me: u8,
    members: RwSignal<Vec<MemberInfo>>,
) -> (web_sys::Element, RwSignal<Vec<RestCommand>>, Id<Document>) {
    let document_id = Id::<Document>::mint();
    let sent = RwSignal::new(Vec::<RestCommand>::new());
    let me = RwSignal::new(Some(Id::from_bytes([me; 16])));
    let current_doc = RwSignal::new(Some(document_id));
    let send = Callback::new(move |cmd| sent.update(|v| v.push(cmd)));
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    StoredValue::new_local(mount_to(target, move || {
        view! { <ShareMembers members=members me=me current_doc=current_doc send=send /> }
    }));
    (container, sent, document_id)
}

fn click(root: &web_sys::Element, selector: &str) {
    let el: web_sys::HtmlElement = root
        .query_selector(selector)
        .unwrap()
        .unwrap_or_else(|| panic!("no `{selector}` on screen"))
        .dyn_into()
        .unwrap();
    el.click();
}

/// `SYNC-141`: an editor leaves from their own row, after a confirmation,
/// and the one command sent is the departure from this document.
#[wasm_bindgen_test]
async fn a_member_who_does_not_own_the_document_leaves_it_from_their_row() {
    let (root, sent, document_id) = mount(2);
    // The owner's row offers a revoke; the user's own row does not.
    assert_eq!(
        root.query_selector_all(".ambre-share-revoke")
            .unwrap()
            .length(),
        1
    );
    click(&root, ".ambre-share-leave");
    assert!(sent.get_untracked().is_empty(), "one click sends nothing");
    // The confirmation is drawn by an effect, which runs on the next tick.
    leptos::task::tick().await;
    click(&root, ".ambre-share-leave-confirm");
    let sent = sent.get_untracked();
    assert_eq!(sent.len(), 1, "one command: {sent:?}");
    assert!(
        matches!(sent[0], RestCommand::LeaveDocument { document_id: d } if d == document_id),
        "{sent:?}"
    );
    root.remove();
}

/// `SYNC-392`: a role picked on the row of a member asks the relay for that
/// role, for that member, on this document.
#[wasm_bindgen_test]
fn a_role_picked_on_a_row_asks_for_that_role() {
    let (root, sent, document_id) = mount(1);
    let roles = root
        .query_selector_all("li:nth-child(2) [role=option]")
        .unwrap();
    let viewer = (0..roles.length())
        .filter_map(|at| roles.item(at)?.dyn_into::<web_sys::HtmlElement>().ok())
        .find(|row| row.text_content().as_deref() == Some("Viewer"))
        .expect("the role of a viewer");
    viewer.click();
    let sent = sent.get_untracked();
    assert!(
        matches!(
            sent[..],
            [RestCommand::UpdateDocumentMemberRole {
                document_id: d,
                user_id,
                role: Role::Viewer,
            }] if d == document_id && user_id == Id::from_bytes([2; 16])
        ),
        "{sent:?}"
    );
    root.remove();
}

/// The row of a member follows a role that changed while the dialog stays
/// open, and its role list keeps the focus. A user who is no owner any more is
/// then offered the departure.
#[wasm_bindgen_test]
async fn a_row_follows_a_role_that_changed() {
    let members = RwSignal::new(vec![member(1, Role::Owner), member(2, Role::Owner)]);
    let (root, _sent, _) = mount_members(1, members);
    let select = || -> web_sys::HtmlElement {
        root.query_selector(".ambre-select-trigger")
            .unwrap()
            .unwrap()
            .dyn_into()
            .unwrap()
    };
    let before = select();
    before.focus().unwrap();
    members.set(vec![member(1, Role::Editor), member(2, Role::Owner)]);
    leptos::task::tick().await;
    assert_eq!(select().text_content().as_deref(), Some("Editor"));
    assert!(root.query_selector(".ambre-share-leave").unwrap().is_some());
    assert_eq!(
        document().active_element().as_ref(),
        Some(before.as_ref()),
        "the list of the member kept the focus"
    );
    root.remove();
}

/// `SYNC-142`: an owner's own row offers no departure and no revoke.
#[wasm_bindgen_test]
fn an_owner_is_offered_no_departure() {
    let (root, _sent, _) = mount(1);
    assert!(root.query_selector(".ambre-share-leave").unwrap().is_none());
    assert_eq!(
        root.query_selector_all(".ambre-share-revoke")
            .unwrap()
            .length(),
        1
    );
    root.remove();
}

/// The row decision, without a browser: whose row, and which role.
#[wasm_bindgen_test]
fn each_row_offers_the_action_its_owner_may_take() {
    let (me, other) = (Id::from_bytes([1; 16]), Id::from_bytes([2; 16]));
    assert_eq!(row_action(other, Role::Owner, Some(me)), RowAction::Revoke);
    assert_eq!(row_action(me, Role::Editor, Some(me)), RowAction::Leave);
    assert_eq!(row_action(me, Role::Viewer, Some(me)), RowAction::Leave);
    assert_eq!(row_action(me, Role::Owner, Some(me)), RowAction::None);
    assert_eq!(row_action(me, Role::Editor, None), RowAction::Revoke);
}

/// `SYNC-393`, `CHROME-073`: a press on Share asks the relay for the members.
/// An address typed there and submitted asks for the key of that invitee
/// alone: nothing is shared yet.
#[wasm_bindgen_test]
async fn the_share_dialog_asks_for_the_members_then_for_the_key_of_an_invitee() {
    let mut page = crate::shell::trame_page::Page::open().await;
    let id = page.document_id();
    page.asked.clear();
    page.press_on(".ambre-header-end .ambre-primary-button")
        .await;
    assert!(
        matches!(page.asked[..], [RestCommand::ListDocumentMembers { document_id }] if document_id == id),
        "{:?}",
        page.asked
    );
    page.asked.clear();
    page.type_in(".ambre-share-input", " bob@example.org ")
        .await;
    page.press_on(".ambre-share-invite > button").await;
    let [
        RestCommand::FetchInviteeKey {
            document_id,
            invitee_email,
        },
    ] = &page.asked[..]
    else {
        panic!("the key of the invitee alone: {:?}", page.asked);
    };
    assert_eq!(*document_id, id);
    assert_eq!(*invitee_email, ambre_bus::Email::from("bob@example.org"));
    // The hold of an open modal outlives the page, and the tests that follow
    // would run under it.
    page.close_dialog().await;
}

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

/// `CHROME-747`: Close of the share dialog is plain beside Invite, which is
/// filled.
#[wasm_bindgen_test]
async fn close_is_plain_beside_the_action_of_a_dialog() {
    let _styled = crate::shell::walk::Styled::whole(crate::shell::walk::Width::Desktop).await;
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
