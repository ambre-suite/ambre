use super::*;
use ambre_bus::Role;
use ambre_bus::{ChannelActivity, ChannelPlace, MemberChannel, Unread};
use ambre_core::Relayed;
use ambre_core::id::Channel;
use ambre_core::id::Space;
use ambre_core::{Count, Instant, Members};
use leptos::mount::mount_to;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

fn document() -> web_sys::Document {
    web_sys::window().unwrap().document().unwrap()
}

/// Yield to the event loop, so leptos flushes what a change scheduled.
async fn sleep(ms: i32) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        web_sys::window()
            .unwrap()
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms)
            .unwrap();
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

async fn tick() {
    sleep(0).await;
}

/// Wait until the fonts of `doc` have loaded. A row measured before reads the
/// metrics of a fallback font, and a slow runner wraps a line there.
async fn fonts_ready(doc: &web_sys::Document) {
    let fonts = js_sys::Reflect::get(doc, &"fonts".into()).unwrap();
    let ready = js_sys::Reflect::get(&fonts, &"ready".into()).unwrap();
    let _ = wasm_bindgen_futures::JsFuture::from(js_sys::Promise::from(ready)).await;
}

fn click(el: &web_sys::Element) {
    el.dyn_ref::<web_sys::HtmlElement>().unwrap().click();
}

/// A bubbling keydown of `key` on `target`, with Ctrl and Shift as given.
fn press(target: &web_sys::EventTarget, key: &str, ctrl: bool, shift: bool) {
    let init = web_sys::KeyboardEventInit::new();
    init.set_key(key);
    init.set_ctrl_key(ctrl);
    init.set_shift_key(shift);
    init.set_bubbles(true);
    init.set_cancelable(true);
    let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
    target.dispatch_event(&ev).unwrap();
}

/// The text of every node `selector` finds under `root`, trimmed, in
/// document order.
fn texts(root: &web_sys::Element, selector: &str) -> Vec<String> {
    let nodes = root.query_selector_all(selector).unwrap();
    (0..nodes.length())
        .filter_map(|i| nodes.item(i))
        .map(|n| n.text_content().unwrap_or_default().trim().to_owned())
        .collect()
}

fn one(root: &web_sys::Element, selector: &str) -> web_sys::Element {
    root.query_selector(selector)
        .unwrap()
        .unwrap_or_else(|| panic!("no `{selector}`"))
}

fn count(root: &web_sys::Element, selector: &str) -> u32 {
    root.query_selector_all(selector).unwrap().length()
}

/// A document of `kind`, last written `age_ms` ago, the user holding
/// `role` in it.
fn doc(name: Option<&str>, kind: DocType, age_ms: u64, role: Role) -> DocItem {
    DocItem {
        document_id: Id::<Document>::mint(),
        doc_type: kind,
        name: name.map(|n| Validated::<ambre_core::Name>::parse(n).unwrap()),
        updated_at: Some(Instant::<Relayed>::new(js_sys::Date::now() as u64 - age_ms)),
        member_count: Count::<Members>::ONE,
        role,
        owner: None,
        expires_at: None,
    }
}

/// A document `owner` owns and shares with the user as `role`.
fn shared(name: &str, role: Role, owner: Id<User>) -> DocItem {
    DocItem {
        owner: Some(owner),
        member_count: Count::<Members>::new(2),
        ..doc(Some(name), DocType::Prose, 3_600_000, role)
    }
}

/// The members of a document, its owner `owner` named `name`.
fn owner_list(owner: Id<User>, name: &str) -> Vec<MemberInfo> {
    vec![MemberInfo {
        user_id: owner,
        display_name: Validated::<ambre_core::DisplayName>::parse(name.to_owned()).unwrap(),
        email: ambre_core::Email::from("owner@example.org"),
        role: Role::Owner,
        standing: ambre_bus::MemberStanding::Verified,
        consent: ambre_bus::Consent::Accepted,
        avatar: None,
    }]
}

/// A home mounted in its own container, and what it sent.
struct Mounted {
    root: web_sys::Element,
    rx: ambre_bus::conduit::Receiver<LogicCommand>,
    docs: RwSignal<Vec<DocItem>>,
    wiring: HomeWiring,
    keys: crate::account::KeysSignals,
    created: RwSignal<Vec<DocType>>,
    files: RwSignal<u32>,
    departures: crate::shell::Departures,
}

impl Mounted {
    fn sent(&self) -> Vec<LogicCommand> {
        self.rx.try_iter().collect()
    }

    fn row(&self, name: &str) -> web_sys::Element {
        let rows = self.root.query_selector_all(".ambre-home-row").unwrap();
        (0..rows.length())
            .filter_map(|i| rows.item(i)?.dyn_into::<web_sys::Element>().ok())
            .find(|r| {
                r.query_selector(".ambre-home-name")
                    .unwrap()
                    .and_then(|n| n.text_content())
                    .is_some_and(|t| t == name)
            })
            .unwrap_or_else(|| panic!("no row named {name}"))
    }

    fn query(&self, text: &str) {
        let field: web_sys::HtmlInputElement = one(&self.root, ".ambre-home-search-input")
            .dyn_into()
            .unwrap();
        field.set_value(text);
        field
            .dispatch_event(&web_sys::Event::new("input").unwrap())
            .unwrap();
    }
}

/// The home of a session that holds `docs`, its listing `listed`.
fn mount(docs: Vec<DocItem>, listed: Listing) -> Mounted {
    let (tx, rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<64>());
    let docs = RwSignal::new(docs);
    let wiring = HomeWiring::detached();
    wiring.state.listed.set(listed);
    let keys = crate::account::KeysSignals::new();
    let created = RwSignal::new(Vec::new());
    let files = RwSignal::new(0_u32);
    let toasts = Toasts::new();
    let props = HomeProps {
        docs,
        username: RwSignal::new(Some(
            Validated::<ambre_core::DisplayName>::parse("Ada".to_owned()).unwrap(),
        )),
        booted: DocType::Prose,
        toasts,
        keys,
        wiring,
        open_file: Callback::new(move |()| files.update(|n| *n += 1)),
        create: Callback::new(move |kind| created.update(|v| v.push(kind))),
    };
    let root = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&root).unwrap();
    let target: web_sys::HtmlElement = root.clone().dyn_into().unwrap();
    let outbox = ShellOutbox::new(tx);
    let limits = wiring.state.limits;
    // The shell mounts the one dialog of a departure over every page.
    let departures = crate::shell::Departures::new(wiring.state, toasts, outbox.clone());
    StoredValue::new_local(mount_to(target, move || {
        // The shell provides the limits to its avatar menu.
        provide_context(crate::shell::LimitsContext {
            limits,
            gone: RwSignal::new(None),
        });
        view! {
            <leptos_router::components::Router>
                {home_view(props, outbox)}
                <crate::shell::DepartureDialog
                    state=wiring.state.departure
                    tell=Callback::new(move |msg| departures.tell(msg))
                />
                <ambre_chrome::ToastHost toasts=toasts />
            </leptos_router::components::Router>
        }
    }));
    Mounted {
        root,
        rx,
        docs,
        wiring,
        keys,
        created,
        files,
        departures,
    }
}

/// Three documents of the user, written an hour, two hours and forty
/// days ago.
fn three() -> Vec<DocItem> {
    vec![
        doc(
            Some("Old budget"),
            DocType::Prose,
            40 * 86_400_000,
            Role::Owner,
        ),
        doc(Some("Payroll"), DocType::Trame, 7_200_000, Role::Owner),
        doc(Some("Budget 2026"), DocType::Toile, 3_600_000, Role::Owner),
    ]
}

/// `CHROME-506`: the header shows the Ambre menu, the search field and
/// the avatar menu, in that order, and no labelled button.
#[wasm_bindgen_test]
async fn the_header_holds_the_ambre_menu_the_search_and_the_avatar_menu() {
    let owner = Owner::new();
    owner.set();
    let home = mount(three(), Listing::Arrived);
    tick().await;
    let header = one(&home.root, ".ambre-home-top");
    let parts = header
        .query_selector_all(".ambre-brand, .ambre-home-search, .ambre-account-menu")
        .unwrap();
    let classes: Vec<String> = (0..parts.length())
        .filter_map(|i| parts.item(i)?.dyn_into::<web_sys::Element>().ok())
        .map(|e| e.class_name())
        .collect();
    assert_eq!(classes.len(), 3, "{classes:?}");
    assert!(classes[0].contains("ambre-brand"), "{classes:?}");
    assert!(classes[1].contains("ambre-home-search"), "{classes:?}");
    assert!(classes[2].contains("ambre-account-menu"), "{classes:?}");
    // The menus show the mark and the avatar; every other control of
    // the header is an icon.
    assert_eq!(texts(&header, ".ambre-brand > button"), ["Ambre"]);
    for label in texts(&header, "button:not(.ambre-header-menu-button)") {
        assert!(label.is_empty(), "a labelled button in the header: {label}");
    }
    home.root.remove();
}

/// `CHROME-507`: the avatar menu offers the passphrase change and the
/// sign-out. The one opens the passphrase form, the other ends the session.
#[wasm_bindgen_test]
async fn the_avatar_menu_offers_the_passphrase_change_and_the_sign_out() {
    let owner = Owner::new();
    owner.set();
    let home = mount(three(), Listing::Arrived);
    tick().await;
    click(&one(
        &home.root,
        ".ambre-account-menu .ambre-header-menu-button",
    ));
    tick().await;
    click(&one(&home.root, ".ambre-change-passphrase"));
    tick().await;
    assert!(home.keys.has_form(), "the passphrase form is not open");
    click(&one(
        &home.root,
        ".ambre-account-menu .ambre-header-menu-button",
    ));
    tick().await;
    click(&one(&home.root, ".ambre-menu-sign-out"));
    tick().await;
    assert!(
        home.sent().iter().any(|c| matches!(
            c,
            LogicCommand::Rest {
                cmd: RestCommand::Logout,
                ..
            }
        )),
        "no sign-out sent"
    );
    home.root.remove();
}

/// `CHROME-508`: the Ambre menu lists Ambre home, New document, Open a
/// file..., Trash, Keyboard shortcuts and Help, in that order. New document
/// offers each creatable kind, and a pick creates it (`CHROME-038`).
#[wasm_bindgen_test]
async fn the_ambre_menu_lists_its_entries_in_order() {
    let owner = Owner::new();
    owner.set();
    let home = mount(three(), Listing::Arrived);
    tick().await;
    click(&one(&home.root, ".ambre-brand .ambre-header-menu-button"));
    tick().await;
    assert_eq!(
        texts(
            &home.root,
            ".ambre-header-menu-list > [role=menuitem] > span:first-of-type, .ambre-header-menu-list > .ambre-menu-sub > [role=menuitem] > span:first-of-type"
        ),
        [
            "Ambre home",
            "New document",
            "Open a file...",
            "Trash",
            "Keyboard shortcuts",
            "Help"
        ]
    );
    click(&one(&home.root, ".ambre-menu-new"));
    tick().await;
    let rows = home.root.query_selector_all(".ambre-new-row").unwrap();
    let kinds: Vec<String> = (0..rows.length())
        .filter_map(|i| rows.item(i)?.dyn_into::<web_sys::Element>().ok())
        .filter_map(|e| e.get_attribute("data-kind"))
        .collect();
    let creatable: Vec<&str> = DocType::creatable().iter().map(|k| k.name()).collect();
    assert_eq!(kinds, creatable);
    for (row, kind) in texts(&home.root, ".ambre-new-row")
        .iter()
        .zip(DocType::creatable())
    {
        assert!(row.contains(kind.generic_label()), "{row}");
    }
    click(&one(&home.root, ".ambre-new-row"));
    tick().await;
    assert_eq!(home.created.get_untracked(), [DocType::creatable()[0]]);
    home.root.remove();
}

/// `CHROME-509`: on the home, Ctrl+K moves the focus to the search field.
#[wasm_bindgen_test]
async fn ctrl_k_moves_the_focus_to_the_search_field() {
    let owner = Owner::new();
    owner.set();
    let home = mount(three(), Listing::Arrived);
    tick().await;
    press(&document().body().unwrap(), "k", true, false);
    tick().await;
    let field = one(&home.root, ".ambre-home-search-input");
    assert_eq!(document().active_element(), Some(field));
    home.root.remove();
}

/// `CHROME-510`, `CHROME-038`: above the list, one control per creatable
/// kind under its generic label, then a control that opens a file.
#[wasm_bindgen_test]
async fn the_creation_row_offers_each_kind_then_the_open_of_a_file() {
    let owner = Owner::new();
    owner.set();
    let home = mount(three(), Listing::Arrived);
    tick().await;
    let labels = texts(&home.root, ".ambre-home-create .ambre-home-create-btn");
    let creatable = DocType::creatable();
    assert_eq!(labels.len(), creatable.len() + 1, "{labels:?}");
    for (label, kind) in labels.iter().zip(creatable) {
        assert!(
            label.ends_with(&format!("New {}", kind.generic_label().to_lowercase())),
            "{label}"
        );
    }
    assert_eq!(labels.last().map(String::as_str), Some("Open a file..."));
    let buttons = home
        .root
        .query_selector_all(".ambre-home-create .ambre-home-create-btn")
        .unwrap();
    click(&buttons.item(1).unwrap().dyn_into().unwrap());
    click(
        &buttons
            .item(creatable.len() as u32)
            .unwrap()
            .dyn_into()
            .unwrap(),
    );
    tick().await;
    assert_eq!(home.created.get_untracked(), [creatable[1]]);
    assert_eq!(home.files.get_untracked(), 1);
    home.root.remove();
}

/// `CHROME-592`: a create that fails turns its control idle again. The
/// create comes from a press of the row or a pick of the Ambre menu.
#[wasm_bindgen_test]
async fn a_failed_create_turns_its_control_idle_again() {
    let owner = Owner::new();
    owner.set();
    let home = mount(three(), Listing::Arrived);
    let (tx, _rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let creator = crate::creating::Creator {
        to_logic: ShellOutbox::new(tx),
        toasts: Toasts::new(),
        pending: home.wiring.state.creating,
    };
    let kind = DocType::creatable()[1];
    let button = one(
        &home.root,
        &format!(".ambre-home-create-btn[data-kind=\"{}\"]", kind.as_str()),
    );
    let idle = button.text_content().unwrap_or_default();
    // A press of the row, then the create the launcher asks for it.
    click(&button);
    crate::creating::ask(&creator, kind, |_, _| {});
    tick().await;
    assert!(
        button
            .text_content()
            .unwrap_or_default()
            .starts_with("Opening a new")
    );
    crate::creating::failed();
    tick().await;
    assert_eq!(button.text_content().unwrap_or_default(), idle);
    assert!(!button.class_list().contains("ambre-home-busy"));
    // A pick of the Ambre menu asks the same create.
    crate::creating::ask(&creator, kind, |_, _| {});
    tick().await;
    assert!(button.class_list().contains("ambre-home-busy"));
    crate::creating::failed();
    tick().await;
    assert_eq!(button.text_content().unwrap_or_default(), idle);
    home.root.remove();
}

/// `CHROME-511`, `CHROME-512`, `CHROME-513`: the navigation offers every
/// document and the documents shared with the user. The second lists the
/// documents another member owns, each with the role of the user.
#[wasm_bindgen_test]
async fn the_navigation_offers_every_document_and_the_shared_ones() {
    let owner = Owner::new();
    owner.set();
    let bruno = Id::<User>::mint();
    let mut docs = three();
    docs.push(shared("Letter", Role::Editor, bruno));
    docs.push(shared("Checklist", Role::Viewer, bruno));
    let home = mount(docs, Listing::Arrived);
    tick().await;
    let nav = texts(
        &home.root,
        ".ambre-home-side .ambre-home-nav:not(.ambre-home-space):not(.ambre-home-nav-quiet)",
    );
    assert_eq!(nav, ["Documents5", "Shared with me2", "Trash"]);
    assert_eq!(count(&home.root, ".ambre-home-row"), 5);
    let views = home
        .root
        .query_selector_all(".ambre-home-side button.ambre-home-nav")
        .unwrap();
    click(&views.item(1).unwrap().dyn_into().unwrap());
    tick().await;
    assert_eq!(
        texts(&home.root, ".ambre-home-name"),
        ["Checklist", "Letter"]
    );
    assert_eq!(texts(&home.root, ".ambre-home-role"), ["Viewer", "Editor"]);
    assert_eq!(
        count(&home.root, ".ambre-home-create"),
        0,
        "a creation row in Shared with me"
    );
    home.root.remove();
}

/// `CHROME-538`, `CHROME-539`: a row of a document another member owns
/// names its owner once the relay answers, and the home asks once per
/// distinct owner.
#[wasm_bindgen_test]
async fn a_shared_row_names_its_owner_asked_once_per_owner() {
    let owner = Owner::new();
    owner.set();
    let (bruno, chloe) = (Id::<User>::mint(), Id::<User>::mint());
    let docs = vec![
        shared("Letter", Role::Editor, bruno),
        shared("Retro", Role::Editor, bruno),
        shared("Plan", Role::Viewer, chloe),
    ];
    let home = mount(docs, Listing::Arrived);
    tick().await;
    let asked = home
        .sent()
        .into_iter()
        .filter(|c| {
            matches!(
                c,
                LogicCommand::Rest {
                    cmd: RestCommand::ListDocumentMembers { .. },
                    ..
                }
            )
        })
        .count();
    assert_eq!(asked, 2, "one request per distinct owner");
    home.docs
        .update(|list| list.push(shared("Notes", Role::Viewer, chloe)));
    tick().await;
    assert!(
        home.sent().is_empty(),
        "a later listing asks a known owner again"
    );

    home.wiring
        .state
        .owners
        .update(|o| o.learn(&owner_list(bruno, "Bruno Roux")));
    tick().await;
    let letter = home.row("Letter");
    assert_eq!(
        texts(&letter, ".ambre-home-owner"),
        ["Shared by Bruno Roux"]
    );
    let label = one(&letter, ".ambre-home-name")
        .get_attribute("aria-label")
        .unwrap();
    assert!(label.contains("shared by Bruno Roux"), "{label}");
    home.root.remove();
}

/// `CHROME-514`, `CHROME-515`: the name of a row is a link to the path of
/// its document, and its accessible name reads the whole row.
#[wasm_bindgen_test]
async fn a_row_is_a_link_that_reads_its_whole_row() {
    let owner = Owner::new();
    owner.set();
    let mut team = doc(Some("Budget 2027"), DocType::Trame, 720_000, Role::Owner);
    team.member_count = Count::<Members>::new(4);
    let id = team.document_id;
    let home = mount(vec![team], Listing::Arrived);
    tick().await;
    let link = one(&home.row("Budget 2027"), "a.ambre-home-name");
    assert_eq!(
        link.get_attribute("href"),
        Some(crate::route::doc_path(DocType::Trame, id))
    );
    assert_eq!(
        link.get_attribute("aria-label").as_deref(),
        Some("Budget 2027, Spreadsheet, edited 12 min ago, shared with 3")
    );
    home.root.remove();
}

/// A click on `link` with `init`, stopped at the window before the browser
/// follows it. Answers whether the page had already taken it.
fn click_taken(link: &web_sys::Element, init: &web_sys::MouseEventInit) -> bool {
    let window = web_sys::window().unwrap();
    let taken = std::rc::Rc::new(std::cell::Cell::new(None));
    let seen = std::rc::Rc::clone(&taken);
    let stop = wasm_bindgen::prelude::Closure::<dyn FnMut(web_sys::Event)>::new(
        move |ev: web_sys::Event| {
            seen.set(Some(ev.default_prevented()));
            ev.prevent_default();
        },
    );
    let hear = stop.as_ref().unchecked_ref();
    window
        .add_event_listener_with_callback("click", hear)
        .unwrap();
    init.set_bubbles(true);
    init.set_cancelable(true);
    let click = web_sys::MouseEvent::new_with_mouse_event_init_dict("click", init).unwrap();
    link.dispatch_event(&click).unwrap();
    window
        .remove_event_listener_with_callback("click", hear)
        .unwrap();
    taken.get().expect("the click reaches the window")
}

/// `CHROME-690`, `CHROME-514`: a click on the name of a row opens its
/// document in place. With `Ctrl` the page leaves the click to the browser,
/// which opens a tab. So it does for a click on a space (`CHROME-524`).
#[wasm_bindgen_test]
async fn a_click_opens_the_document_and_the_browser_keeps_a_modified_one() {
    let owner = Owner::new();
    owner.set();
    let window = web_sys::window().unwrap();
    let path = || window.location().pathname().unwrap();
    let before = path();
    let home = mount(three(), Listing::Arrived);
    let (_, _, listing) = one_space();
    let _ = home.wiring.murmure.absorb(&listing);
    tick().await;
    let link = one(&home.row("Old budget"), "a.ambre-home-name");

    let modified = web_sys::MouseEventInit::new();
    modified.set_ctrl_key(true);
    assert!(!click_taken(&link, &modified), "the page takes the click");
    let space = one(&home.root, ".ambre-home-side .ambre-home-space");
    let plain = web_sys::MouseEventInit::new();
    assert!(!click_taken(&space, &plain), "the page takes the space");
    tick().await;
    assert_eq!(path(), before, "a click left to the browser moved the page");

    assert!(click_taken(&link, &plain), "the browser follows the link");
    tick().await;
    assert_eq!(Some(path()), link.get_attribute("href"));
    home.root.remove();
    let history = window.history().unwrap();
    history
        .replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&before))
        .unwrap();
}

/// `CHROME-516`, `CHROME-517`: the menu of a row opens from its More
/// control, a right click, a long press and Shift+F10 on the focused
/// row. The row takes one stop of the Tab key: More takes none.
#[wasm_bindgen_test]
async fn the_row_menu_opens_four_ways_and_the_row_takes_one_tab_stop() {
    let owner = Owner::new();
    owner.set();
    let home = mount(three(), Listing::Arrived);
    tick().await;
    let row = home.row("Payroll");
    let more = one(&row, ".ambre-home-more");
    assert_eq!(more.get_attribute("tabindex").as_deref(), Some("-1"));
    assert_eq!(
        count(
            &row,
            "a[href]:not([tabindex='-1']), button:not([tabindex='-1'])"
        ),
        1
    );
    let menu_open = || count(&home.root, ".ambre-home-rowmenu[role=menu]") == 1;
    let close = || {
        home.root
            .query_selector(".ambre-home-menu-scrim")
            .unwrap()
            .map(|s| click(&s))
    };

    click(&more);
    tick().await;
    assert!(menu_open(), "More opens no menu");
    close();
    tick().await;
    assert!(!menu_open());

    let right = web_sys::PointerEvent::new_with_event_init_dict("contextmenu", &{
        let init = web_sys::PointerEventInit::new();
        init.set_bubbles(true);
        init.set_cancelable(true);
        init
    })
    .unwrap();
    one(&row, ".ambre-home-name")
        .dispatch_event(&right)
        .unwrap();
    tick().await;
    assert!(menu_open(), "a right click opens no menu");
    assert!(right.default_prevented(), "the browser menu shows too");
    close();
    tick().await;

    press(&one(&row, ".ambre-home-name"), "F10", false, true);
    tick().await;
    assert!(menu_open(), "Shift+F10 opens no menu");
    close();
    tick().await;

    let touch = web_sys::PointerEventInit::new();
    touch.set_pointer_type("touch");
    touch.set_bubbles(true);
    let down = web_sys::PointerEvent::new_with_event_init_dict("pointerdown", &touch).unwrap();
    one(&row, ".ambre-home-name").dispatch_event(&down).unwrap();
    sleep(LONG_PRESS.to_timer_i32() + 100).await;
    assert!(menu_open(), "a long press opens no menu");
    home.root.remove();
}

/// `CHROME-026`: the menu of a row takes the focus, and the keys drive
/// it: End, a first letter, Enter to choose, Escape to close.
#[wasm_bindgen_test]
async fn the_row_menu_is_operable_by_keyboard_alone() {
    let owner = Owner::new();
    owner.set();
    let home = mount(three(), Listing::Arrived);
    tick().await;
    let name = one(&home.row("Payroll"), ".ambre-home-name");
    press(&name, "F10", false, true);
    tick().await;
    let menu = one(&home.root, ".ambre-home-rowmenu[role=menu]");
    let item = |class: &str| one(&menu, &format!(".{class}"));
    let focused = || document().active_element();
    assert_eq!(
        focused(),
        Some(item("ambre-home-open")),
        "the menu took the focus"
    );
    press(&menu, "End", false, false);
    assert_eq!(
        focused(),
        Some(item("ambre-home-delete")),
        "End jumped to the last"
    );
    press(&menu, "Home", false, false);
    press(&menu, "r", false, false);
    assert_eq!(
        focused(),
        Some(item("ambre-home-rename")),
        "the letter found Rename"
    );
    press(&menu, "Enter", false, false);
    tick().await;
    assert_eq!(
        count(&home.root, ".ambre-home-rowmenu"),
        0,
        "Enter left the menu open"
    );
    assert_eq!(
        count(&home.root, ".ambre-home-rename-field"),
        1,
        "Enter chose nothing"
    );

    press(
        &one(&home.row("Old budget"), ".ambre-home-name"),
        "F10",
        false,
        true,
    );
    tick().await;
    press(
        &one(&home.root, ".ambre-home-rowmenu"),
        "Escape",
        false,
        false,
    );
    tick().await;
    assert_eq!(
        count(&home.root, ".ambre-home-rowmenu"),
        0,
        "Escape left the menu open"
    );
    home.root.remove();
}

/// `CHROME-518`, `CHROME-663`: the menu of a row offers Delete to the owner
/// alone, and Rename to the owner and an editor alone. Every member is
/// offered Duplicate.
#[wasm_bindgen_test]
async fn the_row_menu_offers_what_the_role_allows() {
    let owner = Owner::new();
    owner.set();
    let someone = Id::<User>::mint();
    let docs = vec![
        doc(Some("Mine"), DocType::Prose, 1_000, Role::Owner),
        shared("Edited", Role::Editor, someone),
        shared("Viewed", Role::Viewer, someone),
    ];
    let home = mount(docs, Listing::Arrived);
    tick().await;
    for (name, expected) in [("Mine", (1, 1)), ("Edited", (1, 0)), ("Viewed", (0, 0))] {
        click(&one(&home.row(name), ".ambre-home-more"));
        tick().await;
        assert_eq!(
            (
                count(&home.root, ".ambre-home-rowmenu .ambre-home-rename"),
                count(&home.root, ".ambre-home-rowmenu .ambre-home-delete")
            ),
            expected,
            "{name}"
        );
        let copies = count(&home.root, ".ambre-home-rowmenu .ambre-home-duplicate");
        assert_eq!(copies, 1, "{name}");
    }
    home.root.remove();
}

/// `CHROME-540`: the menu of a row offers Leave to a member who does not
/// own its document, and to the owner never. Leave asks first, in the dialog
/// of every departure, which reads the members and names the document. Only
/// its confirmation sends the departure. Offline, Leave waits for the network.
#[wasm_bindgen_test]
async fn a_member_leaves_a_shared_document_from_its_row() {
    let owner = Owner::new();
    owner.set();
    let someone = Id::<User>::mint();
    let edited = shared("Edited", Role::Editor, someone);
    let left = edited.document_id;
    let docs = vec![
        doc(Some("Mine"), DocType::Prose, 1_000, Role::Owner),
        edited,
        shared("Viewed", Role::Viewer, someone),
    ];
    let home = mount(docs, Listing::Arrived);
    home.wiring.me.set(Some(Id::<User>::mint()));
    tick().await;
    let leave = || count(&home.root, ".ambre-home-rowmenu .ambre-home-leave");
    for (name, expected) in [("Mine", 0), ("Edited", 1), ("Viewed", 1)] {
        click(&one(&home.row(name), ".ambre-home-more"));
        tick().await;
        assert_eq!(leave(), expected, "{name}");
    }
    assert_eq!(
        texts(&home.root, ".ambre-home-menu-note"),
        ["You can view this document: an editor renames it."]
    );
    let departures = |sent: Vec<LogicCommand>| -> Vec<Id<Document>> {
        sent.into_iter()
            .filter_map(|c| match c {
                LogicCommand::Rest {
                    cmd: RestCommand::LeaveDocument { document_id },
                    ..
                } => Some(document_id),
                _ => None,
            })
            .collect()
    };
    // The press reads the members of that document, and their answer brings
    // the question.
    let ask = || async {
        let _ = home.sent();
        click(&one(&home.row("Edited"), ".ambre-home-more"));
        tick().await;
        click(&one(&home.root, ".ambre-home-rowmenu .ambre-home-leave"));
        tick().await;
        let asked = home.sent().into_iter().find_map(|c| match c {
            LogicCommand::Rest {
                id,
                cmd: RestCommand::ListDocumentMembers { document_id },
            } if document_id == left => Some(id),
            _ => None,
        });
        home.departures.hear(&ambre_logic::app::UiEvent::Rest {
            id: Some(asked.expect("the members are read first")),
            evt: ambre_bus::RestEvent::DocumentMembers {
                document_id: left,
                members: owner_list(someone, "Bob"),
            },
        });
        tick().await;
        one(&home.root, "dialog.ambre-confirm-dialog[open]")
            .dyn_into::<web_sys::HtmlDialogElement>()
            .unwrap()
    };

    let dialog = ask().await;
    assert_eq!(
        one(&dialog, "h3").text_content().as_deref(),
        Some("Leave Edited?"),
        "the confirmation names the document"
    );
    assert_eq!(
        one(&dialog, "p b").text_content().as_deref(),
        Some("Only an owner can invite you back.")
    );
    assert!(
        departures(home.sent()).is_empty(),
        "Leave sent before the confirmation"
    );
    click(&one(&dialog, ".ambre-btn-secondary"));
    tick().await;
    assert!(!dialog.open(), "Cancel leaves the confirmation open");
    assert!(
        departures(home.sent()).is_empty(),
        "Cancel sent the departure"
    );

    let dialog = ask().await;
    assert_eq!(
        one(&dialog, ".ambre-btn-danger").text_content().as_deref(),
        Some("Leave document")
    );
    click(&one(&dialog, ".ambre-btn-danger"));
    tick().await;
    let (asked, sent): (Vec<_>, Vec<_>) = home
        .sent()
        .into_iter()
        .filter_map(|c| match c {
            LogicCommand::Rest {
                id,
                cmd: RestCommand::LeaveDocument { document_id },
            } => Some((id, document_id)),
            _ => None,
        })
        .unzip();
    assert_eq!(sent, [left], "one departure, of that document");
    home.departures.hear(&ambre_logic::app::UiEvent::Rest {
        id: Some(asked[0]),
        evt: ambre_bus::RestEvent::DocumentLeft { document_id: left },
    });
    tick().await;
    assert!(!dialog.open(), "the answer closes the dialog");

    web_sys::window()
        .unwrap()
        .dispatch_event(&web_sys::Event::new("offline").unwrap())
        .unwrap();
    tick().await;
    click(&one(&home.row("Edited"), ".ambre-home-more"));
    tick().await;
    assert!(one(&home.root, ".ambre-home-rowmenu .ambre-home-leave").has_attribute("disabled"));
    assert_eq!(
        texts(&home.root, ".ambre-home-menu-note"),
        ["Offline: a rename, a copy, a delete and a leave wait for the network."]
    );
    web_sys::window()
        .unwrap()
        .dispatch_event(&web_sys::Event::new("online").unwrap())
        .unwrap();
    tick().await;
    home.root.remove();
}

/// `CHROME-036`, `CHROME-079`: a row shows the decrypted name, and an
/// unnamed document the placeholder, never an identifier or its kind.
#[wasm_bindgen_test]
async fn a_row_shows_the_name_or_the_placeholder() {
    let owner = Owner::new();
    owner.set();
    let docs = vec![
        doc(Some("Budget 2026"), DocType::Trame, 1_000, Role::Owner),
        doc(None, DocType::Trame, 2_000, Role::Owner),
    ];
    let home = mount(docs, Listing::Arrived);
    tick().await;
    assert_eq!(
        texts(&home.root, ".ambre-home-name"),
        ["Budget 2026", "Untitled"]
    );
    assert_eq!(
        count(&home.root, ".ambre-home-name .ambre-home-untitled"),
        1
    );
    for &kind in DocType::creatable() {
        assert_ne!("Untitled", kind.generic_label(), "never the kind's word");
    }
    home.root.remove();
}

/// `SYNC-178`: a rename past the name cap is refused with a toast, sends
/// nothing and leaves the field open. Shortened, it goes.
#[wasm_bindgen_test]
async fn a_rename_past_the_cap_is_refused_and_a_short_one_goes() {
    let owner = Owner::new();
    owner.set();
    let home = mount(three(), Listing::Arrived);
    tick().await;
    let _ = home.sent();
    click(&one(&home.row("Payroll"), ".ambre-home-more"));
    tick().await;
    click(&one(&home.root, ".ambre-home-rowmenu .ambre-home-rename"));
    tick().await;
    let field: web_sys::HtmlInputElement = one(&home.root, ".ambre-home-rename-field")
        .dyn_into()
        .unwrap();
    field.set_value(&"a".repeat(ambre_core::NAME_MAX_CHARS + 1));
    press(&field, "Enter", false, false);
    tick().await;
    assert!(home.sent().is_empty(), "nothing leaves");
    let toast = texts(&home.root, ".ambre-toast").concat();
    assert!(toast.contains(ambre_core::NAME_TOO_LONG), "{toast}");
    assert_eq!(
        count(&home.root, ".ambre-home-rename-field"),
        1,
        "the field stays open"
    );
    field.set_value("Salaries");
    press(&field, "Enter", false, false);
    tick().await;
    assert!(matches!(
        home.sent().as_slice(),
        [LogicCommand::Rest { cmd: RestCommand::RenameDocument { name, .. }, .. }]
            if name.as_str() == "Salaries"
    ));
    home.root.remove();
}

/// `CHROME-118`, `CHROME-119`, `CHROME-120`, `CHROME-122`, `CHROME-124`,
/// `CHROME-521`, `CHROME-522`. The list shows its bands under their
/// headings. A query keeps the names that contain it in those bands, each
/// with its match marked. A query that answers nothing says so, and says
/// that the search reads the names alone. No keystroke leaves the page.
#[wasm_bindgen_test]
async fn a_search_filters_the_bands_marks_the_match_and_sends_nothing() {
    let owner = Owner::new();
    owner.set();
    let home = mount(three(), Listing::Arrived);
    tick().await;
    let _ = home.sent();
    assert_eq!(texts(&home.root, ".ambre-home-band"), ["Past day", "Older"]);
    assert_eq!(
        texts(&home.root, ".ambre-home-name"),
        ["Budget 2026", "Payroll", "Old budget"]
    );
    home.query("BUDGET");
    tick().await;
    assert_eq!(
        texts(&home.root, ".ambre-home-name"),
        ["Budget 2026", "Old budget"]
    );
    assert_eq!(texts(&home.root, ".ambre-home-band"), ["Past day", "Older"]);
    assert_eq!(
        texts(&home.root, ".ambre-home-name mark"),
        ["Budget", "budget"]
    );
    home.query("roadmap");
    tick().await;
    assert!(texts(&home.root, ".ambre-home-name").is_empty());
    let nores = texts(&home.root, ".ambre-home-nores").concat();
    assert!(
        nores.contains("No document name contains \"roadmap\"."),
        "{nores}"
    );
    assert!(
        nores.contains("The search reads the names alone."),
        "{nores}"
    );
    assert!(
        !nores.contains("Create your first document"),
        "the invitation of an empty list"
    );
    assert!(home.sent().is_empty(), "a search sends nothing");
    home.root.remove();
}

/// `CHROME-123`, `CHROME-125`: the search field carries an accessible name
/// inside a search landmark, the count a query lists is announced, and
/// Escape empties the query.
#[wasm_bindgen_test]
async fn the_search_field_is_named_announces_its_count_and_clears_on_escape() {
    let owner = Owner::new();
    owner.set();
    let home = mount(three(), Listing::Arrived);
    tick().await;
    let field = one(&home.root, ".ambre-home-search-input");
    assert_eq!(
        field.get_attribute("aria-label").as_deref(),
        Some("Search documents")
    );
    assert_eq!(
        field
            .closest("[role=search]")
            .unwrap()
            .map(|l| l.class_name())
            .as_deref(),
        Some("ambre-home-search")
    );
    let status = one(&home.root, ".ambre-home-status[role=status]");
    assert_eq!(status.text_content().as_deref(), Some(""));
    home.query("budget");
    tick().await;
    assert_eq!(status.text_content().as_deref(), Some("2 documents"));
    home.query("payroll");
    tick().await;
    assert_eq!(status.text_content().as_deref(), Some("1 document"));
    press(&field, "Escape", false, false);
    tick().await;
    assert_eq!(
        field
            .dyn_ref::<web_sys::HtmlInputElement>()
            .unwrap()
            .value(),
        ""
    );
    assert_eq!(count(&home.root, ".ambre-home-row"), 3);
    assert_eq!(status.text_content().as_deref(), Some(""));
    home.root.remove();
}

/// The clock of the page, in milliseconds.
fn page_ms() -> f64 {
    web_sys::window().unwrap().performance().unwrap().now()
}

/// Wait for the next frame of the page: the callback the browser runs
/// before it paints.
async fn next_frame() {
    let next = js_sys::Promise::new(&mut |resolve, _| {
        web_sys::window()
            .unwrap()
            .request_animation_frame(&resolve)
            .unwrap();
    });
    wasm_bindgen_futures::JsFuture::from(next).await.unwrap();
}

/// `CHROME-580`, and the figure the home search row reads. A list of 2 000
/// documents, the list of a member after a year (`ambre-spec-budgets.md`
/// section 1). One key typed in the empty field updates the rows and their
/// marks before the next frame paints. The test prints the time from the
/// input to the layout of that frame. It asserts none: a time on a shared
/// runner moves by tens of percent (`ambre-spec-testing.md` section 2).
#[wasm_bindgen_test]
async fn one_key_over_a_long_list_updates_it_before_the_next_frame() {
    const LISTED: u64 = 2000;
    const WORDS: [&str; 8] = [
        "Budget", "Roadmap", "Payroll", "Meeting", "Release", "Board", "Plan", "Review",
    ];
    let owner = Owner::new();
    owner.set();
    let kinds = DocType::creatable();
    let names: Vec<String> = (0..LISTED as usize)
        .map(|i| {
            let first = WORDS[i % WORDS.len()];
            let second = WORDS[i / WORDS.len() % WORDS.len()];
            format!("{first} {second} {i:04}")
        })
        .collect();
    // The relay lists by its last write, the most recent first: one write
    // every thirty minutes covers 41 days, so each band holds rows.
    let docs: Vec<DocItem> = names
        .iter()
        .zip(0..LISTED)
        .map(|(name, i)| {
            let kind = kinds[i as usize % kinds.len()];
            doc(Some(name), kind, (i + 1) * 1_800_000, Role::Owner)
        })
        .collect();
    let home = mount(docs, Listing::Arrived);
    tick().await;
    next_frame().await;
    assert_eq!(count(&home.root, ".ambre-home-row"), LISTED as u32);
    let _ = home.sent();
    let kept = names
        .iter()
        .filter(|n| n.to_lowercase().contains('e'))
        .count() as u32;
    assert!(kept > (LISTED / 2) as u32 && kept < LISTED as u32);

    let started = page_ms();
    home.query("e");
    next_frame().await;
    // Reading a size lays the page out, so the figure holds the layout of
    // the frame and not only the change of the nodes.
    let _ = home
        .root
        .dyn_ref::<web_sys::HtmlElement>()
        .unwrap()
        .offset_height();
    let elapsed = page_ms() - started;

    assert_eq!(count(&home.root, ".ambre-home-row"), kept);
    assert_eq!(count(&home.root, ".ambre-home-name mark"), kept);
    assert!(home.sent().is_empty(), "a search sends nothing");
    console_log!("home search, one key over {LISTED} documents to the next frame: {elapsed:.1} ms");
    home.root.remove();
}

/// `CHROME-523`: a query lists from every document, whichever view shows.
#[wasm_bindgen_test]
async fn a_query_lists_from_every_document_in_the_shared_view() {
    let owner = Owner::new();
    owner.set();
    let mut docs = three();
    docs.push(DocItem {
        updated_at: Some(Instant::<Relayed>::new(
            js_sys::Date::now() as u64 - 9_000_000,
        )),
        ..shared("Budget shared", Role::Viewer, Id::<User>::mint())
    });
    let home = mount(docs, Listing::Arrived);
    tick().await;
    let views = home
        .root
        .query_selector_all(".ambre-home-side button.ambre-home-nav")
        .unwrap();
    click(&views.item(1).unwrap().dyn_into().unwrap());
    tick().await;
    assert_eq!(texts(&home.root, ".ambre-home-name"), ["Budget shared"]);
    home.query("budget");
    tick().await;
    assert_eq!(
        texts(&home.root, ".ambre-home-name"),
        ["Budget 2026", "Budget shared", "Old budget"]
    );
    home.root.remove();
}

/// `CHROME-519`: a home with no document shows each creatable kind with
/// what it makes, and the open of a file. One line says what the relay
/// cannot read.
#[wasm_bindgen_test]
async fn a_home_with_no_document_shows_the_kinds_the_file_and_the_guarantee() {
    let owner = Owner::new();
    owner.set();
    let home = mount(Vec::new(), Listing::Arrived);
    tick().await;
    let kinds = home.root.query_selector_all(".ambre-home-kind").unwrap();
    assert_eq!(kinds.length() as usize, DocType::creatable().len());
    for (i, &kind) in DocType::creatable().iter().enumerate() {
        let card: web_sys::Element = kinds.item(i as u32).unwrap().dyn_into().unwrap();
        assert_eq!(
            card.get_attribute("data-kind").as_deref(),
            Some(kind.as_str())
        );
        assert_eq!(texts(&card, "span:not(.ambre-home-tile)"), [purpose(kind)]);
        assert!(!purpose(kind).is_empty());
    }
    click(&one(&home.root, ".ambre-home-alt-file"));
    tick().await;
    assert_eq!(home.files.get_untracked(), 1);
    let zk = texts(&home.root, ".ambre-home-zk").concat();
    assert!(zk.contains("can read none of them"), "{zk}");
    assert_eq!(count(&home.root, ".ambre-home-row"), 0);
    home.root.remove();
}

/// `CHROME-748`: on a phone, no control of a home with no document covers a
/// text, at the top of the page or at its end.
#[wasm_bindgen_test]
async fn nothing_covers_the_guarantee_of_an_empty_home_on_a_phone() {
    let owner = Owner::new();
    owner.set();
    let phone = Frame::new(390, ambre_canvas::Theme::Light, Vec::new()).await;
    let main = phone.find(".ambre-home-main");
    let words = phone.find(".ambre-home-zk > span");
    // The heights of the phones in use, less the bars of their browser.
    for tall in (560..=900).step_by(20) {
        let size = format!("width:390px;height:{tall}px;border:0");
        phone.frame.set_attribute("style", &size).unwrap();
        for end in [0, main.scroll_height()] {
            main.set_scroll_top(end);
            let at = words.get_bounding_client_rect();
            let within = main.get_bounding_client_rect();
            for step in 0..32 {
                let x = at.left() + at.width() * (f64::from(step % 8) + 0.5) / 8.0;
                let y = at.top() + at.height() * (f64::from(step / 8) + 0.5) / 4.0;
                if y >= within.bottom() {
                    continue;
                }
                let seen = phone.inner.element_from_point(x as f32, y as f32);
                let covered = seen.is_some_and(|seen| seen.closest("button").unwrap().is_some());
                assert!(!covered, "a button covers the words at {tall} px");
            }
        }
    }
}

/// `CHROME-520`: until the first listing arrives, the list shows
/// placeholder rows, and the creation controls work.
#[wasm_bindgen_test]
async fn until_the_first_listing_placeholders_show_and_creation_works() {
    let owner = Owner::new();
    owner.set();
    let home = mount(Vec::new(), Listing::Waiting);
    tick().await;
    assert_eq!(count(&home.root, ".ambre-home-skel"), 7);
    assert_eq!(
        count(&home.root, ".ambre-home-kind"),
        0,
        "the first launch before the listing"
    );
    let status = texts(&home.root, ".ambre-home-status");
    assert_eq!(status, ["Loading your documents..."]);
    click(&one(
        &home.root,
        ".ambre-home-create .ambre-home-create-btn",
    ));
    tick().await;
    assert_eq!(home.created.get_untracked(), [DocType::creatable()[0]]);
    home.wiring.state.listed.set(Listing::Arrived);
    home.docs.set(three());
    tick().await;
    assert_eq!(count(&home.root, ".ambre-home-skel"), 0);
    assert_eq!(count(&home.root, ".ambre-home-row"), 3);
    home.root.remove();
}

/// `CHROME-535`: the list holds a row for each document it lists, the
/// rows off screen included.
#[wasm_bindgen_test]
async fn every_listed_document_has_a_row_in_the_page() {
    let owner = Owner::new();
    owner.set();
    let docs: Vec<DocItem> = (0..300_u64)
        .map(|i| {
            doc(
                Some(&format!("Doc {i}")),
                DocType::Prose,
                i * 600_000,
                Role::Owner,
            )
        })
        .collect();
    let home = mount(docs, Listing::Arrived);
    tick().await;
    assert_eq!(count(&home.root, ".ambre-home-row"), 300);
    home.root.remove();
}

/// `CHROME-526`: on a phone, the creation button over the tab bar opens a
/// sheet of the creatable kinds and of the open of a file.
#[wasm_bindgen_test]
async fn the_creation_button_opens_a_sheet_of_the_kinds_and_the_file() {
    let owner = Owner::new();
    owner.set();
    let home = mount(three(), Listing::Arrived);
    tick().await;
    let sheet = one(&home.root, "dialog.ambre-home-sheet");
    let dialog: web_sys::HtmlDialogElement = sheet.clone().dyn_into().unwrap();
    assert!(!dialog.open(), "the sheet shows before the press");
    assert_eq!(dialog.get_attribute("aria-label").as_deref(), Some("New"));
    click(&one(&home.root, ".ambre-home-fab"));
    tick().await;
    assert!(dialog.open(), "the button opens no sheet");
    let kinds: Vec<String> = DocType::creatable()
        .iter()
        .map(|k| k.as_str().to_owned())
        .collect();
    let shown: Vec<String> = {
        let nodes = sheet.query_selector_all(".ambre-home-sheet-kind").unwrap();
        (0..nodes.length())
            .filter_map(|i| nodes.item(i)?.dyn_into::<web_sys::Element>().ok())
            .filter_map(|e| e.get_attribute("data-kind"))
            .collect()
    };
    assert_eq!(shown, kinds);
    assert_eq!(count(&sheet, ".ambre-home-sheet-file"), 1);
    click(&one(&sheet, ".ambre-home-sheet-kind"));
    tick().await;
    assert_eq!(home.created.get_untracked(), [DocType::creatable()[0]]);
    assert!(!dialog.open(), "the sheet stays open");
    home.root.remove();
}

/// A space of the user and one of its channels, as the relay lists them.
fn one_space() -> (Id<Space>, Id<Channel>, ambre_murmure::message::UiEvent) {
    let space = Id::<Space>::mint();
    let channel = Id::<Channel>::mint();
    let listing = ambre_murmure::message::UiEvent::MemberChannels {
        channels: vec![MemberChannel {
            channel_id: channel,
            place: ChannelPlace::Public(space),
            members: None,
        }],
        spaces: vec![space, Id::<Space>::mint()],
        names: Vec::new(),
        peers: Vec::new(),
    };
    (space, channel, listing)
}

/// `CHROME-524`, `CHROME-541`, `CHROME-542`, `CHROME-543`: the navigation
/// lists the spaces of the user under Murmure, each a link to Murmure on
/// that space. A space shows one dot, with no count, once the activity
/// answer holds something past the read cursor of one of its channels.
/// The mark reads that answer alone: it opens no document.
#[wasm_bindgen_test]
async fn a_space_links_to_murmure_and_shows_one_dot_from_the_activity_answer() {
    let owner = Owner::new();
    owner.set();
    let home = mount(three(), Listing::Arrived);
    let murmure = home.wiring.murmure;
    let (space, channel, listing) = one_space();
    let _ = murmure.absorb(&listing);
    tick().await;
    let spaces = home
        .root
        .query_selector_all(".ambre-home-side .ambre-home-space")
        .unwrap();
    assert_eq!(spaces.length(), 2, "the spaces of the user");
    let first: web_sys::Element = spaces.item(0).unwrap().dyn_into().unwrap();
    assert_eq!(
        first.get_attribute("href"),
        Some(crate::route::doc_path(
            DocType::Murmure,
            space.document_id()
        ))
    );
    assert_eq!(
        count(&home.root, ".ambre-home-udot"),
        0,
        "a dot before the answer"
    );

    let answer = ambre_murmure::message::UiEvent::ChannelActivity {
        channels: vec![ChannelActivity {
            channel_id: channel,
            active: ambre_bus::Activity::Active,
            unread: Some(Count::<Unread>::new(7)),
            mentions: None,
        }],
    };
    let asked = murmure.absorb(&answer);
    tick().await;
    assert!(asked.is_empty(), "the mark asked for {asked:?}");
    let dots = home
        .root
        .query_selector_all(".ambre-home-side .ambre-home-udot")
        .unwrap();
    assert_eq!(dots.length(), 1, "one dot on the space of the channel");
    let marked = one(&home.root, ".ambre-home-side .ambre-home-unread");
    assert_eq!(marked.get_attribute("href"), first.get_attribute("href"));
    assert!(
        !marked.text_content().unwrap_or_default().contains('7'),
        "a count"
    );
    assert_eq!(dots.item(0).unwrap().text_content().as_deref(), Some(""));
    home.root.remove();
}

/// `CHROME-586`, then `CHROME-531`, `CHROME-584`, `CHROME-532`,
/// `CHROME-484`, `CHROME-488`, `CHROME-533` and `CHROME-585`. With no
/// limit the home shows no space, no expiry and no notice.
///
/// Under a cap and a retention, the foot gives the space, its meter and
/// the rule. The
/// avatar menu gives the same space. Each row gives its expiry. One line
/// names each document inside the window. Past the cap, the foot turns
/// to the danger colour, and one line says a change stays on this device.
#[wasm_bindgen_test]
async fn the_home_shows_the_limits_the_relay_answers_and_none_without() {
    let owner = Owner::new();
    owner.set();
    let now = js_sys::Date::now() as u64;
    let day = 86_400_000_u64;
    let mut docs = three();
    docs[1].expires_at = Some(Instant::<Relayed>::new(now + 3 * day - 60_000));
    docs[2].expires_at = Some(Instant::<Relayed>::new(now + 20 * day));
    let home = mount(docs, Listing::Arrived);
    tick().await;
    for none in [
        ".ambre-home-foot",
        ".ambre-home-chip",
        ".ambre-home-notice-soon",
        ".ambre-home-notice-full",
        ".ambre-home-pfoot",
    ] {
        assert_eq!(count(&home.root, none), 0, "{none} with no limit");
    }

    let space = |stored: u64| ambre_bus::StorageUse {
        cap: Count::<ambre_core::Octets>::new(200_000_000),
        stored: Count::<ambre_core::Octets>::new(stored),
    };
    home.wiring.state.limits.set(ambre_bus::InstanceLimits {
        cap: Some(space(38_000_000)),
        retention: Some(ambre_core::TimeSpan::<ambre_core::Sec>::new(30 * 86_400)),
    });
    tick().await;
    assert_eq!(
        texts(&home.root, ".ambre-home-foot > div"),
        [
            "Storage: 38\u{a0}MB of 200\u{a0}MB used",
            "",
            "162\u{a0}MB left.",
            "This instance deletes a document 30 days after its creation."
        ]
    );
    let meter = one(&home.root, ".ambre-home-foot [role=meter]");
    assert_eq!(meter.get_attribute("aria-valuenow").as_deref(), Some("38"));
    assert_eq!(meter.get_attribute("aria-valuemax").as_deref(), Some("200"));
    assert_eq!(
        texts(&home.row("Payroll"), ".ambre-home-chip"),
        ["Deleted in 3 days"]
    );
    assert_eq!(count(&home.row("Payroll"), ".ambre-home-chip-soon"), 1);
    let kept = texts(&home.row("Budget 2026"), ".ambre-home-chip");
    assert!(kept[0].starts_with("Kept until "), "{kept:?}");
    assert_eq!(count(&home.row("Old budget"), ".ambre-home-chip"), 0);
    assert_eq!(
        texts(&home.root, ".ambre-home-notice-soon > div"),
        [
            "Deleted within 7 days: Payroll (3 days). Export a document from its Ambre menu to keep a copy."
        ]
    );
    click(&one(
        &home.root,
        ".ambre-account-menu .ambre-header-menu-button",
    ));
    tick().await;
    assert_eq!(
        texts(&home.root, ".ambre-menu-who + hr + .ambre-menu-space"),
        ["Storage: 38\u{a0}MB of 200\u{a0}MB used, 162\u{a0}MB left"]
    );

    home.wiring
        .state
        .limits
        .update(|l| l.cap = Some(space(200_000_000)));
    tick().await;
    assert_eq!(
        count(&home.root, ".ambre-home-foot.ambre-home-foot-full"),
        1
    );
    assert_eq!(
        count(&home.root, ".ambre-menu-space.ambre-menu-space-full"),
        1
    );
    let full = texts(&home.root, ".ambre-home-notice-full > div");
    assert!(
        full[0].starts_with("Storage full: your account uses 200\u{a0}MB of 200\u{a0}MB."),
        "{full:?}"
    );
    home.root.remove();
}

/// `CHROME-577`, `CHROME-578`. While the browser reports no network, the
/// header shows the offline state. The menu of a row then shows Rename and
/// Delete unavailable, and says that they wait for the network.
#[wasm_bindgen_test]
async fn offline_the_header_says_so_and_a_rename_or_a_delete_waits() {
    let owner = Owner::new();
    owner.set();
    let docs = three();
    let held = docs
        .iter()
        .find(|d| d.name.as_ref().is_some_and(|n| n.as_str() == "Payroll"))
        .unwrap()
        .document_id;
    let home = mount(docs, Listing::Arrived);
    // This device holds a copy of Payroll, so its row opens offline
    // (`CHROME-529`).
    home.wiring.state.copies.set([held].into_iter().collect());
    tick().await;
    let window = web_sys::window().unwrap();
    window
        .dispatch_event(&web_sys::Event::new("offline").unwrap())
        .unwrap();
    tick().await;
    assert_eq!(
        texts(&home.root, ".ambre-home-top .ambre-home-offline"),
        ["Offline"]
    );
    click(&one(&home.row("Payroll"), ".ambre-home-more"));
    tick().await;
    for entry in [
        ".ambre-home-rename",
        ".ambre-home-duplicate",
        ".ambre-home-delete",
    ] {
        assert!(one(&home.root, &format!(".ambre-home-rowmenu {entry}")).has_attribute("disabled"));
    }
    assert!(!one(&home.root, ".ambre-home-rowmenu .ambre-home-open").has_attribute("disabled"));
    assert_eq!(
        texts(&home.root, ".ambre-home-menu-note"),
        ["Offline: a rename, a copy, a delete and a leave wait for the network."]
    );
    window
        .dispatch_event(&web_sys::Event::new("online").unwrap())
        .unwrap();
    tick().await;
    assert_eq!(count(&home.root, ".ambre-home-top .ambre-home-offline"), 0);
    home.root.remove();
}

/// `CHROME-528`, `CHROME-530`. While the link of the session is down,
/// the header and the notice show the offline state, though the browser
/// reports a network. The menu of a row then shows Rename and Delete
/// unavailable, and says that they wait for the network. Before the first
/// report, and once the link is back, the home shows none of it.
#[wasm_bindgen_test]
async fn a_link_down_shows_the_offline_state_and_a_rename_or_a_delete_waits() {
    let owner = Owner::new();
    owner.set();
    let docs = three();
    let held = docs
        .iter()
        .find(|d| d.name.as_ref().is_some_and(|n| n.as_str() == "Payroll"))
        .unwrap()
        .document_id;
    let home = mount(docs, Listing::Arrived);
    // This device holds a copy of Payroll, so its row opens offline
    // (`CHROME-529`).
    home.wiring.state.copies.set([held].into_iter().collect());
    tick().await;
    assert_eq!(count(&home.root, ".ambre-home-top .ambre-home-offline"), 0);
    home.wiring.state.relay.set(Some(LinkState::Connected));
    tick().await;
    assert_eq!(count(&home.root, ".ambre-home-top .ambre-home-offline"), 0);

    home.wiring.state.relay.set(Some(LinkState::Disconnected));
    tick().await;
    assert_eq!(
        texts(&home.root, ".ambre-home-top .ambre-home-offline"),
        ["Offline"]
    );
    assert_eq!(count(&home.root, ".ambre-home-notice-off"), 1);
    click(&one(&home.row("Payroll"), ".ambre-home-more"));
    tick().await;
    for entry in [
        ".ambre-home-rename",
        ".ambre-home-duplicate",
        ".ambre-home-delete",
    ] {
        assert!(one(&home.root, &format!(".ambre-home-rowmenu {entry}")).has_attribute("disabled"));
    }
    assert!(!one(&home.root, ".ambre-home-rowmenu .ambre-home-open").has_attribute("disabled"));
    assert_eq!(
        texts(&home.root, ".ambre-home-menu-note"),
        ["Offline: a rename, a copy, a delete and a leave wait for the network."]
    );

    home.wiring.state.relay.set(Some(LinkState::Connected));
    tick().await;
    assert_eq!(count(&home.root, ".ambre-home-top .ambre-home-offline"), 0);
    assert_eq!(count(&home.root, ".ambre-home-notice-off"), 0);
    home.root.remove();
}

/// `CHROME-529`. Given a link down, a row whose document this device
/// holds no copy of says that it needs the network. Its text and its
/// accessible name say it, and a press on its name opens nothing. Its
/// menu holds both opens unavailable. A row this device holds keeps its
/// last write. Once the link is back, no row needs
/// the network.
#[wasm_bindgen_test]
async fn with_the_link_down_a_row_with_no_copy_needs_the_network_and_opens_nothing() {
    let owner = Owner::new();
    owner.set();
    let docs = three();
    let held = docs
        .iter()
        .find(|d| d.name.as_ref().is_some_and(|n| n.as_str() == "Payroll"))
        .unwrap()
        .document_id;
    let home = mount(docs, Listing::Arrived);
    home.wiring.state.copies.set([held].into_iter().collect());
    tick().await;
    assert_eq!(count(&home.root, ".ambre-home-away"), 0, "the link is up");

    home.wiring.state.relay.set(Some(LinkState::Disconnected));
    tick().await;
    let away = home.row("Old budget");
    assert!(away.class_list().contains("ambre-home-away"));
    assert_eq!(texts(&away, ".ambre-home-edited"), ["Needs the network"]);
    let name = one(&away, ".ambre-home-name");
    assert!(
        name.get_attribute("aria-label")
            .unwrap_or_default()
            .ends_with(", needs the network"),
        "{:?}",
        name.get_attribute("aria-label")
    );
    let kept = home.row("Payroll");
    assert!(!kept.class_list().contains("ambre-home-away"));
    assert_ne!(texts(&kept, ".ambre-home-edited"), ["Needs the network"]);

    let location = web_sys::window().unwrap().location();
    let before = location.pathname().unwrap();
    let press = web_sys::PointerEventInit::new();
    press.set_bubbles(true);
    press.set_cancelable(true);
    let event = web_sys::PointerEvent::new_with_event_init_dict("click", &press).unwrap();
    let followed = name.dispatch_event(&event).unwrap();
    tick().await;
    assert!(!followed, "the browser followed the link");
    assert_eq!(
        location.pathname().unwrap(),
        before,
        "the press opened the document"
    );

    // Its menu holds both opens unavailable, under the note of the
    // network.
    click(&one(&away, ".ambre-home-more"));
    tick().await;
    for entry in [".ambre-home-open", ".ambre-home-open-tab"] {
        assert!(
            one(&home.root, &format!(".ambre-home-rowmenu {entry}")).has_attribute("disabled"),
            "{entry} stays live"
        );
    }
    assert_eq!(
        texts(&home.root, ".ambre-home-menu-note"),
        ["Offline: a rename, a copy, a delete and a leave wait for the network."]
    );

    home.wiring.state.relay.set(Some(LinkState::Connected));
    tick().await;
    assert_eq!(count(&home.root, ".ambre-home-away"), 0);
    home.root.remove();
}

// -- The stylesheet, in a frame of a set width and theme -----------------

const STYLES: &str = include_str!("../../styles.css");

/// The home mounted in a frame `width` pixels wide, in `theme`.
struct Frame {
    frame: web_sys::HtmlIFrameElement,
    inner: web_sys::Document,
    _handle: Box<dyn std::any::Any>,
}

impl Frame {
    async fn new(width: u32, theme: ambre_canvas::Theme, docs: Vec<DocItem>) -> Self {
        let frame: web_sys::HtmlIFrameElement = document()
            .create_element("iframe")
            .unwrap()
            .dyn_into()
            .unwrap();
        frame
            .set_attribute("style", &format!("width:{width}px;height:700px;border:0"))
            .unwrap();
        document().body().unwrap().append_child(&frame).unwrap();
        let inner = frame.content_document().unwrap();
        for css in [ambre_canvas::theme::THEME_CSS, STYLES] {
            let sheet = inner.create_element("style").unwrap();
            sheet.set_text_content(Some(css));
            inner.head().unwrap().append_child(&sheet).unwrap();
        }
        let fill = inner.create_element("style").unwrap();
        fill.set_text_content(Some("html,body{margin:0;height:100%}"));
        inner.head().unwrap().append_child(&fill).unwrap();
        if theme == ambre_canvas::Theme::Dark {
            inner
                .document_element()
                .unwrap()
                .set_attribute("data-theme", "dark")
                .unwrap();
        }
        let (tx, _rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
            ambre_bus::conduit::ChannelSlots,
        >::of::<64>());
        let props = HomeProps {
            docs: RwSignal::new(docs),
            username: RwSignal::new(None),
            booted: DocType::Prose,
            toasts: Toasts::new(),
            keys: crate::account::KeysSignals::new(),
            wiring: {
                let wiring = HomeWiring::detached();
                wiring.state.listed.set(Listing::Arrived);
                wiring
            },
            open_file: Callback::new(|()| {}),
            create: Callback::new(|_| {}),
        };
        let outbox = ShellOutbox::new(tx);
        let handle = mount_to(inner.body().unwrap(), move || {
            view! {
                <leptos_router::components::Router>
                    {home_view(props, outbox)}
                </leptos_router::components::Router>
            }
        });
        tick().await;
        // Each measure reads the laid out fonts, never a fallback.
        fonts_ready(&inner).await;
        // A row skips its content until the second frame
        // (`content-visibility`), and its text then reads empty.
        next_frame().await;
        next_frame().await;
        Self {
            frame,
            inner,
            _handle: Box::new(handle),
        }
    }

    fn find(&self, selector: &str) -> web_sys::Element {
        self.inner
            .query_selector(selector)
            .unwrap()
            .unwrap_or_else(|| panic!("no `{selector}` in the frame"))
    }

    fn style(&self, selector: &str, property: &str) -> String {
        self.inner
            .default_view()
            .unwrap()
            .get_computed_style(&self.find(selector))
            .unwrap()
            .unwrap()
            .get_property_value(property)
            .unwrap()
    }

    fn rect(&self, selector: &str) -> web_sys::DomRect {
        self.find(selector).get_bounding_client_rect()
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        self.frame.remove();
    }
}

/// The colour a computed `rgb(r, g, b)` names, or the `color(srgb r g b)`
/// a `color-mix` computes to.
fn rgb(css: &str) -> ambre_core::Rgb {
    if let Some(srgb) = css.strip_prefix("color(srgb ") {
        let channels: Vec<u8> = srgb
            .trim_end_matches(')')
            .split_whitespace()
            .take(3)
            .map(|c| {
                (c.parse::<f64>()
                    .unwrap_or_else(|_| panic!("not a colour: {css}"))
                    * 255.0)
                    .round() as u8
            })
            .collect();
        return ambre_core::Rgb::from_channels(channels[0], channels[1], channels[2]);
    }
    let channels: Vec<u8> = css
        .trim_start_matches("rgba(")
        .trim_start_matches("rgb(")
        .trim_end_matches(')')
        .split(',')
        .take(3)
        .map(|c| {
            c.trim()
                .parse()
                .unwrap_or_else(|_| panic!("not a colour: {css}"))
        })
        .collect();
    ambre_core::Rgb::from_channels(channels[0], channels[1], channels[2])
}

/// A shared and an unnamed document, so every kind of row text shows.
fn every_text() -> Vec<DocItem> {
    let mut docs = three();
    docs.push(doc(None, DocType::Trame, 5_000, Role::Owner));
    docs.push(shared("Letter", Role::Editor, Id::<User>::mint()));
    docs
}

/// `CHROME-525`, `CHROME-527`. On a phone, a tab bar on the bottom edge
/// holds the documents, the shared documents and Murmure. A row takes two
/// lines, the name then the rest. A desktop shows the navigation column
/// and no tab bar.
#[wasm_bindgen_test]
async fn a_phone_lays_out_a_tab_bar_and_rows_of_two_lines() {
    let owner = Owner::new();
    owner.set();
    let phone = Frame::new(390, ambre_canvas::Theme::Light, three()).await;
    assert_eq!(phone.style(".ambre-home-tabbar", "display"), "grid");
    assert_eq!(phone.style(".ambre-home-side", "display"), "none");
    let bar = phone.rect(".ambre-home-tabbar");
    let height = phone.inner.document_element().unwrap().client_height() as f64;
    assert!(
        (bar.bottom() - height).abs() < 1.0,
        "the bar sits at {} of {height}",
        bar.bottom()
    );
    let tabs: Vec<String> = {
        let nodes = phone
            .find(".ambre-home-tabbar")
            .query_selector_all("button")
            .unwrap();
        (0..nodes.length())
            .filter_map(|i| nodes.item(i)?.text_content())
            .map(|t| t.trim().to_owned())
            .collect()
    };
    assert_eq!(tabs, ["Documents", "Shared", "Murmure"]);
    let name = phone.rect(".ambre-home-row .ambre-home-name");
    let rest = phone.rect(".ambre-home-row .ambre-home-edited");
    assert!(
        rest.top() >= name.bottom() - 1.0,
        "one line: {} {}",
        rest.top(),
        name.bottom()
    );
    assert_eq!(phone.style(".ambre-home-fab", "display"), "grid");
    drop(phone);

    let desktop = Frame::new(1100, ambre_canvas::Theme::Light, three()).await;
    assert_eq!(desktop.style(".ambre-home-tabbar", "display"), "none");
    assert_eq!(desktop.style(".ambre-home-fab", "display"), "none");
    assert_eq!(desktop.style(".ambre-home-side", "display"), "flex");
    let name = desktop.rect(".ambre-home-row .ambre-home-name");
    let rest = desktop.rect(".ambre-home-row .ambre-home-edited");
    assert!(rest.top() < name.bottom(), "a desktop row takes one line");
    assert_eq!(desktop.rect(".ambre-home-row").height(), 44.0);
}

/// `CHROME-536`, `CHROME-537`. In both themes, the text of a row and of a
/// band heading holds 4.5:1 on the list and on a lit row. A kind tile
/// takes no accent.
#[wasm_bindgen_test]
async fn the_rows_read_at_four_and_a_half_to_one_and_no_tile_takes_the_accent() {
    let owner = Owner::new();
    owner.set();
    for theme in [ambre_canvas::Theme::Light, ambre_canvas::Theme::Dark] {
        let frame = Frame::new(1100, theme, every_text()).await;
        let grounds = [
            rgb(&frame.style(".ambre-home", "background-color")),
            rgb(&frame.style(".ambre-home-side", "background-color")),
        ];
        for text in [
            ".ambre-home-name",
            ".ambre-home-untitled",
            ".ambre-home-band",
            ".ambre-home-edited",
            ".ambre-home-sharing",
            ".ambre-home-owner",
            ".ambre-home-alone",
        ] {
            let ink = rgb(&frame.style(text, "color"));
            for ground in grounds {
                let ratio = ink.contrast(ground);
                assert!(ratio >= 4.5, "{theme:?} {text}: {ratio:.2}");
            }
        }
        let accent = rgb(&frame.style(".ambre-home-fab", "background-color"));
        let tiles = frame.inner.query_selector_all(".ambre-home-tile").unwrap();
        assert!(tiles.length() > 0);
        for i in 0..tiles.length() {
            let tile: web_sys::Element = tiles.item(i).unwrap().dyn_into().unwrap();
            let style = frame
                .inner
                .default_view()
                .unwrap()
                .get_computed_style(&tile)
                .unwrap()
                .unwrap();
            for property in ["color", "background-color", "border-top-color"] {
                let value = rgb(&style.get_property_value(property).unwrap());
                assert_ne!(
                    value, accent,
                    "{theme:?} a tile takes the accent as {property}"
                );
            }
        }
    }
}

/// `CHROME-587`: a first listing that failed shows a notice that names
/// the failure and offers Retry, and no placeholder row. A listing that
/// fails after one arrived keeps the list.
#[wasm_bindgen_test]
async fn a_failed_first_listing_shows_its_failure_and_retry_never_placeholders() {
    let owner = Owner::new();
    owner.set();
    let failure = ambre_core::ApiFailure::NoAnswer;
    let home = mount(Vec::new(), Listing::Waiting.failed(failure));
    tick().await;
    assert_eq!(count(&home.root, ".ambre-home-skel"), 0);
    let alert = one(&home.root, ".ambre-home-list-failed[role=alert]");
    let shown = alert.text_content().unwrap_or_default();
    assert!(shown.contains("Your documents did not load"), "{shown}");
    assert!(
        shown.contains(&ambre_chrome::commands::failure::api(&failure)),
        "{shown}"
    );
    assert_eq!(count(&alert, ".ambre-home-retry"), 1);
    assert_eq!(texts(&home.root, ".ambre-home-status"), [""]);
    assert_eq!(
        Listing::Arrived.failed(failure),
        Listing::Arrived,
        "a list that arrived stays"
    );
    home.root.remove();
}

/// `CHROME-590`, `CHROME-591`: Retry asks the listing once, and nothing
/// else, then shows the placeholder rows until the listing answers. The
/// creation row stays usable throughout.
#[wasm_bindgen_test]
async fn retry_asks_the_listing_alone_and_waits_on_placeholders() {
    let owner = Owner::new();
    owner.set();
    let home = mount(
        Vec::new(),
        Listing::Failed(ambre_core::ApiFailure::NoAnswer),
    );
    tick().await;
    let _ = home.sent();
    click(&one(&home.root, ".ambre-home-retry"));
    tick().await;
    let sent = home.sent();
    assert!(
        matches!(
            sent.as_slice(),
            [LogicCommand::Rest {
                cmd: RestCommand::ListDocuments,
                ..
            }]
        ),
        "{} commands",
        sent.len()
    );
    assert_eq!(home.wiring.state.listed.get_untracked(), Listing::Waiting);
    assert_eq!(count(&home.root, ".ambre-home-skel"), 7);
    assert_eq!(count(&home.root, ".ambre-home-list-failed"), 0);
    click(&one(
        &home.root,
        ".ambre-home-create .ambre-home-create-btn",
    ));
    tick().await;
    assert_eq!(home.created.get_untracked(), [DocType::creatable()[0]]);
    home.root.remove();
}

// -- The rows and the menus beside the mockup -------------------------------

/// A press on `selector` in the frame. Its node belongs to the realm of
/// the frame, so no cast to a type of the outer page checks it.
fn click_in(frame: &Frame, selector: &str) {
    frame
        .find(selector)
        .unchecked_ref::<web_sys::HtmlElement>()
        .click();
}

/// The colour the frame computes for `token`, read through a probe that
/// paints its text with it.
fn token(frame: &Frame, token: &str) -> ambre_core::Rgb {
    let probe = frame.inner.create_element("span").unwrap();
    probe
        .set_attribute("style", &format!("color:var({token})"))
        .unwrap();
    frame.inner.body().unwrap().append_child(&probe).unwrap();
    let value = frame
        .inner
        .default_view()
        .unwrap()
        .get_computed_style(&probe)
        .unwrap()
        .unwrap()
        .get_property_value("color")
        .unwrap();
    probe.remove();
    rgb(&value)
}

/// `CHROME-607`. On a phone, the second line of a row shows the fields
/// that hold a word. One separator stands between two, and none at an
/// end. A document the user alone holds reads its kind and its last write
/// alone.
#[wasm_bindgen_test]
async fn a_phone_row_separates_the_fields_it_shows_and_ends_on_none() {
    let owner = Owner::new();
    owner.set();
    let mut docs = three();
    let mut team = doc(Some("Team plan"), DocType::Prose, 9_000, Role::Owner);
    team.member_count = Count::<Members>::new(3);
    docs.push(team);
    docs.push(shared("Letter", Role::Editor, Id::<User>::mint()));
    let phone = Frame::new(390, ambre_canvas::Theme::Light, docs).await;
    let view = phone.inner.default_view().unwrap();
    let lines = phone.inner.query_selector_all(".ambre-home-line2").unwrap();
    assert_eq!(lines.length(), 5);
    let mut read = Vec::new();
    for i in 0..lines.length() {
        let line: web_sys::Element = lines.item(i).unwrap().unchecked_into();
        let parts = line.children();
        let mut shown: Vec<(f64, String, String)> = (0..parts.length())
            .filter_map(|j| parts.item(j))
            .filter(|part| part.get_bounding_client_rect().width() > 0.0)
            .map(|part| {
                let before = view
                    .get_computed_style_with_pseudo_elt(&part, "::before")
                    .unwrap()
                    .unwrap()
                    .get_property_value("content")
                    .unwrap();
                let text = part
                    .unchecked_ref::<web_sys::HtmlElement>()
                    .inner_text()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                (part.get_bounding_client_rect().left(), before, text)
            })
            .collect();
        shown.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (at, (_, before, text)) in shown.iter().enumerate() {
            assert!(!text.is_empty(), "row {i}: a shown field holds no word");
            let separated = before.contains('\u{b7}');
            assert_eq!(separated, at > 0, "row {i}, field {at} `{text}`: {before}");
        }
        read.push(
            shown
                .into_iter()
                .map(|(_, _, text)| text)
                .collect::<Vec<_>>(),
        );
    }
    let alone = read
        .iter()
        .find(|line| line.first().is_some_and(|kind| kind == "Spreadsheet"))
        .unwrap();
    assert_eq!(alone.len(), 2, "{alone:?}");
    assert!(
        read.iter()
            .any(|line| line.iter().any(|t| t == "3 members")),
        "{read:?}"
    );
}

/// `CHROME-608`. On a phone, the second line of a row sits right under the
/// name, the two lines centred in the row.
#[wasm_bindgen_test]
async fn a_phone_row_stacks_its_two_lines_with_no_gap() {
    let owner = Owner::new();
    owner.set();
    let phone = Frame::new(390, ambre_canvas::Theme::Light, three()).await;
    let row = phone.rect(".ambre-home-row");
    let name = phone.rect(".ambre-home-row .ambre-home-name");
    let line = phone.rect(".ambre-home-row .ambre-home-line2");
    assert!(
        (line.top() - name.bottom()).abs() < 1.0,
        "the second line sits {} px under the name, whose line is {} px",
        line.top() - name.top(),
        name.height()
    );
    let above = name.top() - row.top();
    let below = row.bottom() - line.bottom();
    assert!((above - below).abs() <= 2.0, "{above} over, {below} under");
    assert_eq!(row.height(), 60.0, "a row of two lines");
}

/// `CHROME-609`, `CHROME-610`. The Ambre menu of the home shows `Ctrl+/`
/// beside Keyboard shortcuts, in a key cap, and `Ctrl+/` opens the list
/// of the shortcuts.
#[wasm_bindgen_test]
async fn the_ambre_menu_shows_ctrl_slash_and_the_chord_opens_the_shortcuts() {
    let owner = Owner::new();
    owner.set();
    let home = mount(three(), Listing::Arrived);
    tick().await;
    click(&one(&home.root, ".ambre-brand .ambre-header-menu-button"));
    tick().await;
    assert_eq!(
        texts(&home.root, ".ambre-menu-shortcuts > kbd.ambre-kbd"),
        ["Ctrl+/"]
    );
    click(&one(&home.root, ".ambre-brand .ambre-header-menu-button"));
    tick().await;
    let dialog: web_sys::HtmlDialogElement = one(&home.root, "dialog.ambre-shortcuts")
        .dyn_into()
        .unwrap();
    assert!(!dialog.open());
    press(&web_sys::window().unwrap(), "/", true, false);
    tick().await;
    assert!(dialog.open(), "Ctrl+/ opens no list of the shortcuts");
    home.root.remove();
}

/// `CHROME-611`. In both themes, Ambre home reads as the current page of
/// the Ambre menu: its text and its icon take the accent.
#[wasm_bindgen_test]
async fn ambre_home_reads_as_the_current_page_in_the_accent() {
    let owner = Owner::new();
    owner.set();
    for theme in [ambre_canvas::Theme::Light, ambre_canvas::Theme::Dark] {
        let frame = Frame::new(1100, theme, three()).await;
        click_in(&frame, ".ambre-brand .ambre-header-menu-button");
        tick().await;
        let accent = token(&frame, "--accent-text");
        let entry = rgb(&frame.style(".ambre-home-entry", "color"));
        assert_eq!(entry, accent, "{theme:?}: Ambre home");
        let icon = rgb(&frame.style(".ambre-home-entry > svg", "color"));
        assert_eq!(icon, accent, "{theme:?}: its icon");
        assert_ne!(
            rgb(&frame.style(".ambre-menu-import", "color")),
            accent,
            "{theme:?}: every entry takes the accent"
        );
    }
}

/// `CHROME-612`. In both themes, Delete and Leave read in the danger
/// colour, in the popover of a desktop and in the sheet of a phone.
#[wasm_bindgen_test]
async fn delete_and_leave_read_in_the_danger_colour() {
    let owner = Owner::new();
    owner.set();
    for theme in [ambre_canvas::Theme::Light, ambre_canvas::Theme::Dark] {
        for width in [1100, 390] {
            let mut docs = three();
            docs.push(shared("Letter", Role::Editor, Id::<User>::mint()));
            let frame = Frame::new(width, theme, docs).await;
            let danger = token(&frame, "--error");
            for (name, entry) in [
                ("Payroll", ".ambre-home-delete"),
                ("Letter", ".ambre-home-leave"),
            ] {
                let rows = frame.inner.query_selector_all(".ambre-home-row").unwrap();
                let row: web_sys::Element = (0..rows.length())
                    .filter_map(|i| rows.item(i))
                    .map(|r| r.unchecked_into::<web_sys::Element>())
                    .find(|r| {
                        r.query_selector(".ambre-home-name")
                            .unwrap()
                            .and_then(|n| n.text_content())
                            .is_some_and(|t| t == name)
                    })
                    .unwrap_or_else(|| panic!("no row named {name}"));
                row.query_selector(".ambre-home-more")
                    .unwrap()
                    .unwrap()
                    .unchecked_ref::<web_sys::HtmlElement>()
                    .click();
                tick().await;
                let ink = rgb(&frame.style(entry, "color"));
                assert_eq!(ink, danger, "{theme:?} {width} px: {entry}");
                click_in(&frame, ".ambre-home-menu-scrim");
                tick().await;
            }
        }
    }
}

/// `CHROME-613`. On a phone, the sheet of a row and the New sheet show a
/// grab bar and a close button. A press on the close button closes the
/// sheet.
#[wasm_bindgen_test]
async fn a_phone_sheet_of_the_home_shows_a_grab_bar_and_a_close_button() {
    let owner = Owner::new();
    owner.set();
    let phone = Frame::new(390, ambre_canvas::Theme::Light, three()).await;
    click_in(&phone, ".ambre-home-more");
    tick().await;
    assert_eq!(
        phone.style(".ambre-home-rowmenu > .ambre-sheet-grab", "display"),
        "block"
    );
    assert!(
        phone
            .rect(".ambre-home-rowmenu > .ambre-sheet-grab")
            .width()
            > 0.0
    );
    assert!(
        phone
            .rect(".ambre-home-rowmenu .ambre-home-sheet-close")
            .width()
            > 0.0
    );
    click_in(&phone, ".ambre-home-rowmenu .ambre-home-sheet-close");
    tick().await;
    assert!(
        phone
            .inner
            .query_selector(".ambre-home-rowmenu")
            .unwrap()
            .is_none(),
        "the close button leaves the sheet open"
    );
    click_in(&phone, ".ambre-home-fab");
    tick().await;
    assert_eq!(
        phone.style(".ambre-home-sheet .ambre-sheet-grab", "display"),
        "block"
    );
    assert!(
        phone
            .rect(".ambre-home-sheet .ambre-home-sheet-close")
            .width()
            > 0.0
    );
    drop(phone);

    let desktop = Frame::new(1100, ambre_canvas::Theme::Light, three()).await;
    click_in(&desktop, ".ambre-home-more");
    tick().await;
    assert_eq!(
        desktop.style(".ambre-home-rowmenu > .ambre-sheet-grab", "display"),
        "none",
        "a popover shows a grab bar"
    );
}

/// `CHROME-614`. While a query searches, the navigation marks no view of
/// the list current; a cleared query marks the view again.
#[wasm_bindgen_test]
async fn a_query_marks_no_view_of_the_navigation() {
    let owner = Owner::new();
    owner.set();
    let home = mount(three(), Listing::Arrived);
    tick().await;
    let marked = |home: &Mounted| {
        texts(
            &home.root,
            ".ambre-home-side button.ambre-home-nav[aria-current=page] > span:not(.ambre-home-count)",
        )
    };
    assert_eq!(marked(&home), ["Documents"]);
    home.query("bud");
    tick().await;
    assert!(marked(&home).is_empty(), "{:?}", marked(&home));
    home.query("");
    tick().await;
    assert_eq!(marked(&home), ["Documents"]);
    home.root.remove();
}

/// `CHROME-742`: a button the home fills with a colour keeps the ink its
/// class sets on that colour, in both themes.
#[wasm_bindgen_test]
async fn a_filled_button_of_the_home_keeps_its_own_ink() {
    let owner = Owner::new();
    owner.set();
    for theme in [ambre_canvas::Theme::Light, ambre_canvas::Theme::Dark] {
        let phone = Frame::new(390, theme, three()).await;
        // The button of a confirmation, which shows on a question alone, and
        // the ink each button must read in.
        phone
            .find(".ambre-home")
            .insert_adjacent_html(
                "beforeend",
                "<button class='ambre-btn-danger'>Leave</button>\
                 <i class='on-accent' style='color: var(--on-accent)'></i>\
                 <i class='on-error' style='color: var(--bg)'></i>",
            )
            .unwrap();
        for (button, ink) in [
            (".ambre-home-fab", ".on-accent"),
            (".ambre-btn-danger", ".on-error"),
        ] {
            let want = phone.style(ink, "color");
            assert_eq!(phone.style(button, "color"), want, "{button} {theme:?}");
        }
    }
}

/// `CHROME-623`, `CHROME-624`: the account button of the home is 30 px tall
/// and round around its avatar. The More button of a row and the open of a
/// file read in the muted ink. A creation button sets its words at weight
/// 500 in a corner of 10 px, and so does the More button of a phone row.
#[wasm_bindgen_test]
async fn the_account_row_and_creation_buttons_take_the_look_of_the_mockup() {
    let owner = Owner::new();
    owner.set();
    let desktop = Frame::new(1300, ambre_canvas::Theme::Light, three()).await;
    let account = desktop.rect(".ambre-account-menu .ambre-header-menu-button");
    assert_eq!((account.width(), account.height()), (40.0, 30.0));
    assert_eq!(
        desktop.style(
            ".ambre-account-menu .ambre-header-menu-button",
            "border-radius"
        ),
        "999px"
    );
    let muted = desktop.style(".ambre-home-mcount", "color");
    for control in [
        ".ambre-home-row .ambre-home-more",
        ".ambre-home-create-file",
    ] {
        assert_eq!(desktop.style(control, "color"), muted, "{control}");
    }
    assert_eq!(
        desktop.style(".ambre-home-create-btn", "font-weight"),
        "500"
    );
    assert_eq!(
        desktop.style(".ambre-home-create-btn", "border-radius"),
        "10px"
    );
    assert_eq!(
        desktop.style(".ambre-home-row .ambre-home-more", "border-radius"),
        "8px"
    );
    drop(desktop);

    let phone = Frame::new(390, ambre_canvas::Theme::Light, three()).await;
    let more = ".ambre-home-row .ambre-home-more";
    assert_eq!(phone.style(more, "border-radius"), "10px");
    assert_eq!(
        phone.style(more, "color"),
        phone.style(".ambre-home-mcount", "color")
    );
}

/// The trash and the copies, over the helpers of this file.
#[path = "trash_tests.rs"]
mod trash;
