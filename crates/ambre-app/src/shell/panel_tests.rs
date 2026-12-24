use super::*;
use wasm_bindgen_test::wasm_bindgen_test;

/// Run `f` inside a mounted view, which starts the executor the effects
/// run on, then let the effects write.
async fn owned<T: 'static>(f: impl FnOnce() -> T + 'static) -> T {
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let put = slot.clone();
    let doc = web_sys::window().unwrap().document().unwrap();
    let host = doc.create_element("div").unwrap();
    doc.body().unwrap().append_child(&host).unwrap();
    let host: web_sys::HtmlElement = leptos::wasm_bindgen::JsCast::dyn_into(host).unwrap();
    leptos::mount::mount_to(host, move || {
        *put.borrow_mut() = Some(f());
    })
    .forget();
    leptos::task::tick().await;
    slot.borrow_mut().take().unwrap()
}

/// The prefs of `kind` on a page whose account has not answered, its
/// writes dropped.
fn prefs(kind: DocType) -> PanelPrefs {
    let (tx, rx) = ambre_bus::conduit::local(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<8>(),
    );
    std::mem::forget(rx);
    panel_prefs(
        kind,
        RwSignal::new(None),
        crate::outbox::ShellOutbox::new(tx),
    )
}

/// `SETTINGS-041`, `SETTINGS-080`: the side and the fold follow the account once it
/// answers. A change of the person reaches the account, and a value of
/// the account is never written back.
#[wasm_bindgen_test]
async fn the_side_and_the_fold_follow_the_account() {
    clear();
    let (tx, rx) = ambre_bus::conduit::local(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<8>(),
    );
    let account = RwSignal::new(None);
    let outbox = crate::outbox::ShellOutbox::new(tx);
    let trame = owned(move || panel_prefs(DocType::Trame, account, outbox)).await;
    let changes = || -> Vec<SettingChange> {
        rx.try_iter()
            .filter_map(|command| match command {
                ambre_logic::app::LogicCommand::ChangeSetting { change } => Some(change),
                _ => None,
            })
            .collect()
    };
    assert!(changes().is_empty(), "the boot writes nothing");
    trame.side.set(DockSide::Left);
    leptos::task::tick().await;
    assert_eq!(
        changes(),
        vec![SettingChange::PanelSide(PanelSide::Left)],
        "a change before the account answers leaves too"
    );
    trame.fold.set(Fold::Rail);
    leptos::task::tick().await;
    assert_eq!(
        changes(),
        vec![SettingChange::PanelFold(
            PanelApplication::Trame,
            PanelFold::Folded
        )]
    );
    trame.fold.set(Fold::Open);
    leptos::task::tick().await;
    assert_eq!(changes().len(), 1);
    account.set(Some(UserSettings {
        panel_fold_trame: PanelFold::Folded,
        ..UserSettings::default()
    }));
    leptos::task::tick().await;
    assert_eq!(trame.side.get_untracked(), DockSide::Right);
    assert_eq!(trame.fold.get_untracked(), Fold::Rail);
    assert!(changes().is_empty(), "the account is not written back");
    trame.fold.set(Fold::Open);
    leptos::task::tick().await;
    assert_eq!(
        changes(),
        vec![SettingChange::PanelFold(
            PanelApplication::Trame,
            PanelFold::Open
        )]
    );
}

/// The fold of the Murmure sidebar follows the account once it answers (the Murmure layout
/// spec). A
/// press of the person reaches the account, and a value of the account is never written
/// back.
#[wasm_bindgen_test]
async fn the_sidebar_fold_follows_the_account() {
    let (tx, rx) = ambre_bus::conduit::local(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<8>(),
    );
    let account = RwSignal::new(None);
    let outbox = crate::outbox::ShellOutbox::new(tx);
    let open = owned(move || sidebar_fold(account, outbox)).await;
    let changes = || -> Vec<SettingChange> {
        rx.try_iter()
            .filter_map(|command| match command {
                ambre_logic::app::LogicCommand::ChangeSetting { change } => Some(change),
                _ => None,
            })
            .collect()
    };
    assert_eq!(open.get_untracked(), ambre_chrome::Openness::Open);
    assert!(changes().is_empty(), "the boot writes nothing");
    open.set(ambre_chrome::Openness::Closed);
    leptos::task::tick().await;
    assert_eq!(
        changes(),
        vec![SettingChange::SidebarFold(SidebarFold::Folded)],
        "a press before the account answers leaves too"
    );
    account.set(Some(UserSettings {
        sidebar_fold: SidebarFold::Folded,
        ..UserSettings::default()
    }));
    leptos::task::tick().await;
    assert_eq!(open.get_untracked(), ambre_chrome::Openness::Closed);
    assert!(changes().is_empty(), "the account is not written back");
    open.set(ambre_chrome::Openness::Open);
    leptos::task::tick().await;
    assert_eq!(
        changes(),
        vec![SettingChange::SidebarFold(SidebarFold::Open)]
    );
}

fn clear() {
    let s = web_sys::window().unwrap().local_storage().unwrap().unwrap();
    for key in [SIDE_KEY, WIDTH_KEY] {
        s.remove_item(key.as_str()).unwrap();
    }
    for kind in [DocType::Prose, DocType::Trame, DocType::Toile] {
        s.remove_item(fold_key(kind).as_str()).unwrap();
    }
}

#[wasm_bindgen_test]
async fn the_side_is_one_setting_for_the_three_applications() {
    clear();
    let prose = owned(|| prefs(DocType::Prose)).await;
    assert_eq!(
        prose.side.get_untracked(),
        DockSide::Right,
        "the right by default"
    );
    prose.side.set(DockSide::Left);
    leptos::task::tick().await;
    for kind in [DocType::Trame, DocType::Toile] {
        let other = owned(move || prefs(kind)).await;
        assert_eq!(other.side.get_untracked(), DockSide::Left);
    }
}

#[wasm_bindgen_test]
async fn a_fold_in_one_application_leaves_the_others_open() {
    clear();
    let trame = owned(|| prefs(DocType::Trame)).await;
    trame.fold.set(Fold::Rail);
    leptos::task::tick().await;
    for kind in [DocType::Prose, DocType::Toile] {
        let other = owned(move || prefs(kind)).await;
        assert_eq!(other.fold.get_untracked(), Fold::Open);
    }
}

#[wasm_bindgen_test]
async fn the_panel_opens_as_it_was_last_left_in_that_application() {
    clear();
    let first = owned(|| prefs(DocType::Toile)).await;
    first.fold.set(Fold::Rail);
    first
        .width
        .set(PanelWidth::clamped(ambre_core::Px::<ambre_core::Css>::new(
            420.0,
        )));
    leptos::task::tick().await;
    let again = owned(|| prefs(DocType::Toile)).await;
    assert_eq!(again.fold.get_untracked(), Fold::Rail);
    assert_eq!(again.width.get_untracked(), first.width.get_untracked());
    again.fold.set(Fold::Open);
    leptos::task::tick().await;
    let third = owned(|| prefs(DocType::Toile)).await;
    assert_eq!(third.fold.get_untracked(), Fold::Open);
}
