// ambre-chrome/src/palette.rs
// ============================================================================
// The command palette (ambre-spec-chrome.md, CHROME-008).
//
// One overlay listing every command the active application DECLARES -- not the
// subset a menu happens to show. That distinction is the whole rule: a menu is
// a layout, and a command outside every layout is reachable only here.
//
// The palette is the first view that can borrow no label from a menu. It reads
// the description a command carries (`ambre-spec-commands.md`, UI-THREAD-019),
// and nothing else. It is app-agnostic: it takes a command table and a state
// store, and names no application.
//
// The filter is a pure function, tested on the host; the component around it is
// the DOM half, tested under wasm.
// ============================================================================

use ambre_commands::{Chip, Command, CountedTitle, Home, KeyBinding, Locale, TitleWords, shared};
use ambre_core::id::{Channel, Id, User};
use ambre_core::index::{Axis, Circular, Delta, Len, Pos};
use ambre_core::search::FindText;
use ambre_core::{Commands, StaticKey};
use leptos::html;
use leptos::prelude::*;
use leptos_icons::Icon;

use crate::shortcut::Kbd;
use ambre_core::Flag as _;

/// The rows the palette lists, in the order it shows them: the focus moves
/// along them.
#[derive(PartialEq, Eq)]
enum PaletteLine {}

impl Axis for PaletteLine {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("PaletteLine");
}

/// The arrow keys wrap the focus: past the last row comes the first.
impl Circular for PaletteLine {}

/// Whether `label` answers `query`: a case-insensitive substring match.
///
/// A substring and not a subsequence: "sr" must not offer "Sort range" beside
/// nine other rows. A user who types three letters expects the rows that
/// contain them, and that expectation is falsifiable in one assertion.
/// An empty query answers everything, so an opened palette lists the whole
/// table (`CHROME-008`).
pub fn matches(label: &str, query: &str) -> bool {
    let query = query.trim();
    if query.is_empty() {
        return true;
    }
    label.to_lowercase().contains(&query.to_lowercase())
}

/// The commands of `table` whose label answers `query`, in declaration order.
/// A command that counts the selection answers under both its names: the
/// counted one it shows, and the plain one a person knows.
///
/// Declaration order, never a relevance rank. The table is written in the order
/// an application groups its commands. A rank that reorders rows under the
/// user's fingers as they type costs more than it buys.
pub fn filter<'a>(
    table: &'a [Command],
    counted: CountedTitle<'_>,
    query: &str,
    locale: &Locale,
) -> Vec<&'a Command> {
    table
        .iter()
        .filter(|c| {
            matches(c.title.pick(locale).as_str(), query)
                || counted(c.id).is_some_and(|title| matches(title.as_str(), query))
        })
        .collect()
}

/// What a palette entry names: a channel to open, or a member to write to.
/// The palette hands it back when the entry is chosen. A list that changed
/// meanwhile picks no other, and a member is never read as a channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaletteKey {
    /// A channel, or a direct message.
    Channel(Id<Channel>),
    /// A member of a space.
    Member(Id<User>),
}

/// One entry an application supplies to the palette, such as a channel to
/// open. The entries come before the commands (`CHROME-093`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteEntry {
    /// What the entry names, handed back when it is chosen.
    pub key: PaletteKey,
    /// What the row reads, and what the query matches.
    pub label: String,
    /// A word beside the label, such as the section of the entry.
    pub hint: Option<&'static str>,
}

/// A command of the shell that the palette lists after the table of the
/// application (`CHROME-008`). The shell runs it, as the control it
/// repeats does (`CHROME-465` to `CHROME-469`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellRow {
    /// Opens a collapsed context panel.
    ShowPanel,
    /// Opens the home, as All documents of the Ambre menu does.
    BackToHome,
    /// Opens the version history of the document, as the entry of the Ambre
    /// menu does.
    VersionHistory,
    /// Switches the theme, as Theme of the avatar menu does.
    DarkTheme,
    /// Opens the settings dialog.
    Settings,
    /// Ends the session.
    SignOut,
}

impl ShellRow {
    /// The rows, in the order of the shared chrome mockup.
    pub const ALL: [Self; 6] = [
        Self::ShowPanel,
        Self::BackToHome,
        Self::VersionHistory,
        Self::DarkTheme,
        Self::Settings,
        Self::SignOut,
    ];

    /// The words of the row.
    pub fn title(self) -> TitleWords {
        match self {
            Self::ShowPanel => ambre_commands::words!("Show the panel"),
            Self::BackToHome => {
                ambre_commands::words!("Back to home")
            }
            Self::VersionHistory => ambre_commands::words!("Version history"),
            Self::DarkTheme => ambre_commands::words!("Dark theme"),
            Self::Settings => ambre_commands::words!("Settings"),
            Self::SignOut => ambre_commands::words!("Sign out"),
        }
    }

    /// The region the mockup tags the row with.
    pub fn home(self) -> Home {
        match self {
            Self::ShowPanel => Home::StatusBar,
            Self::BackToHome | Self::VersionHistory => Home::AmbreMenu,
            Self::DarkTheme | Self::Settings | Self::SignOut => Home::AvatarMenu,
        }
    }

    /// The chord the row shows, when the shell binds one.
    pub fn chord(self) -> Option<KeyBinding> {
        match self {
            Self::ShowPanel => shared::PANEL_TOGGLE_CHORDS.first().copied(),
            Self::Settings => Some(shared::SETTINGS_CHORD),
            Self::BackToHome | Self::VersionHistory | Self::DarkTheme | Self::SignOut => None,
        }
    }

    /// The glyph of the row, the one the control it repeats shows.
    fn icon(self) -> icondata::Icon {
        match self {
            Self::ShowPanel => icondata::LuPanelRight,
            Self::BackToHome => icondata::LuHouse,
            Self::VersionHistory => icondata::LuHistory,
            Self::DarkTheme => icondata::LuMoon,
            Self::Settings => icondata::LuSlidersVertical,
            Self::SignOut => icondata::LuLogOut,
        }
    }
}

/// One row of the palette: an entry of the application, a command, or a row
/// of the shell.
#[derive(Clone, Copy)]
pub enum PaletteRow<'a> {
    Entry(&'a PaletteEntry),
    Command(&'a Command),
    Shell(ShellRow),
}

/// The rows `query` lists: the entries whose label answers it, then the
/// commands (`CHROME-093`), then the rows of the shell (`CHROME-008`). A
/// query that starts with `>` lists the commands and the rows of the shell
/// alone, matched against what follows it (`CHROME-094`).
pub fn rows<'a>(
    entries: &'a [PaletteEntry],
    table: &'a [Command],
    counted: CountedTitle<'_>,
    shell: &[ShellRow],
    query: &str,
    locale: &Locale,
) -> Vec<PaletteRow<'a>> {
    let (entries, query) = match query.trim_start().strip_prefix('>') {
        Some(rest) => (&[][..], rest),
        None => (entries, query),
    };
    entries
        .iter()
        .filter(|e| matches(&e.label, query))
        .map(PaletteRow::Entry)
        .chain(
            filter(table, counted, query, locale)
                .into_iter()
                .map(PaletteRow::Command),
        )
        .chain(
            shell
                .iter()
                .filter(|row| matches(row.title().pick(locale).as_str(), query))
                .map(|row| PaletteRow::Shell(*row)),
        )
        .collect()
}

/// The text the find row offers to find: what the user typed, trimmed.
/// `None` for a blank query, and for one that asks for commands alone
/// (`CHROME-094`).
fn sought(query: &str) -> Option<FindText> {
    let text = query.trim();
    FindText::new(text.to_owned()).filter(|_| !text.starts_with('>'))
}

/// The glyph resolver of a table that declares none.
fn no_icon(_: &Command) -> Option<icondata::Icon> {
    None
}

/// One row as the palette draws it.
#[derive(Clone, PartialEq)]
struct Drawn {
    chosen: Chosen,
    label: String,
    hint: Option<&'static str>,
    icon: Option<icondata::Icon>,
    home: Option<Home>,
    /// The chord, the two-step chord or the slash word (`CHROME-574`).
    chord: Option<Chip>,
    /// Why the command cannot run now (`CHROME-727`).
    off: Option<TitleWords>,
    /// Whether the document already holds the choice the command gives
    /// (`CHROME-733`).
    current: Option<crate::menu::Checked>,
}

/// What a drawn row runs once chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Chosen {
    Entry(PaletteKey),
    Command(StaticKey<Commands>),
    Shell(ShellRow),
    /// Find the typed text in the document.
    Find,
}

/// The command palette overlay.
///
/// `table` is the active application's whole command table. Selecting a row
/// invokes it through `on_command`, the same sink every other trigger uses, and
/// closes the overlay. An application may supply `entries` too, listed first,
/// and `on_entry` receives the key of the one chosen.
///
/// A command that cannot run now shows off with its reason, which the
/// [`PageAccess`](crate::PageAccess) of the page gives (`CHROME-727`).
#[component]
pub fn CommandPalette(
    /// Visibility, driven by the launcher when the palette command is invoked.
    open: RwSignal<crate::Openness>,
    /// Every command the active application declares (`CHROME-008`).
    table: &'static [Command],
    on_command: Callback<StaticKey<Commands>>,
    /// The title that counts the selection, over the one the table declares.
    #[prop(optional_no_strip)]
    counted: Option<crate::CountedTitleOf>,
    /// The entries of the application, listed before the commands.
    #[prop(optional, into)]
    entries: Option<Signal<Vec<PaletteEntry>>>,
    /// Receives the key of the entry chosen.
    #[prop(optional)]
    on_entry: Option<Callback<PaletteKey>>,
    /// The glyph of a command, which the application resolves from the
    /// handle the command declares (`CHROME-281`).
    /// A table with no glyph keeps the default, which resolves none.
    #[prop(default = no_icon)]
    icon: fn(&Command) -> Option<icondata::Icon>,
    /// The rows of the shell, listed after the table (`CHROME-008`). A page
    /// that hands none lists the table alone.
    #[prop(default = &[])]
    shell: &'static [ShellRow],
    /// Runs the row of the shell chosen.
    #[prop(optional)]
    on_shell: Option<Callback<ShellRow>>,
    /// The commands whose home region does not show them. Their rows name no
    /// region (`CHROME-157`).
    #[prop(default = &[])]
    untagged: &'static [StaticKey<Commands>],
    /// Finds a text in the document. A page that hands it gets the find row,
    /// last under the rows that match (`CHROME-718`).
    #[prop(optional_no_strip)]
    on_find: Option<Callback<FindText>>,
) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let focused = RwSignal::new(Pos::<PaletteLine>::ZERO);
    let input_ref = NodeRef::<html::Input>::new();
    // What the list says of the last row pressed that is off.
    let said = RwSignal::new(None::<&'static str>);

    // Each open starts from a blank query on the first row, and takes the
    // caret. A palette that reopens on the last search is a palette that runs
    // the wrong command on the next Enter.
    Effect::new(move |_| {
        if open.get() == crate::Openness::Open {
            query.set(String::new());
            said.set(None);
            focused.set(Pos::ZERO);
            if let Some(el) = input_ref.get() {
                let _ = el.focus();
            }
        }
    });

    let access = crate::PageAccess::here();
    let rows = Memo::new(move |_| {
        let entries = entries.map(|e| e.get()).unwrap_or_default();
        let counted = |id| counted.and_then(|title| title.run(id));
        let query = query.get();
        let find = on_find.and_then(|_| sought(&query)).map(|text| Drawn {
            chosen: Chosen::Find,
            label: ambre_commands::trf!(
                "Find \u{201c}{text}\u{201d} in the document",
                text = text.as_str()
            ),
            hint: None,
            icon: Some(icondata::LuTextSearch),
            home: None,
            chord: None,
            off: None,
            current: None,
        });
        self::rows(&entries, table, &counted, shell, &query, &crate::language())
            .into_iter()
            // The rows a reader gets change no document (`CHROME-696`).
            .filter(|row| match row {
                // The palette opens nothing new from itself.
                PaletteRow::Command(c) => {
                    access.offers(c.id) && !c.keybindings.contains(&shared::PALETTE_CHORD)
                }
                _ => true,
            })
            .map(|row| match row {
                PaletteRow::Entry(e) => Drawn {
                    chosen: Chosen::Entry(e.key),
                    label: e.label.clone(),
                    hint: e.hint,
                    icon: None,
                    home: None,
                    chord: None,
                    off: None,
                    current: None,
                },
                PaletteRow::Command(c) => Drawn {
                    chosen: Chosen::Command(c.id),
                    label: counted(c.id)
                        .unwrap_or_else(|| c.title.pick(&crate::language()))
                        .into_string(),
                    hint: None,
                    icon: icon(c),
                    home: (!untagged.contains(&c.id)).then_some(c.home),
                    chord: c.chip(),
                    off: access.why_off(c.id),
                    current: access.current(c.id),
                },
                PaletteRow::Shell(row) => Drawn {
                    chosen: Chosen::Shell(row),
                    label: row.title().pick(&crate::language()).into_string(),
                    hint: None,
                    icon: Some(row.icon()),
                    home: Some(row.home()),
                    chord: row.chord().map(Chip::Chord),
                    off: None,
                    current: None,
                },
            })
            .chain(find)
            .collect::<Vec<_>>()
    });

    let run = move |chosen: Chosen, off: Option<TitleWords>| {
        // A row that is off keeps the palette open, and says why.
        if off.is_some() {
            said.set(off.map(|why| ambre_commands::shown(&why)));
            return;
        }
        open.set(crate::Openness::Closed);
        match chosen {
            Chosen::Command(id) => on_command.run(id),
            Chosen::Entry(key) => {
                if let Some(on_entry) = on_entry {
                    on_entry.run(key);
                }
            }
            Chosen::Shell(row) => {
                if let Some(on_shell) = on_shell {
                    on_shell.run(row);
                }
            }
            Chosen::Find => {
                let typed = query.get_untracked();
                if let (Some(on_find), Some(text)) = (on_find, sought(&typed)) {
                    on_find.run(text);
                }
            }
        }
    };

    let on_keydown = move |ev: web_sys::KeyboardEvent| {
        let len = Len::<PaletteLine>::of(rows.get_untracked().len());
        // An empty list has no row to wrap to, and the focus stays on the first.
        let step = move |by: Delta<PaletteLine>| {
            focused.update(|at| *at = at.wrapped(by, len).unwrap_or(Pos::ZERO));
        };
        match crate::typed_key(&ev).as_str() {
            "ArrowDown" => {
                ev.prevent_default();
                step(Delta::new(1));
            }
            "ArrowUp" => {
                ev.prevent_default();
                step(Delta::new(-1));
            }
            "Enter" => {
                ev.prevent_default();
                if let Some(row) = rows.get_untracked().get(focused.get_untracked().to_usize()) {
                    run(row.chosen, row.off);
                }
            }
            "Escape" => open.set(crate::Openness::Closed),
            _ => {}
        }
    };

    view! {
        // The shared modal traps the focus and leaves the page inert
        // (`CHROME-028`, `CHROME-068`); its backdrop and Escape close it.
        <crate::dialog::Dialog
            open=open
            class={StaticKey::<ambre_core::CssClasses>::new("ambre-palette-modal")}
            label=ambre_commands::tr!("Command palette")
        >
            <div class="ambre-palette">
                <input
                    node_ref=input_ref
                    class="ambre-palette-query"
                    type="text"
                    role="combobox"
                    aria-label=ambre_commands::tr!("Search commands")
                    placeholder=ambre_commands::tr!(
                        "Search for a command or a setting..."
                    )
                    aria-expanded="true"
                    autocomplete="off"
                    prop:value=move || query.get()
                    on:input=move |ev| {
                        query.set(event_target_value(&ev));
                        focused.set(Pos::ZERO);
                        said.set(None);
                    }
                    on:keydown=on_keydown
                />
                <ul class="ambre-palette-list" role="listbox">
                    {move || {
                        let drawn = rows.get();
                        // A query that answers nothing says so, rather than
                        // leaving a blank list (`CHROME-284`).
                        let empty = drawn.is_empty().then(|| {
                            view! {
                                <li class="ambre-palette-empty">
                                    {ambre_commands::trf!(
                                        "No command matches \u{201c}{}\u{201d}.", query.get_untracked().trim())}
                                </li>
                            }
                        });
                        let rows = drawn
                            .into_iter()
                            .enumerate()
                            .map(|(i, row)| {
                                let i = Pos::<PaletteLine>::from_usize(i);
                                let Drawn { chosen, label, hint, icon, home, chord, off, current } = row;
                                // The mark takes the slot of the icon.
                                let held = current == Some(crate::menu::Checked::On);
                                let icon = if held { Some(icondata::LuCheck) } else { icon };
                                view! {
                                    <li
                                        class="ambre-palette-row"
                                        class:focused=move || focused.get() == i
                                        class:off=off.is_some()
                                        role="option"
                                        aria-disabled=off.map(|_| "true")
                                        aria-checked=current.map(crate::menu::Checked::aria)
                                        aria-selected=move || {
                                            crate::menu::Selected::from_bool(focused.get() == i).aria()
                                        }
                                        // A row the list redraws under a pointer at
                                        // rest must not take the keyboard focus, so
                                        // only a real move does (see `context_menu`).
                                        on:mousemove=move |_| {
                                            if focused.get_untracked() != i {
                                                focused.set(i);
                                            }
                                        }
                                        on:click=move |_| run(chosen, off)
                                    >
                                        // The slot holds its width without a glyph,
                                        // so every name starts on one line.
                                        <span class="ambre-palette-icon" aria-hidden="true">
                                            {icon.map(|ic| view! { <Icon icon=ic /> })}
                                        </span>
                                        <span class="ambre-palette-label">{label}</span>
                                        {hint
                                            .or(off.map(|why| ambre_commands::shown(&why)))
                                            .map(|hint| {
                                                view! {
                                                    <span class="ambre-palette-hint">{hint}</span>
                                                }
                                            })}
                                        // The chip, then the home region as a tag in
                                        // the colour of the region (`CHROME-157`,
                                        // `CHROME-158`, `CHROME-281`). A two-step
                                        // chord or a slash word sits where a chord
                                        // does (`CHROME-573`, `CHROME-574`).
                                        {chord
                                            .filter(|_| off.is_none())
                                            .map(|kb| {
                                                view! {
                                                    <span class="ambre-palette-kbd">
                                                        <Kbd binding=kb />
                                                    </span>
                                                }
                                            })}
                                        {home
                                            .map(|home: Home| {
                                                view! {
                                                    <span class="ambre-palette-home" data-home=home.slug()>
                                                        {home.name(&crate::language()).into_string()}
                                                    </span>
                                                }
                                            })}
                                    </li>
                                }
                            })
                            .collect_view();
                        (empty, rows)
                    }}
                </ul>
                <p class="ambre-palette-said" role="status">{move || said.get()}</p>
                // The keys of the list, and what the tag says (`CHROME-283`).
                <div class="ambre-palette-foot">
                    <span>
                        <kbd class="ambre-kbd">"\u{2191}"</kbd>
                        " "
                        <kbd class="ambre-kbd">"\u{2193}"</kbd>
                        " "
                        {ambre_commands::tr!("navigate")}
                    </span>
                    <span>
                        <kbd class="ambre-kbd">{ambre_commands::tr!("Enter")}</kbd>
                        " "
                        {ambre_commands::tr!("run")}
                    </span>
                    <span>
                        <kbd class="ambre-kbd">{ambre_commands::tr!("Esc")}</kbd>
                        " "
                        {ambre_commands::tr!("close")}
                    </span>
                    <span class="ambre-palette-note">
                        {ambre_commands::tr!(
                            "The tag says where the command lives outside the palette."
                        )}
                    </span>
                </div>
            </div>
        </crate::dialog::Dialog>
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "palette_tests.rs"]
mod tests;
