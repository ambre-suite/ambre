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

/// The ruler of a page bound with `kept` on the device, its writes
/// handed back.
async fn bound(
    kept: Option<&str>,
    account: RwSignal<Option<UserSettings>>,
) -> (
    RwSignal<RulerShown>,
    ambre_bus::conduit::Receiver<ambre_logic::app::LogicCommand>,
) {
    match kept {
        Some(word) => storage().set_item(RULER_KEY.as_str(), word).unwrap(),
        None => storage().remove_item(RULER_KEY.as_str()).unwrap(),
    }
    let (tx, rx) = ambre_bus::conduit::local(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<8>(),
    );
    let outbox = crate::outbox::ShellOutbox::new(tx);
    let shown = owned(move || {
        let shown = RwSignal::new(RulerShown::default());
        bind_ruler(shown, account, outbox);
        shown
    })
    .await;
    (shown, rx)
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

/// `PROSE-UI-308`: before the account answers, the page shows the ruler
/// the device kept, and a device that kept none shows no ruler.
#[wasm_bindgen_test]
async fn a_page_boots_with_the_ruler_the_device_kept() {
    let (fresh, _rx) = bound(None, RwSignal::new(None)).await;
    assert_eq!(fresh.get_untracked(), RulerShown::Hidden);
    let (kept, rx) = bound(Some("shown"), RwSignal::new(None)).await;
    assert_eq!(kept.get_untracked(), RulerShown::Shown);
    assert!(changes(&rx).is_empty(), "the boot writes nothing");
}

/// `PROSE-UI-307`, `SETTINGS-080`: the ruler follows the account once it answers. A
/// press of the person reaches the account and the device, and a value of
/// the account is never written back.
#[wasm_bindgen_test]
async fn the_ruler_follows_the_account() {
    let account = RwSignal::new(None);
    let (shown, rx) = bound(Some("hidden"), account).await;
    shown.set(RulerShown::Shown);
    leptos::task::tick().await;
    assert_eq!(
        changes(&rx),
        vec![SettingChange::ProseRuler(RulerShown::Shown)],
        "a press before the account answers leaves too"
    );
    account.set(Some(UserSettings {
        prose_ruler: RulerShown::Shown,
        ..UserSettings::default()
    }));
    leptos::task::tick().await;
    assert_eq!(shown.get_untracked(), RulerShown::Shown);
    assert!(changes(&rx).is_empty(), "the account is not written back");
    shown.update(|ruler| *ruler = ruler.toggled());
    leptos::task::tick().await;
    assert_eq!(
        changes(&rx),
        vec![SettingChange::ProseRuler(RulerShown::Hidden)]
    );
    assert_eq!(
        storage().get_item(RULER_KEY.as_str()).unwrap().as_deref(),
        Some("hidden")
    );
}

/// The formatting marks of a page bound with `kept` on the device, its
/// writes handed back.
async fn bound_marks(
    kept: Option<&str>,
    account: RwSignal<Option<UserSettings>>,
) -> (
    RwSignal<FormattingMarks>,
    ambre_bus::conduit::Receiver<ambre_logic::app::LogicCommand>,
) {
    match kept {
        Some(word) => storage().set_item(MARKS_KEY.as_str(), word).unwrap(),
        None => storage().remove_item(MARKS_KEY.as_str()).unwrap(),
    }
    let (tx, rx) = ambre_bus::conduit::local(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<8>(),
    );
    let outbox = crate::outbox::ShellOutbox::new(tx);
    let shown = owned(move || {
        let shown = RwSignal::new(FormattingMarks::default());
        bind_marks(shown, account, outbox);
        shown
    })
    .await;
    (shown, rx)
}

/// `SETTINGS-085`, `SETTINGS-086`: a sign inserted before the account answers
/// goes before the ones it holds, and the list then follows the account. This
/// device keeps none of them.
#[wasm_bindgen_test]
async fn the_last_signs_follow_the_account() {
    let signs = |text: &str| {
        let signs = text.chars().filter_map(ambre_client_core::Sign::new);
        signs.collect::<LastSigns>()
    };
    let held = |prose_signs| {
        Some(UserSettings {
            prose_signs,
            ..UserSettings::default()
        })
    };
    let before = storage().length().unwrap();
    let account = RwSignal::new(None);
    let (tx, rx) = ambre_bus::conduit::local(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<8>(),
    );
    let outbox = crate::outbox::ShellOutbox::new(tx);
    let last = owned(move || {
        let last = RwSignal::new(LastSigns::default());
        bind_signs(last, account, outbox);
        last
    })
    .await;
    last.set(signs("x"));
    leptos::task::tick().await;
    assert!(changes(&rx).is_empty(), "the account has yet to answer");
    account.set(held(signs("ab")));
    leptos::task::tick().await;
    assert_eq!(last.get_untracked(), signs("xab"));
    assert_eq!(changes(&rx), vec![SettingChange::ProseSigns(signs("xab"))]);
    // Another device used one: the list follows, and is not written back.
    account.set(held(signs("cxab")));
    leptos::task::tick().await;
    assert_eq!(last.get_untracked(), signs("cxab"));
    assert!(changes(&rx).is_empty());
    assert_eq!(storage().length().unwrap(), before, "no word on the device");
}

/// `PROSE-UI-444`: before the account answers, the page shows the marks
/// the device kept, and a device that kept none shows no mark.
#[wasm_bindgen_test]
async fn a_page_boots_with_the_marks_the_device_kept() {
    let (fresh, _rx) = bound_marks(None, RwSignal::new(None)).await;
    assert_eq!(fresh.get_untracked(), FormattingMarks::Hidden);
    let (kept, rx) = bound_marks(Some("shown"), RwSignal::new(None)).await;
    assert_eq!(kept.get_untracked(), FormattingMarks::Shown);
    assert!(changes(&rx).is_empty(), "the boot writes nothing");
}

/// `PROSE-UI-443`, `SETTINGS-080`: the marks follow the account once it answers. A press
/// of the person reaches the account and the device, and a value of the
/// account is never written back.
#[wasm_bindgen_test]
async fn the_formatting_marks_follow_the_account() {
    let account = RwSignal::new(None);
    let (shown, rx) = bound_marks(Some("hidden"), account).await;
    shown.set(FormattingMarks::Shown);
    leptos::task::tick().await;
    assert_eq!(
        changes(&rx),
        vec![SettingChange::ProseMarks(FormattingMarks::Shown)],
        "a press before the account answers leaves too"
    );
    account.set(Some(UserSettings {
        prose_marks: FormattingMarks::Shown,
        ..UserSettings::default()
    }));
    leptos::task::tick().await;
    assert_eq!(shown.get_untracked(), FormattingMarks::Shown);
    assert!(changes(&rx).is_empty(), "the account is not written back");
    shown.update(|marks| *marks = marks.toggled());
    leptos::task::tick().await;
    assert_eq!(
        changes(&rx),
        vec![SettingChange::ProseMarks(FormattingMarks::Hidden)]
    );
    assert_eq!(
        storage().get_item(MARKS_KEY.as_str()).unwrap().as_deref(),
        Some("hidden")
    );
}

/// `PROSE-FEAT-522`: the count of a long selection never pushes a control out
/// of the bar. It is whole in a wide one.
#[wasm_bindgen_test]
async fn a_long_count_leaves_every_control_in_the_bar() {
    use crate::shell::prose_phone::styled_frame;
    for (width, whole) in [(1500, true), (1060, false), (720, false)] {
        let (frame, inner) = styled_frame(width);
        let figures = RwSignal::new(Some(StatusFigures {
            words: "18,412 of 120,480 words".to_owned(),
            characters: "108,300 of 702,650 characters".to_owned(),
            page: "page 214 of 312".to_owned(),
        }));
        let zoom = RwSignal::new(Scale::ONE);
        let signals = crate::host::ProseSignals::new();
        let handle = crate::shell::test_mount::mount_owned(inner.body().unwrap(), move || {
            view! {
                <div class="ambre-statusbar">
                    <ProseFigures figures=figures zoom=zoom signals=signals />
                </div>
            }
        });
        leptos::task::tick().await;
        let el = |selector: &str| inner.query_selector(selector).unwrap().unwrap();
        let end = el(".statusbar-zoom-btn").get_bounding_client_rect().right();
        assert!(end <= f64::from(width), "{width}: the zoom ends at {end}");
        let words = el(".stat");
        assert_eq!(
            words.scroll_width() <= words.client_width(),
            whole,
            "{width}: the words"
        );
        drop(handle);
        frame.remove();
    }
}
