//! The crate is `#![cfg(target_arch = "wasm32")]`, so the launcher chrome is
//! only reachable on the wasm target. These tests mount the type picker into a
//! real headless Chrome document and drive it through `web-sys`
//! (`just test-wasm`).

use super::*;
use leptos::mount::mount_to;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

fn document() -> web_sys::Document {
    web_sys::window().unwrap().document().unwrap()
}

/// Mount a view into its own container appended to the body, mirroring the
/// Trame chrome tests. A per-test container keeps the runner's own harness
/// DOM nodes untouched, and the test's owner keeps the view for assertions.
fn mount_in_container<F, N>(f: F) -> web_sys::Element
where
    F: FnOnce() -> N + 'static,
    N: IntoView + 'static,
{
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    // The mount lives as long as the owner of the test, and leaves with the
    // signals it reads. A forgotten mount kept effects that could run in the
    // next test and read disposed signals.
    StoredValue::new_local(mount_to(target, f));
    container
}

fn click(el: &web_sys::Element) {
    el.dyn_ref::<web_sys::HtmlElement>().unwrap().click();
}

/// Yield to the event loop so leptos flushes the reactive DOM update a click
/// scheduled. CSR render effects run on a microtask, not synchronously in the
/// click handler.
async fn tick() {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 0)
            .unwrap();
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

/// The picker starts collapsed, opens to exactly one entry per creatable
/// `DocType` (in order), and picking an entry reports that type and closes.
#[wasm_bindgen_test]
async fn picker_lists_creatable_types_and_reports_pick() {
    // A reactive owner backs the sink signal (Send + Sync, unlike an `Rc`,
    // which the `Callback` bound rejects) and the picker's own signals.
    let owner = Owner::new();
    owner.set();
    let picks = RwSignal::new(Vec::<DocType>::new());
    let on_pick = Callback::new(move |dt: DocType| picks.update(|v| v.push(dt)));

    let container = mount_in_container(move || view! { <NewDocPicker on_pick=on_pick /> });

    // Collapsed: the trigger is present, no options yet.
    let button = container.query_selector(".ambre-new-doc").unwrap().unwrap();
    assert_eq!(
        button.get_attribute("aria-expanded").as_deref(),
        Some("false")
    );
    assert_eq!(
        container
            .query_selector_all(".ambre-new-doc-option")
            .unwrap()
            .length(),
        0
    );

    // Open: one entry per creatable type, in the canonical order, each
    // carrying its generic type label (not the brand name).
    click(&button);
    tick().await;
    let options = container
        .query_selector_all(".ambre-new-doc-option")
        .unwrap();
    let creatable = DocType::creatable();
    assert_eq!(options.length() as usize, creatable.len());
    for (i, &dt) in creatable.iter().enumerate() {
        let text = options
            .item(i as u32)
            .unwrap()
            .text_content()
            .unwrap_or_default();
        assert!(
            text.contains(dt.generic_label()),
            "entry {i} missing label {}: {text}",
            dt.generic_label()
        );
    }

    // Pick the first entry -> the callback fires with that type and the menu
    // collapses again.
    let first: web_sys::Element = options.item(0).unwrap().dyn_into().unwrap();
    click(&first);
    tick().await;
    assert_eq!(picks.get_untracked().as_slice(), &[creatable[0]]);
    assert_eq!(
        container
            .query_selector_all(".ambre-new-doc-option")
            .unwrap()
            .length(),
        0
    );

    container.remove();
}

/// Dispatch a bubbling keydown carrying `key` on `target`.
fn press(target: &web_sys::Element, key: &str) {
    let init = web_sys::KeyboardEventInit::new();
    init.set_key(key);
    init.set_bubbles(true);
    init.set_cancelable(true);
    let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
    target.dispatch_event(&ev).unwrap();
}

/// The type menu is driven by the keyboard alone: it takes the focus, End
/// and a letter move it, Enter picks, and Escape closes (`CHROME-026`).
#[wasm_bindgen_test]
async fn the_type_menu_is_operable_by_keyboard_alone() {
    let owner = Owner::new();
    owner.set();
    let picks = RwSignal::new(Vec::<DocType>::new());
    let on_pick = Callback::new(move |dt: DocType| picks.update(|v| v.push(dt)));
    let container = mount_in_container(move || view! { <NewDocPicker on_pick=on_pick /> });
    let button = container.query_selector(".ambre-new-doc").unwrap().unwrap();
    let creatable = DocType::creatable();
    let focused = || document().active_element();

    click(&button);
    tick().await;
    let menu = container.query_selector("[role=menu]").unwrap().unwrap();
    let options = menu.query_selector_all("[role=menuitem]").unwrap();
    let at = |i: usize| options.item(i as u32).and_then(|n| n.dyn_into().ok());
    assert_eq!(focused(), at(0), "the menu took the focus");

    press(&menu, "End");
    assert_eq!(focused(), at(creatable.len() - 1), "End jumped to the last");
    // The letter answers to the type's word, not its monogram.
    let last = creatable[creatable.len() - 1].generic_label();
    let letter = last
        .chars()
        .next()
        .unwrap()
        .to_ascii_lowercase()
        .to_string();
    press(&menu, "Home");
    press(&menu, &letter);
    assert_eq!(focused(), at(creatable.len() - 1), "the letter found it");

    press(&menu, "Enter");
    tick().await;
    assert_eq!(
        picks.get_untracked().as_slice(),
        &[creatable[creatable.len() - 1]]
    );
    assert!(container.query_selector("[role=menu]").unwrap().is_none());

    click(&button);
    tick().await;
    let menu = container.query_selector("[role=menu]").unwrap().unwrap();
    press(&menu, "Escape");
    tick().await;
    assert!(container.query_selector("[role=menu]").unwrap().is_none());
    assert_eq!(picks.get_untracked().len(), 1, "Escape picked nothing");
    container.remove();
}

/// The provider control asks for the provider's address, and goes nowhere
/// on its own: the page stays put until the address arrives (`CHROME-095`).
#[wasm_bindgen_test]
async fn the_provider_control_asks_for_the_address() {
    let owner = Owner::new();
    owner.set();
    let (tx, rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let dev_mode = RwSignal::new(Some(SignInMode::Oidc));
    let before = web_sys::window().unwrap().location().href().unwrap();

    let container = mount_in_container(move || {
        sign_in_panel(
            dev_mode,
            RwSignal::new(None),
            crate::account::KeysSignals::new(),
            crate::outbox::ShellOutbox::new(tx),
        )
    });
    let button = container
        .query_selector(".ambre-signin-btn")
        .unwrap()
        .unwrap();
    click(&button);
    tick().await;

    let sent: Vec<LogicCommand> = rx.try_iter().collect();
    assert_eq!(sent.len(), 1);
    assert!(matches!(
        &sent[0],
        LogicCommand::Rest { cmd: RestCommand::ProviderSignIn { provider }, .. }
            if *provider == ambre_core::OidcProvider::Google
    ));
    assert_eq!(
        web_sys::window().unwrap().location().href().unwrap(),
        before
    );
    container.remove();
}

/// `CHROME-146`, `CHROME-147`: the launcher of a session names a reclaim of its
/// address, then says that shares to the address now reach the verified
/// account. The notice is an alert, and an account that holds its address
/// shows none.
#[wasm_bindgen_test]
async fn the_launcher_names_a_reclaimed_address_and_what_it_means() {
    let owner = Owner::new();
    owner.set();
    let (tx, _rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let keys = crate::account::KeysSignals::new();
    let signals = LandingSignals {
        docs: RwSignal::new(Vec::new()),
        username: RwSignal::new(Some(
            ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada".to_owned()).unwrap(),
        )),
        dev_mode: RwSignal::new(Some(SignInMode::Oidc)),
        booted: DocType::Prose,
        toasts: Toasts::new(),
        opened_file: RwSignal::new(None),
        keys,
        gate: crate::keys_gate::KeysGate::new(),
    };
    let container = mount_in_container(move || {
        view! {
            <leptos_router::components::Router>
                {landing_view(signals, crate::outbox::ShellOutbox::new(tx))}
            </leptos_router::components::Router>
        }
    });
    tick().await;
    let notice = |c: &web_sys::Element| {
        c.query_selector(".ambre-address-reclaimed[role='alert']")
            .unwrap()
    };
    assert!(
        notice(&container).is_none(),
        "an account that holds its address shows a reclaim"
    );
    assert!(
        container
            .query_selector(".ambre-landing-user")
            .unwrap()
            .is_some(),
        "the launcher shows no session"
    );

    keys.address_reclaimed();
    tick().await;
    let shown = notice(&container).expect("the launcher names the reclaim");
    let title = shown
        .query_selector("h2")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert_eq!(title, "Your address was reclaimed");
    let meaning = shown
        .query_selector("p")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert!(
        meaning.contains("shared with the address now reach that account, not yours"),
        "the notice does not say where a share goes: {meaning}"
    );
    container.remove();
}

/// The sign-out control asks the live threads to end the session, once,
/// and leaves the page where it is until the worker confirms
/// (`CHROME-107`).
#[wasm_bindgen_test]
async fn the_sign_out_control_ends_the_session_once() {
    let owner = Owner::new();
    owner.set();
    let (tx, rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let before = web_sys::window().unwrap().location().href().unwrap();

    let container =
        mount_in_container(move || sign_out_control(crate::outbox::ShellOutbox::new(tx)));
    let button = container
        .query_selector(".ambre-sign-out")
        .unwrap()
        .unwrap();
    click(&button);
    tick().await;
    click(&button);
    tick().await;

    let sent: Vec<LogicCommand> = rx.try_iter().collect();
    assert_eq!(sent.len(), 1, "one sign-out, however many clicks");
    assert!(matches!(
        &sent[0],
        LogicCommand::Rest {
            cmd: RestCommand::Logout,
            ..
        }
    ));
    assert!(button.has_attribute("disabled"));
    assert_eq!(
        web_sys::window().unwrap().location().href().unwrap(),
        before
    );
    container.remove();
}

/// A card shows the decrypted name it was handed (`CHROME-036`). An
/// unnamed document shows the dimmed placeholder, and no identifier or
/// kind word (`CHROME-079`).
#[wasm_bindgen_test]
fn a_card_shows_the_name_or_the_placeholder() {
    let named = mount_in_container(|| {
        card_name(Some(
            ambre_core::Validated::<ambre_core::Name>::parse("Budget 2026").unwrap(),
        ))
    });
    let span = named.query_selector(".ambre-doc-name").unwrap().unwrap();
    assert_eq!(span.text_content().as_deref(), Some("Budget 2026"));
    assert_eq!(span.class_name(), "ambre-doc-name");
    named.remove();

    let unnamed = mount_in_container(|| card_name(None));
    let span = unnamed.query_selector(".ambre-doc-name").unwrap().unwrap();
    assert_eq!(span.text_content().as_deref(), Some("Untitled"));
    assert!(span.class_name().contains("ambre-doc-name-untitled"));
    for &kind in DocType::creatable() {
        assert_ne!("Untitled", kind.generic_label(), "never the kind's word");
    }
    unnamed.remove();
}

/// A delete is confirmed against the document's own name before anything
/// is dispatched (`CHROME-041`).
///
/// Asking opens the modal on the name and dispatches nothing. Cancel
/// dispatches nothing, and only the confirming action dispatches.
#[wasm_bindgen_test]
async fn a_delete_waits_for_the_confirmation_on_the_name() {
    let owner = Owner::new();
    owner.set();
    let pending = RwSignal::new(None::<(Id<Document>, ComposedName)>);
    let confirmed = RwSignal::new(Vec::<Id<Document>>::new());
    let on_confirm = Callback::new(move |id| confirmed.update(|v| v.push(id)));
    let container = mount_in_container(move || {
        view! { <DeleteConfirm pending=pending on_confirm=on_confirm /> }
    });
    let dialog: web_sys::HtmlDialogElement = container
        .query_selector("dialog")
        .unwrap()
        .unwrap()
        .dyn_into()
        .unwrap();
    let button = |class: &str| {
        container
            .query_selector(&format!(".{class}"))
            .unwrap()
            .unwrap()
    };

    let id = Id::<Document>::mint();
    let payroll = || {
        ComposedName::or_placeholder(Some(
            &ambre_core::Validated::<ambre_core::Name>::parse("Payroll").unwrap(),
        ))
    };
    pending.set(Some((id, payroll())));
    leptos::task::tick().await;
    assert!(dialog.open(), "a delete opens the confirmation");
    let text = dialog.text_content().unwrap_or_default();
    assert!(text.contains("\"Payroll\""), "it names the target: {text}");
    assert!(
        confirmed.get_untracked().is_empty(),
        "nothing dispatched yet"
    );

    click(&button("ambre-btn-secondary"));
    tick().await;
    assert!(!dialog.open(), "cancel closes it");
    assert!(pending.get_untracked().is_none());
    assert!(
        confirmed.get_untracked().is_empty(),
        "cancel dispatches nothing"
    );

    pending.set(Some((id, payroll())));
    leptos::task::tick().await;
    click(&button("ambre-btn-danger"));
    tick().await;
    assert_eq!(
        confirmed.get_untracked(),
        vec![id],
        "the confirmation dispatches"
    );
    assert!(!dialog.open());
    container.remove();
}

/// The sign-in panel shows neither route until the server has answered
/// which one applies (`CHROME-045`).
#[wasm_bindgen_test]
async fn the_sign_in_waits_for_the_answer() {
    let owner = Owner::new();
    owner.set();
    let (tx, _rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let dev_mode = RwSignal::new(None);
    let container = mount_in_container(move || {
        sign_in_panel(
            dev_mode,
            RwSignal::new(None),
            crate::account::KeysSignals::new(),
            crate::outbox::ShellOutbox::new(tx),
        )
    });
    let routes = |c: &web_sys::Element| {
        (
            c.query_selector(".ambre-signin-input").unwrap().is_some(),
            c.query_selector(".ambre-signin-btn").unwrap().is_some(),
        )
    };
    assert_eq!(
        routes(&container),
        (false, false),
        "no route before the answer"
    );
    assert!(
        container
            .query_selector(".ambre-signin-loading")
            .unwrap()
            .is_some()
    );

    dev_mode.set(Some(SignInMode::Dev));
    tick().await;
    // A build without the development sign-in shows no name field,
    // whatever the relay answers (`ZK-045`).
    let dev = cfg!(feature = "dev-login");
    assert_eq!(
        routes(&container),
        (dev, dev),
        "the dev route once answered"
    );
    container.remove();
}

/// A recovery re-seals the seed of a session, so the dev panel links to
/// it only while a session holds. Signed out, the form fails as not
/// signed in, so the panel offers no recovery (`CHROME-135`). In a
/// session the panel keeps the link alone, with no sign-in field.
#[wasm_bindgen_test]
async fn the_recovery_link_shows_only_in_a_session() {
    let owner = Owner::new();
    owner.set();
    let (tx, _rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let username = RwSignal::new(None);
    let container = mount_in_container(move || {
        sign_in_panel(
            RwSignal::new(Some(SignInMode::Dev)),
            username,
            crate::account::KeysSignals::new(),
            crate::outbox::ShellOutbox::new(tx),
        )
    });
    let link = |c: &web_sys::Element| c.query_selector(".ambre-signin-recover").unwrap().is_some();
    // The name field exists only in a build with the development
    // sign-in (`ZK-045`).
    assert_eq!(
        container
            .query_selector(".ambre-signin-input")
            .unwrap()
            .is_some(),
        cfg!(feature = "dev-login"),
        "the sign-in field follows the development sign-in signed out"
    );
    assert!(
        container
            .query_selector(".ambre-signin-setup")
            .unwrap()
            .is_none(),
        "a link to an anonymous account setup"
    );
    assert!(!link(&container), "a recovery link signed out");

    username.set(Some(
        ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada".to_owned()).unwrap(),
    ));
    tick().await;
    assert!(link(&container), "no recovery link in a session");
    assert!(
        container
            .query_selector(".ambre-signin-input")
            .unwrap()
            .is_none(),
        "the sign-in field shows in a session"
    );
    container.remove();
}

/// Every creatable type maps to a path that round-trips back to a matching
/// document route. So a picked type boots the right engine on the hard nav.
#[wasm_bindgen_test]
fn creatable_types_round_trip_through_doc_path() {
    for &doc_type in DocType::creatable() {
        let id = Id::<Document>::mint();
        let route = route::parse(&route::doc_path(doc_type, id));
        assert_eq!(route.doc(), Some((doc_type, id)));
    }
}

/// A rename past the name cap is refused with a toast, sends nothing and
/// leaves the field open. Shortened, it goes (`SYNC-178`).
#[wasm_bindgen_test]
async fn a_rename_past_the_cap_is_refused_with_a_toast() {
    let owner = Owner::new();
    owner.set();
    let (tx, rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let toasts = Toasts::new();
    let item = DocItem {
        document_id: Id::<Document>::mint(),
        doc_type: DocType::Prose,
        name: Some(ambre_core::Validated::<ambre_core::Name>::parse("Plan").unwrap()),
        updated_at: None,
        member_count: ambre_core::Count::<ambre_core::Members>::ONE,
    };
    let docs = RwSignal::new(vec![item.clone()]);
    let pending_delete = RwSignal::new(None);
    let container = mount_in_container(move || {
        view! {
            <leptos_router::components::Router>
                {doc_card(item, docs, crate::outbox::ShellOutbox::new(tx), pending_delete, DocType::Prose, toasts)}
                <ambre_chrome::ToastHost toasts=toasts />
            </leptos_router::components::Router>
        }
    });
    let rename = container
        .query_selector(".ambre-doc-action[title='Rename']")
        .unwrap()
        .unwrap();
    click(&rename);
    tick().await;

    let commit = |text: String| {
        let input: web_sys::HtmlInputElement = container
            .query_selector(".ambre-doc-rename-input")
            .unwrap()
            .expect("the field is open")
            .dyn_into()
            .unwrap();
        input.set_value(&text);
        input
            .dispatch_event(&web_sys::Event::new("input").unwrap())
            .unwrap();
        press(&input, "Enter");
    };
    commit("a".repeat(ambre_core::NAME_MAX_CHARS + 1));
    tick().await;
    assert_eq!(rx.try_iter().count(), 0, "nothing leaves");
    let toast = container
        .query_selector(".ambre-toast")
        .unwrap()
        .and_then(|t| t.text_content())
        .unwrap_or_default();
    assert!(toast.contains(ambre_core::NAME_TOO_LONG), "{toast}");
    assert!(
        container
            .query_selector(".ambre-doc-rename-input")
            .unwrap()
            .is_some(),
        "the field stays open to shorten it"
    );
    assert_eq!(
        docs.get_untracked()[0]
            .name
            .as_ref()
            .map(ambre_core::Validated::as_str),
        Some("Plan")
    );

    commit("Budget".to_owned());
    tick().await;
    let sent: Vec<LogicCommand> = rx.try_iter().collect();
    assert!(matches!(
        sent.as_slice(),
        [LogicCommand::Rest { cmd: RestCommand::RenameDocument { name, .. }, .. }]
            if name.as_str() == "Budget"
    ));
    container.remove();
}

/// Three documents, two written today and one forty days ago, in the list
/// mounted with its search field. The receiver hears whatever the list
/// sends.
fn mounted_list() -> (web_sys::Element, ambre_bus::conduit::Receiver<LogicCommand>) {
    let (tx, rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let now_ms = js_sys::Date::now() as u64;
    let item = |name: &str, age_ms: u64| DocItem {
        document_id: Id::<Document>::mint(),
        doc_type: DocType::Prose,
        name: Some(ambre_core::Validated::<ambre_core::Name>::parse(name).unwrap()),
        updated_at: Some(ambre_core::Instant::<Relayed>::new(now_ms - age_ms)),
        member_count: ambre_core::Count::<ambre_core::Members>::ONE,
    };
    let docs = RwSignal::new(vec![
        item("Old budget", 40 * 86_400_000),
        item("Payroll", 7_200_000),
        item("Budget 2026", 3_600_000),
    ]);
    let pending_delete = RwSignal::new(None);
    let toasts = Toasts::new();
    let container = mount_in_container(move || {
        view! {
            <leptos_router::components::Router>
                {document_list(docs, crate::outbox::ShellOutbox::new(tx), pending_delete, DocType::Prose, toasts)}
            </leptos_router::components::Router>
        }
    });
    (container, rx)
}

fn search_field(container: &web_sys::Element) -> web_sys::HtmlInputElement {
    container
        .query_selector(".ambre-doc-search-input")
        .unwrap()
        .expect("the search field")
        .dyn_into()
        .unwrap()
}

fn type_query(field: &web_sys::HtmlInputElement, text: &str) {
    field.set_value(text);
    field
        .dispatch_event(&web_sys::Event::new("input").unwrap())
        .unwrap();
}

/// The text of every node `selector` finds, in document order.
fn texts(container: &web_sys::Element, selector: &str) -> Vec<String> {
    let nodes = container.query_selector_all(selector).unwrap();
    (0..nodes.length())
        .filter_map(|i| nodes.item(i))
        .map(|n| n.text_content().unwrap_or_default())
        .collect()
}

/// The list shows its bands under their headings, and a query keeps the
/// names that contain it in those bands (`CHROME-118`, `CHROME-119`,
/// `CHROME-120`). A query that answers nothing says so, never the
/// invitation of an empty list (`CHROME-124`). No keystroke leaves the UI
/// thread (`CHROME-122`).
#[wasm_bindgen_test]
async fn a_search_filters_the_bands_and_sends_nothing() {
    let owner = Owner::new();
    owner.set();
    let (container, rx) = mounted_list();
    tick().await;
    assert_eq!(
        texts(&container, ".ambre-doc-group-heading"),
        vec!["Past day".to_owned(), "Older".to_owned()]
    );
    assert_eq!(
        texts(&container, ".ambre-doc-name"),
        vec![
            "Budget 2026".to_owned(),
            "Payroll".to_owned(),
            "Old budget".to_owned()
        ]
    );

    let field = search_field(&container);
    type_query(&field, "BUDGET");
    tick().await;
    assert_eq!(
        texts(&container, ".ambre-doc-name"),
        vec!["Budget 2026".to_owned(), "Old budget".to_owned()]
    );
    assert_eq!(
        texts(&container, ".ambre-doc-group-heading"),
        vec!["Past day".to_owned(), "Older".to_owned()]
    );
    assert_eq!(
        texts(&container, ".ambre-doc-empty"),
        vec!["2 documents".to_owned()]
    );

    type_query(&field, "invoice");
    tick().await;
    assert!(texts(&container, ".ambre-doc-name").is_empty());
    assert!(texts(&container, ".ambre-doc-group-heading").is_empty());
    let empty = texts(&container, ".ambre-doc-empty");
    assert_eq!(
        empty,
        vec!["No document name contains this search.".to_owned()],
        "the search says it answers nothing"
    );
    assert_eq!(rx.try_iter().count(), 0, "a search sends nothing");
    container.remove();
}

/// The search field carries an accessible name inside a search landmark,
/// and the count a query lists is announced politely (`CHROME-123`).
/// Escape empties the query and lists every document again
/// (`CHROME-125`).
#[wasm_bindgen_test]
async fn the_search_field_is_named_announces_its_count_and_clears_on_escape() {
    let owner = Owner::new();
    owner.set();
    let (container, _rx) = mounted_list();
    tick().await;
    let field = search_field(&container);
    assert_eq!(
        field.get_attribute("aria-label").as_deref(),
        Some("Search documents by name")
    );
    assert_eq!(field.type_(), "search");
    let landmark = field.parent_element().unwrap();
    assert_eq!(landmark.get_attribute("role").as_deref(), Some("search"));
    let status = container
        .query_selector("[role='status']")
        .unwrap()
        .unwrap();
    assert_eq!(
        status.text_content().as_deref(),
        Some(""),
        "nothing is announced before a search"
    );

    type_query(&field, "budget");
    tick().await;
    assert_eq!(status.text_content().as_deref(), Some("2 documents"));
    type_query(&field, "payroll");
    tick().await;
    assert_eq!(status.text_content().as_deref(), Some("1 document"));
    type_query(&field, "invoice");
    tick().await;
    assert_eq!(
        status.text_content().as_deref(),
        Some("No document name contains this search.")
    );

    press(&field, "Escape");
    tick().await;
    assert_eq!(field.value(), "", "Escape empties the field");
    assert_eq!(texts(&container, ".ambre-doc-name").len(), 3);
    assert_eq!(status.text_content().as_deref(), Some(""));
    container.remove();
}
