use super::*;
use ambre_bus::{Consent, MemberStanding, RestEvent, TrashAct};
use ambre_core::id::{Channel, Meta, Space};
use ambre_murmure::message::{SpaceCommand, SpaceEvent};
use leptos::mount::mount_to;
use leptos::wasm_bindgen::JsCast;
use wasm_bindgen_test::wasm_bindgen_test;

fn user(byte: u8) -> Id<User> {
    Id::from_bytes([byte; 16])
}

fn member(byte: u8, role: Role) -> MemberInfo {
    MemberInfo {
        user_id: user(byte),
        display_name: Validated::<ambre_core::DisplayName>::parse(format!("member {byte}"))
            .unwrap(),
        email: ambre_bus::Email::new(format!("m{byte}@example.com")),
        role,
        standing: MemberStanding::Verified,
        consent: Consent::Accepted,
        avatar: None,
    }
}

fn space() -> Id<Space> {
    Id::from_bytes([9; 16])
}

/// The dialog and the toasts of a page, and what they sent.
struct Page {
    root: web_sys::Element,
    departures: Departures,
    sent: ambre_bus::conduit::Receiver<LogicCommand>,
}

impl Page {
    fn new() -> Self {
        let root = document().create_element("div").unwrap();
        document().body().unwrap().append_child(&root).unwrap();
        let target: web_sys::HtmlElement = root.clone().dyn_into().unwrap();
        let (to_logic, sent) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
            ambre_bus::conduit::ChannelSlots,
        >::of::<8>());
        let (home, toasts) = (HomeState::new(), Toasts::new());
        let departures = Departures::new(home, toasts, ShellOutbox::new(to_logic));
        StoredValue::new_local(mount_to(target, move || {
            view! {
                <DepartureDialog
                    state=home.departure
                    tell=Callback::new(move |msg| departures.tell(msg))
                />
                <ambre_chrome::ToastHost toasts=toasts />
            }
        }));
        Self {
            root,
            departures,
            sent,
        }
    }

    /// The space `space()` left by member 1, once `members` came back.
    async fn leaving(members: Vec<MemberInfo>) -> Self {
        let page = Self::new();
        page.departures.part(
            Parting::LeaveSpace {
                space: space(),
                name: "North Studio".to_owned(),
            },
            Some(user(1)),
        );
        settle().await;
        let (id, asked) = page.asked();
        let document_id = space().document_id();
        assert!(
            matches!(asked, RestCommand::ListDocumentMembers { document_id: of } if of == document_id),
            "{asked:?}"
        );
        page.answer(
            id,
            RestEvent::DocumentMembers {
                document_id,
                members,
            },
        )
        .await;
        page
    }

    async fn hear(&self, event: UiEvent) -> bool {
        let told = self.departures.hear(&event);
        settle().await;
        told
    }

    async fn answer(&self, id: ambre_bus::Seq<ambre_bus::Request>, evt: RestEvent) {
        self.hear(UiEvent::Rest { id: Some(id), evt }).await;
    }

    async fn refuse(&self, id: ambre_bus::Seq<ambre_bus::Request>) {
        let told = self
            .hear(UiEvent::ApiError {
                id: Some(id),
                request: ambre_bus::ApiRequest::Rest,
                failure: ambre_core::ApiFailure::NoAnswer,
            })
            .await;
        assert!(told, "the dialog tells it, so no notice does");
    }

    /// The one request sent since the last read.
    fn asked(&self) -> (ambre_bus::Seq<ambre_bus::Request>, RestCommand) {
        match self.sent.try_recv() {
            Ok(LogicCommand::Rest { id, cmd }) => (id, cmd),
            other => panic!("a request: {other:?}"),
        }
    }

    fn find(&self, selector: &str) -> Option<web_sys::HtmlElement> {
        let found = self.root.query_selector(selector).unwrap()?;
        Some(found.dyn_into().unwrap())
    }

    fn text(&self, selector: &str) -> String {
        self.find(selector)
            .unwrap_or_else(|| panic!("no `{selector}` on screen"))
            .text_content()
            .unwrap()
    }

    async fn click(&self, selector: &str) {
        self.find(selector)
            .unwrap_or_else(|| panic!("no `{selector}` on screen"))
            .click();
        settle().await;
    }
}

/// The dialog opens one tick after its question.
async fn settle() {
    leptos::task::tick().await;
    leptos::task::tick().await;
}

const OPEN: &str = ".ambre-confirm-dialog[open]";
const CONFIRM: &str = ".ambre-confirm-dialog[open] .ambre-departure-confirm";

/// `SYNC-418`: the only owner picks who comes next. The place changes hands,
/// then the user leaves. A refusal of the first step sends no second one.
#[wasm_bindgen_test]
async fn the_only_owner_picks_the_next_one_and_leaves() {
    let page = Page::leaving(vec![
        member(1, Role::Owner),
        member(2, Role::Viewer),
        member(3, Role::Editor),
    ])
    .await;
    assert_eq!(
        page.text(&format!("{OPEN} h3")),
        "Who owns North Studio after you?"
    );
    assert_eq!(
        document().active_element().unwrap().class_name(),
        "ambre-btn-secondary",
        "Enter cancels"
    );
    assert_eq!(page.text(CONFIRM), "Make member 3 owner and leave");
    page.click(".ambre-heir:last-child input").await;
    assert_eq!(page.text(CONFIRM), "Make member 2 owner and leave");

    page.click(CONFIRM).await;
    let (id, asked) = page.asked();
    let handed = |asked: &RestCommand| {
        matches!(
            asked,
            RestCommand::UpdateDocumentMemberRole { document_id, user_id, role: Role::Owner }
                if *document_id == space().document_id() && *user_id == user(2)
        )
    };
    assert!(handed(&asked), "{asked:?}");
    page.refuse(id).await;
    assert_eq!(
        page.text(".ambre-share-trouble"),
        "member 2 is not an owner: the server refused it. You are still here."
    );
    assert!(page.sent.try_recv().is_err(), "nothing left");

    page.click(CONFIRM).await;
    let (id, asked) = page.asked();
    assert!(handed(&asked), "{asked:?}");
    page.answer(
        id,
        RestEvent::MemberRoleUpdated {
            document_id: space().document_id(),
            user_id: user(2),
            role: Role::Owner,
        },
    )
    .await;
    let (id, asked) = page.asked();
    assert!(
        matches!(asked, RestCommand::LeaveDocument { document_id } if document_id == space().document_id()),
        "{asked:?}"
    );
    page.answer(
        id,
        RestEvent::DocumentLeft {
            document_id: space().document_id(),
        },
    )
    .await;
    assert!(page.find(OPEN).is_none());
    page.root.remove();
}

/// `SYNC-141`: members that did not load offer a retry and no departure, and a
/// cancel leaves nothing behind.
#[wasm_bindgen_test]
async fn members_that_did_not_load_offer_a_retry() {
    let page = Page::new();
    let name = ambre_core::Validated::<ambre_core::Name>::parse("Plan".to_owned()).unwrap();
    page.departures
        .leave_document(space().document_id(), Some(&name), Some(user(1)));
    settle().await;
    let (id, _) = page.asked();
    page.refuse(id).await;
    assert!(page.find(CONFIRM).is_none());
    page.click(".ambre-departure-retry").await;
    let (id, asked) = page.asked();
    assert!(
        matches!(asked, RestCommand::ListDocumentMembers { .. }),
        "{asked:?}"
    );
    page.answer(
        id,
        RestEvent::DocumentMembers {
            document_id: space().document_id(),
            members: vec![member(1, Role::Editor), member(2, Role::Owner)],
        },
    )
    .await;
    assert_eq!(page.text(&format!("{OPEN} h3")), "Leave Plan?");
    page.click(&format!("{OPEN} .ambre-btn-secondary")).await;
    assert!(page.find(OPEN).is_none());
    assert!(page.sent.try_recv().is_err());
    page.root.remove();
}

/// `SYNC-421`: a channel deleted asks nothing, and its toast takes it back.
#[wasm_bindgen_test]
async fn the_toast_of_a_deleted_channel_restores_it() {
    let page = Page::new();
    let (channel, meta) = (Id::<Channel>::mint(), Id::<Meta>::mint());
    page.departures.part(
        Parting::DeleteChannel {
            channel,
            space: space(),
            name: "#design".to_owned(),
        },
        Some(user(1)),
    );
    settle().await;
    assert!(page.find(OPEN).is_none());
    let sent = page.sent.try_recv();
    assert!(
        matches!(
            sent,
            Ok(LogicCommand::Space { command: SpaceCommand::DeleteChannel { channel_id, .. }, .. })
                if channel_id == channel
        ),
        "{sent:?}"
    );
    page.hear(UiEvent::Space {
        space_id: space(),
        event: SpaceEvent::ChannelDeleted {
            channel_id: channel,
            meta: Some(meta),
        },
    })
    .await;
    assert!(
        page.text(".ambre-toast-message")
            .contains("#design is in the trash.")
    );
    page.click(".ambre-toast-action").await;
    let (_, asked) = page.asked();
    assert!(
        matches!(asked, RestCommand::Trash(TrashAct::Restore(id)) if id == meta.document_id()),
        "{asked:?}"
    );
    page.root.remove();
}

/// Leaving a direct message says what goes and who keeps it, and
/// offers to hide it. A departure that fails says so in the dialog.
#[wasm_bindgen_test]
async fn a_direct_message_is_left_or_hidden() {
    use ambre_murmure::message::{MurmureCommand, MurmureEvent};
    let page = Page::new();
    let channel = Id::<Channel>::mint();
    let ask = async || {
        let name = "member 2".to_owned();
        page.departures
            .part(Parting::LeaveDirect { channel, name }, Some(user(1)));
        settle().await;
        let id = match page.sent.try_recv() {
            Ok(LogicCommand::Channel {
                channel_id,
                command: MurmureCommand::ListMembers { id },
            }) if channel_id == channel => id,
            other => panic!("the members first: {other:?}"),
        };
        page.answer(
            id,
            RestEvent::DocumentMembers {
                document_id: Id::mint(),
                members: vec![member(1, Role::Editor), member(2, Role::Editor)],
            },
        )
        .await;
    };
    ask().await;
    assert_eq!(
        page.text(&format!("{OPEN} h3")),
        "Leave the conversation with member 2?"
    );
    let words = page.text(&format!("{OPEN} p"));
    for part in ["You cannot get it back", "member 2 keeps it.", "hide it."] {
        assert!(words.contains(part), "{words}");
    }
    page.click(CONFIRM).await;
    let sent = page.sent.try_recv();
    assert!(
        matches!(
            sent,
            Ok(LogicCommand::Channel { channel_id, command: MurmureCommand::Leave { .. } })
                if channel_id == channel
        ),
        "{sent:?}"
    );
    page.hear(UiEvent::Channel {
        channel_id: channel,
        event: MurmureEvent::LeaveFailed,
    })
    .await;
    let trouble = page.text(".ambre-share-trouble");
    assert!(
        trouble.contains("You did not leave the conversation"),
        "{trouble}"
    );
    page.click(".ambre-departure-hide").await;
    let sent = page.sent.try_recv();
    assert!(
        matches!(
            sent,
            Ok(LogicCommand::ChangeSetting {
                change: SettingChange::ChannelVisibility(hidden, ChannelVisibility::Hidden)
            }) if hidden == channel
        ),
        "{sent:?}"
    );
    assert!(page.find(OPEN).is_none());

    ask().await;
    page.click(CONFIRM).await;
    page.hear(UiEvent::Channel {
        channel_id: channel,
        event: MurmureEvent::Left,
    })
    .await;
    assert!(page.find(OPEN).is_none());
    page.root.remove();
}
