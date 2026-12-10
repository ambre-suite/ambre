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
        home: crate::home::HomeWiring::detached(),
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
        container.query_selector(".ambre-home").unwrap().is_some(),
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

/// `CHROME-545`: before a session holds, the home shows one panel under
/// the Ambre mark, and no header; the header shows once signed in.
#[wasm_bindgen_test]
async fn before_a_session_the_home_shows_one_panel_and_no_header() {
    let owner = Owner::new();
    owner.set();
    let (tx, _rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let username = RwSignal::new(None);
    let gate = crate::keys_gate::KeysGate::new();
    gate.arrival.set(crate::keys_gate::Arrival::SignedOut);
    let signals = LandingSignals {
        docs: RwSignal::new(Vec::new()),
        username,
        dev_mode: RwSignal::new(Some(SignInMode::Oidc)),
        booted: DocType::Prose,
        toasts: Toasts::new(),
        opened_file: RwSignal::new(None),
        keys: crate::account::KeysSignals::new(),
        gate,
        home: crate::home::HomeWiring::detached(),
    };
    let container = mount_in_container(move || {
        view! {
            <leptos_router::components::Router>
                {landing_view(signals, crate::outbox::ShellOutbox::new(tx))}
            </leptos_router::components::Router>
        }
    });
    tick().await;
    assert!(
        container.query_selector("header").unwrap().is_none(),
        "a header signed out"
    );
    assert_eq!(
        container
            .query_selector_all(".ambre-card")
            .unwrap()
            .length(),
        1
    );
    assert!(
        container
            .query_selector(".ambre-card .ambre-brand .ambre-mark")
            .unwrap()
            .is_some(),
        "the panel shows no mark"
    );
    username.set(Some(
        ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada".to_owned()).unwrap(),
    ));
    tick().await;
    assert!(container.query_selector("header").unwrap().is_some());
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
