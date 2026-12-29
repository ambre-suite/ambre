use super::*;
use ambre_bus::{
    AuthFailure, Consent, DeletionAsk, DeletionPlan, DeletionStep, Request, RestCommand, RestEvent,
    Role,
};
use ambre_bus::{MemberInfo, MemberStanding};
use ambre_client_core::{AccountEnd, SettingChange};
use ambre_core::{Count, Seq};
use ambre_logic::app::{LogicCommand, UiEvent};
use wasm_bindgen::JsCast as _;
use wasm_bindgen_test::wasm_bindgen_test;

/// The dialog on a page, over a queue the test reads.
struct Bench {
    page: web_sys::Element,
    deletion: Deletion,
    outbox: ShellOutbox,
    sent: ambre_bus::conduit::Receiver<LogicCommand>,
    _mounted: super::super::test_mount::Mounted,
}

impl Bench {
    async fn open(me: Id<User>) -> Self {
        let document = web_sys::window().unwrap().document().unwrap();
        let page = document.create_element("div").unwrap();
        document.body().unwrap().append_child(&page).unwrap();
        let (to_logic, sent) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
            ambre_bus::conduit::ChannelSlots,
        >::of::<8>());
        let outbox = ShellOutbox::new(to_logic);
        let deletion = Deletion::new();
        let mounted = super::super::test_mount::mount_owned(page.clone().unchecked_into(), {
            let outbox = outbox.clone();
            move || {
                provide_context(deletion);
                view! {
                    <DeletionDialog
                        to_logic=outbox
                        me=RwSignal::new(Some(me))
                        docs=RwSignal::new(Vec::new())
                        murmure=MurmureRelay::new()
                    />
                }
            }
        });
        leptos::task::tick().await;
        Self {
            page,
            deletion,
            outbox,
            sent,
            _mounted: mounted,
        }
    }

    /// Opens the dialog on `plan`.
    async fn planned(&self, plan: DeletionPlan) {
        self.deletion.act(|flow| flow.begin(&self.outbox));
        let (id, cmd) = self.request();
        assert!(matches!(
            cmd,
            RestCommand::Deletion {
                ask: DeletionAsk::Plan
            }
        ));
        self.step(id, DeletionStep::Plan(plan)).await;
    }

    /// The next command the page sent.
    fn next(&self) -> LogicCommand {
        self.sent.try_recv().expect("the page sent a command")
    }

    fn request(&self) -> (Seq<Request>, RestCommand) {
        match self.next() {
            LogicCommand::Rest { id, cmd } => (id, cmd),
            other => panic!("not a request: {other:?}"),
        }
    }

    async fn hear(&self, id: Seq<Request>, evt: RestEvent) -> bool {
        let ev = UiEvent::Rest { id: Some(id), evt };
        let heard = self.deletion.hear(&ev, &self.outbox);
        leptos::task::tick().await;
        heard
    }

    async fn step(&self, id: Seq<Request>, step: DeletionStep) {
        assert!(self.hear(id, RestEvent::Deletion(step)).await);
    }

    async fn press(&self, selector: &str) {
        self.element(selector).click();
        leptos::task::tick().await;
    }

    fn element(&self, selector: &str) -> web_sys::HtmlElement {
        self.page
            .query_selector(selector)
            .unwrap()
            .unwrap_or_else(|| panic!("no {selector}"))
            .unchecked_into()
    }

    /// Types `passphrase` and sends the form.
    async fn submit(&self, passphrase: &str) -> Seq<Request> {
        let field: web_sys::HtmlInputElement =
            self.element("input[type=password]").unchecked_into();
        field.set_value(passphrase);
        self.press("button[type=submit]").await;
        assert_eq!(field.value(), "", "the field empties at each try");
        let (id, cmd) = self.request();
        assert!(matches!(
            cmd,
            RestCommand::Deletion {
                ask: DeletionAsk::Run(_)
            }
        ));
        id
    }

    fn text(&self) -> String {
        self.page.text_content().unwrap_or_default()
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.page.remove();
    }
}

fn holding(standing: DeletionStanding) -> Holding {
    Holding {
        id: Id::mint(),
        doc_type: DocType::Prose,
        standing,
        channel: None,
    }
}

fn plan(documents: Vec<Holding>) -> DeletionPlan {
    DeletionPlan {
        documents,
        organizations: Vec::new(),
    }
}

fn member(user_id: Id<User>, name: &str, consent: Consent) -> MemberInfo {
    MemberInfo {
        user_id,
        display_name: serde_json::from_value(serde_json::json!(name)).unwrap(),
        email: serde_json::from_value(serde_json::json!("someone@example.org")).unwrap(),
        role: Role::Editor,
        standing: MemberStanding::Verified,
        consent,
        avatar: None,
    }
}

fn at(left: usize, total: usize) -> DeletionStep {
    DeletionStep::Leaving {
        left: Count::of(left),
        total: Count::of(total),
    }
}

/// `CHROME-681`: a document the user owns and shares holds the deletion
/// until it has another owner. The members offered leave out the user and
/// whoever never answered.
#[wasm_bindgen_test]
async fn a_shared_document_goes_to_another_owner_first() {
    let (me, bob) = (Id::mint(), Id::mint());
    let bench = Bench::open(me).await;
    let shared = holding(DeletionStanding::Settle);
    bench.planned(plan(vec![shared.clone()])).await;
    let go_on: web_sys::HtmlButtonElement =
        bench.element(".ambre-delete-continue").unchecked_into();
    assert!(go_on.disabled(), "nothing goes before it is settled");

    bench.press(".ambre-delete-transfer").await;
    let (id, cmd) = bench.request();
    assert!(
        matches!(cmd, RestCommand::ListDocumentMembers { document_id } if document_id == shared.id)
    );
    let members = vec![
        member(me, "Alice", Consent::Accepted),
        member(bob, "Bob", Consent::Accepted),
        member(Id::mint(), "Carol", Consent::Pending),
    ];
    let listed = RestEvent::DocumentMembers {
        document_id: shared.id,
        members,
    };
    assert!(bench.hear(id, listed).await, "no other view reads it");
    let offered = bench
        .page
        .query_selector_all(".ambre-delete-heirs button")
        .unwrap();
    assert_eq!(offered.length(), 1);
    bench.press(".ambre-delete-heirs button").await;
    let (id, cmd) = bench.request();
    assert!(matches!(
        cmd,
        RestCommand::UpdateDocumentMemberRole { document_id, user_id, role: Role::Owner }
            if document_id == shared.id && user_id == bob
    ));

    let done = RestEvent::MemberRoleUpdated {
        document_id: shared.id,
        user_id: bob,
        role: Role::Owner,
    };
    bench.hear(id, done).await;
    // The relay says what is left, never the page.
    let (id, _) = bench.request();
    let left = Holding {
        standing: DeletionStanding::Leave,
        ..shared
    };
    bench.step(id, DeletionStep::Plan(plan(vec![left]))).await;
    assert!(bench.text().contains("Bob"));
    bench.press(".ambre-delete-continue").await;
    assert_eq!(bench.deletion.stage.get_untracked(), Stage::Confirm);
}

/// `CHROME-681`: a document goes to the trash with one press. A space and a
/// private channel, which others lose too, ask first: a cancel sends nothing,
/// and each goes by its own route.
#[wasm_bindgen_test]
async fn a_delete_of_a_space_or_a_channel_asks_first() {
    let bench = Bench::open(Id::mint()).await;
    let settle = || holding(DeletionStanding::Settle);
    let space = Holding {
        doc_type: DocType::Murmure,
        ..settle()
    };
    let channel = Holding {
        channel: Some(Id::mint()),
        ..space.clone()
    };
    let channel = Holding {
        id: Id::mint(),
        ..channel
    };
    for (held, asks) in [(settle(), false), (space, true), (channel, true)] {
        bench.planned(plan(vec![held.clone()])).await;
        bench.press(".ambre-delete-document").await;
        if asks {
            bench
                .press(".ambre-delete-doubt .ambre-btn-secondary")
                .await;
            assert!(bench.sent.try_recv().is_err(), "a cancel sends nothing");
            bench.press(".ambre-delete-document").await;
            bench.press(".ambre-delete-doubt .ambre-btn-danger").await;
        }
        let (id, cmd) = bench.request();
        match (held.channel, cmd) {
            (None, RestCommand::DeleteDocument { document_id })
            | (
                Some(_),
                RestCommand::Deletion {
                    ask: DeletionAsk::Channel { document_id, .. },
                },
            ) => assert_eq!(document_id, held.id),
            (_, other) => panic!("not the delete of this row: {other:?}"),
        }
        let document_id = held.id;
        bench
            .hear(id, RestEvent::DocumentDeleted { document_id })
            .await;
        // The relay says what is left, never the page.
        let (id, _) = bench.request();
        bench.step(id, DeletionStep::Plan(plan(Vec::new()))).await;
        bench.press(".ambre-delete-continue").await;
        assert_eq!(bench.deletion.stage.get_untracked(), Stage::Confirm);
        bench.deletion.act(Flow::close);
        leptos::task::tick().await;
    }
}

/// `CHROME-681`: a transfer the device cannot sign says how to unblock it.
#[wasm_bindgen_test]
async fn a_refused_transfer_says_what_to_do() {
    ambre_chrome::set_language(ambre_chrome::commands::Locale::En);
    let (me, bob) = (Id::mint(), Id::mint());
    let bench = Bench::open(me).await;
    let shared = holding(DeletionStanding::Settle);
    bench.planned(plan(vec![shared.clone()])).await;
    bench
        .deletion
        .act(|flow| flow.transfer_to(&bench.outbox, shared.id, bob, "Bob".to_owned()));
    let (id, _) = bench.request();
    let refused = UiEvent::ApiError {
        id: Some(id),
        request: ambre_bus::ApiRequest::UpdateDocumentMemberRole,
        failure: ApiFailure::Local(LocalFailure::DocumentNotOpen),
    };
    assert!(bench.deletion.hear(&refused, &bench.outbox));
    leptos::task::tick().await;
    assert!(bench.text().contains("Open this document once"));
}

/// `CHROME-682`: a wrong passphrase leaves the question open. The first
/// departure marks the account, so any device can finish the deletion.
#[wasm_bindgen_test]
async fn a_run_marks_the_account_at_its_first_departure() {
    let bench = Bench::open(Id::mint()).await;
    bench
        .planned(plan(vec![holding(DeletionStanding::Leave)]))
        .await;
    bench.press(".ambre-delete-continue").await;
    let id = bench.submit("wrong").await;
    bench
        .step(id, DeletionStep::Stopped(AuthFailure::BadPassphrase))
        .await;
    assert_eq!(bench.deletion.stage.get_untracked(), Stage::Confirm);
    assert!(bench.sent.try_recv().is_err(), "nothing began");

    let id = bench.submit("right").await;
    bench.step(id, at(0, 1)).await;
    assert!(matches!(
        bench.next(),
        LogicCommand::ChangeSetting {
            change: SettingChange::AccountEnd(AccountEnd::Begun)
        }
    ));
    bench.deletion.act(Flow::close);
    assert!(matches!(
        bench.deletion.stage.get_untracked(),
        Stage::Running(Some(_))
    ));
    let failure = AuthFailure::Api(ApiFailure::NoAnswer);
    bench.step(id, DeletionStep::Stopped(failure)).await;
    assert!(matches!(
        bench.deletion.stage.get_untracked(),
        Stage::Stopped(Some(_))
    ));
}

/// `CHROME-682`: a page that reads the mark offers to finish the deletion,
/// or to keep the account.
#[wasm_bindgen_test]
async fn a_deletion_that_began_elsewhere_is_finished_or_given_up() {
    let bench = Bench::open(Id::mint()).await;
    bench.deletion.act(|flow| flow.marked(AccountEnd::Begun));
    leptos::task::tick().await;
    let run = bench.submit("right").await;
    let cut = AuthFailure::Api(ApiFailure::NoAnswer);
    bench.step(run, DeletionStep::Stopped(cut)).await;
    bench.press("form .ambre-btn-secondary").await;
    assert!(matches!(
        bench.next(),
        LogicCommand::ChangeSetting {
            change: SettingChange::AccountEnd(AccountEnd::Kept)
        }
    ));
    assert_eq!(bench.deletion.stage.get_untracked(), Stage::Closed);
}

/// `CHROME-687`: on a phone, the dialog spans the screen less its margins. A
/// long name wraps, so no part of the dialog leaves the screen.
#[wasm_bindgen_test]
async fn the_dialog_fits_a_phone() {
    const PHONE: f64 = 390.0;
    let bench = Bench::open(Id::mint()).await;
    let shared = holding(DeletionStanding::Settle);
    bench.planned(plan(vec![shared.clone()])).await;
    let name = "belt-5c09c4a5ee6c460c8eeacf530611b24f".repeat(2);
    bench.deletion.act(|flow| {
        flow.settled
            .push((shared.id, crate::deletion::Settled::Owner(name)));
    });
    leptos::task::tick().await;

    let document = web_sys::window().unwrap().document().unwrap();
    let frame: web_sys::HtmlIFrameElement =
        document.create_element("iframe").unwrap().unchecked_into();
    frame
        .set_attribute("style", "width:390px;height:800px;border:0")
        .unwrap();
    document.body().unwrap().append_child(&frame).unwrap();
    let inner = frame.content_document().unwrap();
    for css in [
        ambre_canvas::theme::THEME_CSS,
        include_str!("../../styles.css"),
    ] {
        let style = inner.create_element("style").unwrap();
        style.set_text_content(Some(css));
        inner.head().unwrap().append_child(&style).unwrap();
    }
    inner
        .body()
        .unwrap()
        .set_inner_html(&bench.element("dialog").outer_html());

    let dialog = inner.query_selector("dialog").unwrap().unwrap();
    let bounds = dialog.get_bounding_client_rect();
    assert!(
        bounds.left() >= 0.0 && bounds.right() <= PHONE,
        "in the screen"
    );
    assert!(bounds.width() > PHONE * 0.9, "{} px wide", bounds.width());
    for part in [".ambre-dialog-body", ".ambre-delete-lists"] {
        let part = inner.query_selector(part).unwrap().unwrap();
        assert!(
            part.scroll_width() <= part.client_width(),
            "nothing scrolls sideways"
        );
    }
    frame.remove();
}
