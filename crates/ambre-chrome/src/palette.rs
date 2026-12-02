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

use ambre_commands::{Command, Home, Locale};
use ambre_core::id::{Channel, Id, User};
use ambre_core::index::{Axis, Circular, Delta, Len, Pos};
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
///
/// Declaration order, never a relevance rank. The table is written in the order
/// an application groups its commands. A rank that reorders rows under the
/// user's fingers as they type costs more than it buys.
pub fn filter<'a>(table: &'a [Command], query: &str, locale: &Locale) -> Vec<&'a Command> {
    table
        .iter()
        .filter(|c| matches(c.title.pick(locale).as_str(), query))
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

/// One row of the palette: an entry of the application, or a command.
#[derive(Clone, Copy)]
pub enum PaletteRow<'a> {
    Entry(&'a PaletteEntry),
    Command(&'a Command),
}

/// The rows `query` lists: the entries whose label answers it, then the
/// commands (`CHROME-093`). A query that starts with `>` lists the commands
/// alone, matched against what follows it (`CHROME-094`).
pub fn rows<'a>(
    entries: &'a [PaletteEntry],
    table: &'a [Command],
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
            filter(table, query, locale)
                .into_iter()
                .map(PaletteRow::Command),
        )
        .collect()
}

/// The word that names `home` to the stylesheet: the tag of a row reads its
/// colour from it (`CHROME-260`). One word per region, so no two regions
/// share a colour.
pub fn home_slug(home: Home) -> &'static str {
    match home {
        Home::StatusBar => "status-bar",
        Home::ContextPanel => "context-panel",
        Home::CreationBar => "creation-bar",
        Home::ContextMenu => "context-menu",
        Home::AmbreMenu => "ambre-menu",
        Home::AvatarMenu => "avatar-menu",
    }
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
    chord: Option<ambre_commands::KeyBinding>,
}

/// What a drawn row runs once chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Chosen {
    Entry(PaletteKey),
    Command(StaticKey<Commands>),
}

/// The command palette overlay.
///
/// `table` is the active application's whole command table. Selecting a row
/// invokes it through `on_command`, the same sink every other trigger uses, and
/// closes the overlay. An application may supply `entries` too, listed first,
/// and `on_entry` receives the key of the one chosen.
///
/// Every row reads enabled. The command store is `Rc` and stays in the mount
/// owner, out of the `Send` router subtree, so this view cannot subscribe to it.
/// The palette therefore offers Undo on an empty history (`ambre-spec-chrome.md`
/// section 5).
#[component]
pub fn CommandPalette(
    /// Visibility, driven by the launcher when the palette command is invoked.
    open: RwSignal<crate::Openness>,
    /// Every command the active application declares (`CHROME-008`).
    table: &'static [Command],
    on_command: Callback<StaticKey<Commands>>,
    /// The entries of the application, listed before the commands.
    #[prop(optional, into)]
    entries: Option<Signal<Vec<PaletteEntry>>>,
    /// Receives the key of the entry chosen.
    #[prop(optional)]
    on_entry: Option<Callback<PaletteKey>>,
    /// The glyph of a command, which the application resolves from the
    /// handle the command declares (`CHROME-259`).
    /// A table with no glyph keeps the default, which resolves none.
    #[prop(default = no_icon)]
    icon: fn(&Command) -> Option<icondata::Icon>,
) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let focused = RwSignal::new(Pos::<PaletteLine>::ZERO);
    let input_ref = NodeRef::<html::Input>::new();

    // Each open starts from a blank query on the first row, and takes the
    // caret. A palette that reopens on the last search is a palette that runs
    // the wrong command on the next Enter.
    Effect::new(move |_| {
        if open.get() == crate::Openness::Open {
            query.set(String::new());
            focused.set(Pos::ZERO);
            if let Some(el) = input_ref.get() {
                let _ = el.focus();
            }
        }
    });

    let rows = Memo::new(move |_| {
        let entries = entries.map(|e| e.get()).unwrap_or_default();
        self::rows(&entries, table, &query.get(), &crate::language())
            .into_iter()
            .map(|row| match row {
                PaletteRow::Entry(e) => Drawn {
                    chosen: Chosen::Entry(e.key),
                    label: e.label.clone(),
                    hint: e.hint,
                    icon: None,
                    home: None,
                    chord: None,
                },
                PaletteRow::Command(c) => Drawn {
                    chosen: Chosen::Command(c.id),
                    label: c.title.pick(&crate::language()).into_string(),
                    hint: None,
                    icon: icon(c),
                    home: Some(c.home),
                    chord: c.chord(),
                },
            })
            .collect::<Vec<_>>()
    });

    let run = move |chosen: Chosen| {
        open.set(crate::Openness::Closed);
        match chosen {
            Chosen::Command(id) => on_command.run(id),
            Chosen::Entry(key) => {
                if let Some(on_entry) = on_entry {
                    on_entry.run(key);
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
        match ev.key().as_str() {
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
                    run(row.chosen);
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
            label=ambre_commands::tr!("Command palette", "Palette de commandes")
        >
            <div class="ambre-palette">
                <input
                    node_ref=input_ref
                    class="ambre-palette-query"
                    type="text"
                    role="combobox"
                    aria-label=ambre_commands::tr!("Search commands", "Rechercher une commande")
                    placeholder=ambre_commands::tr!(
                        "Search for a command or a setting...",
                        "Rechercher une commande ou un r\u{e9}glage..."
                    )
                    aria-expanded="true"
                    autocomplete="off"
                    prop:value=move || query.get()
                    on:input=move |ev| {
                        query.set(event_target_value(&ev));
                        focused.set(Pos::ZERO);
                    }
                    on:keydown=on_keydown
                />
                <ul class="ambre-palette-list" role="listbox">
                    {move || {
                        let drawn = rows.get();
                        // A query that answers nothing says so, rather than
                        // leaving a blank list (`CHROME-262`).
                        let empty = drawn.is_empty().then(|| {
                            view! {
                                <li class="ambre-palette-empty">
                                    {ambre_commands::trf!(
                                        "No command matches \u{201c}{}\u{201d}.",
                                        "Aucune commande ne correspond \u{e0} \u{ab}\u{a0}{}\u{a0}\u{bb}.",
                                        query.get_untracked().trim()
                                    )}
                                </li>
                            }
                        });
                        let rows = drawn
                            .into_iter()
                            .enumerate()
                            .map(|(i, row)| {
                                let i = Pos::<PaletteLine>::from_usize(i);
                                let Drawn { chosen, label, hint, icon, home, chord } = row;
                                view! {
                                    <li
                                        class="ambre-palette-row"
                                        class:focused=move || focused.get() == i
                                        role="option"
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
                                        on:click=move |_| run(chosen)
                                    >
                                        // The slot holds its width without a glyph,
                                        // so every name starts on one line.
                                        <span class="ambre-palette-icon" aria-hidden="true">
                                            {icon.map(|ic| view! { <Icon icon=ic /> })}
                                        </span>
                                        <span class="ambre-palette-label">{label}</span>
                                        {hint
                                            .map(|hint| {
                                                view! {
                                                    <span class="ambre-palette-hint">{hint}</span>
                                                }
                                            })}
                                        // The chord, then the home region as a tag in
                                        // the colour of the region (`CHROME-157`,
                                        // `CHROME-158`, `CHROME-259`).
                                        {chord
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
                                                    <span class="ambre-palette-home" data-home=home_slug(home)>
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
                // The keys of the list, and what the tag says (`CHROME-261`).
                <div class="ambre-palette-foot">
                    <span>
                        <kbd class="ambre-kbd">"\u{2191}"</kbd>
                        " "
                        <kbd class="ambre-kbd">"\u{2193}"</kbd>
                        " "
                        {ambre_commands::tr!("navigate", "naviguer")}
                    </span>
                    <span>
                        <kbd class="ambre-kbd">"Enter"</kbd>
                        " "
                        {ambre_commands::tr!("run", "lancer")}
                    </span>
                    <span>
                        <kbd class="ambre-kbd">"Esc"</kbd>
                        " "
                        {ambre_commands::tr!("close", "fermer")}
                    </span>
                    <span class="ambre-palette-note">
                        {ambre_commands::tr!(
                            "The tag says where the command lives outside the palette.",
                            "L'\u{e9}tiquette dit o\u{f9} vit la commande hors de la palette."
                        )}
                    </span>
                </div>
            </div>
        </crate::dialog::Dialog>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambre_commands::{KeyBinding, KeyChar};
    use ambre_core::{Categories, Icons};

    const BOLD: ambre_commands::TitleWords = ambre_commands::TitleWords {
        en: "Bold",
        fr: "Bold",
    };
    const SORT_ASC: ambre_commands::TitleWords = ambre_commands::TitleWords {
        en: "Sort range ascending",
        fr: "Sort range ascending",
    };
    const EXPORT: ambre_commands::TitleWords = ambre_commands::TitleWords {
        en: "Export CSV",
        fr: "Export CSV",
    };

    const TABLE: &[Command] = &[
        Command {
            id: StaticKey::<Commands>::new("t.format.bold"),
            title: BOLD,
            icon: Some(StaticKey::<Icons>::new("format-bold")),
            keybindings: &[KeyBinding::primary(KeyChar::B)],
            category: StaticKey::<Categories>::new("format"),
            home: ambre_commands::Home::ContextPanel,
            description: None,
        },
        Command {
            id: StaticKey::<Commands>::new("t.sort.asc"),
            title: SORT_ASC,
            icon: None,
            keybindings: &[],
            category: StaticKey::<Categories>::new("sort"),
            home: ambre_commands::Home::ContextPanel,
            description: None,
        },
        Command {
            id: StaticKey::<Commands>::new("t.interop.export"),
            title: EXPORT,
            icon: None,
            keybindings: &[],
            category: StaticKey::<Categories>::new("interop"),
            home: ambre_commands::Home::AmbreMenu,
            description: None,
        },
    ];

    /// An opened palette lists the whole table: every command the application
    /// declares, and not a subset (`CHROME-008`).
    #[test]
    fn an_empty_query_lists_every_declared_command() {
        assert_eq!(filter(TABLE, "", &Locale::En).len(), TABLE.len());
        // Whitespace is not a query either.
        assert_eq!(filter(TABLE, "   ", &Locale::En).len(), TABLE.len());
    }

    #[test]
    fn a_query_matches_any_case_and_any_position() {
        let hits = filter(TABLE, "RANGE", &Locale::En);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, StaticKey::<Commands>::new("t.sort.asc"));
        assert!(matches("Export CSV", "csv"));
        assert!(matches("Export CSV", "Export"));
    }

    #[test]
    fn a_query_that_answers_nothing_lists_nothing() {
        assert!(filter(TABLE, "zzz", &Locale::En).is_empty());
    }

    fn entry(key: u8, label: &str) -> PaletteEntry {
        PaletteEntry {
            key: PaletteKey::Channel(Id::from_bytes([key; 16])),
            label: label.into(),
            hint: None,
        }
    }

    /// Each row as the label of its entry or the id of its command.
    fn shown(entries: &[PaletteEntry], query: &str) -> Vec<String> {
        rows(entries, TABLE, query, &Locale::En)
            .into_iter()
            .map(|row| match row {
                PaletteRow::Entry(e) => e.label.clone(),
                PaletteRow::Command(c) => c.id.as_str().to_owned(),
            })
            .collect()
    }

    /// The entries an application supplies come before its commands, each
    /// side filtered by the one query.
    #[test]
    fn the_entries_of_the_application_come_before_the_commands() {
        let entries = [entry(1, "budget"), entry(2, "general"), entry(3, "Bob")];
        assert_eq!(shown(&entries, "b"), ["budget", "Bob", "t.format.bold"]);
        // An application that supplies none sees the commands alone.
        assert_eq!(shown(&[], "").len(), TABLE.len());
    }

    /// A query that starts with `>` drops the entries, and what follows it
    /// filters the commands.
    #[test]
    fn a_query_that_starts_with_a_chevron_lists_the_commands_alone() {
        let entries = [entry(1, "export-notes"), entry(2, "Bold ideas")];
        assert_eq!(
            shown(&entries, ">"),
            ["t.format.bold", "t.sort.asc", "t.interop.export"]
        );
        assert_eq!(shown(&entries, " > export"), ["t.interop.export"]);
    }

    /// Each home region names its own word to the stylesheet, so no two
    /// regions share the colour of a tag (`CHROME-260`).
    #[test]
    fn each_home_region_names_its_own_tag() {
        let homes = [
            Home::StatusBar,
            Home::ContextPanel,
            Home::CreationBar,
            Home::ContextMenu,
            Home::AmbreMenu,
            Home::AvatarMenu,
        ];
        let slugs: std::collections::BTreeSet<&str> = homes.into_iter().map(home_slug).collect();
        assert_eq!(slugs.len(), homes.len());
    }

    /// Rows keep the table's order, so they do not move under the user as the
    /// query narrows.
    #[test]
    fn rows_keep_the_declaration_order() {
        let ids: Vec<StaticKey<Commands>> = filter(TABLE, "o", &Locale::En)
            .iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(
            ids,
            vec![
                StaticKey::<Commands>::new("t.format.bold"),
                StaticKey::<Commands>::new("t.sort.asc"),
                StaticKey::<Commands>::new("t.interop.export"),
            ]
        );
    }
}
