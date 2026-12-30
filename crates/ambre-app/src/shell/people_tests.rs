use super::*;
use ambre_bus::{Consent, RestEvent, Seq};
use ambre_core::RefusalCode;
use ambre_core::id::Document;
use ambre_logic::app::UiEvent;
use leptos::mount::mount_to;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

fn user(byte: u8) -> Id<User> {
    Id::from_bytes([byte; 16])
}

fn member(byte: u8, role: Role) -> MemberInfo {
    MemberInfo {
        user_id: user(byte),
        display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse(format!(
            "member {byte}"
        ))
        .unwrap(),
        email: ambre_bus::Email::new(format!("m{byte}@example.com")),
        role,
        standing: MemberStanding::Verified,
        consent: Consent::Accepted,
        avatar: None,
    }
}

/// The dialog open on one place, and what it sent.
struct Shown {
    root: web_sys::Element,
    people: RwSignal<State>,
    open: RwSignal<Openness>,
    sent: RwSignal<Vec<LogicCommand>>,
    /// How many times the row asked to leave.
    leaves: RwSignal<u32>,
}

impl Shown {
    /// The dialog open on `place` for the user `me`, over a queue that takes
    /// each command. No answer came yet.
    async fn waiting(place: Place, me: u8) -> Self {
        let root = document().create_element("div").unwrap();
        document().body().unwrap().append_child(&root).unwrap();
        let target: web_sys::HtmlElement = root.clone().dyn_into().unwrap();
        let (people, open, sent) = (
            RwSignal::new(State::default()),
            RwSignal::new(Openness::Closed),
            RwSignal::new(Vec::new()),
        );
        let leaves = RwSignal::new(0);
        StoredValue::new_local(mount_to(target, move || {
            view! {
                <PeopleDialog
                    open=open
                    people=people
                    place=Signal::stored(Some(place))
                    space_name=Callback::new(|_| "North Studio".to_owned())
                    me=Signal::stored(Some(user(me)))
                    bare=Signal::stored(BareName::Address)
                    link=RwSignal::new(None)
                    on_close=Callback::new(|()| {})
                    on_leave=Callback::new(move |()| leaves.update(|n| *n += 1))
                    on_copy=Callback::new(|()| {})
                    send=Callback::new(move |command| {
                        sent.update(|all| all.push(command));
                        SendOutcome::Sent
                    })
                />
            }
        }));
        open.set(Openness::Open);
        leptos::task::tick().await;
        Self {
            root,
            people,
            open,
            sent,
            leaves,
        }
    }

    /// The dialog open on `place` for `me`, once `members` came back.
    async fn with(place: Place, me: u8, members: Vec<MemberInfo>) -> Self {
        let shown = Self::waiting(place, me).await;
        let [
            LogicCommand::Rest {
                id,
                cmd: RestCommand::ListDocumentMembers { document_id },
            },
        ] = shown.take()[..]
        else {
            panic!("an open lists the members");
        };
        assert_eq!(document_id, place.document_id());
        shown
            .hear(UiEvent::Rest {
                id: Some(id),
                evt: RestEvent::DocumentMembers {
                    document_id,
                    members,
                },
            })
            .await;
        shown
    }

    /// Hands `event` to the dialog, as the launcher does.
    async fn hear(&self, event: UiEvent) {
        let msg = Msg::of(&event).expect("an event of the dialog");
        self.people.update(|s| {
            s.update(msg);
        });
        leptos::task::tick().await;
    }

    async fn refuse(&self, id: Seq<ambre_bus::Request>, code: RefusalCode) {
        self.hear(UiEvent::ApiError {
            id: Some(id),
            request: ambre_bus::ApiRequest::ListDocumentMembers,
            failure: ApiFailure::refused(code),
        })
        .await;
    }

    fn take(&self) -> Vec<LogicCommand> {
        std::mem::take(&mut *self.sent.write_untracked())
    }

    /// The one request sent since the last read.
    fn asked(&self) -> (Seq<ambre_bus::Request>, RestCommand) {
        let mut sent = self.take();
        assert_eq!(sent.len(), 1, "{sent:?}");
        match sent.pop() {
            Some(LogicCommand::Rest { id, cmd }) => (id, cmd),
            other => panic!("a request: {other:?}"),
        }
    }

    fn count(&self, selector: &str) -> u32 {
        self.root.query_selector_all(selector).unwrap().length()
    }

    fn el<T: JsCast>(&self, selector: &str) -> T {
        self.root
            .query_selector(selector)
            .unwrap()
            .unwrap_or_else(|| panic!("no `{selector}` on screen"))
            .dyn_into()
            .unwrap()
    }

    fn text(&self, selector: &str) -> String {
        self.el::<web_sys::Element>(selector)
            .text_content()
            .unwrap()
    }

    async fn click(&self, selector: &str) {
        self.el::<web_sys::HtmlElement>(selector).click();
        leptos::task::tick().await;
    }

    /// Picks `value` in the role list of the row `row`.
    async fn pick(&self, row: u32, value: &str) {
        self.click(&format!("li:nth-child({row}) .ambre-select-trigger"))
            .await;
        let rows = self
            .root
            .query_selector_all(&format!("li:nth-child({row}) [role=option]"))
            .unwrap();
        (0..rows.length())
            .filter_map(|at| rows.item(at)?.dyn_into::<web_sys::HtmlElement>().ok())
            .find(|choice| choice.text_content().as_deref() == Some(value))
            .expect("the role in the list")
            .click();
        leptos::task::tick().await;
    }

    async fn invite(&self, address: &str) {
        let field: web_sys::HtmlInputElement = self.el(".ambre-share-input");
        field.set_value(address);
        field
            .dispatch_event(&web_sys::Event::new("input").unwrap())
            .unwrap();
        leptos::task::tick().await;
        self.click(".ambre-share-invite > button").await;
    }

    async fn end(self) {
        self.open.set(Openness::Closed);
        leptos::task::tick().await;
        self.root.remove();
    }
}

fn space() -> Place {
    Place::Space(Id::from_bytes([9; 16]))
}

fn shared() -> Place {
    Place::Document(Id::<Document>::from_bytes([8; 16]))
}

/// `SYNC-141`: an editor and an owner leave a document from
/// their own row alone. The press sends nothing: the question of the
/// departure has its own dialog.
#[wasm_bindgen_test]
async fn a_member_leaves_the_document_from_their_own_row() {
    for me in [1, 2] {
        let members = vec![member(1, Role::Owner), member(2, Role::Editor)];
        let shown = Shown::with(shared(), me, members).await;
        assert_eq!(shown.count(".ambre-share-leave"), 1);
        shown
            .click(&format!("li:nth-child({me}) .ambre-share-leave"))
            .await;
        assert_eq!(shown.leaves.get_untracked(), 1);
        assert!(shown.take().is_empty());
        shown.end().await;
    }
}

/// `SYNC-392`, `SYNC-410`: a role picked on the row of a member asks for
/// that role there. A refusal gives the row its role back, and says so.
#[wasm_bindgen_test]
async fn a_refused_role_goes_back_and_the_dialog_says_so() {
    let shown = Shown::with(
        space(),
        1,
        vec![member(1, Role::Owner), member(2, Role::Editor)],
    )
    .await;
    shown.pick(2, "Viewer").await;
    let (id, asked) = shown.asked();
    assert!(
        matches!(
            asked,
            RestCommand::UpdateDocumentMemberRole { document_id, user_id, role: Role::Viewer }
                if document_id == space().document_id() && user_id == user(2)
        ),
        "{asked:?}"
    );
    let select = || shown.el::<web_sys::HtmlButtonElement>("li:nth-child(2) .ambre-select-trigger");
    assert!(
        select().matches(":disabled").unwrap(),
        "the answer is awaited"
    );
    assert_eq!(select().text_content().as_deref(), Some("Viewer"));
    shown.refuse(id, RefusalCode::Forbidden).await;
    assert_eq!(select().text_content().as_deref(), Some("Editor"));
    assert!(!select().matches(":disabled").unwrap());
    assert_eq!(
        shown.text(".ambre-share-trouble"),
        "The role of member 2 did not change: the server refused it. They are still an editor."
    );
    shown.end().await;
}

/// `SYNC-411`: a removal asks first, under words that name the space. The
/// cancel comes first and takes the focus, and sends nothing.
#[wasm_bindgen_test]
async fn a_removal_asks_before_it_leaves() {
    let shown = Shown::with(
        space(),
        1,
        vec![member(1, Role::Owner), member(2, Role::Editor)],
    )
    .await;
    let question = ".ambre-confirm-dialog[open]";
    shown.click(".ambre-share-revoke").await;
    leptos::task::tick().await;
    assert_eq!(
        shown.text(&format!("{question} h3")),
        "Remove member 2 from North Studio?"
    );
    assert_eq!(
        document().active_element().unwrap().class_name(),
        "ambre-btn-secondary",
        "Enter cancels"
    );
    shown
        .click(&format!("{question} .ambre-btn-secondary"))
        .await;
    leptos::task::tick().await;
    assert_eq!(shown.count(question), 0);
    assert!(shown.take().is_empty());

    shown.click(".ambre-share-revoke").await;
    leptos::task::tick().await;
    shown
        .click(&format!("{question} .ambre-share-confirm"))
        .await;
    let (_, asked) = shown.asked();
    assert!(
        matches!(
            asked,
            RestCommand::RevokeFromDocument { document_id, user_id }
                if document_id == space().document_id() && user_id == user(2)
        ),
        "{asked:?}"
    );
    shown.end().await;
}

/// `SYNC-415`: an owner invites with a role of the list, which offers no
/// owner. An address no account uses says so, and stays.
#[wasm_bindgen_test]
async fn an_invite_no_account_answers_keeps_the_address() {
    let shown = Shown::with(space(), 1, vec![member(1, Role::Owner)]).await;
    assert_eq!(shown.text(".ambre-share h2"), "People of North Studio");
    assert_eq!(
        shown.text(".ambre-share-invite .ambre-select-list"),
        "EditorViewer",
        "an owner is named from the list"
    );
    assert_eq!(
        shown.text(".ambre-share-note"),
        "Nobody else is in this space yet."
    );
    shown.invite(" marta@example.org ").await;
    let (id, asked) = shown.asked();
    assert!(
        matches!(
            &asked,
            RestCommand::FetchInviteeKey { document_id, invitee_email }
                if *document_id == space().document_id()
                    && *invitee_email == ambre_bus::Email::from("marta@example.org")
        ),
        "{asked:?}"
    );
    shown.refuse(id, RefusalCode::NotFound).await;
    assert_eq!(
        shown.text(".ambre-share-trouble"),
        "No Ambre account uses this address. Ask them to sign up first."
    );
    let field: web_sys::HtmlInputElement = shown.el(".ambre-share-input");
    assert_eq!(field.value(), " marta@example.org ");
    shown.end().await;
}

/// `SYNC-409`, `SYNC-412`: who does not own the space reads the list
/// alone, and the only owner has no control on their own row.
#[wasm_bindgen_test]
async fn a_row_offers_a_control_to_an_owner_alone() {
    let members = vec![member(1, Role::Owner), member(2, Role::Editor)];
    let shown = Shown::with(space(), 2, members.clone()).await;
    assert_eq!(shown.count(".ambre-select"), 0);
    assert_eq!(shown.count(".ambre-share-members button"), 0);
    assert_eq!(shown.count(".ambre-share-invite"), 0);
    assert_eq!(
        shown.text(".ambre-share-note"),
        "Only an owner of the space changes this list."
    );
    shown.end().await;

    let shown = Shown::with(space(), 1, members).await;
    assert_eq!(shown.count("li:nth-child(1) .ambre-select"), 0);
    assert_eq!(shown.count("li:nth-child(1) button"), 0);
    assert_eq!(
        shown.text("li:nth-child(1) .ambre-share-member-email"),
        "The only owner: name another before you change your role"
    );
    assert_eq!(shown.count("li:nth-child(2) .ambre-select"), 1);
    shown.end().await;
}

/// `SYNC-413`: a list that did not load names nobody and offers a retry.
#[wasm_bindgen_test]
async fn a_list_that_did_not_load_offers_a_retry() {
    let shown = Shown::waiting(space(), 1).await;
    let (id, _) = shown.asked();
    shown.refuse(id, RefusalCode::Forbidden).await;
    assert_eq!(shown.count("li"), 0);
    shown.click(".ambre-share-retry").await;
    let (_, asked) = shown.asked();
    assert!(matches!(asked, RestCommand::ListDocumentMembers { .. }));
    assert_eq!(shown.count(".ambre-share-failed"), 0);
    shown.end().await;
}

/// The row of a member follows a role that changed while the dialog stays
/// open, and its role list keeps the focus.
#[wasm_bindgen_test]
async fn a_row_follows_a_role_that_changed() {
    let shown = Shown::with(
        shared(),
        1,
        vec![member(1, Role::Owner), member(2, Role::Owner)],
    )
    .await;
    let select = || shown.el::<web_sys::HtmlButtonElement>("li:nth-child(2) .ambre-select-trigger");
    let before = select();
    before.focus().unwrap();
    shown
        .hear(UiEvent::Rest {
            id: None,
            evt: RestEvent::DocumentMembers {
                document_id: shared().document_id(),
                members: vec![member(1, Role::Owner), member(2, Role::Editor)],
            },
        })
        .await;
    assert_eq!(select().text_content().as_deref(), Some("Editor"));
    assert_eq!(
        document().active_element().as_ref(),
        Some(before.as_ref()),
        "the list of the member kept the focus"
    );
    shown.end().await;
}

/// Gives the dialog of `page` the list of a document whose owner is the user.
/// Nothing answers on this page, and it holds no session.
async fn list_the_owner(page: &crate::shell::trame_page::Page) {
    let document_id = page.document_id();
    page.people.update(|s| {
        s.update(Msg::Opened {
            place: Place::Document(document_id),
            me: Some(user(1)),
            request: ambre_bus::next_request(),
        });
        s.update(Msg::Listed {
            document_id,
            request: None,
            members: vec![member(1, Role::Owner)],
        });
    });
    leptos::task::tick().await;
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
    list_the_owner(&page).await;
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

/// `CHROME-747`: Close of the share dialog is plain beside Invite, which is
/// filled.
#[wasm_bindgen_test]
async fn close_is_plain_beside_the_action_of_a_dialog() {
    let _styled = crate::shell::walk::Styled::whole(crate::shell::walk::Width::Desktop).await;
    let mut page = crate::shell::trame_page::Page::open().await;
    page.press_on(".ambre-header-end .ambre-primary-button")
        .await;
    list_the_owner(&page).await;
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

/// `VERSION-023`: Share says that a new member reads the older versions, and
/// copies the document without them.
#[wasm_bindgen_test]
async fn share_offers_a_copy_without_the_history() {
    let mut page = crate::shell::trame_page::Page::open().await;
    page.press_on(".ambre-header-end .ambre-primary-button")
        .await;
    assert!(page.all(".ambre-share-versions").is_empty(), "no role yet");
    list_the_owner(&page).await;
    assert_eq!(
        page.texts(".ambre-share-versions span"),
        ["A new member can also read the older versions of this document."]
    );
    page.press_on(".ambre-share-copy").await;
    assert_eq!(page.copied, [page.document_id()]);
    assert!(page.all("dialog[open]").is_empty());
}
