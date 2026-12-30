//! Each document kind names its own command table, palette icon, file menu
//! and creation bar. The shell reads them through these lookups.

use super::*;

/// The table the command palette searches: the booted application's whole
/// declaration, never a menu's subset (`CHROME-008`). No application
/// borrows another's table.
pub(crate) fn palette_table(kind: DocType) -> &'static [ambre_chrome::commands::Command] {
    match kind {
        DocType::Toile => ambre_toile::ui::commands::COMMANDS,
        DocType::Prose => ambre_prose::ui::commands::COMMANDS,
        DocType::Trame => trame_chrome::COMMANDS,
        DocType::Murmure => ambre_murmure::ui::commands::COMMANDS,
        // No page shows the settings document, so no table serves it.
        DocType::Settings => &[],
    }
}

/// The commands of that table whose rows name no region (`CHROME-157`).
pub(crate) fn palette_untagged(kind: DocType) -> &'static [StaticKey<Commands>] {
    match kind {
        DocType::Toile => ambre_toile::ui::commands::UNTAGGED,
        DocType::Prose => ambre_prose::ui::commands::UNTAGGED,
        DocType::Trame => ambre_trame::ui::commands::UNTAGGED,
        DocType::Murmure => ambre_murmure::ui::commands::UNTAGGED,
        DocType::Settings => &[],
    }
}

/// What a page of `kind` offers its user (`CHROME-696`). Murmure binds no
/// document, so its page hides nothing, and says why a command is off.
pub(crate) fn page_access(
    kind: DocType,
    prose: ambre_prose::chrome::ProseSignals,
    trame: trame_chrome::Reads,
    toile: toile_chrome::Reads,
    murmure: ambre_murmure::chrome::MurmureRelay,
) -> ambre_chrome::PageAccess {
    match kind {
        DocType::Toile => toile_chrome::page_access(toile),
        DocType::Prose => ambre_prose::chrome::page_access(prose),
        DocType::Trame => trame_chrome::page_access(trame),
        DocType::Murmure => {
            ambre_chrome::PageAccess::default().with_off(Callback::new(move |id| {
                super::super::call_bar::standing(murmure).why_off(id)
            }))
        }
        DocType::Settings => ambre_chrome::PageAccess::default(),
    }
}

/// The glyph resolver of the table `palette_table` gives (`CHROME-281`).
/// Murmure lists channels and resolves no command glyph.
pub(crate) fn palette_icon(
    kind: DocType,
) -> fn(&ambre_chrome::commands::Command) -> Option<icondata::Icon> {
    match kind {
        DocType::Toile => toile_chrome::icon_of,
        DocType::Prose => ambre_prose::chrome::icon_of,
        DocType::Trame => trame_chrome::icon_of,
        DocType::Murmure | DocType::Settings => |_| None,
    }
}

/// The rows of the shell the palette of `kind` lists after its table
/// (`CHROME-008`). A Murmure page keeps the palette of its own mockup.
pub(crate) fn palette_shell(kind: DocType) -> &'static [ambre_chrome::ShellRow] {
    match kind {
        DocType::Toile | DocType::Prose | DocType::Trame => &ambre_chrome::ShellRow::ALL,
        DocType::Murmure | DocType::Settings => &[],
    }
}

/// The file entries of the Ambre menu of a page of `kind`, after the shared
/// chrome mockup (`CHROME-296`). A Murmure page keeps the menu of its own
/// mockup, so it declares none.
pub(crate) fn file_menu(kind: DocType) -> Option<&'static ambre_chrome::commands::FileMenu> {
    match kind {
        DocType::Toile => Some(&toile_chrome::FILE_MENU),
        DocType::Prose => Some(&ambre_prose::ui::commands::FILE_MENU),
        DocType::Trame => Some(&trame_chrome::FILE_MENU),
        DocType::Murmure | DocType::Settings => None,
    }
}

/// The creation bar of a page of `kind`: the one shared bar, over the table of
/// that application (`CHROME-152`, `CHROME-153`). The board arms its tools
/// through it. Prose writes text as its one mode, so the bar marks it current;
/// Trame has no mode, and marks none (`CHROME-287`). A page with no creation
/// command lays out none.
pub(crate) fn creation_bar(
    kind: DocType,
    tool: RwSignal<ambre_toile::ui::Tool>,
    on_command: Callback<StaticKey<Commands>>,
    cover: RwSignal<ambre_client_core::cover::Cover>,
) -> AnyView {
    creation_bar_with(kind, tool, on_command, cover, Vec::new())
}

/// The creation bar of a page of `kind`. Each of `slots` draws in place of
/// the entry it names, as the table entry of Prose does.
pub(crate) fn creation_bar_with(
    kind: DocType,
    tool: RwSignal<ambre_toile::ui::Tool>,
    on_command: Callback<StaticKey<Commands>>,
    cover: RwSignal<ambre_client_core::cover::Cover>,
    slots: Vec<ambre_chrome::CreationSlot>,
) -> AnyView {
    let (resolve, mode): (
        fn(&ambre_chrome::commands::Command) -> Option<icondata::Icon>,
        _,
    ) = match kind {
        DocType::Toile => {
            return view! { <toile_chrome::ToolPalette active=tool cover=cover on_command=on_command /> }
                .into_any();
        }
        DocType::Prose => (
            ambre_prose::chrome::icon_of,
            Some(ambre_prose::chrome::creation_mode()),
        ),
        DocType::Trame => (trame_chrome::icon_of, None),
        DocType::Murmure | DocType::Settings => return ().into_any(),
    };
    view! {
        <ambre_chrome::CreationBar
            table=palette_table(kind)
            resolve=resolve
            on_command=on_command
            cover=cover
            armed=mode.map(|id| Signal::stored(Some(id)))
            slots=slots
        />
    }
    .into_any()
}

/// The palette command of `kind`, which the search field of the header runs
/// (`CHROME-239`). Each application declares its own under the one palette
/// chord, so the shell finds it by that chord and names no id of it
/// (`ARCH-018`).
pub(crate) fn palette_command(kind: DocType) -> Option<&'static ambre_chrome::commands::Command> {
    palette_table(kind).iter().find(|c| {
        c.keybindings
            .contains(&ambre_chrome::commands::shared::PALETTE_CHORD)
    })
}

/// The undo and the redo of `kind`, which the header of a phone shows
/// (`CHROME-713`). The shell finds each by the chords the applications share
/// for it, and names no id of theirs (`ARCH-018`).
pub(crate) fn history_reach(
    kind: DocType,
    can_undo: Signal<ambre_chrome::Availability>,
    can_redo: Signal<ambre_chrome::Availability>,
) -> Option<ambre_chrome::HistoryReach> {
    use ambre_chrome::commands::shared::{REDO_CHORDS, UNDO_CHORDS};
    let under = |chords| palette_table(kind).iter().find(|c| c.keybindings == chords);
    Some(ambre_chrome::HistoryReach {
        undo: under(UNDO_CHORDS)?,
        redo: under(REDO_CHORDS)?,
        can_undo,
        can_redo,
    })
}
