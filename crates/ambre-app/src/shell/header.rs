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
use ambre_chrome::commands::{
    Command, ExportGlyph, FileMenu, FunctionKey, Home, Key, KeyBinding, KeyChar, ModifierKeys,
    TitleWords, words,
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

/// The chords the mockup shows beside an entry whose command is still to
/// build (`CHROME-305`). They answer nothing yet.
const PRINT_CHORD: KeyBinding = KeyBinding::primary(KeyChar::P);
const RENAME_CHORD: KeyBinding = KeyBinding::new(ModifierKeys::NONE, Key::F(FunctionKey::F2));
const SHORTCUTS_CHORD: KeyBinding = KeyBinding::primary(KeyChar::new('/'));
/// The chord the mockup shows beside Settings (`CHROME-314`).
pub(crate) const SETTINGS_CHORD: KeyBinding = KeyBinding::primary(KeyChar::new(','));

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
        ExportGlyph::Download => icondata::LuDownload,
        ExportGlyph::Print => icondata::LuPrinter,
        ExportGlyph::Image => icondata::LuImage,
    }
}

/// The rows of the Export submenu: each names its format and its extension,
/// and runs its command through the one command path (`CHROME-300`).
fn export_rows(
    menu: &'static FileMenu,
    on_command: Callback<StaticKey<Commands>>,
) -> impl IntoView {
    menu.exports
        .iter()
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

/// The entries of the Ambre menu of Prose, Trame and Toile, in the order of
/// the shared chrome mockup (`CHROME-296`). The way home comes first
/// (`CHROME-155`). Search for a command shows on a phone alone, before the
/// keyboard shortcuts (`CHROME-297`). Export opens its submenu in place, and
/// a phone lays the submenu out as a sheet on the bottom edge (`CHROME-300`,
/// `CHROME-302`). Help opens the about dialog (`CHROME-306`).
#[component]
pub(crate) fn FileRows(
    /// The file entries the application declares.
    menu: &'static FileMenu,
    /// The palette command of the booted application.
    palette: Option<&'static Command>,
    /// The one command path of the shell.
    on_command: Callback<StaticKey<Commands>>,
    about_open: RwSignal<ambre_chrome::Openness>,
    /// Goes home in place, or leaves a modified click to the browser.
    go_home: Callback<web_sys::MouseEvent>,
) -> impl IntoView {
    // Each opening of the menu draws these rows again, so the submenu
    // starts closed.
    let export = RwSignal::new(ambre_chrome::Openness::Closed);
    let import = menu.import;
    let import_chord = ambre_chrome::commands::shared::IMPORT_CHORDS
        .first()
        .copied();
    view! {
        <a role="menuitem" class="ambre-menu-item ambre-home" href="/" on:click=move |ev| go_home.run(ev)>
            <Icon icon=icondata::LuHouse />
            <span>{said(&words!("Ambre home", "Accueil Ambre"))}</span>
        </a>
        <hr class="ambre-menu-sep" />
        <button role="menuitem" class="ambre-menu-item ambre-menu-new" aria-disabled="true">
            <Icon icon=icondata::LuPlus />
            <span>{said(&words!("New document", "Nouveau document"))}</span>
            <span class="ambre-menu-trail" aria-hidden="true">"\u{25b8}"</span>
        </button>
        <button
            role="menuitem"
            class="ambre-menu-item ambre-menu-import"
            data-reach=ambre_chrome::commands::Reach::Command(import).marker()
            aria-keyshortcuts=import_chord.map(|c| c.to_string())
            on:click=move |_| on_command.run(import)
        >
            <Icon icon=icondata::LuUpload />
            <span>{said(&words!("Import...", "Importer..."))}</span>
            {import_chord.map(|c| view! { <ambre_chrome::Kbd binding=c /> })}
        </button>
        <div class="ambre-menu-sub">
            <button
                role="menuitem"
                class="ambre-menu-item ambre-menu-export"
                aria-haspopup="menu"
                aria-expanded=move || export.get().aria()
                on:click=move |ev: web_sys::MouseEvent| {
                    // The submenu opens inside the menu, so the press must
                    // not reach the menu, which closes on any click.
                    ev.stop_propagation();
                    export.update(|o| *o = o.toggled());
                }
            >
                <Icon icon=icondata::LuDownload />
                <span>{said(&words!("Export", "Exporter"))}</span>
                <span class="ambre-menu-trail" aria-hidden="true">"\u{25b8}"</span>
            </button>
            <Show when=move || export.get() == ambre_chrome::Openness::Open>
                <div class="ambre-export-menu" role="group" aria-label=words!("Export", "Exporter").pick(&ambre_chrome::language()).into_string()>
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
        {unavailable(icondata::LuPrinter, words!("Print", "Imprimer"), StaticKey::new("ambre-menu-print"), Some(PRINT_CHORD))}
        {unavailable(icondata::LuHistory, words!("Version history", "Historique des versions"), StaticKey::new("ambre-menu-history"), None)}
        {unavailable(icondata::LuPencilLine, words!("Rename", "Renommer"), StaticKey::new("ambre-menu-rename"), Some(RENAME_CHORD))}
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
        {unavailable(icondata::LuKeyboard, words!("Keyboard shortcuts", "Raccourcis clavier"), StaticKey::new("ambre-menu-shortcuts"), Some(SHORTCUTS_CHORD))}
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
