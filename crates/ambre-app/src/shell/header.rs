// ambre-app/src/shell/header.rs
// ============================================================================
// The rows the two header menus take from the command tables
// (`ambre-spec-shell.md` section 2). The Ambre menu holds what acts on the
// document as a file (`CHROME-154`). The avatar menu holds what acts on the
// person (`CHROME-156`). Each row reads its words and its chord from the
// description of its command, so no row carries a word of its own
// (`UI-THREAD-036`).
// ============================================================================

use super::super::*;
use ambre_bus::DocType;
use ambre_chrome::Show;
use ambre_chrome::commands::{
    Command, ExportGlyph, ExportRow, FileMenu, FunctionKey, Home, Key, KeyBinding, KeyChar,
    ModifierKeys, TitleWords, words,
};
use ambre_core::{Commands, CssClasses, StaticKey};

/// The commands of `table` that `region` homes, in the order of the table.
/// `skip` names a command the menu already shows in a row of its own, such
/// as the palette of the Ambre menu.
pub(crate) fn homed_rows(
    table: &'static [Command],
    region: Home,
    skip: Option<StaticKey<Commands>>,
) -> Vec<&'static Command> {
    table
        .iter()
        .filter(|c| c.home == region && Some(c.id) != skip)
        .collect()
}

/// The rows of a header menu for each command `region` homes. A row is a
/// `menuitem` that names its command, shows its chord, and runs it through
/// the one command path. A row the page holds unavailable is disabled, such
/// as an undo with nothing to undo (`UNDO-006`).
#[component]
pub(crate) fn HomedRows(
    /// The table of the booted application.
    table: &'static [Command],
    /// The region whose commands the rows show.
    region: Home,
    /// A command the menu shows in a row of its own.
    #[prop(optional_no_strip)]
    skip: Option<StaticKey<Commands>>,
    /// The one command path of the shell.
    on_command: Callback<StaticKey<Commands>>,
    /// The commands the page holds unavailable.
    #[prop(optional, into)]
    disabled: Option<Signal<Vec<StaticKey<Commands>>>>,
) -> impl IntoView {
    homed_rows(table, region, skip)
        .into_iter()
        .map(|command| {
            let id = command.id;
            let label = command.title.pick(&ambre_chrome::language()).into_string();
            let off = move || disabled.is_some_and(|d| d.with(|ids| ids.contains(&id)));
            view! {
                <button
                    role="menuitem"
                    class="ambre-menu-item ambre-menu-command"
                    data-reach=ambre_chrome::commands::Reach::Command(id).marker()
                    aria-keyshortcuts=command.chord().map(|c| c.to_string())
                    disabled=off
                    on:click=move |_| on_command.run(id)
                >
                    <span>{label}</span>
                    {command.chord().map(|c| view! { <ambre_chrome::Kbd binding=c /> })}
                </button>
            }
        })
        .collect_view()
}

/// The chords the mockup shows beside Print, Rename and Keyboard shortcuts.
/// [`listen_to_file_chords`] runs each one as its entry does (`CHROME-372`).
const PRINT_CHORD: KeyBinding = KeyBinding::primary(KeyChar::P);
const RENAME_CHORD: KeyBinding = KeyBinding::new(ModifierKeys::NONE, Key::F(FunctionKey::F2));
const SHORTCUTS_CHORD: KeyBinding = KeyBinding::primary(KeyChar::new('/'));
/// The chord the mockup shows beside Settings (`CHROME-314`).
pub(crate) use ambre_chrome::commands::shared::SETTINGS_CHORD;

/// The words of `words` in the interface language.
fn said(words: &TitleWords) -> impl IntoView + use<> {
    words.pick(&ambre_chrome::language()).into_string()
}

/// An entry of a header menu whose command is still to build: it shows as
/// unavailable, and a press runs nothing (`CHROME-305`). It keeps the focus
/// of the keys, so the arrows still walk past it.
pub(crate) fn unavailable(
    icon: icondata::Icon,
    label: TitleWords,
    class: StaticKey<CssClasses>,
    chord: Option<KeyBinding>,
) -> impl IntoView {
    view! {
        <button role="menuitem" class=format!("ambre-menu-item {}", class.as_str()) aria-disabled="true">
            <Icon icon=icon />
            <span>{said(&label)}</span>
            {chord.map(|c| view! { <ambre_chrome::Kbd binding=c /> })}
        </button>
    }
}

/// The glyph of a row of the Export submenu.
fn export_icon(glyph: ExportGlyph) -> icondata::Icon {
    match glyph {
        ExportGlyph::Download => icondata::LuArrowDownToLine,
        ExportGlyph::Print => icondata::LuPrinter,
        ExportGlyph::Image => icondata::LuImage,
    }
}

/// The rows of the Export submenu: each names its format and its extension,
/// and runs its command through the one command path (`CHROME-300`). The
/// rows of the mockup come first, then a separator and the other formats
/// (`CHROME-386`).
fn export_rows(
    menu: &'static FileMenu,
    on_command: Callback<StaticKey<Commands>>,
) -> impl IntoView {
    let groups = menu.export_groups();
    let sep = (!groups.others.is_empty())
        .then(|| view! { <hr class="ambre-menu-sep ambre-export-sep" /> });
    view! {
        {export_group(groups.mockup, on_command)}
        {sep}
        {export_group(groups.others, on_command)}
    }
}

/// One group of rows of the Export submenu.
fn export_group(
    rows: &'static [ExportRow],
    on_command: Callback<StaticKey<Commands>>,
) -> impl IntoView {
    rows.iter()
        .map(|row| {
            let id = row.command;
            view! {
                <button
                    role="menuitem"
                    class="ambre-menu-item ambre-export-row"
                    data-reach=ambre_chrome::commands::Reach::Command(id).marker()
                    on:click=move |_| on_command.run(id)
                >
                    <Icon icon=export_icon(row.glyph) />
                    <span>{said(&row.label)}</span>
                </button>
            }
        })
        .collect_view()
}

/// The glyph of a kind of document in the New document submenu.
fn kind_icon(kind: DocType) -> icondata::Icon {
    match kind {
        DocType::Prose => icondata::LuFileText,
        DocType::Trame => icondata::LuSheet,
        DocType::Toile => icondata::LuPresentation,
        DocType::Murmure => icondata::LuMessagesSquare,
        DocType::Settings => icondata::LuSlidersVertical,
    }
}

/// The rows of the New document submenu: one per kind the launcher creates,
/// in its order (`CHROME-368`). A pick opens a new document of that kind, as
/// the New document picker of the home screen does.
fn new_rows(booted: DocType) -> impl IntoView {
    let navigate = leptos_router::hooks::use_navigate();
    let creator = use_context::<crate::creating::Creator>();
    DocType::creatable()
        .iter()
        .map(|&kind| {
            let navigate = navigate.clone();
            let creator = creator.clone();
            view! {
                <button
                    role="menuitem"
                    class="ambre-menu-item ambre-new-row"
                    data-kind=kind.name()
                    on:click=move |_| {
                        // The Logic thread mints the id and stores the first
                        // state; the page opens it then (`BUS-047`).
                        let Some(creator) = creator.as_ref() else {
                            return;
                        };
                        let navigate = navigate.clone();
                        crate::creating::ask(&creator.to_logic, creator.toasts, kind, move |kind, document_id| {
                            crate::landing::open_document(&navigate, kind, document_id, booted);
                        });
                    }
                >
                    <Icon icon=kind_icon(kind) />
                    <span>{kind.generic_label()}</span>
                </button>
            }
        })
        .collect_view()
}

/// Puts the keys in the name of the open document, its text selected, as a
/// press on the name does (`CHROME-370`). A page with no open document has no
/// name to edit, and the press does nothing.
fn edit_the_name() {
    use wasm_bindgen::JsCast as _;
    let field = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.query_selector(".ambre-doc-name").ok().flatten())
        .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok());
    if let Some(field) = field {
        let _ = field.focus();
        field.select();
    }
}

/// The entry of the Ambre menu that a chord of the page runs (`CHROME-372`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileChord {
    /// `Ctrl+P`: the paged export (`CHROME-369`).
    Print,
    /// `F2`: the name in place (`CHROME-370`).
    Rename,
    /// `Ctrl+/`: the list of the shortcuts (`CHROME-371`).
    Shortcuts,
}

impl FileChord {
    /// The entry that `chord` runs, or `None` for a chord of no entry.
    pub(crate) fn of(chord: KeyBinding) -> Option<Self> {
        [
            (PRINT_CHORD, Self::Print),
            (RENAME_CHORD, Self::Rename),
            (SHORTCUTS_CHORD, Self::Shortcuts),
        ]
        .into_iter()
        .find_map(|(bound, entry)| (bound == chord).then_some(entry))
    }
}

/// Runs Print, Rename and Keyboard shortcuts from their chords, as their
/// entries do, while the menu is closed (`CHROME-372`). The listener sits on
/// the window, so the content pipe and the keymap of the application read
/// the key first. A key either of them consumed stays theirs: `F2` on a
/// Trame grid edits the cell (`CHROME-461`). Print without a paged row runs
/// nothing, as its entry does (`CHROME-305`), and leaves the key alone.
pub(crate) fn listen_to_file_chords(
    menu: &'static FileMenu,
    on_command: Callback<StaticKey<Commands>>,
    shortcuts_open: RwSignal<ambre_chrome::Openness>,
) {
    let keys = window_event_listener(leptos::ev::keydown, move |ev| {
        if ev.default_prevented() {
            return;
        }
        let Some(entry) = ambre_chrome::keybinding_from_event(&ev).and_then(FileChord::of) else {
            return;
        };
        match entry {
            FileChord::Print => {
                let Some(id) = menu.print() else {
                    return;
                };
                on_command.run(id);
            }
            FileChord::Rename => edit_the_name(),
            FileChord::Shortcuts => shortcuts_open.set(ambre_chrome::Openness::Open),
        }
        ev.prevent_default();
    });
    on_cleanup(move || keys.remove());
}

/// The opening of one submenu of the Ambre menu. Two submenus never show at
/// once: opening one closes the other.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Submenu {
    None,
    New,
    Export,
}

/// The entries of the Ambre menu of Prose, Trame and Toile, in the order of
/// the shared chrome mockup (`CHROME-296`). The way home comes first
/// (`CHROME-155`). Search for a command shows on a phone alone, before the
/// keyboard shortcuts (`CHROME-297`). New document and Export open their
/// submenu in place (`CHROME-300`, `CHROME-368`). A phone lays the submenu
/// out as a sheet on the bottom edge (`CHROME-302`).
///
/// Print runs the paged export, Rename edits the name in place, and Keyboard
/// shortcuts opens their list (`CHROME-308`). Help opens the about dialog
/// (`CHROME-306`).
#[component]
pub(crate) fn FileRows(
    /// The file entries the application declares.
    menu: &'static FileMenu,
    /// The palette command of the booted application.
    palette: Option<&'static Command>,
    /// The one command path of the shell.
    on_command: Callback<StaticKey<Commands>>,
    about_open: RwSignal<ambre_chrome::Openness>,
    /// The list of the keyboard shortcuts (`CHROME-371`).
    shortcuts_open: RwSignal<ambre_chrome::Openness>,
    /// Goes home in place, or leaves a modified click to the browser.
    go_home: Callback<web_sys::MouseEvent>,
    /// The application the page booted, which a new document of another
    /// kind leaves.
    booted: DocType,
) -> impl IntoView {
    // Each opening of the menu draws these rows again, so each submenu
    // starts closed.
    let sub = RwSignal::new(Submenu::None);
    let toggle = move |ev: web_sys::MouseEvent, which: Submenu| {
        // The submenu opens inside the menu, so the press must not reach the
        // menu, which closes on any click.
        ev.stop_propagation();
        sub.update(|s| *s = if *s == which { Submenu::None } else { which });
    };
    let expanded = move |which: Submenu| if sub.get() == which { "true" } else { "false" };
    let import = menu.import;
    let import_chord = ambre_chrome::commands::shared::IMPORT_CHORDS
        .first()
        .copied();
    let print = menu.print();
    view! {
        <a role="menuitem" class="ambre-menu-item ambre-menu-home" href="/" on:click=move |ev| go_home.run(ev)>
            <Icon icon=icondata::LuHouse />
            <span>{said(&words!("Ambre home", "Accueil Ambre"))}</span>
        </a>
        <hr class="ambre-menu-sep" />
        <div class="ambre-menu-sub">
            <button
                role="menuitem"
                class="ambre-menu-item ambre-menu-new"
                aria-haspopup="menu"
                aria-expanded=move || expanded(Submenu::New)
                on:click=move |ev| toggle(ev, Submenu::New)
            >
                <Icon icon=icondata::LuPlus />
                <span>{said(&words!("New document", "Nouveau document"))}</span>
                <span class="ambre-menu-trail" aria-hidden="true">"\u{25b8}"</span>
            </button>
            <Show when=move || sub.get() == Submenu::New>
                <div class="ambre-submenu ambre-new-menu" role="group" aria-label=words!("New document", "Nouveau document").pick(&ambre_chrome::language()).into_string()>
                    <div class="ambre-export-grab" aria-hidden="true"></div>
                    <div class="ambre-export-head">
                        <b>{said(&words!("New document", "Nouveau document"))}</b>
                        <button class="ambre-export-close" aria-label=words!("Close", "Fermer").pick(&ambre_chrome::language()).into_string()>
                            <Icon icon=icondata::LuX />
                        </button>
                    </div>
                    {new_rows(booted)}
                </div>
            </Show>
        </div>
        <button
            role="menuitem"
            class="ambre-menu-item ambre-menu-import"
            data-reach=ambre_chrome::commands::Reach::Command(import).marker()
            aria-keyshortcuts=import_chord.map(|c| c.to_string())
            on:click=move |_| on_command.run(import)
        >
            <Icon icon=icondata::LuArrowUpFromLine />
            <span>{said(&words!("Import...", "Importer..."))}</span>
            {import_chord.map(|c| view! { <ambre_chrome::Kbd binding=c /> })}
        </button>
        <div class="ambre-menu-sub">
            <button
                role="menuitem"
                class="ambre-menu-item ambre-menu-export"
                aria-haspopup="menu"
                aria-expanded=move || expanded(Submenu::Export)
                on:click=move |ev| toggle(ev, Submenu::Export)
            >
                <Icon icon=icondata::LuArrowDownToLine />
                <span>{said(&words!("Export", "Exporter"))}</span>
                <span class="ambre-menu-trail" aria-hidden="true">"\u{25b8}"</span>
            </button>
            <Show when=move || sub.get() == Submenu::Export>
                <div class="ambre-submenu ambre-export-menu" role="group" aria-label=words!("Export", "Exporter").pick(&ambre_chrome::language()).into_string()>
                    <div class="ambre-export-grab" aria-hidden="true"></div>
                    <div class="ambre-export-head">
                        <b>{said(&words!("Export", "Exporter"))}</b>
                        <button class="ambre-export-close" aria-label=words!("Close", "Fermer").pick(&ambre_chrome::language()).into_string()>
                            <Icon icon=icondata::LuX />
                        </button>
                    </div>
                    {export_rows(menu, on_command)}
                </div>
            </Show>
        </div>
        {setup_rows(menu, booted, on_command)}
        {match print {
            Some(id) => view! {
                <button
                    role="menuitem"
                    class="ambre-menu-item ambre-menu-print"
                    data-reach=ambre_chrome::commands::Reach::Command(id).marker()
                    on:click=move |_| on_command.run(id)
                >
                    <Icon icon=icondata::LuPrinter />
                    <span>{said(&words!("Print", "Imprimer"))}</span>
                    <ambre_chrome::Kbd binding=PRINT_CHORD />
                </button>
            }
            .into_any(),
            None => unavailable(icondata::LuPrinter, words!("Print", "Imprimer"), StaticKey::new("ambre-menu-print"), Some(PRINT_CHORD)).into_any(),
        }}
        {unavailable(icondata::LuHistory, words!("Version history", "Historique des versions"), StaticKey::new("ambre-menu-history"), None)}
        <button role="menuitem" class="ambre-menu-item ambre-menu-rename" on:click=move |_| edit_the_name()>
            <Icon icon=icondata::LuPencilLine />
            <span>{said(&words!("Rename", "Renommer"))}</span>
            <ambre_chrome::Kbd binding=RENAME_CHORD />
        </button>
        {view_rows(menu, booted, on_command)}
        <hr class="ambre-menu-sep" />
        {palette.map(|command| {
            let id = command.id;
            view! {
                <button
                    role="menuitem"
                    class="ambre-menu-item ambre-menu-search"
                    data-reach=ambre_chrome::commands::Reach::Command(id).marker()
                    on:click=move |_| on_command.run(id)
                >
                    <Icon icon=icondata::LuSearch />
                    <span>{ambre_chrome::commands::shown(&ambre_chrome::SEARCH_LABEL)}</span>
                </button>
            }
        })}
        <button
            role="menuitem"
            class="ambre-menu-item ambre-menu-shortcuts"
            aria-haspopup="dialog"
            on:click=move |_| shortcuts_open.set(ambre_chrome::Openness::Open)
        >
            <Icon icon=icondata::LuKeyboard />
            <span>{said(&words!("Keyboard shortcuts", "Raccourcis clavier"))}</span>
            <ambre_chrome::Kbd binding=SHORTCUTS_CHORD />
        </button>
        <button
            role="menuitem"
            class="ambre-menu-item ambre-menu-help"
            aria-haspopup="dialog"
            on:click=move |_| about_open.set(ambre_chrome::Openness::Open)
        >
            <Icon icon=icondata::LuCircleHelp />
            <span>{said(&words!("Help", "Aide"))}</span>
        </button>
    }
}

/// The commands on the view that the Ambre menu of `booted` lists after
/// Rename, under a rule. The board lists the start of its presentation
/// (`CHROME-307`). Each row takes its words and its chord from
/// the table of the application.
fn view_rows(
    menu: &'static FileMenu,
    booted: DocType,
    on_command: Callback<StaticKey<Commands>>,
) -> impl IntoView {
    let table = super::app_root::palette_table(booted);
    let glyph = super::app_root::palette_icon(booted);
    let rows = menu.view_rows;
    let entries: Vec<_> = rows
        .iter()
        .filter_map(|&id| ambre_chrome::commands::find(table, id))
        .collect();
    (!entries.is_empty()).then(|| {
        let buttons = entries
            .into_iter()
            .map(|command| {
                let id = command.id;
                let chord = command.chord();
                let icon = glyph(command);
                view! {
                    <button
                        role="menuitem"
                        class="ambre-menu-item ambre-menu-view"
                        data-reach=ambre_chrome::commands::Reach::Command(id).marker()
                        aria-keyshortcuts=chord.map(|c| c.to_string())
                        on:click=move |_| on_command.run(id)
                    >
                        {icon.map(|icon| view! { <Icon icon=icon /> })}
                        <span>{said(&command.title)}</span>
                        {chord.map(|c| view! { <ambre_chrome::Kbd binding=c /> })}
                    </button>
                }
            })
            .collect_view();
        view! {
            <hr class="ambre-menu-sep" />
            {buttons}
        }
    })
}

/// The commands on the setup of the document that the Ambre menu of `booted`
/// lists between Export and Print: Page setup... in Prose. Each row takes its words from the table of the
/// application, and its icon from the map the palette reads.
fn setup_rows(
    menu: &'static FileMenu,
    booted: DocType,
    on_command: Callback<StaticKey<Commands>>,
) -> impl IntoView {
    let table = super::app_root::palette_table(booted);
    let glyph = super::app_root::palette_icon(booted);
    menu.setup_rows
        .iter()
        .filter_map(|&id| ambre_chrome::commands::find(table, id))
        .map(|command| {
            let id = command.id;
            let icon = glyph(command);
            view! {
                <button
                    role="menuitem"
                    class="ambre-menu-item ambre-menu-setup"
                    data-reach=ambre_chrome::commands::Reach::Command(id).marker()
                    on:click=move |_| on_command.run(id)
                >
                    {icon.map(|icon| view! { <Icon icon=icon /> })}
                    <span>{said(&command.title)}</span>
                </button>
            }
        })
        .collect_view()
}

/// The list of the keyboard shortcuts of the booted application
/// (`CHROME-371`). Each row names a command of the table that a chord runs,
/// then shows each chord it answers. The rows read the description of each
/// command, so the list never disagrees with a key.
#[component]
pub(crate) fn ShortcutsDialog(
    open: RwSignal<ambre_chrome::Openness>,
    /// The table of the booted application.
    table: &'static [Command],
) -> impl IntoView {
    let title = words!("Keyboard shortcuts", "Raccourcis clavier");
    view! {
        <ambre_chrome::Dialog open=open class={StaticKey::<CssClasses>::new("ambre-shortcuts")}>
            <h2>{said(&title)}</h2>
            <table class="ambre-shortcuts-table">
                <tbody>
                    {table
                        .iter()
                        .filter(|command| !command.keybindings.is_empty())
                        .map(|command| {
                            view! {
                                <tr>
                                    <td>{said(&command.title)}</td>
                                    <td class="ambre-shortcuts-keys">
                                        {command
                                            .keybindings
                                            .iter()
                                            .map(|&binding| view! { <ambre_chrome::Kbd binding=binding /> })
                                            .collect_view()}
                                    </td>
                                </tr>
                            }
                        })
                        .collect_view()}
                </tbody>
            </table>
            <div class="ambre-dialog-actions">
                <button on:click=move |_| open.set(ambre_chrome::Openness::Closed)>{said(&words!("Close", "Fermer"))}</button>
            </div>
        </ambre_chrome::Dialog>
    }
}

#[cfg(test)]
mod tests {
    use wasm_bindgen_test::wasm_bindgen_test;

    /// Each page of the chrome mockup declares its file entries. Each command
    /// on the file of its table takes one place: the import, a row of Export,
    /// or the palette alone (`CHROME-154`, `CHROME-307`). A Murmure page
    /// keeps the menu of its own mockup.
    #[wasm_bindgen_test]
    fn each_page_of_the_mockup_places_each_command_on_the_file() {
        use super::super::app_root::{file_menu, palette_table};
        use ambre_bus::DocType;
        for kind in [DocType::Prose, DocType::Trame, DocType::Toile] {
            let menu = file_menu(kind).expect("a page of the mockup");
            assert_eq!(
                ambre_chrome::commands::file_menu_defects(menu, palette_table(kind)),
                [],
                "{kind:?}"
            );
        }
        assert!(file_menu(DocType::Murmure).is_none());
    }
}
