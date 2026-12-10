use super::*;
use wasm_bindgen_test::wasm_bindgen_test;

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
    assert_eq!(fed(DocType::Prose), ids(ambre_prose::commands::COMMANDS));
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
        Some(ambre_prose::commands::PALETTE)
    );
    assert_eq!(palette(DocType::Trame), Some(trame_chrome::PALETTE));
    assert_eq!(
        palette(DocType::Murmure),
        Some(ambre_murmure::ui::commands::PALETTE)
    );
}

/// `CHROME-307`: the Ambre menu of a board lists Start
/// presentation after Rename, under a rule, with its icon and its chord
/// `F5`. A press on it runs the start of the presentation.
#[wasm_bindgen_test]
async fn the_board_menu_starts_the_presentation_after_rename() {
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
    StoredValue::new_local(leptos::mount::mount_to(target, move || {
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
                />
            </leptos_router::components::Router>
        }
    }));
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
    let rename = classes
        .iter()
        .position(|c| c.contains("ambre-menu-rename"))
        .expect("Rename");
    assert!(
        classes[rename + 1].contains("ambre-menu-sep"),
        "{classes:?}"
    );
    assert!(
        classes[rename + 2].contains("ambre-menu-view"),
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
    }]);
    let current_doc = RwSignal::new(None);
    let ran = RwSignal::new(None::<StaticKey<Commands>>);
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
    StoredValue::new_local(leptos::mount::mount_to(target, move || {
        view! {
            <leptos_router::components::Router>
                <HeaderTitle
                    docs=docs
                    current_doc=current_doc
                    palette=palette_command(DocType::Prose)
                    table=ambre_prose::commands::COMMANDS
                    on_command=Callback::new(move |id| ran.set(Some(id)))
                    about_open=about_open
                    file_menu=file_menu(DocType::Prose)
                />
            </leptos_router::components::Router>
        }
    }));
    let query = |selector: &str| container.query_selector(selector).expect("a selector");
    let click = |selector: &str| {
        query(selector)
            .unwrap_or_else(|| panic!("{selector}"))
            .dyn_ref::<web_sys::HtmlElement>()
            .expect("an element")
            .click();
    };
    let brand = ".ambre-brand .ambre-header-menu-button";
    assert!(query("a.ambre-home").is_none(), "the menu starts closed");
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
            "ambre-home",
            "ambre-menu-new",
            "ambre-menu-import",
            "ambre-menu-export",
            "ambre-menu-print",
            "ambre-menu-history",
            "ambre-menu-rename",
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
    assert!(names[4].starts_with("Print"), "{}", names[4]);
    assert!(names[8].starts_with("Keyboard shortcuts"), "{}", names[8]);
    assert!(
        entries
            .iter()
            .all(|e| e.query_selector("svg").ok().flatten().is_some()),
        "an icon per entry"
    );
    // Version history alone is still to build (`CHROME-305`,
    // `CHROME-379`).
    for (k, entry) in entries.iter().enumerate() {
        assert_eq!(
            entry.get_attribute("aria-disabled").as_deref() == Some("true"),
            k == 5,
            "{}",
            kinds[k]
        );
    }

    // An entry still to build runs nothing.
    click(".ambre-menu-history");
    leptos::task::tick().await;
    assert_eq!(ran.get_untracked(), None);

    // Import... runs the one picker of the application.
    click(brand);
    leptos::task::tick().await;
    click(".ambre-menu-import");
    leptos::task::tick().await;
    assert_eq!(ran.get_untracked(), Some(ambre_prose::commands::IMPORT));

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
    assert!(query("a.ambre-home").is_some(), "the menu stays open");
    let rows = container
        .query_selector_all(".ambre-export-menu .ambre-export-row")
        .expect("the rows");
    let labels: Vec<String> = (0..rows.length())
        .filter_map(|i| rows.item(i)?.text_content())
        .map(|t| t.trim().to_owned())
        .collect();
    assert_eq!(labels.len(), ambre_prose::commands::FILE_MENU.exports.len());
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
    assert_eq!(ran.get_untracked(), Some(ambre_prose::commands::EXPORT_PDF));
    assert!(query("a.ambre-home").is_none(), "a row closes the menu");

    click(brand);
    leptos::task::tick().await;
    click(".ambre-menu-search");
    leptos::task::tick().await;
    assert_eq!(ran.get_untracked(), Some(ambre_prose::commands::PALETTE));
    click(brand);
    leptos::task::tick().await;
    click(".ambre-menu-help");
    leptos::task::tick().await;
    assert_eq!(about_open.get_untracked(), ambre_chrome::Openness::Open);

    click(brand);
    leptos::task::tick().await;
    let home = query("a.ambre-home").expect("the way home");
    assert_eq!(home.get_attribute("href").as_deref(), Some("/"));

    current_doc.set(Some(document_id));
    leptos::task::tick().await;
    let name = query(".ambre-doc-name").expect("the name of the open document");
    let name: &web_sys::HtmlInputElement = name.dyn_ref().expect("a field");
    assert_eq!(name.value(), "Plan");

    // A plain click moves the address bar home, which the frame loop reads.
    let window = web_sys::window().expect("a window");
    let history = window.history().expect("a history");
    let runner = window.location().href().expect("the runner address");
    let doc = crate::route::doc_path(DocType::Prose, document_id);
    history
        .push_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&doc))
        .expect("a document address");
    let button = query(brand).expect("the Ambre menu button");
    home.dyn_ref::<web_sys::HtmlElement>()
        .expect("an element")
        .click();
    leptos::task::tick().await;
    let path = window.location().pathname().expect("a path");
    history
        .replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&runner))
        .expect("the runner address back");
    assert_eq!(path, "/", "the address bar goes home");
    assert!(
        button.is_connected(),
        "the page did not reload (`CHROME-205`)"
    );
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
    StoredValue::new_local(leptos::mount::mount_to(target, move || {
        provide_context(crate::creating::Creator {
            to_logic: outbox,
            toasts: ambre_chrome::Toasts::new(),
        });
        view! {
            <leptos_router::components::Router>
                <HeaderTitle
                    docs=docs
                    current_doc=current_doc
                    palette=palette_command(DocType::Prose)
                    table=ambre_prose::commands::COMMANDS
                    on_command=Callback::new(move |id| ran.set(Some(id)))
                    about_open=RwSignal::new(ambre_chrome::Openness::Closed)
                    on_rename=Some(Callback::new(|_| {}))
                    file_menu=file_menu(DocType::Prose)
                    booted=DocType::Prose
                />
            </leptos_router::components::Router>
        }
    }));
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
    assert_eq!(ran.get_untracked(), Some(ambre_prose::commands::EXPORT_PDF));
    assert!(query("a.ambre-home").is_none(), "Print closes the menu");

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
    let chorded: Vec<&ambre_chrome::commands::Command> = ambre_prose::commands::COMMANDS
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
    assert!(query("a.ambre-home").is_some(), "the menu stays open");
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
    leptos::task::tick().await;
    let path = window.location().pathname().expect("a path");
    history
        .replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&runner))
        .expect("the runner address back");
    assert_eq!(path, crate::route::doc_path(DocType::Prose, created));
    assert!(query("a.ambre-home").is_none(), "a row closes the menu");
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
    StoredValue::new_local(leptos::mount::mount_to(target, move || {
        view! {
            <leptos_router::components::Router>
                <header class="ambre-header">
                    <ShellHeader
                        theme_ctl=ambre_canvas::ThemeControl::new(ambre_canvas::Theme::Light)
                        to_logic=to_logic.clone()
                        theme_sig=theme_sig
                        toasts=Toasts::new()
                        chrome_status=RwSignal::new(ChromeStatus::default())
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
    }));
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

    // The avatar menu lists the name, Settings, the theme with its
    // value, and Sign out, in that order (`CHROME-309`).
    press(".ambre-account-menu .ambre-header-menu-button");
    leptos::task::tick().await;
    let items = container
        .query_selector_all(".ambre-account-menu [role=\"menuitem\"]")
        .expect("a selector");
    let kinds: Vec<String> = (0..items.length())
        .filter_map(|i| items.item(i)?.dyn_into::<web_sys::Element>().ok())
        .map(|e| e.class_name())
        .collect();
    assert_eq!(kinds.len(), 3, "{kinds:?}");
    assert!(kinds[0].contains("ambre-menu-settings"), "{kinds:?}");
    assert!(kinds[1].contains("ambre-menu-theme"), "{kinds:?}");
    assert!(kinds[2].contains("ambre-menu-sign-out"), "{kinds:?}");
    assert!(
        container
            .query_selector(".ambre-account-menu .ambre-menu-who + hr + .ambre-menu-settings")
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
    frame: web_sys::HtmlIFrameElement,
    inner: web_sys::Document,
    view: web_sys::Window,
    from_shell: ambre_bus::conduit::Receiver<LogicCommand>,
    docs: RwSignal<Vec<crate::landing::DocItem>>,
    selection: RwSignal<ambre_chrome::Selection>,
    fold: RwSignal<ambre_chrome::Fold>,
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

/// Mount the header of a Prose page in a shell frame of `width` pixels,
/// under the theme and the shell stylesheet. The open document is named
/// `name`, and two collaborators and the user have a session open on it.
async fn mount_header(width: u32, name: Option<&str>) -> HeaderFrame {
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
        "{}\n{}",
        ambre_canvas::theme::THEME_CSS,
        include_str!("../../styles.css")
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
        role: Role::Editor,
        standing: ambre_bus::MemberStanding::Verified,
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
    }]);
    let selection = RwSignal::new(ambre_chrome::Selection::Empty);
    let fold = RwSignal::new(ambre_chrome::Fold::Rail);
    let (to_logic, from_shell) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
        ambre_bus::conduit::ChannelSlots,
    >::of::<8>());
    let to_logic = crate::outbox::ShellOutbox::new(to_logic);
    let target: web_sys::HtmlElement = inner.body().expect("a body");
    StoredValue::new_local(leptos::mount::mount_to(target, move || {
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
                            table=ambre_prose::commands::COMMANDS
                            on_command=Callback::new(|_| {})
                            properties=Some((selection.into(), fold))
                        />
                    </header>
                </div>
            </leptos_router::components::Router>
        }
    }));
    leptos::task::tick().await;
    let _ = frame.offset_width();
    let view = frame.content_window().expect("the frame's window");
    HeaderFrame {
        frame,
        inner,
        view,
        from_shell,
        docs,
        selection,
        fold,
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
    assert_eq!(cap.text_content().as_deref(), Some("Ctrl K"));
    assert_eq!(
        h.css(".ambre-command-search .ambre-kbd", "border-bottom-width"),
        "2px"
    );
    assert_eq!(h.height(".ambre-primary-button"), 32.0);
    let own = ".ambre-account-menu .ambre-avatar";
    assert_eq!(h.height(own), 28.0);
    assert_eq!(h.css(own, "color"), "rgb(255, 255, 255)");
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
    sheet.set_text_content(Some(include_str!("../../styles.css")));
    inner
        .head()
        .expect("a head")
        .append_child(&sheet)
        .expect("appended");
    let docs = RwSignal::new(Vec::new());
    let current_doc = RwSignal::new(None);
    let palette = palette_command(DocType::Trame);
    let on_command = Callback::new(|_| {});
    StoredValue::new_local(leptos::mount::mount_to(
        inner.body().expect("a body"),
        move || {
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
                        />
                        {palette.map(|command| view! { <ambre_chrome::CommandSearch command=command on_command=on_command /> })}
                    </header>
                </leptos_router::components::Router>
            }
        },
    ));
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
    let label = shown(".ambre-command-search-label");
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
    let home = shown(".ambre-home");
    frame.remove();
    (search, label, on_edge, home)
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
        StoredValue::new_local(leptos::mount::mount_to(target, move || {
            view! {
                <leptos_router::components::Router>
                    <header class="ambre-header">
                        <ShellHeader
                            theme_ctl=ambre_canvas::ThemeControl::new(ambre_canvas::Theme::Light)
                            to_logic=to_logic.clone()
                            theme_sig=RwSignal::new(ambre_canvas::Theme::Light)
                            toasts=Toasts::new()
                            chrome_status=RwSignal::new(ChromeStatus::default())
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
        }));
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
