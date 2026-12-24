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

fn storage() -> web_sys::Storage {
    web_sys::window().unwrap().local_storage().unwrap().unwrap()
}

/// The look of a board bound with `kept` on the device, its writes handed
/// back.
async fn bound(
    kept: Option<&str>,
    account: RwSignal<Option<UserSettings>>,
) -> (
    RwSignal<BoardLook>,
    ambre_bus::conduit::Receiver<ambre_logic::app::LogicCommand>,
) {
    match kept {
        Some(word) => storage().set_item(SNAP_KEY.as_str(), word).unwrap(),
        None => storage().remove_item(SNAP_KEY.as_str()).unwrap(),
    }
    let (tx, rx) = ambre_bus::conduit::local(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<8>(),
    );
    let outbox = crate::outbox::ShellOutbox::new(tx);
    let board = owned(move || {
        let board = RwSignal::new(BoardLook::default());
        bind_snap(board, account, outbox);
        board
    })
    .await;
    (board, rx)
}

/// What the view does each frame: adopt the kept snap and clear it.
async fn frame(board: RwSignal<BoardLook>) {
    board.update(|look| {
        if let Some(snap) = look.kept.take() {
            look.snap = snap;
        }
    });
    leptos::task::tick().await;
}

fn changes(
    rx: &ambre_bus::conduit::Receiver<ambre_logic::app::LogicCommand>,
) -> Vec<SettingChange> {
    rx.try_iter()
        .filter_map(|command| match command {
            ambre_logic::app::LogicCommand::ChangeSetting { change } => Some(change),
            _ => None,
        })
        .collect()
}

/// `TOILE-UI-434`: before the account answers, the view takes the snap the
/// device kept, and a device that kept none snaps off. The boot writes
/// nothing, and the old value of the view never reaches the device.
#[wasm_bindgen_test]
async fn a_board_boots_with_the_snap_the_device_kept() {
    let (fresh, _rx) = bound(None, RwSignal::new(None)).await;
    assert_eq!(fresh.get_untracked().kept, Some(SnapToGrid::Off));
    let (kept, rx) = bound(Some("on"), RwSignal::new(None)).await;
    assert_eq!(kept.get_untracked().kept, Some(SnapToGrid::On));
    assert_eq!(
        storage().get_item(SNAP_KEY.as_str()).unwrap().as_deref(),
        Some("on"),
        "the view's old value is not kept"
    );
    frame(kept).await;
    assert_eq!(kept.get_untracked().snap, SnapToGrid::On);
    assert!(changes(&rx).is_empty(), "the boot writes nothing");
}

/// `TOILE-UI-434`, `SETTINGS-069`, `SETTINGS-080`: the snap follows the account once it
/// answers. A press reaches the account and the device, and a value of the
/// account is never written back.
#[wasm_bindgen_test]
async fn the_snap_follows_the_account() {
    let account = RwSignal::new(None);
    let (board, rx) = bound(Some("off"), account).await;
    frame(board).await;
    board.update(|look| look.snap = SnapToGrid::On);
    leptos::task::tick().await;
    assert_eq!(
        changes(&rx),
        vec![SettingChange::ToileSnap(SnapToGrid::On)],
        "a press before the account answers leaves too"
    );
    account.set(Some(UserSettings {
        toile_snap: SnapToGrid::On,
        ..UserSettings::default()
    }));
    leptos::task::tick().await;
    assert_eq!(board.get_untracked().kept, Some(SnapToGrid::On));
    frame(board).await;
    assert!(changes(&rx).is_empty(), "the account is not written back");
    board.update(|look| look.snap = look.snap.toggled());
    leptos::task::tick().await;
    assert_eq!(
        changes(&rx),
        vec![SettingChange::ToileSnap(SnapToGrid::Off)]
    );
    assert_eq!(
        storage().get_item(SNAP_KEY.as_str()).unwrap().as_deref(),
        Some("off")
    );
}
