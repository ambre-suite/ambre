use super::super::super::test_mount::mount_owned;
use super::super::file_menu;
use super::super::gone::{refused_card, refused_view};
use super::*;
use wasm_bindgen_test::wasm_bindgen_test;

/// One turn of the event loop, past the timers a mount schedules.
async fn settle() {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        let _ = web_sys::window()
            .expect("a window")
            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 10);
    });
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

/// `CHROME-486`, `CHROME-487`, then `CHROME-479`, `CHROME-480` and
/// `CHROME-485`.
/// Under a retention, a failed open of a listed document past its expiry
/// shows the card of its expiry and its date. A document never listed
/// names the retention among the causes. A listed document shows
/// its expiry beside the sync state, in days inside the window. With no
/// limit, the header shows none.
#[wasm_bindgen_test]
async fn the_header_and_a_failed_open_name_the_expiry() {
    let now = js_sys::Date::now() as u64;
    let day = 86_400_000_u64;
    let gone = Id::<Document>::mint();
    let open = Id::<Document>::mint();
    let item = |document_id, expires: u64| crate::landing::DocItem {
        document_id,
        doc_type: DocType::Prose,
        name: Some(ambre_core::Validated::<ambre_core::Name>::parse("Budget").unwrap()),
        updated_at: None,
        member_count: ambre_core::Count::<ambre_core::Members>::ONE,
        role: ambre_core::Role::Owner,
        owner: None,
        expires_at: Some(ambre_core::Instant::<ambre_core::Relayed>::new(expires)),
    };
    let docs = RwSignal::new(vec![
        item(gone, now - day),
        item(open, now + 3 * day - 60_000),
    ]);
    let current = RwSignal::new(Some(gone));
    let limits = RwSignal::new(ambre_bus::InstanceLimits {
        cap: None,
        retention: Some(ambre_core::TimeSpan::<ambre_core::Sec>::new(30 * 86_400)),
    });
    let gone_sig = RwSignal::new(Some(gone));
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    let _mounted = mount_owned(target, move || {
        provide_context(crate::shell::LimitsContext {
            limits,
            gone: gone_sig,
        });
        view! { {gone_card(docs, current)}{expiry_chip(docs, current)} }
    });
    let card = container
        .query_selector(".ambre-gone-card")
        .unwrap()
        .unwrap();
    let text = card.text_content().unwrap();
    assert!(text.starts_with("This document was deleted"), "{text}");
    assert!(text.contains("Budget expired on "), "{text}");

    docs.update(|list| list.retain(|d| d.document_id != gone));
    leptos::task::tick().await;
    let text = container
        .query_selector(".ambre-gone-card")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert!(text.starts_with("This document cannot be opened"), "{text}");
    assert!(
        text.contains("or it expired: this instance deletes a document 30 days"),
        "{text}"
    );

    current.set(Some(open));
    leptos::task::tick().await;
    assert!(
        container
            .query_selector(".ambre-gone-card")
            .unwrap()
            .is_none()
    );
    let chip = container
        .query_selector(".ambre-expiry.ambre-expiry-soon")
        .unwrap()
        .unwrap();
    assert_eq!(chip.text_content().unwrap(), "Deleted in 3 days");
    assert_eq!(
        container
            .query_selector(".ambre-expiry-lead")
            .unwrap()
            .unwrap()
            .text_content()
            .unwrap(),
        "Deleted in "
    );

    limits.set(ambre_bus::InstanceLimits::default());
    leptos::task::tick().await;
    assert!(container.query_selector(".ambre-expiry").unwrap().is_none());
    container.remove();
}

/// `CHROME-662`, `CHROME-668`: the page of a document in the trash shows a card in place of
/// the content. An owner reads until when it can be restored, and restores it
/// there. A member reads who deleted it, and an erased document offers nothing.
#[wasm_bindgen_test]
async fn the_page_of_a_deleted_document_shows_its_card() {
    use ambre_bus::{RestEvent, TrashAct, TrashState, TrashStay};
    let id = Id::<Document>::mint();
    let now = js_sys::Date::now() as u64;
    let home = crate::home::HomeState::new();
    let status = RwSignal::new(ChromeStatus {
        gone: Some(TrashState::InTrash),
        ..ChromeStatus::default()
    });
    assert_eq!(status.get_untracked().label(), "In the trash");
    let current = RwSignal::new(Some(id));
    let (tx, rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<16>());
    let outbox = crate::outbox::ShellOutbox::new(tx);
    let held = StoredValue::new_local(outbox.clone());
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    let _mounted = mount_owned(target, move || trash_card(home, status, current, held));
    let shown = |selector: &str| container.query_selector(selector).unwrap();
    let list = |documents| {
        let ask = crate::trash::Ask::Trash(TrashAct::List);
        let _ = crate::home::send(home.trash, &outbox, ask);
        let Some(LogicCommand::Rest { id, .. }) = rx.try_iter().last() else {
            panic!("no listing asked");
        };
        crate::home::hear(
            home,
            Toasts::new(),
            &outbox,
            &UiEvent::Rest {
                id: Some(id),
                evt: RestEvent::TrashList { documents },
            },
        );
    };
    assert!(
        shown(".ambre-gone-card").is_none(),
        "the trash of the user is not read yet"
    );
    list(vec![ambre_bus::DocumentSummary {
        document_id: id,
        doc_type: DocType::Prose,
        name: None,
        role: ambre_core::Role::Owner,
        owner: None,
        updated_at: None,
        member_count: ambre_core::Count::<ambre_core::Members>::ONE,
        expires_at: Some(ambre_core::Instant::new(now + 86_400_000)),
        trashed: Some(TrashStay {
            at: ambre_core::Instant::new(now),
            stored: None,
        }),
    }]);
    leptos::task::tick().await;
    let text = shown(".ambre-gone-card").unwrap().text_content().unwrap();
    assert!(text.starts_with("This document is in your trash"), "{text}");
    let restore = shown(".ambre-gone-card .ambre-btn-primary").unwrap();
    restore.dyn_ref::<web_sys::HtmlElement>().unwrap().click();
    assert!(rx.try_iter().any(|c| matches!(
        c,
        LogicCommand::Rest { cmd: RestCommand::Trash(TrashAct::Restore(back)), .. } if back == id
    )));

    list(Vec::new());
    leptos::task::tick().await;
    let text = shown(".ambre-gone-card").unwrap().text_content().unwrap();
    assert!(
        text.starts_with("The owner deleted this document"),
        "{text}"
    );
    assert!(shown(".ambre-btn-primary").is_none());

    status.update(|s| s.gone = Some(TrashState::Erased));
    leptos::task::tick().await;
    let text = shown(".ambre-gone-card").unwrap().text_content().unwrap();
    assert!(text.starts_with("This document was deleted"), "{text}");
    status.update(|s| s.gone = None);
    leptos::task::tick().await;
    assert!(shown(".ambre-gone-card").is_none());
    container.remove();
}

/// A palette that lists the rows of the shell, mounted open, the sink of
/// those rows, and what each row reaches (`CHROME-465` to `CHROME-469`).
struct ShellPalette {
    container: web_sys::Element,
    theme_sig: RwSignal<ambre_canvas::Theme>,
    settings_open: RwSignal<ambre_chrome::Openness>,
    homes: RwSignal<usize>,
    fold: RwSignal<ambre_chrome::Fold>,
    from_shell: ambre_bus::conduit::Receiver<LogicCommand>,
    /// The mount: its drop unmounts the panel and removes its window
    /// listeners, so no later test reaches them.
    _mounted: Box<dyn std::any::Any>,
}

impl ShellPalette {
    /// Mounts the palette of a Prose page beside a collapsed context panel.
    fn mount() -> Self {
        use wasm_bindgen::JsCast as _;
        let page = web_sys::window()
            .and_then(|w| w.document())
            .expect("a page");
        let container = page.create_element("div").expect("a container");
        page.body()
            .expect("a body")
            .append_child(&container)
            .expect("appended");
        let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
        let theme_sig = RwSignal::new(ambre_canvas::Theme::Light);
        let settings_open = RwSignal::new(ambre_chrome::Openness::Closed);
        let homes = RwSignal::new(0_usize);
        let prefs = ambre_chrome::PanelPrefs::new(
            ambre_chrome::DockSide::Right,
            ambre_chrome::PanelWidth::DEFAULT,
            ambre_chrome::Fold::Rail,
        );
        let fold = prefs.fold;
        let (to_logic, from_shell) =
            ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
                ambre_bus::conduit::ChannelSlots,
            >::of::<8>());
        let to_logic = crate::outbox::ShellOutbox::new(to_logic);
        let mounted = leptos::mount::mount_to(target, move || {
            let on_shell = shell_row_sink(ShellReach {
                theme_ctl: ambre_canvas::ThemeControl::new(ambre_canvas::Theme::Light),
                theme_sig,
                to_logic: to_logic.clone(),
                toasts: Toasts::new(),
                settings_open,
                home: Callback::new(move |()| homes.update(|n| *n += 1)),
                versions: Callback::new(|()| {}),
            });
            view! {
                <ambre_chrome::ContextPanel
                    prefs=prefs
                    title="Nothing selected"
                    sections=Signal::stored(Vec::<ambre_chrome::PanelSection>::new())
                    cover=RwSignal::new(ambre_client_core::cover::Cover::default())
                />
                <ambre_chrome::CommandPalette
                    open=RwSignal::new(ambre_chrome::Openness::Open)
                    table=palette_table(DocType::Prose)
                    icon=palette_icon(DocType::Prose)
                    on_command=Callback::new(|_| {})
                    shell=palette_shell(DocType::Prose)
                    on_shell=on_shell
                />
            }
        });
        Self {
            container,
            theme_sig,
            settings_open,
            homes,
            fold,
            from_shell,
            _mounted: Box::new(mounted),
        }
    }

    /// Clicks the row of the palette that reads `label`.
    async fn choose(&self, label: &str) {
        use wasm_bindgen::JsCast as _;
        let rows = self
            .container
            .query_selector_all(".ambre-palette-row")
            .expect("a selector");
        let row = (0..rows.length())
            .filter_map(|i| rows.item(i)?.dyn_into::<web_sys::HtmlElement>().ok())
            .find(|row| {
                row.query_selector(".ambre-palette-label")
                    .ok()
                    .flatten()
                    .and_then(|l| l.text_content())
                    .as_deref()
                    == Some(label)
            })
            .unwrap_or_else(|| panic!("a row reads {label}"));
        row.click();
        leptos::task::tick().await;
    }

    /// The commands the shell sent to the Logic thread since the last read.
    fn sent(&self) -> Vec<LogicCommand> {
        std::iter::from_fn(|| self.from_shell.try_recv().ok()).collect()
    }
}

impl Drop for ShellPalette {
    fn drop(&mut self) {
        self.container.remove();
    }
}

/// The palette row Show the panel opens a collapsed context panel
/// (`CHROME-465`).
#[wasm_bindgen_test]
async fn the_show_the_panel_row_opens_a_collapsed_panel() {
    let palette = ShellPalette::mount();
    leptos::task::tick().await;
    assert_eq!(palette.fold.get_untracked(), ambre_chrome::Fold::Rail);
    palette.choose("Show the panel").await;
    assert_eq!(palette.fold.get_untracked(), ambre_chrome::Fold::Open);
}

/// The palette row Back to home runs the path to the home that All
/// documents runs (`CHROME-466`).
#[wasm_bindgen_test]
async fn the_back_to_home_row_opens_the_home() {
    let palette = ShellPalette::mount();
    leptos::task::tick().await;
    palette.choose("Back to home").await;
    assert_eq!(palette.homes.get_untracked(), 1);
    assert!(palette.sent().is_empty(), "the home sends nothing");
}

/// The palette row Dark theme switches the theme and writes it to the
/// account, as Theme of the avatar menu does (`CHROME-467`).
#[wasm_bindgen_test]
async fn the_dark_theme_row_switches_the_theme() {
    let palette = ShellPalette::mount();
    leptos::task::tick().await;
    palette.choose("Dark theme").await;
    assert_eq!(palette.theme_sig.get_untracked(), ambre_canvas::Theme::Dark);
    let changes = palette
        .sent()
        .into_iter()
        .filter(|cmd| matches!(cmd, LogicCommand::ChangeSetting { .. }))
        .count();
    assert_eq!(changes, 1);
    crate::platform::apply_theme_attr(ambre_canvas::Theme::Light);
}

/// The palette row Settings opens the settings dialog (`CHROME-468`).
#[wasm_bindgen_test]
async fn the_settings_row_opens_the_settings_dialog() {
    let palette = ShellPalette::mount();
    leptos::task::tick().await;
    palette.choose("Settings").await;
    assert_eq!(
        palette.settings_open.get_untracked(),
        ambre_chrome::Openness::Open
    );
}

/// The palette row Sign out asks the threads to end the session once
/// (`CHROME-469`).
#[wasm_bindgen_test]
async fn the_sign_out_row_ends_the_session_once() {
    let palette = ShellPalette::mount();
    leptos::task::tick().await;
    palette.choose("Sign out").await;
    let logouts = palette
        .sent()
        .into_iter()
        .filter(|cmd| {
            matches!(
                cmd,
                LogicCommand::Rest {
                    cmd: RestCommand::Logout,
                    ..
                }
            )
        })
        .count();
    assert_eq!(logouts, 1);
}

/// Prose, Trame and Toile list the rows of the shell after their table,
/// and Murmure keeps the palette of its own mockup (`CHROME-008`).
#[wasm_bindgen_test]
fn the_palette_lists_the_shell_rows_on_the_three_pages() {
    for kind in [DocType::Prose, DocType::Trame, DocType::Toile] {
        assert_eq!(palette_shell(kind), ambre_chrome::ShellRow::ALL, "{kind:?}");
    }
    assert!(palette_shell(DocType::Murmure).is_empty());
}

/// The palette is fed each application's whole table, not a menu's subset
/// (`CHROME-008`). A Toile menu lists fewer ids than the board declares.
#[wasm_bindgen_test]
fn the_palette_is_fed_the_whole_declared_table() {
    let ids =
        |table: &[ambre_chrome::commands::Command]| table.iter().map(|c| c.id).collect::<Vec<_>>();
    let fed = |kind| ids(palette_table(kind));
    assert_eq!(
        fed(DocType::Toile),
        ids(ambre_toile::ui::commands::COMMANDS)
    );
    assert_eq!(
        fed(DocType::Prose),
        ids(ambre_prose::ui::commands::COMMANDS)
    );
    assert_eq!(fed(DocType::Trame), ids(trame_chrome::COMMANDS));
    assert_eq!(
        fed(DocType::Murmure),
        ids(ambre_murmure::ui::commands::COMMANDS)
    );
    assert!(fed(DocType::Toile).len() > ambre_toile::ui::menu::COMMANDS.len());
    // The header finds the palette command of each table by its chord.
    let palette = |kind| palette_command(kind).map(|c| c.id);
    assert_eq!(
        palette(DocType::Toile),
        Some(ambre_toile::ui::commands::PALETTE)
    );
    assert_eq!(
        palette(DocType::Prose),
        Some(ambre_prose::ui::commands::PALETTE)
    );
    assert_eq!(palette(DocType::Trame), Some(trame_chrome::PALETTE));
    assert_eq!(
        palette(DocType::Murmure),
        Some(ambre_murmure::ui::commands::PALETTE)
    );
}

/// `CHROME-307`: the Ambre menu of a board lists Start
/// presentation right after Print, with its icon and its chord `F5`. A
/// press on it runs the start of the presentation.
#[wasm_bindgen_test]
async fn the_board_menu_starts_the_presentation_after_print() {
    use wasm_bindgen::JsCast as _;
    let ran = RwSignal::new(None::<StaticKey<Commands>>);
    let page = web_sys::window()
        .and_then(|w| w.document())
        .expect("a document");
    let container = page.create_element("div").expect("a container");
    page.body()
        .expect("a body")
        .append_child(&container)
        .expect("appended");
    let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
    let _mounted = mount_owned(target, move || {
        view! {
            <leptos_router::components::Router>
                <HeaderTitle
                    docs=RwSignal::new(Vec::new())
                    current_doc=RwSignal::new(None)
                    palette=palette_command(DocType::Toile)
                    table=ambre_toile::ui::commands::COMMANDS
                    on_command=Callback::new(move |id| ran.set(Some(id)))
                    about_open=RwSignal::new(ambre_chrome::Openness::Closed)
                    file_menu=file_menu(DocType::Toile)
                    booted=DocType::Toile
                    versions=Some(Callback::new(|()| {}))
                />
            </leptos_router::components::Router>
        }
    });
    let click = |selector: &str| {
        container
            .query_selector(selector)
            .expect("a selector")
            .unwrap_or_else(|| panic!("{selector}"))
            .dyn_ref::<web_sys::HtmlElement>()
            .expect("an element")
            .click();
    };
    click(".ambre-brand .ambre-header-menu-button");
    leptos::task::tick().await;
    let list = container
        .query_selector(".ambre-brand .ambre-header-menu-list")
        .expect("a selector")
        .expect("the menu opens");
    let parts = list.children();
    let classes: Vec<String> = (0..parts.length())
        .filter_map(|i| parts.item(i))
        .map(|e| e.class_name())
        .collect();
    let print = classes
        .iter()
        .position(|c| c.contains("ambre-menu-print"))
        .expect("Print");
    assert!(
        classes[print + 1].contains("ambre-menu-view"),
        "{classes:?}"
    );
    assert!(
        classes[print + 2].contains("ambre-menu-history"),
        "{classes:?}"
    );
    let start = list
        .query_selector(".ambre-menu-view")
        .expect("a selector")
        .expect("the start of the presentation");
    let text = start.text_content().unwrap_or_default();
    assert!(text.contains("Start presentation"), "{text}");
    assert!(text.contains("F5"), "{text}");
    assert_eq!(
        start.get_attribute("aria-keyshortcuts").as_deref(),
        Some("F5")
    );
    assert!(
        start.query_selector("svg").ok().flatten().is_some(),
        "an icon"
    );
    click(".ambre-menu-view");
    leptos::task::tick().await;
    assert_eq!(
        ran.get_untracked(),
        Some(ambre_toile::ui::menu_bar::PRESENT)
    );
    container.remove();
}

/// The header names the open document (`CHROME-203`). The Ambre menu
/// lists the entries of the mockup in order, each with its icon
/// (`CHROME-296`), the way home first (`CHROME-155`), and no other
/// (`CHROME-307`).
///
/// Import... runs the one picker (`CHROME-298`). Export
/// opens its rows in place (`CHROME-300`). An entry still to build runs
/// nothing (`CHROME-305`). Help opens the about dialog (`CHROME-306`).
///
/// The way home moves the address bar home (`CHROME-204`) with no reload
/// (`CHROME-205`). A page with no document shows the menu alone.
#[wasm_bindgen_test]
async fn the_header_links_home_and_names_the_open_document() {
    use wasm_bindgen::JsCast as _;
    let document_id = Id::<Document>::mint();
    let docs = RwSignal::new(vec![crate::landing::DocItem {
        document_id,
        doc_type: DocType::Prose,
        name: Some(ambre_core::Validated::<ambre_core::Name>::parse("Plan").expect("a name")),
        updated_at: None,
        member_count: ambre_core::Count::<ambre_core::Members>::ONE,
        role: ambre_bus::Role::Owner,
        owner: None,
        expires_at: None,
    }]);
    let current_doc = RwSignal::new(None);
    let ran = RwSignal::new(None::<StaticKey<Commands>>);
    let asked = RwSignal::new(0);
    let about_open = RwSignal::new(ambre_chrome::Openness::Closed);
    let page = web_sys::window()
        .and_then(|w| w.document())
        .expect("a document");
    let container = page.create_element("div").expect("a container");
    page.body()
        .expect("a body")
        .append_child(&container)
        .expect("appended");
    let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
    // The router's own way to move the address, which the test takes below.
    let router_navigate: RouterNavigate = StoredValue::new_local(None);
    let held_navigate = router_navigate;
    let _mounted = mount_owned(target, move || {
        view! {
            <leptos_router::components::Router>
                <TakeNavigate held=held_navigate />
                <HeaderTitle
                    docs=docs
                    current_doc=current_doc
                    palette=palette_command(DocType::Prose)
                    table=ambre_prose::ui::commands::COMMANDS
                    on_command=Callback::new(move |id| ran.set(Some(id)))
                    about_open=about_open
                    file_menu=file_menu(DocType::Prose)
                    versions=Some(Callback::new(move |()| asked.update(|n| *n += 1)))
                />
            </leptos_router::components::Router>
        }
    });
    let query = |selector: &str| container.query_selector(selector).expect("a selector");
    let click = |selector: &str| {
        query(selector)
            .unwrap_or_else(|| panic!("{selector}"))
            .dyn_ref::<web_sys::HtmlElement>()
            .expect("an element")
            .click();
    };
    let brand = ".ambre-brand .ambre-header-menu-button";
    assert!(
        query("a.ambre-menu-home").is_none(),
        "the menu starts closed"
    );
    assert!(query(".ambre-doc-name").is_none(), "no document, no name");

    // The entries of the mockup, in order, each with its icon.
    click(brand);
    leptos::task::tick().await;
    let items = container
        .query_selector_all(".ambre-brand [role=\"menuitem\"]")
        .expect("the items");
    let entries: Vec<web_sys::Element> = (0..items.length())
        .filter_map(|i| items.item(i)?.dyn_into::<web_sys::Element>().ok())
        .collect();
    let kinds: Vec<String> = entries
        .iter()
        .map(|e| {
            e.class_name()
                .split_whitespace()
                .find(|w| *w != "ambre-menu-item")
                .unwrap_or("")
                .to_owned()
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "ambre-menu-home",
            "ambre-menu-new",
            "ambre-menu-import",
            "ambre-menu-export",
            // Page setup... sits between Export and Print in Prose.
            "ambre-menu-setup",
            "ambre-menu-print",
            "ambre-menu-history",
            "ambre-menu-rename",
            "ambre-menu-duplicate",
            "ambre-menu-find",
            "ambre-menu-search",
            "ambre-menu-shortcuts",
            "ambre-menu-help",
        ]
    );
    let names: Vec<String> = entries
        .iter()
        .map(|e| e.text_content().unwrap_or_default().trim().to_owned())
        .collect();
    assert_eq!(names[0], "Ambre home");
    assert!(names[2].starts_with("Import..."), "{}", names[2]);
    assert_eq!(names[4], "Page setup...");
    assert!(names[5].starts_with("Print"), "{}", names[5]);
    assert_eq!(names[9], "Find and replace...Ctrl+F");
    assert!(names[11].starts_with("Keyboard shortcuts"), "{}", names[11]);
    assert!(
        entries
            .iter()
            .all(|e| e.query_selector("svg").ok().flatten().is_some()),
        "an icon per entry"
    );
    // Each command of the page is built (`CHROME-305`).
    for (entry, kind) in entries.iter().zip(&kinds) {
        assert!(!entry.has_attribute("aria-disabled"), "{kind}");
    }

    // Version history shows the versions, and is no command of the page.
    click(".ambre-menu-history");
    leptos::task::tick().await;
    assert_eq!(asked.get_untracked(), 1);
    assert_eq!(ran.get_untracked(), None);

    // Import... runs the one picker of the application.
    click(brand);
    leptos::task::tick().await;
    click(".ambre-menu-import");
    leptos::task::tick().await;
    assert_eq!(ran.get_untracked(), Some(ambre_prose::ui::commands::IMPORT));

    // Export opens its rows in place: the menu stays open, and each row
    // names its format and its extension.
    click(brand);
    leptos::task::tick().await;
    assert!(
        query(".ambre-export-menu").is_none(),
        "the submenu starts closed"
    );
    click(".ambre-menu-export");
    leptos::task::tick().await;
    assert!(query("a.ambre-menu-home").is_some(), "the menu stays open");
    let rows = container
        .query_selector_all(".ambre-export-menu .ambre-export-row")
        .expect("the rows");
    let labels: Vec<String> = (0..rows.length())
        .filter_map(|i| rows.item(i)?.text_content())
        .map(|t| t.trim().to_owned())
        .collect();
    assert_eq!(
        labels.len(),
        ambre_prose::ui::commands::FILE_MENU.exports.len()
    );
    assert_eq!(
        labels[..3],
        ["PDF (.pdf)...", "Microsoft Word (.docx)", "Markdown (.md)"]
    );
    // A separator follows the three rows of the mockup (`CHROME-386`).
    let third: web_sys::Element = rows
        .item(2)
        .and_then(|n| n.dyn_into().ok())
        .expect("a third row");
    assert!(
        third
            .next_element_sibling()
            .is_some_and(|e| e.class_name().contains("ambre-export-sep")),
        "the separator follows the third row"
    );
    assert_eq!(
        container
            .query_selector_all(".ambre-export-menu .ambre-export-sep")
            .expect("the separators")
            .length(),
        1
    );
    click(".ambre-export-menu .ambre-export-row");
    leptos::task::tick().await;
    assert_eq!(
        ran.get_untracked(),
        Some(ambre_prose::ui::commands::EXPORT_PDF)
    );
    assert!(
        query("a.ambre-menu-home").is_none(),
        "a row closes the menu"
    );

    click(brand);
    leptos::task::tick().await;
    click(".ambre-menu-find");
    leptos::task::tick().await;
    assert_eq!(ran.get_untracked(), Some(ambre_prose::ui::commands::FIND));

    click(brand);
    leptos::task::tick().await;
    click(".ambre-menu-search");
    leptos::task::tick().await;
    assert_eq!(
        ran.get_untracked(),
        Some(ambre_prose::ui::commands::PALETTE)
    );
    click(brand);
    leptos::task::tick().await;
    click(".ambre-menu-help");
    leptos::task::tick().await;
    assert_eq!(about_open.get_untracked(), ambre_chrome::Openness::Open);

    click(brand);
    leptos::task::tick().await;
    let home = query("a.ambre-menu-home").expect("the way home");
    assert_eq!(home.get_attribute("href").as_deref(), Some("/"));

    current_doc.set(Some(document_id));
    leptos::task::tick().await;
    let name = query(".ambre-doc-name").expect("the name of the open document");
    let name: &web_sys::HtmlInputElement = name.dyn_ref().expect("a field");
    // The field takes its text in the task after the one that draws it.
    leptos::task::tick().await;
    assert_eq!(name.value(), "Plan");

    // A plain click moves the address bar home, which the frame loop reads.
    // The document address goes through the router, and the runner address
    // comes back before the test yields: no later test meets either
    // (`CHROME-205`).
    let window = web_sys::window().expect("a window");
    let history = window.history().expect("a history");
    let runner = window.location().href().expect("the runner address");
    let doc = crate::route::doc_path(DocType::Prose, document_id);
    router_navigate.with_value(|navigate| {
        (navigate.as_ref().expect("the router's navigation"))(&doc);
    });
    let button = query(brand).expect("the Ambre menu button");
    home.dyn_ref::<web_sys::HtmlElement>()
        .expect("an element")
        .click();
    let path = window.location().pathname().expect("a path");
    history
        .replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&runner))
        .expect("the runner address back");
    leptos::task::tick().await;
    assert_eq!(path, "/", "the address bar goes home");
    assert!(
        button.is_connected(),
        "the page did not reload (`CHROME-205`)"
    );
    container.remove();
}

/// `Ctrl+P`, `F2` and `Ctrl+/` run Print, Rename and Keyboard shortcuts
/// while the Ambre menu is closed, as the entries do (`CHROME-372`). A
/// key the content consumed first stays the content's (`CHROME-461`).
#[wasm_bindgen_test]
async fn the_chords_of_the_ambre_menu_run_their_entries() {
    use wasm_bindgen::JsCast as _;
    let document_id = Id::<Document>::mint();
    let docs = RwSignal::new(vec![crate::landing::DocItem {
        document_id,
        doc_type: DocType::Prose,
        name: Some(ambre_core::Validated::<ambre_core::Name>::parse("Plan").expect("a name")),
        updated_at: None,
        member_count: ambre_core::Count::<ambre_core::Members>::ONE,
        role: ambre_bus::Role::Owner,
        owner: None,
        expires_at: None,
    }]);
    let current_doc = RwSignal::new(Some(document_id));
    let ran = RwSignal::new(None::<StaticKey<Commands>>);
    let page = web_sys::window()
        .and_then(|w| w.document())
        .expect("a document");
    let container = page.create_element("div").expect("a container");
    page.body()
        .expect("a body")
        .append_child(&container)
        .expect("appended");
    let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
    let (to_logic, _from_ui) = ambre_bus::conduit::local(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let outbox = crate::outbox::ShellOutbox::new(to_logic);
    let _mounted = mount_owned(target, move || {
        provide_context(crate::creating::Creator {
            to_logic: outbox,
            toasts: ambre_chrome::Toasts::new(),
            pending: RwSignal::new(None),
        });
        view! {
            <leptos_router::components::Router>
                <HeaderTitle
                    docs=docs
                    current_doc=current_doc
                    palette=palette_command(DocType::Prose)
                    table=ambre_prose::ui::commands::COMMANDS
                    on_command=Callback::new(move |id| ran.set(Some(id)))
                    about_open=RwSignal::new(ambre_chrome::Openness::Closed)
                    on_rename=Some(Callback::new(|_| {}))
                    file_menu=file_menu(DocType::Prose)
                    booted=DocType::Prose
                />
            </leptos_router::components::Router>
        }
    });
    leptos::task::tick().await;
    let query = |selector: &str| container.query_selector(selector).expect("a selector");
    // A key on `on`, which bubbles to the window. Answers whether a
    // listener took the key from the browser.
    let press = |on: &web_sys::EventTarget, key: &str, code: &str, ctrl: bool| {
        let init = web_sys::KeyboardEventInit::new();
        init.set_key(key);
        init.set_code(code);
        init.set_ctrl_key(ctrl);
        init.set_bubbles(true);
        init.set_cancelable(true);
        let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)
            .expect("a key event");
        on.dispatch_event(&ev).expect("dispatched");
        ev.default_prevented()
    };
    let body: web_sys::EventTarget = page.body().expect("a body").into();
    assert!(
        query("a.ambre-menu-home").is_none(),
        "the menu stays closed"
    );

    // The default of another chord is not read: listeners other tests
    // leave on the document may take it.
    press(&body, "j", "KeyJ", true);
    assert_eq!(ran.get_untracked(), None, "another chord runs nothing");

    // Ctrl+P runs the PDF row of Export, and the browser prints nothing.
    assert!(press(&body, "p", "KeyP", true), "the chord is the page's");
    assert_eq!(
        ran.get_untracked(),
        Some(ambre_prose::ui::commands::EXPORT_PDF)
    );

    // F2 puts the keys in the name, all of it selected.
    assert!(press(&body, "F2", "F2", false));
    leptos::task::tick().await;
    let name: web_sys::HtmlInputElement = query(".ambre-doc-name")
        .expect("the name")
        .dyn_into()
        .expect("a field");
    assert!(
        page.active_element().is_some_and(|e| e == *name.as_ref()),
        "the name holds the keys"
    );
    assert_eq!(name.selection_start().ok().flatten(), Some(0));
    assert_eq!(name.selection_end().ok().flatten(), Some(4));
    let _ = name.blur();

    // Ctrl+/ opens the list of the shortcuts. The dialog mounts, then opens,
    // each on a turn of its own: a slow runner takes more than one tick.
    assert!(press(&body, "/", "Slash", true));
    let mut shown = None;
    for _ in 0..100 {
        leptos::task::tick().await;
        shown = query("dialog.ambre-shortcuts")
            .and_then(|e| e.dyn_into::<web_sys::HtmlDialogElement>().ok())
            .filter(web_sys::HtmlDialogElement::open);
        if shown.is_some() {
            break;
        }
        settle().await;
    }
    let dialog = shown.expect("the list opens");
    assert!(dialog.open(), "the list opens");
    dialog.close();
    leptos::task::tick().await;

    // A key the content consumed on its way up stays the content's: the
    // name keeps no focus.
    let content = page.create_element("div").expect("a content");
    container.append_child(&content).expect("appended");
    let consume =
        wasm_bindgen::closure::Closure::<dyn FnMut(web_sys::Event)>::new(|ev: web_sys::Event| {
            ev.prevent_default()
        });
    content
        .add_event_listener_with_callback("keydown", consume.as_ref().unchecked_ref())
        .expect("a listener");
    let content: web_sys::EventTarget = content.into();
    press(&content, "F2", "F2", false);
    leptos::task::tick().await;
    assert!(
        !page.active_element().is_some_and(|e| e == *name.as_ref()),
        "a consumed F2 renames nothing"
    );
    ran.set(None);
    press(&content, "p", "KeyP", true);
    assert_eq!(
        ran.get_untracked(),
        None,
        "a consumed Ctrl+P prints nothing"
    );
    drop(consume);
    container.remove();
}

/// New document, Print, Rename and Keyboard shortcuts each run their
/// command from the Ambre menu (`CHROME-308`). New document opens one
/// row per kind the launcher creates, and a row opens a new document of
/// that kind (`CHROME-368`). Print runs the paged export
/// (`CHROME-369`). Rename puts the keys in the name, its text selected
/// (`CHROME-370`). Keyboard shortcuts lists each chorded command of the
/// table with its chords (`CHROME-371`).
#[wasm_bindgen_test]
async fn the_file_entries_of_the_ambre_menu_reach_their_commands() {
    use wasm_bindgen::JsCast as _;
    let document_id = Id::<Document>::mint();
    let docs = RwSignal::new(vec![crate::landing::DocItem {
        document_id,
        doc_type: DocType::Prose,
        name: Some(ambre_core::Validated::<ambre_core::Name>::parse("Plan").expect("a name")),
        updated_at: None,
        member_count: ambre_core::Count::<ambre_core::Members>::ONE,
        role: ambre_bus::Role::Owner,
        owner: None,
        expires_at: None,
    }]);
    let current_doc = RwSignal::new(Some(document_id));
    let ran = RwSignal::new(None::<StaticKey<Commands>>);
    let page = web_sys::window()
        .and_then(|w| w.document())
        .expect("a document");
    let container = page.create_element("div").expect("a container");
    page.body()
        .expect("a body")
        .append_child(&container)
        .expect("appended");
    let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
    // The queue to the Logic thread, whose far end the test reads: a row
    // of New document asks it for the create (`BUS-047`).
    let (to_logic, from_ui) = ambre_bus::conduit::local(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let outbox = crate::outbox::ShellOutbox::new(to_logic);
    let _mounted = mount_owned(target, move || {
        provide_context(crate::creating::Creator {
            to_logic: outbox,
            toasts: ambre_chrome::Toasts::new(),
            pending: RwSignal::new(None),
        });
        view! {
            <leptos_router::components::Router>
                <HeaderTitle
                    docs=docs
                    current_doc=current_doc
                    palette=palette_command(DocType::Prose)
                    table=ambre_prose::ui::commands::COMMANDS
                    on_command=Callback::new(move |id| ran.set(Some(id)))
                    about_open=RwSignal::new(ambre_chrome::Openness::Closed)
                    on_rename=Some(Callback::new(|_| {}))
                    file_menu=file_menu(DocType::Prose)
                    booted=DocType::Prose
                />
            </leptos_router::components::Router>
        }
    });
    let query = |selector: &str| container.query_selector(selector).expect("a selector");
    let click = |selector: &str| {
        query(selector)
            .unwrap_or_else(|| panic!("{selector}"))
            .dyn_ref::<web_sys::HtmlElement>()
            .expect("an element")
            .click();
    };
    let brand = ".ambre-brand .ambre-header-menu-button";

    // Print runs the PDF row of Export.
    click(brand);
    leptos::task::tick().await;
    click(".ambre-menu-print");
    leptos::task::tick().await;
    assert_eq!(
        ran.get_untracked(),
        Some(ambre_prose::ui::commands::EXPORT_PDF)
    );
    assert!(
        query("a.ambre-menu-home").is_none(),
        "Print closes the menu"
    );

    // Rename puts the keys in the name of the document, all of it
    // selected.
    click(brand);
    leptos::task::tick().await;
    click(".ambre-menu-rename");
    leptos::task::tick().await;
    let name: web_sys::HtmlInputElement = query(".ambre-doc-name")
        .expect("the name")
        .dyn_into()
        .expect("a field");
    assert!(
        page.active_element().is_some_and(|e| e == *name.as_ref()),
        "the name holds the keys"
    );
    assert_eq!(name.selection_start().ok().flatten(), Some(0));
    assert_eq!(name.selection_end().ok().flatten(), Some(4));
    let _ = name.blur();

    // Keyboard shortcuts opens the list: one row per chorded command,
    // each naming its command and showing its chords.
    click(brand);
    leptos::task::tick().await;
    click(".ambre-menu-shortcuts");
    leptos::task::tick().await;
    let dialog: web_sys::HtmlDialogElement = query("dialog.ambre-shortcuts")
        .expect("the list")
        .dyn_into()
        .expect("a dialog");
    assert!(dialog.open(), "the list opens");
    let chorded: Vec<&ambre_chrome::commands::Command> = ambre_prose::ui::commands::COMMANDS
        .iter()
        .filter(|c| !c.keybindings.is_empty())
        .collect();
    let rows = dialog
        .query_selector_all(".ambre-shortcuts-table tr")
        .expect("the rows");
    assert_eq!(rows.length() as usize, chorded.len());
    let first = rows.item(0).expect("a row");
    let first_text = first.text_content().unwrap_or_default();
    assert!(first_text.contains(chorded[0].title.en), "{first_text}");
    let keys = dialog
        .query_selector_all(".ambre-shortcuts-table tr:first-child kbd")
        .expect("the chords");
    assert_eq!(keys.length() as usize, chorded[0].keybindings.len());
    dialog.close();
    leptos::task::tick().await;

    // New document opens one row per kind, in the order of the launcher.
    click(brand);
    leptos::task::tick().await;
    assert!(
        query(".ambre-new-menu").is_none(),
        "the submenu starts closed"
    );
    click(".ambre-menu-new");
    leptos::task::tick().await;
    assert!(query("a.ambre-menu-home").is_some(), "the menu stays open");
    let rows = container
        .query_selector_all(".ambre-new-menu .ambre-new-row")
        .expect("the rows");
    let kinds: Vec<String> = (0..rows.length())
        .filter_map(|i| rows.item(i)?.dyn_into::<web_sys::Element>().ok())
        .filter_map(|e| e.get_attribute("data-kind"))
        .collect();
    let creatable: Vec<String> = DocType::creatable()
        .iter()
        .map(|k| k.name().to_owned())
        .collect();
    assert_eq!(kinds, creatable);
    // Export closes it: one submenu at a time.
    click(".ambre-menu-export");
    leptos::task::tick().await;
    assert!(query(".ambre-new-menu").is_none(), "one submenu at a time");
    assert!(query(".ambre-export-menu").is_some());
    click(".ambre-menu-new");
    leptos::task::tick().await;
    assert!(query(".ambre-export-menu").is_none());

    // A row asks the Logic thread for a document of its kind and opens
    // nothing yet (`BUS-047`).
    let window = web_sys::window().expect("a window");
    let history = window.history().expect("a history");
    let runner = window.location().href().expect("the runner address");
    let runner_path = window.location().pathname().expect("a path");
    click(".ambre-new-row[data-kind=\"Prose\"]");
    leptos::task::tick().await;
    assert!(
        matches!(
            from_ui.try_recv(),
            Ok(ambre_logic::app::LogicCommand::CreateDocument {
                doc_type: DocType::Prose
            })
        ),
        "the row asks for a Prose document"
    );
    assert_eq!(
        window.location().pathname().expect("a path"),
        runner_path,
        "nothing opens before the store holds the document"
    );

    // Once the store holds its first state, the switchboard opens the
    // new document in place, at its address: the booted kind.
    struct Nobody;
    impl crate::switchboard::Roster for Nobody {
        fn member_name(
            &self,
            _: Id<ambre_core::id::User>,
        ) -> Option<ambre_core::Validated<ambre_core::DisplayName>> {
            None
        }
        fn take_invite(&self, _: Id<ambre_core::id::User>) -> Option<Id<ambre_core::id::Channel>> {
            None
        }
    }
    let created = Id::<Document>::mint();
    let stored = ambre_logic::app::UiEvent::Created {
        document_id: created,
        doc_type: DocType::Prose,
    };
    let shown = crate::switchboard::Shown {
        current: Some(document_id),
        status: crate::ChromeStatus::default(),
        keys: None,
        account_form: crate::switchboard::AccountForm::Hidden,
    };
    let mut switchboard = crate::switchboard::Switchboard::new(crate::switchboard::Page::Document);
    for effect in switchboard.service(&stored, shown, &Nobody) {
        if let crate::switchboard::Effect::OpenCreated {
            doc_type,
            document_id,
        } = effect
        {
            crate::creating::created(doc_type, document_id);
        }
    }
    // The open moves the address at once: it is read, and the runner
    // address comes back, before the test yields.
    let path = window.location().pathname().expect("a path");
    history
        .replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&runner))
        .expect("the runner address back");
    leptos::task::tick().await;
    assert_eq!(path, crate::route::doc_path(DocType::Prose, created));
    assert!(
        query("a.ambre-menu-home").is_none(),
        "a row closes the menu"
    );
    container.remove();
}

/// The header lays out the Ambre menu, the name, the sync state and the
/// search field, then Share and the avatar menu alone (`CHROME-243`).
/// Share is the primary button and opens the share dialog
/// (`CHROME-244`). The theme sits in the avatar menu, the about dialog
/// in the Ambre menu, and no icon button of the header holds either.
/// The mark and the avatar alone open a menu (`CHROME-161`), and the
/// avatar menu runs the pointer of the board (`CHROME-156`).
#[wasm_bindgen_test]
async fn the_header_ends_on_share_and_the_avatar_menu() {
    use wasm_bindgen::JsCast as _;
    let page = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let container = page.create_element("div").expect("a container");
    page.body()
        .expect("a body")
        .append_child(&container)
        .expect("appended");
    let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
    let theme_sig = RwSignal::new(ambre_canvas::Theme::Light);
    let share_open = RwSignal::new(ambre_chrome::Openness::Closed);
    let current_doc = RwSignal::new(Some(Id::<Document>::mint()));
    let (to_logic, from_shell) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let to_logic = crate::outbox::ShellOutbox::new(to_logic);
    let settings_open = RwSignal::new(ambre_chrome::Openness::Closed);
    let _mounted = mount_owned(target, move || {
        view! {
            <leptos_router::components::Router>
                <header class="ambre-header">
                    <ShellHeader
                        theme_ctl=ambre_canvas::ThemeControl::new(ambre_canvas::Theme::Light)
                        to_logic=to_logic.clone()
                        theme_sig=theme_sig
                        toasts=Toasts::new()
                        chrome_status=RwSignal::new(ChromeStatus::default())
                        trash=RwSignal::new(crate::trash::Trash::default())
                        current_doc=current_doc
                        share_open=share_open
                        about_open=RwSignal::new(ambre_chrome::Openness::Closed)
                        settings_open=settings_open
                        username=RwSignal::new(None)
                        me=RwSignal::new(None)
                        peers=RwSignal::new(None)
                        members=RwSignal::new(Vec::new())
                        docs=RwSignal::new(Vec::new())
                        palette=palette_command(DocType::Toile)
                        table=ambre_toile::ui::commands::COMMANDS
                        on_command=Callback::new(|_| {})
                    />
                </header>
            </leptos_router::components::Router>
        }
    });
    leptos::task::tick().await;
    let header = container
        .query_selector(".ambre-header")
        .expect("a selector")
        .expect("the header");
    let classes: Vec<String> = (0..header.children().length())
        .filter_map(|i| header.children().item(i))
        .map(|el| el.class_name())
        .collect();
    let order: Vec<&str> = classes
        .iter()
        .map(|c| {
            c.split_whitespace()
                .find(|w| w.starts_with("ambre-"))
                .unwrap_or("")
        })
        .collect();
    assert_eq!(
        order,
        [
            "ambre-header-menu",
            "ambre-doc-name",
            "ambre-sync",
            "ambre-command-search",
            "ambre-header-end"
        ],
        "{classes:?}"
    );
    let end = container
        .query_selector(".ambre-header-end")
        .expect("a selector")
        .expect("the end");
    let ends: Vec<String> = (0..end.children().length())
        .filter_map(|i| end.children().item(i))
        .map(|el| el.class_name())
        .collect();
    assert_eq!(ends.len(), 2, "{ends:?}");
    assert!(ends[0].contains("ambre-primary-button"), "{ends:?}");
    assert!(ends[1].contains("ambre-account-menu"), "{ends:?}");
    assert!(
        container
            .query_selector("button.icon")
            .expect("a selector")
            .is_none(),
        "no icon button of its own"
    );
    // Only the mark and the avatar open a menu, each with a subject. No
    // bar of menus shows, and no button opens a list of commands alone
    // (`CHROME-160`, `CHROME-161`). No icon of the header goes untipped
    // (`CHROME-185`).
    let openers = container
        .query_selector_all("[aria-haspopup=\"menu\"]")
        .expect("a selector");
    let menus: Vec<String> = (0..openers.length())
        .filter_map(|i| openers.item(i)?.dyn_into::<web_sys::Element>().ok())
        .filter_map(|e| e.closest(".ambre-header-menu").ok().flatten())
        .map(|e| e.class_name())
        .collect();
    assert_eq!(openers.length(), 2, "{menus:?}");
    assert!(menus[0].contains("ambre-brand"), "{menus:?}");
    assert!(menus[1].contains("ambre-account-menu"), "{menus:?}");
    assert!(
        container
            .query_selector("[role=\"menubar\"]")
            .expect("a selector")
            .is_none()
    );
    assert_eq!(
        ambre_chrome::untipped_icons(&header, ambre_toile::ui::commands::COMMANDS),
        Vec::<String>::new()
    );

    let press = |selector: &str| {
        container
            .query_selector(selector)
            .expect("a selector")
            .unwrap_or_else(|| panic!("{selector}"))
            .dyn_ref::<web_sys::HtmlElement>()
            .expect("an element")
            .click();
    };
    press(".ambre-primary-button");
    leptos::task::tick().await;
    assert_eq!(share_open.get_untracked(), ambre_chrome::Openness::Open);

    // The avatar menu lists the name, the picture, Settings, the theme
    // with its value, and Sign out, in that order (`CHROME-309`). With no
    // picture set, the removal is not offered.
    press(".ambre-account-menu .ambre-header-menu-button");
    leptos::task::tick().await;
    let items = container
        .query_selector_all(".ambre-account-menu [role=\"menuitem\"]")
        .expect("a selector");
    let kinds: Vec<String> = (0..items.length())
        .filter_map(|i| items.item(i)?.dyn_into::<web_sys::Element>().ok())
        .map(|e| e.class_name())
        .collect();
    assert_eq!(kinds.len(), 4, "{kinds:?}");
    assert!(kinds[0].contains("ambre-menu-picture"), "{kinds:?}");
    assert!(kinds[1].contains("ambre-menu-settings"), "{kinds:?}");
    assert!(kinds[2].contains("ambre-menu-theme"), "{kinds:?}");
    assert!(kinds[3].contains("ambre-menu-sign-out"), "{kinds:?}");
    assert!(
        container
            .query_selector(".ambre-account-menu .ambre-menu-who + hr + .ambre-menu-picture")
            .expect("a selector")
            .is_some(),
        "the name comes first"
    );
    let value = || {
        container
            .query_selector(".ambre-menu-theme .ambre-menu-value")
            .expect("a selector")
            .and_then(|v| v.text_content())
    };
    assert_eq!(value().as_deref(), Some("light"));

    // The theme switches, and the entry names the theme it holds
    // (`CHROME-311`).
    press(".ambre-menu-theme");
    leptos::task::tick().await;
    assert_eq!(theme_sig.get_untracked(), ambre_canvas::Theme::Dark);
    assert!(
        container
            .query_selector(".ambre-menu-theme")
            .expect("a selector")
            .is_none(),
        "a pick closes the avatar menu"
    );
    press(".ambre-account-menu .ambre-header-menu-button");
    leptos::task::tick().await;
    assert_eq!(value().as_deref(), Some("dark"));

    // Settings opens the settings dialog (`CHROME-313`).
    press(".ambre-menu-settings");
    leptos::task::tick().await;
    assert_eq!(settings_open.get_untracked(), ambre_chrome::Openness::Open);

    // Sign out asks the threads to end the session (`CHROME-312`).
    while from_shell.try_recv().is_ok() {}
    press(".ambre-account-menu .ambre-header-menu-button");
    leptos::task::tick().await;
    press(".ambre-menu-sign-out");
    leptos::task::tick().await;
    let logouts = std::iter::from_fn(|| from_shell.try_recv().ok())
        .filter(|cmd| {
            matches!(
                cmd,
                LogicCommand::Rest {
                    cmd: RestCommand::Logout,
                    ..
                }
            )
        })
        .count();
    assert_eq!(logouts, 1);
    current_doc.set(None);
    leptos::task::tick().await;
    assert!(
        container
            .query_selector(".ambre-primary-button")
            .expect("a selector")
            .is_none(),
        "no document, nothing to share"
    );
    container.remove();
}

/// What the header frame of [`mount_header`] hands a test.
struct HeaderFrame {
    _mounted: super::super::super::test_mount::Mounted,
    frame: web_sys::HtmlIFrameElement,
    inner: web_sys::Document,
    view: web_sys::Window,
    from_shell: ambre_bus::conduit::Receiver<LogicCommand>,
    docs: RwSignal<Vec<crate::landing::DocItem>>,
    selection: RwSignal<ambre_chrome::Selection>,
    fold: RwSignal<ambre_chrome::Fold>,
    can_undo: RwSignal<ambre_chrome::Availability>,
    /// The commands the header ran, in order.
    ran: RwSignal<Vec<StaticKey<Commands>>>,
}

impl HeaderFrame {
    /// The first element `selector` names in the frame.
    fn el(&self, selector: &str) -> web_sys::Element {
        self.inner
            .query_selector(selector)
            .expect("a selector")
            .unwrap_or_else(|| panic!("{selector}"))
    }

    /// The computed value of `property` on the first element `selector`
    /// names.
    fn css(&self, selector: &str, property: &str) -> String {
        self.view
            .get_computed_style(&self.el(selector))
            .expect("a style")
            .expect("a computed style")
            .get_property_value(property)
            .expect("a value")
    }

    /// The rendered height of the first element `selector` names.
    fn height(&self, selector: &str) -> f64 {
        self.el(selector).get_bounding_client_rect().height()
    }

    /// The rendered box of the first element `selector` names.
    fn rect(&self, selector: &str) -> web_sys::DomRect {
        self.el(selector).get_bounding_client_rect()
    }

    fn shown(&self, selector: &str) -> bool {
        self.inner
            .query_selector(selector)
            .expect("a selector")
            .is_some_and(|el| {
                self.view
                    .get_computed_style(&el)
                    .ok()
                    .flatten()
                    .and_then(|st| st.get_property_value("display").ok())
                    .is_some_and(|d| d != "none")
            })
    }
}

/// The reset the page `index.html` sets before the shell stylesheet: each
/// box counts its padding and its border in its width.
const PAGE_RESET: &str =
    "*, *::before, *::after { margin: 0; padding: 0; box-sizing: border-box; }";

/// Mount the header of a Prose page in a shell frame of `width` pixels,
/// under the theme and the shell stylesheet. The open document is named
/// `name`, and two collaborators and the user have a session open on it.
async fn mount_header(width: u32, name: Option<&str>) -> HeaderFrame {
    mount_header_with(width, name, None).await
}

/// The header of [`mount_header`], with the actions of an application.
async fn mount_header_with(
    width: u32,
    name: Option<&str>,
    app_actions: Option<ViewFn>,
) -> HeaderFrame {
    use wasm_bindgen::JsCast as _;
    let page = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let frame: web_sys::HtmlIFrameElement = page
        .create_element("iframe")
        .expect("a frame")
        .dyn_into()
        .expect("an iframe");
    let style = format!("width:{width}px;height:400px;border:0");
    frame.set_attribute("style", &style).expect("a style");
    page.body()
        .expect("a body")
        .append_child(&frame)
        .expect("appended");
    let inner = frame.content_document().expect("the frame's page");
    let sheet = inner.create_element("style").expect("a sheet");
    sheet.set_text_content(Some(&format!(
        "{PAGE_RESET}\n{}\n{}",
        ambre_canvas::theme::THEME_CSS,
        include_str!("../../../styles.css")
    )));
    inner
        .head()
        .expect("a head")
        .append_child(&sheet)
        .expect("appended");
    let document_id = Id::<Document>::mint();
    let me = Id::<User>::mint();
    let (bruno, chloe) = (Id::<User>::mint(), Id::<User>::mint());
    let member = |user_id, name: &str| MemberInfo {
        user_id,
        display_name: ambre_core::Validated::parse(name).expect("a name"),
        email: "m@example.org".into(),
        role: ambre_bus::Role::Editor,
        standing: ambre_bus::MemberStanding::Verified,
        consent: ambre_bus::Consent::Accepted,
        avatar: None,
    };
    let members = RwSignal::new(vec![
        member(me, "Alice Martin"),
        member(bruno, "Bruno Roy"),
        member(chloe, "Chloe Henry"),
    ]);
    let peers = RwSignal::new(Some(crate::shell::DocPeers {
        document_id,
        // Chloe opened her session first: the stack still reads in the
        // order of the names (`CHROME-374`).
        users: vec![me, chloe, bruno],
    }));
    let docs = RwSignal::new(vec![crate::landing::DocItem {
        document_id,
        doc_type: DocType::Prose,
        name: name.map(|n| ambre_core::Validated::parse(n).expect("a name")),
        updated_at: None,
        member_count: ambre_core::Count::<ambre_core::Members>::ONE,
        role: ambre_bus::Role::Owner,
        owner: None,
        expires_at: None,
    }]);
    let selection = RwSignal::new(ambre_chrome::Selection::Empty);
    let fold = RwSignal::new(ambre_chrome::Fold::Rail);
    let can_undo = RwSignal::new(ambre_chrome::Availability::Disabled);
    let can_redo = Signal::stored(ambre_chrome::Availability::Disabled);
    let ran = RwSignal::new(Vec::new());
    let (to_logic, from_shell) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let to_logic = crate::outbox::ShellOutbox::new(to_logic);
    let target: web_sys::HtmlElement = inner.body().expect("a body");
    let mounted = mount_owned(target, move || {
        view! {
            <leptos_router::components::Router>
                <div class="ambre-shell">
                    <header class="ambre-header">
                        <ShellHeader
                            theme_ctl=ambre_canvas::ThemeControl::new(ambre_canvas::Theme::Light)
                            to_logic=to_logic.clone()
                            theme_sig=RwSignal::new(ambre_canvas::Theme::Light)
                            toasts=Toasts::new()
                            chrome_status=RwSignal::new(ChromeStatus::default())
                            trash=RwSignal::new(crate::trash::Trash::default())
                            current_doc=RwSignal::new(Some(document_id))
                            share_open=RwSignal::new(ambre_chrome::Openness::Closed)
                            about_open=RwSignal::new(ambre_chrome::Openness::Closed)
                            settings_open=RwSignal::new(ambre_chrome::Openness::Closed)
                            username=RwSignal::new(ambre_core::Validated::parse("Alice Martin").ok())
                            me=RwSignal::new(Some(me))
                            peers=peers
                            members=members
                            docs=docs
                            palette=palette_command(DocType::Prose)
                            table=ambre_prose::ui::commands::COMMANDS
                            on_command=Callback::new(move |id| ran.update(|r| r.push(id)))
                            properties=Some((selection.into(), fold))
                            history=super::super::tables::history_reach(DocType::Prose, can_undo.into(), can_redo)
                            app_actions=app_actions.clone()
                        />
                    </header>
                </div>
            </leptos_router::components::Router>
        }
    });
    leptos::task::tick().await;
    let _ = frame.offset_width();
    let view = frame.content_window().expect("the frame's window");
    HeaderFrame {
        _mounted: mounted,
        frame,
        inner,
        view,
        from_shell,
        docs,
        selection,
        fold,
        can_undo,
        ran,
    }
}

/// The desktop header takes the measures of the mockup. It is 48 px tall
/// (`CHROME-261`), under a gradient mark (`CHROME-262`). The search field
/// is 34 px on the sunken ground, with `Ctrl K` in a key cap
/// (`CHROME-265`). Share is 32 px (`CHROME-266`). The avatar is 28 px,
/// with white initials at weight 700 (`CHROME-267`). The two
/// collaborators stand left of Share, each over the one before, and the
/// user is not among them (`CHROME-264`).
#[wasm_bindgen_test]
async fn the_desktop_header_takes_the_measures_of_the_mockup() {
    let h = mount_header(1280, Some("Plan")).await;
    assert_eq!(h.height(".ambre-header"), 48.0);
    // The word Ambre takes the type of the header, in a button 32 px tall
    // (`CHROME-599`, `CHROME-602`). The name follows the button by 10 px,
    // Share keeps 14 px from the avatar, and the avatar 16 px from the
    // edge (`CHROME-600`).
    let root = h.inner.document_element().expect("a root");
    for theme in ["light", "dark"] {
        root.set_attribute("data-theme", theme).expect("a theme");
        let brand = ".ambre-brand .ambre-header-menu-button";
        assert_eq!(h.css(".ambre-brand-name", "font-size"), "14px", "{theme}");
        assert_eq!(h.css(".ambre-brand-name", "font-weight"), "700", "{theme}");
        let button = h.rect(brand);
        assert!(
            (button.height() - 32.0).abs() <= 1.0,
            "{theme}: the button is {} px tall",
            button.height()
        );
        let to_name = h.rect(".ambre-doc-name").left() - button.right();
        assert!(
            (to_name - 10.0).abs() <= 1.0,
            "{theme}: the name starts {to_name} px after the button"
        );
        let avatar = h.rect(".ambre-account-menu .ambre-avatar");
        let to_avatar = avatar.left() - h.rect(".ambre-primary-button").right();
        assert!(
            (to_avatar - 14.0).abs() <= 1.0,
            "{theme}: Share is {to_avatar} px from the avatar"
        );
        let to_edge = h.rect(".ambre-header").right() - avatar.right();
        assert!(
            (to_edge - 16.0).abs() <= 1.0,
            "{theme}: the avatar is {to_edge} px from the edge"
        );
    }
    root.remove_attribute("data-theme").expect("no theme");
    assert!(
        h.css(".ambre-mark", "background-image")
            .starts_with("linear-gradient"),
        "{}",
        h.css(".ambre-mark", "background-image")
    );
    assert_eq!(h.height(".ambre-command-search"), 34.0);
    let probe = h.inner.create_element("div").expect("a probe");
    probe
        .set_attribute("style", "background: var(--surface-2)")
        .expect("a style");
    h.inner
        .body()
        .expect("a body")
        .append_child(&probe)
        .expect("appended");
    let surface_2 = h
        .view
        .get_computed_style(&probe)
        .expect("a style")
        .expect("a computed style")
        .get_property_value("background-color")
        .expect("a value");
    assert_eq!(
        h.css(".ambre-command-search", "background-color"),
        surface_2
    );
    let cap = h.el(".ambre-command-search .ambre-kbd");
    assert_eq!(cap.text_content().as_deref(), Some("Ctrl+K"));
    assert_eq!(
        h.css(".ambre-command-search .ambre-kbd", "border-bottom-width"),
        "2px"
    );
    assert_eq!(h.height(".ambre-primary-button"), 32.0);
    let own = ".ambre-account-menu .ambre-avatar";
    assert_eq!(h.height(own), 28.0);
    // The initials take the ink that reads on the identity colour,
    // white or black (`PROFILE-010`).
    let channels: Vec<u8> = h
        .css(own, "background-color")
        .trim_start_matches("rgb(")
        .trim_end_matches(')')
        .split(", ")
        .filter_map(|c| c.parse().ok())
        .collect();
    let [r, g, b] = <[u8; 3]>::try_from(channels).expect("an opaque colour");
    let [ir, ig, ib] = ambre_core::Rgb::from_channels(r, g, b)
        .initials_ink()
        .channels();
    assert_eq!(h.css(own, "color"), format!("rgb({ir}, {ig}, {ib})"));
    assert_eq!(h.css(own, "font-weight"), "700");
    // The collaborators, before Share, the user left out.
    let end = h.el(".ambre-header-end");
    assert!(
        end.first_element_child()
            .is_some_and(|e| e.class_name().contains("ambre-peers"))
    );
    let peers = h
        .inner
        .query_selector_all(".ambre-peers .ambre-avatar")
        .expect("a selector");
    assert_eq!(peers.length(), 2);
    let text = |i| {
        peers
            .item(i)
            .and_then(|n| n.text_content())
            .unwrap_or_default()
    };
    assert_eq!([text(0), text(1)], ["BR".to_owned(), "CH".to_owned()]);
    assert_eq!(h.css(".ambre-peers .ambre-avatar", "margin-left"), "-8px");
    assert_eq!(h.height(".ambre-peers .ambre-avatar"), 28.0);
    let title = h
        .el(".ambre-peers")
        .get_attribute("title")
        .unwrap_or_default();
    assert!(
        title.contains("Bruno Roy") && title.contains("Chloe Henry"),
        "{title}"
    );
    assert!(!title.contains("Alice"), "{title}");
    // The avatar menu shows the address of the user under the name
    // (`CHROME-310`).
    h.el(".ambre-account-menu .ambre-header-menu-button")
        .dyn_ref::<web_sys::HtmlElement>()
        .expect("an element")
        .click();
    leptos::task::tick().await;
    assert_eq!(
        h.el(".ambre-menu-who b + .ambre-menu-address")
            .text_content()
            .as_deref(),
        Some("m@example.org")
    );
    h.el(".ambre-menu-settings")
        .dyn_ref::<web_sys::HtmlElement>()
        .expect("an element")
        .click();
    leptos::task::tick().await;
    // A desktop shows no properties button, whether the panel is folded
    // to its rail or open (`CHROME-385`).
    assert_eq!(h.fold.get_untracked(), ambre_chrome::Fold::Rail);
    assert!(!h.shown(".ambre-doc-props"), "none beside the rail");
    h.fold.set(ambre_chrome::Fold::Open);
    leptos::task::tick().await;
    assert!(!h.shown(".ambre-doc-props"), "none beside the open panel");
    // The dark theme asks the browser for its dark scheme, so a native
    // scroll bar draws dark (`CHROME-491`).
    let root = h.inner.document_element().expect("a root");
    assert_eq!(h.css("html", "color-scheme"), "normal");
    root.set_attribute("data-theme", "dark").expect("a theme");
    assert_eq!(h.css("html", "color-scheme"), "dark");
    root.remove_attribute("data-theme").expect("no theme");
    h.frame.remove();
}

/// A phone header drops the search field of a document, its sync state
/// and Share (`CHROME-269`). While nothing is selected and the panel is
/// folded, it shows the properties of the document. A press opens the
/// context panel (`CHROME-268`), and the button stays beside the open
/// panel, as the mockup draws it (`CHROME-378`).
#[wasm_bindgen_test]
async fn a_phone_header_drops_search_and_share_and_offers_the_properties() {
    use wasm_bindgen::JsCast as _;
    let h = mount_header(370, Some("Plan")).await;
    assert_eq!(h.height(".ambre-header"), 48.0);
    assert!(!h.shown(".ambre-command-search"), "no search field");
    assert!(!h.shown(".ambre-primary-button"), "no Share");
    assert!(!h.shown(".ambre-sync"), "no sync state");
    assert!(!h.shown(".ambre-peers"), "no collaborators (`CHROME-380`)");
    assert!(h.shown(".ambre-doc-name"));
    assert!(h.shown(".ambre-account-menu"));
    assert!(h.shown(".ambre-doc-props"));
    h.el(".ambre-doc-props")
        .dyn_ref::<web_sys::HtmlElement>()
        .expect("an element")
        .click();
    leptos::task::tick().await;
    assert_eq!(h.fold.get_untracked(), ambre_chrome::Fold::Open);
    assert!(
        h.shown(".ambre-doc-props"),
        "a phone keeps it beside the open panel"
    );
    // A phone shows the chord of a header menu entry in its cap
    // (`CHROME-375`).
    h.el(".ambre-account-menu .ambre-header-menu-button")
        .dyn_ref::<web_sys::HtmlElement>()
        .expect("an element")
        .click();
    leptos::task::tick().await;
    let cap = ".ambre-menu-settings .ambre-kbd";
    assert!(h.shown(cap), "the chord of Settings shows on a phone");
    assert_eq!(h.css(cap, "border-bottom-width"), "2px");
    h.el(".ambre-header-menu-backdrop")
        .dyn_ref::<web_sys::HtmlElement>()
        .expect("an element")
        .dispatch_event(&web_sys::PointerEvent::new("pointerdown").expect("an event"))
        .expect("dispatched");
    leptos::task::tick().await;
    h.fold.set(ambre_chrome::Fold::Rail);
    h.selection.set(ambre_chrome::Selection::Held);
    leptos::task::tick().await;
    assert!(!h.shown(".ambre-doc-props"), "a selection hides it");
    h.frame.remove();
}

/// `CHROME-713`: the header of a phone 360 px wide shows Undo and Redo, on
/// targets 44 px wide and tall. With nothing to undo they stay in place, off.
/// Neither a step to undo nor a selection moves them, and a press keeps the
/// focus. A wider window shows none.
#[wasm_bindgen_test]
async fn a_phone_header_shows_undo_and_redo_in_one_place() {
    use wasm_bindgen::JsCast as _;
    let h = mount_header(360, Some("A long name of a document of the user")).await;
    let button = |name: &str| format!(".ambre-header-history [aria-label='{name}']");
    let (undo, redo) = (button("Undo"), button("Redo"));
    let off = |selector: &str| h.el(selector).has_attribute("disabled");
    for selector in [&undo, &redo] {
        let at = h.rect(selector);
        assert_eq!((at.width(), at.height()), (44.0, 44.0), "{selector}");
        assert!(off(selector), "{selector} with an empty history");
    }
    let bar = h.rect(".ambre-header");
    let end = h.rect(".ambre-account-menu").right();
    assert!(end <= bar.right(), "the avatar ends at {end}");
    let name = h.rect(".ambre-doc-name").width();
    assert!(name >= 80.0, "the name keeps {name} px");
    assert!(h.rect(&redo).right() <= h.rect(".ambre-account-menu").left() + 8.0);
    assert!(h.rect(".ambre-doc-props").right() <= h.rect(&undo).left() + 8.0);

    let place = h.rect(&undo).left();
    h.can_undo.set(ambre_chrome::Availability::Enabled);
    h.selection.set(ambre_chrome::Selection::Held);
    leptos::task::tick().await;
    assert!(!h.shown(".ambre-doc-props"));
    assert_eq!(h.rect(&undo).left(), place, "Undo stays in its place");
    assert!(!off(&undo) && off(&redo));
    for selector in [undo.as_str(), ".ambre-header-history"] {
        let init = web_sys::MouseEventInit::new();
        init.set_bubbles(true);
        init.set_cancelable(true);
        let down = web_sys::MouseEvent::new_with_mouse_event_init_dict("mousedown", &init)
            .expect("an event");
        let kept = !h.el(selector).dispatch_event(&down).expect("dispatched");
        assert!(kept, "{selector} keeps the focus where it is");
    }
    let press = |selector: &str| {
        h.el(selector)
            .dyn_ref::<web_sys::HtmlElement>()
            .expect("an element")
            .click();
    };
    press(&undo);
    press(&redo);
    assert_eq!(h.ran.get_untracked(), [ambre_prose::ui::commands::UNDO]);
    h.frame.remove();

    let wide = mount_header(1280, Some("Plan")).await;
    assert!(!wide.shown(".ambre-header-history"), "a desktop shows none");
    wide.frame.remove();
}

/// The header of a phone draws Present as its glyph alone, with no menu,
/// beside Undo and Redo (`CHROME-713`). The name keeps a readable width, and a
/// press starts the show.
#[wasm_bindgen_test]
async fn a_phone_header_draws_present_as_a_glyph() {
    use ambre_toile::{chrome::PresentSplit, message::Broadcast};
    use wasm_bindgen::JsCast as _;
    let presented = RwSignal::new(Vec::new());
    let live = RwSignal::new(Broadcast::Broadcasting);
    let split = move || {
        view! {
            <PresentSplit
                on_command=Callback::new(move |id| presented.update(|p| p.push(id)))
                live_start=live
                on_intent=Callback::new(|_| {})
            />
        }
    };
    let actions = || Some(ViewFn::from(split));
    let h = mount_header_with(360, Some("A long name of a board"), actions()).await;
    assert!(!h.shown(".ambre-present-menu"), "no menu on a phone");
    assert!(!h.shown(".ambre-present-go > span:last-child"), "no word");
    assert!(h.shown(".ambre-present-play"));
    let glyph = h.rect(".ambre-present-split");
    assert_eq!((glyph.width(), glyph.height()), (28.0, 28.0));
    let right = h.rect(".ambre-account-menu").right();
    assert!(right <= h.rect(".ambre-header").right(), "{right}");
    let name = h.rect(".ambre-doc-name").width();
    assert!(name >= 50.0, "the name keeps {name} px");
    h.el(".ambre-present-go")
        .dyn_ref::<web_sys::HtmlElement>()
        .expect("an element")
        .click();
    assert_eq!(
        presented.get_untracked(),
        [ambre_toile::ui::menu_bar::PRESENT]
    );
    h.frame.remove();

    let wide = mount_header_with(1280, Some("Plan"), actions()).await;
    assert!(
        wide.shown(".ambre-present-menu"),
        "a desktop keeps the menu"
    );
    wide.frame.remove();
}

/// The name of the document is edited in place (`CHROME-263`). Enter
/// renames the document through the one rename of the list, and Escape
/// restores the stored name. An unnamed document shows the placeholder
/// as a hint, and a blur that typed nothing stores nothing.
#[wasm_bindgen_test]
async fn the_name_of_the_document_is_edited_in_place() {
    use wasm_bindgen::JsCast as _;
    let key = |input: &web_sys::HtmlInputElement, key: &str| {
        let init = web_sys::KeyboardEventInit::new();
        init.set_key(key);
        init.set_bubbles(true);
        let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)
            .expect("a key");
        input.dispatch_event(&ev).expect("dispatched");
    };
    let renames = |h: &HeaderFrame| {
        std::iter::from_fn(|| h.from_shell.try_recv().ok())
            .filter_map(|cmd| match cmd {
                LogicCommand::Rest {
                    cmd: RestCommand::RenameDocument { name, .. },
                    ..
                } => Some(name.into_string()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let h = mount_header(1280, Some("Plan")).await;
    let field: web_sys::HtmlInputElement = h.el(".ambre-doc-name").dyn_into().expect("a field");
    assert_eq!(field.value(), "Plan");
    field.focus().expect("focused");
    field.set_value("Minutes");
    key(&field, "Enter");
    leptos::task::tick().await;
    assert_eq!(renames(&h), ["Minutes".to_owned()]);
    assert_eq!(
        h.docs
            .with_untracked(|d| d[0].name.as_ref().map(|n| n.as_str().to_owned())),
        Some("Minutes".to_owned())
    );
    field.focus().expect("focused");
    field.set_value("Draft");
    key(&field, "Escape");
    leptos::task::tick().await;
    assert_eq!(field.value(), "Minutes", "Escape restores the stored name");
    assert!(renames(&h).is_empty());
    h.frame.remove();

    let h = mount_header(1280, None).await;
    let field: web_sys::HtmlInputElement = h.el(".ambre-doc-name").dyn_into().expect("a field");
    assert_eq!(field.value(), "");
    assert_eq!(
        field.placeholder(),
        ambre_chrome::ComposedName::untitled_hint()
    );
    field.focus().expect("focused");
    field.blur().expect("blurred");
    leptos::task::tick().await;
    assert!(renames(&h).is_empty(), "the placeholder is never stored");
    h.frame.remove();
}

/// Mount the start of the header and the search field in a frame of
/// `width` pixels, under the shell stylesheet. Open the Ambre menu, then
/// read whether the palette entry and the label of the field show. Open
/// Export, then read whether its rows lie on the bottom edge as a sheet
/// and whether the way home still shows beside them.
async fn header_shown_at(width: u32) -> (bool, bool, bool, bool) {
    use wasm_bindgen::JsCast as _;
    let page = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let frame: web_sys::HtmlIFrameElement = page
        .create_element("iframe")
        .expect("a frame")
        .dyn_into()
        .expect("an iframe");
    let style = format!("width:{width}px;height:400px;border:0");
    frame.set_attribute("style", &style).expect("a style");
    page.body()
        .expect("a body")
        .append_child(&frame)
        .expect("appended");
    let inner = frame.content_document().expect("the frame's page");
    let sheet = inner.create_element("style").expect("a sheet");
    sheet.set_text_content(Some(include_str!("../../../styles.css")));
    inner
        .head()
        .expect("a head")
        .append_child(&sheet)
        .expect("appended");
    let docs = RwSignal::new(Vec::new());
    let current_doc = RwSignal::new(None);
    let palette = palette_command(DocType::Trame);
    let on_command = Callback::new(|_| {});
    let _mounted = mount_owned(inner.body().expect("a body"), move || {
        view! {
            <leptos_router::components::Router>
                <header class="ambre-header">
                    <HeaderTitle
                        docs=docs
                        current_doc=current_doc
                        palette=palette
                        table=trame_chrome::COMMANDS
                        on_command=on_command
                        about_open=RwSignal::new(ambre_chrome::Openness::Closed)
                        file_menu=file_menu(DocType::Trame)
                        booted=DocType::Trame
                    />
                    {palette.map(|command| view! { <ambre_chrome::CommandSearch command=command on_command=on_command /> })}
                </header>
            </leptos_router::components::Router>
        }
    });
    let _ = frame.offset_width();
    inner
        .query_selector(".ambre-brand .ambre-header-menu-button")
        .expect("a selector")
        .expect("the Ambre menu button")
        .dyn_ref::<web_sys::HtmlElement>()
        .expect("an element")
        .click();
    leptos::task::tick().await;
    let view = frame.content_window().expect("the frame's window");
    let shown = |selector: &str| {
        let el = inner
            .query_selector(selector)
            .expect("a selector")
            .unwrap_or_else(|| panic!("{selector}"));
        view.get_computed_style(&el)
            .expect("a style")
            .expect("a computed style")
            .get_property_value("display")
            .expect("a display")
            != "none"
    };
    let search = shown(".ambre-menu-search");
    assert!(shown(".ambre-menu-find"), "at every width (`CHROME-704`)");
    let label = shown(".ambre-command-search-label");
    // The way home is one row of the menu, as tall as the next: no rule
    // of the home screen lays it out.
    let height = |selector: &str| {
        inner
            .query_selector(selector)
            .expect("a selector")
            .unwrap_or_else(|| panic!("{selector}"))
            .get_bounding_client_rect()
            .height()
    };
    let (home_row, new_row) = (height(".ambre-menu-home"), height(".ambre-menu-new"));
    assert!(
        (home_row - new_row).abs() < 1.0,
        "the way home is {home_row} px tall, the next row {new_row} px"
    );
    inner
        .query_selector(".ambre-menu-export")
        .expect("a selector")
        .expect("the Export entry")
        .dyn_ref::<web_sys::HtmlElement>()
        .expect("an element")
        .click();
    leptos::task::tick().await;
    let sheet = inner
        .query_selector(".ambre-export-menu")
        .expect("a selector")
        .expect("the Export rows");
    let style = view
        .get_computed_style(&sheet)
        .expect("a style")
        .expect("a computed style");
    let rect = sheet.get_bounding_client_rect();
    let on_edge = style.get_property_value("position").expect("a position") == "fixed"
        && (rect.bottom() - 400.0).abs() < 1.0
        && (rect.width() - f64::from(width)).abs() < 1.0;
    let home = shown(".ambre-menu-home");
    frame.remove();
    (search, label, on_edge, home)
}

/// What [`export_measures_at`] reads of the Ambre menu and its Export
/// submenu.
struct ExportMeasures {
    /// The computed weight of each row of the menu and of Export.
    weights: Vec<String>,
    /// The width of Export.
    width: f64,
    /// The height of each row of Export.
    rows: Vec<f64>,
}

/// Mount the Ambre menu of a Prose page in a frame of `width` pixels. The
/// theme, the shell stylesheet and the reset of the page style it, in
/// `theme`. Open the menu, then Export, and read their rows.
async fn export_measures_at(width: u32, theme: &str) -> ExportMeasures {
    use wasm_bindgen::JsCast as _;
    let page = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let frame: web_sys::HtmlIFrameElement = page
        .create_element("iframe")
        .expect("a frame")
        .dyn_into()
        .expect("an iframe");
    let style = format!("width:{width}px;height:600px;border:0");
    frame.set_attribute("style", &style).expect("a style");
    page.body()
        .expect("a body")
        .append_child(&frame)
        .expect("appended");
    let inner = frame.content_document().expect("the frame's page");
    let sheet = inner.create_element("style").expect("a sheet");
    sheet.set_text_content(Some(&format!(
        "{PAGE_RESET}\n{}\n{}",
        ambre_canvas::theme::THEME_CSS,
        include_str!("../../../styles.css")
    )));
    inner
        .head()
        .expect("a head")
        .append_child(&sheet)
        .expect("appended");
    inner
        .document_element()
        .expect("a root")
        .set_attribute("data-theme", theme)
        .expect("a theme");
    let docs = RwSignal::new(Vec::new());
    let current_doc = RwSignal::new(None);
    let _mounted = mount_owned(inner.body().expect("a body"), move || {
        view! {
            <leptos_router::components::Router>
                <div class="ambre-shell">
                    <header class="ambre-header">
                        <HeaderTitle
                            docs=docs
                            current_doc=current_doc
                            palette=palette_command(DocType::Prose)
                            table=ambre_prose::ui::commands::COMMANDS
                            on_command=Callback::new(|_| {})
                            about_open=RwSignal::new(ambre_chrome::Openness::Closed)
                            file_menu=file_menu(DocType::Prose)
                        />
                    </header>
                </div>
            </leptos_router::components::Router>
        }
    });
    let _ = frame.offset_width();
    let click = |selector: &str| {
        inner
            .query_selector(selector)
            .expect("a selector")
            .unwrap_or_else(|| panic!("{selector}"))
            .dyn_ref::<web_sys::HtmlElement>()
            .expect("an element")
            .click();
    };
    click(".ambre-brand .ambre-header-menu-button");
    leptos::task::tick().await;
    click(".ambre-menu-export");
    leptos::task::tick().await;
    let view = frame.content_window().expect("the frame's window");
    let all = |selector: &str| {
        let list = inner.query_selector_all(selector).expect("a selector");
        (0..list.length())
            .filter_map(|i| list.item(i))
            .filter_map(|n| n.dyn_into::<web_sys::Element>().ok())
            .collect::<Vec<_>>()
    };
    let weights = all(".ambre-header-menu-list .ambre-menu-item")
        .iter()
        .map(|row| {
            view.get_computed_style(row)
                .expect("a style")
                .expect("a computed style")
                .get_property_value("font-weight")
                .expect("a weight")
        })
        .collect();
    let width = inner
        .query_selector(".ambre-export-menu")
        .expect("a selector")
        .expect("the Export rows")
        .get_bounding_client_rect()
        .width();
    let rows = all(".ambre-export-row")
        .iter()
        .map(|row| row.get_bounding_client_rect().height())
        .collect();
    frame.remove();
    ExportMeasures {
        weights,
        width,
        rows,
    }
}

/// The rows of the Ambre menu and of Export draw at the regular weight
/// (`CHROME-596`). This holds on a desktop and on the phone sheet, in
/// both themes. On a desktop Export is 300 px wide, and its longest
/// format wraps (`CHROME-597`).
#[wasm_bindgen_test]
async fn the_ambre_menu_draws_its_rows_at_the_weight_and_width_of_the_mockup() {
    for theme in ["light", "dark"] {
        let desk = export_measures_at(1280, theme).await;
        assert!(desk.weights.len() > 9, "{theme}: {:?}", desk.weights);
        assert!(
            desk.weights.iter().all(|w| w == "400"),
            "{theme}: {:?}",
            desk.weights
        );
        assert!(
            (desk.width - 300.0).abs() <= 1.0,
            "{theme}: Export is {} px wide",
            desk.width
        );
        let (low, high) = desk
            .rows
            .iter()
            .fold((f64::MAX, 0.0_f64), |(lo, hi), h| (lo.min(*h), hi.max(*h)));
        assert!(
            high > low + 10.0,
            "{theme}: no format wraps: {:?}",
            desk.rows
        );
        let phone = export_measures_at(400, theme).await;
        assert!(
            phone.weights.iter().all(|w| w == "400"),
            "{theme}, the phone sheet: {:?}",
            phone.weights
        );
    }
}

/// On a phone the search field keeps its icon alone (`CHROME-240`), and
/// the Ambre menu offers the palette (`CHROME-169`, `CHROME-297`). A
/// tablet and a desktop show the field whole, and their menu leaves the
/// entry to the field, as the mockup does. On a phone, Export lays its
/// rows out as a sheet on the bottom edge, in place of the menu
/// (`CHROME-302`). A wider window opens them beside the menu.
#[wasm_bindgen_test]
async fn a_phone_folds_the_search_field_and_offers_the_palette_in_the_menu() {
    assert_eq!(
        header_shown_at(400).await,
        (true, false, true, false),
        "a phone"
    );
    assert_eq!(
        header_shown_at(599).await,
        (true, false, true, false),
        "the widest phone"
    );
    assert_eq!(
        header_shown_at(600).await,
        (false, true, false, true),
        "a tablet"
    );
    assert_eq!(
        header_shown_at(1280).await,
        (false, true, false, true),
        "a desktop"
    );
}

/// Each application lays out its own rows (`CHROME-199`). The formula bar
/// is Trame's alone. No application lays out the tab strip, since Trame's
/// sheet tabs sit in the status bar (`CHROME-162`). No document page lays
/// out a command bar. A Prose page and a Trame sheet format from the
/// context panel (`CHROME-159`), and a board docks no bar of menus
/// (`CHROME-160`).
#[wasm_bindgen_test]
fn the_formula_bar_is_trames_alone_and_no_page_has_a_command_bar() {
    use ambre_chrome::RowShown::{Absent, Shown};
    let rows = |kind| {
        let r = shell_rows(kind);
        (r.toolbar, r.formula_bar, r.tabs)
    };
    assert_eq!(rows(DocType::Trame), (Absent, Shown, Absent));
    assert_eq!(rows(DocType::Toile), (Absent, Absent, Absent));
    assert_eq!(rows(DocType::Prose), (Absent, Absent, Absent));
}

/// `TOILE-065`: a followed web address opens in a fresh tab that can neither
/// reach back into this window nor learn where it came from. The page's own
/// `open` is swapped for a recorder, so the test opens no tab.
#[wasm_bindgen_test]
fn a_web_address_opens_in_a_fresh_tab_with_no_opener_and_no_referrer() {
    let window = web_sys::window().expect("a window");
    let key = wasm_bindgen::JsValue::from_str("open");
    let original = js_sys::Reflect::get(&window, &key).expect("window.open");
    let recorder = js_sys::Function::new_with_args(
        "url, target, features",
        "globalThis.__ambreOpened = [url, target, features]; return null;",
    );
    js_sys::Reflect::set(&window, &key, &recorder).expect("a writable open");
    let navigated = std::cell::Cell::new(false);
    follow_shell_nav(
        toile_chrome::ShellNav::Url("https://example.com/a".into()),
        &|_: &str, _| navigated.set(true),
        DocType::Toile,
    );
    js_sys::Reflect::set(&window, &key, &original).expect("open restored");
    let opened = js_sys::Reflect::get(&window, &"__ambreOpened".into()).expect("a record");
    let opened: Vec<String> = js_sys::Array::from(&opened)
        .iter()
        .filter_map(|v| v.as_string())
        .collect();
    assert_eq!(
        opened,
        ["https://example.com/a", "_blank", "noopener,noreferrer"]
    );
    assert!(!navigated.get(), "an address moved this tab");
}

/// Audit `P49`: a followed address that is no web address
/// opens nothing, whatever reached the shell. The page's own `open` is
/// swapped for a recorder, which stays empty.
#[wasm_bindgen_test]
fn an_address_that_is_no_web_address_opens_nothing() {
    let window = web_sys::window().expect("a window");
    let key = wasm_bindgen::JsValue::from_str("open");
    let original = js_sys::Reflect::get(&window, &key).expect("window.open");
    let recorder = js_sys::Function::new_with_args(
        "url",
        "globalThis.__ambreRefused = (globalThis.__ambreRefused || 0) + 1; return null;",
    );
    js_sys::Reflect::set(&window, &key, &recorder).expect("a writable open");
    for hostile in [
        "javascript:alert(1)",
        "file:///etc/passwd",
        "ms-officecmd:open",
        "https://exa mple.com",
    ] {
        follow_shell_nav(
            toile_chrome::ShellNav::Url(hostile.into()),
            &|_: &str, _| {},
            DocType::Toile,
        );
    }
    js_sys::Reflect::set(&window, &key, &original).expect("open restored");
    let opened = js_sys::Reflect::get(&window, &"__ambreRefused".into()).expect("a record");
    assert!(opened.is_undefined(), "an address opened a tab");
}

/// `TOILE-114`: a followed link to another Ambre document is opened by the
/// shell's own router, at the document's path, and opens no tab.
#[wasm_bindgen_test]
fn a_document_link_is_opened_by_the_shells_router() {
    let document_id = Id::<Document>::mint();
    let to = std::cell::RefCell::new(Vec::new());
    follow_shell_nav(
        toile_chrome::ShellNav::Document {
            document_id,
            doc_type: DocType::Toile,
        },
        &|path: &str, _| to.borrow_mut().push(path.to_owned()),
        DocType::Toile,
    );
    assert_eq!(
        *to.borrow(),
        [crate::route::doc_path(DocType::Toile, document_id)]
    );
}

/// A Murmure header names Murmure after the mark, with no chevron (the Murmure layout spec).
/// Its search field reads that it searches and goes to a channel. A Toile header names no
/// application, keeps its chevron and the words of the shell.
#[wasm_bindgen_test::wasm_bindgen_test]
async fn a_murmure_header_names_murmure_and_goes_to_a_channel() {
    use wasm_bindgen::JsCast as _;
    let page = web_sys::window()
        .and_then(|w| w.document())
        .expect("a page");
    let read = |container: &web_sys::Element, selector: &str| {
        container
            .query_selector(selector)
            .expect("a selector")
            .and_then(|el| el.text_content())
    };
    for (booted, app, search) in [
        (
            DocType::Murmure,
            Some("\u{b7} Murmure"),
            "Search or go to\u{2026}",
        ),
        (
            DocType::Toile,
            None,
            ambre_chrome::commands::shown(&ambre_chrome::SEARCH_LABEL),
        ),
    ] {
        let container = page.create_element("div").expect("a container");
        page.body()
            .expect("a body")
            .append_child(&container)
            .expect("appended");
        let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
        let (to_logic, _from_shell) =
            ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
                ambre_bus::conduit::ChannelSlots,
            >::of::<8>());
        let to_logic = crate::outbox::ShellOutbox::new(to_logic);
        let _mounted = mount_owned(target, move || {
            view! {
                <leptos_router::components::Router>
                    <header class="ambre-header">
                        <ShellHeader
                            theme_ctl=ambre_canvas::ThemeControl::new(ambre_canvas::Theme::Light)
                            to_logic=to_logic.clone()
                            theme_sig=RwSignal::new(ambre_canvas::Theme::Light)
                            toasts=Toasts::new()
                            chrome_status=RwSignal::new(ChromeStatus::default())
                            trash=RwSignal::new(crate::trash::Trash::default())
                            current_doc=RwSignal::new(None)
                            share_open=RwSignal::new(ambre_chrome::Openness::Closed)
                            about_open=RwSignal::new(ambre_chrome::Openness::Closed)
                            settings_open=RwSignal::new(ambre_chrome::Openness::Closed)
                            username=RwSignal::new(None)
                            me=RwSignal::new(None)
                            peers=RwSignal::new(None)
                            members=RwSignal::new(Vec::new())
                            docs=RwSignal::new(Vec::new())
                            palette=palette_command(booted)
                            table=palette_table(booted)
                            on_command=Callback::new(|_| {})
                            booted=booted
                        />
                    </header>
                </leptos_router::components::Router>
            }
        });
        leptos::task::tick().await;
        assert_eq!(read(&container, ".ambre-brand-app").as_deref(), app);
        let chevron = container
            .query_selector(".ambre-brand svg")
            .expect("a selector");
        assert_eq!(chevron.is_some(), app.is_none(), "{booted:?}");
        assert_eq!(
            read(&container, ".ambre-command-search-label").as_deref(),
            Some(search)
        );
        let field = container
            .query_selector(".ambre-command-search")
            .expect("a selector")
            .expect("the field");
        assert_eq!(field.get_attribute("aria-label").as_deref(), Some(search));
        container.remove();
    }
}

/// `CHROME-629`: the Export... row of the palette of Prose opens the Ambre
/// menu on its Export submenu, which lists each format.
#[wasm_bindgen_test]
async fn the_export_row_of_the_palette_opens_the_export_submenu() {
    use wasm_bindgen::JsCast as _;
    let page = web_sys::window()
        .and_then(|w| w.document())
        .expect("a document");
    let container = page.create_element("div").expect("a container");
    page.body()
        .expect("a body")
        .append_child(&container)
        .expect("appended");
    let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
    let _mounted = mount_owned(target, move || {
        view! {
            <leptos_router::components::Router>
                <HeaderTitle
                    docs=RwSignal::new(Vec::new())
                    current_doc=RwSignal::new(None)
                    palette=palette_command(DocType::Prose)
                    table=ambre_prose::ui::commands::COMMANDS
                    on_command=Callback::new(|_| {})
                    about_open=RwSignal::new(ambre_chrome::Openness::Closed)
                    file_menu=file_menu(DocType::Prose)
                    booted=DocType::Prose
                />
            </leptos_router::components::Router>
        }
    });
    leptos::task::tick().await;
    assert!(
        container
            .query_selector(".ambre-brand .ambre-header-menu-list")
            .expect("a selector")
            .is_none(),
        "the menu starts closed"
    );
    // The handler of the Prose page runs this for the palette row.
    ambre_chrome::show_export();
    leptos::task::tick().await;
    let list = container
        .query_selector(".ambre-brand .ambre-header-menu-list")
        .expect("a selector")
        .expect("the request opens the Ambre menu");
    let export = list
        .query_selector(".ambre-export-menu")
        .expect("a selector")
        .expect("the menu opens on its Export submenu");
    let text = export.text_content().unwrap_or_default();
    assert!(text.contains("PDF"), "{text}");
    assert_eq!(
        ambre_chrome::take_export_request(),
        ambre_chrome::MenuRequest::None,
        "the rows took the request"
    );
    // The request opened this menu alone: no other menu of the page is open.
    let open = page
        .query_selector_all(".ambre-header-menu-list")
        .expect("a selector");
    assert_eq!(open.length(), 1, "the request opened one menu alone");
    // Close it, so no later test meets an open menu.
    let backdrop: web_sys::HtmlElement = container
        .query_selector(".ambre-header-menu-backdrop")
        .expect("a selector")
        .expect("the backdrop of the open menu")
        .dyn_into()
        .expect("an element");
    let init = web_sys::PointerEventInit::new();
    init.set_bubbles(true);
    backdrop
        .dispatch_event(
            &web_sys::PointerEvent::new_with_event_init_dict("pointerdown", &init)
                .expect("a pointer event"),
        )
        .expect("dispatched");
    leptos::task::tick().await;
    assert!(
        container
            .query_selector(".ambre-header-menu-list")
            .expect("a selector")
            .is_none(),
        "the menu closed"
    );
    container.remove();
}

/// The way the router of a test moves the address, taken out of it.
type RouterNavigate = StoredValue<Option<Box<dyn Fn(&str)>>, leptos::reactive::owner::LocalStorage>;

/// Puts the navigation of the router around it into `held`. An address
/// moved through it lands on the router's own stack of paths. One moved
/// behind its back does not, and the router's next move to a path its
/// stack ends on writes no address (`leptos_router` 0.8,
/// `BrowserUrl::complete_navigation`).
#[leptos::component]
fn TakeNavigate(held: RouterNavigate) -> impl IntoView {
    let navigate = leptos_router::hooks::use_navigate();
    held.set_value(Some(Box::new(move |to: &str| {
        navigate(to, leptos_router::NavigateOptions::default());
    })));
}

/// `CHROME-756`, `CHROME-754`: the page of a document this build does not read
/// shows a card. It offers a reload while one may bring a newer build, and else
/// says whom to ask. A document of the trash keeps the card of the trash.
/// `CHROME-763`: one that needs its invite link asks for it.
#[wasm_bindgen_test]
async fn the_page_of_a_document_not_read_shows_its_card() {
    use crate::chrome_status::Refused;
    use crate::platform::Offered;
    use ambre_core::SchemaRefusal::{Newer, Unreadable};
    let id = Id::<Document>::mint();
    let docs = RwSignal::new(vec![crate::landing::DocItem {
        document_id: id,
        doc_type: DocType::Prose,
        name: Some(ambre_core::Validated::<ambre_core::Name>::parse("Plan").unwrap()),
        updated_at: None,
        member_count: ambre_core::Count::<ambre_core::Members>::ONE,
        role: ambre_core::Role::Owner,
        owner: None,
        expires_at: None,
    }]);
    let status = RwSignal::new(ChromeStatus::default());
    let current = RwSignal::new(Some(id));
    let container = document().create_element("div").unwrap();
    document().body().unwrap().append_child(&container).unwrap();
    let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
    let _mounted = mount_owned(target, move || refused_card(docs, status, current));
    let shown = |selector: &str| {
        container
            .query_selector(selector)
            .unwrap()
            .and_then(|found| found.text_content())
    };
    assert_eq!(shown(".ambre-gone-card"), None, "the document is read");

    for (refusal, head, says) in [
        (Newer, "This document needs a newer Ambre", "than this page"),
        (
            Unreadable,
            "This document cannot be opened",
            "could not read",
        ),
    ] {
        status.update(|s| s.refused = Some(Refused::Schema(refusal)));
        settle().await;
        let text = shown(".ambre-gone-card").unwrap();
        assert!(text.starts_with(head) && text.contains(says), "{text}");
        assert!(text.contains("Plan"), "{text}");
        let button = shown(".ambre-btn-primary").unwrap_or_default();
        assert_eq!(button.trim(), "Reload");
        assert!(shown(".ambre-gone-home").is_some());
    }
    status.update(|s| s.refused = Some(Refused::NeedsLink));
    settle().await;
    let text = shown(".ambre-gone-card").unwrap();
    assert!(text.starts_with("Open the invite link once"), "{text}");
    assert!(!text.contains("Plan"), "nothing of it opened: {text}");
    assert!(shown(".ambre-btn-primary").is_some_and(|button| button.trim() == "Reload"));

    status.update(|s| s.gone = Some(ambre_bus::TrashState::InTrash));
    settle().await;
    assert_eq!(shown(".ambre-gone-card"), None, "the trash has its card");
    container.remove();

    let last = document().create_element("div").unwrap();
    let target: web_sys::HtmlElement = last.clone().dyn_into().unwrap();
    let name = ambre_chrome::ComposedName::or_placeholder(None);
    let _view = mount_owned(target, move || {
        refused_view(Newer, Offered::Same, name.clone())
    });
    let text = last.text_content().unwrap();
    assert!(
        text.contains("Ask the person who runs your server"),
        "{text}"
    );
    assert!(last.query_selector(".ambre-btn-primary").unwrap().is_none());
}
