// ambre-prose/src/chrome/menu.rs
// The page's context menu lists the clipboard entries first. The actions on
// the selection that the context panel also holds follow, titled from the
// command table (`CHROME-179`, `CHROME-182`). Built here so the shell only
// renders it (`ARCH-018`). Undo and redo live in the Ambre menu.

use ambre_chrome::{MenuEntry, MenuNote};
use ambre_core::{Commands, StaticKey};
use leptos::prelude::*;

use super::ProseSignals;
use crate::ui::annotate::SpellingMenu;
use crate::ui::commands::{
    BLOCK_MENU, COMMANDS, CONTENTS_MENU, CONTEXT_MENU, COPY, CUT, DELETE_FOOTNOTE, MENU_CLIPBOARD,
    MENU_GROUP_ENDS, NOTE_MENU, PICTURE_MENU, SPELLING_COMMANDS, SpellingRow, TABLE_CONTEXT_MENU,
    spelling_rows,
};
use crate::ui::panel::{TableFocus, TextSelected};

/// Whether the page holds a selection the menu acts on, which picks the
/// rows and the note of the menu (`CHROME-355`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuSelection {
    /// A caret alone: the clipboard applies, and cut and copy show disabled.
    Caret,
    /// A selection of text: every row applies.
    Text,
}

/// Which menu the page opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuKind {
    /// The one of the pointer, or of the caret.
    #[default]
    Page,
    /// The one of a block, from its handle.
    Block,
}

/// The entries of the context menu in a cell: the entries of what is
/// selected there, then the commands of the table (`PROSE-UI-479`).
///
/// Text selected inside the cell keeps its marks, its comment and its link. A
/// selection of cells has none of them. Cut and copy show disabled with
/// nothing selected.
#[must_use]
pub fn cell_entries(
    selection: MenuSelection,
    focus: TableFocus,
    spelling: Option<&SpellingMenu>,
) -> Vec<MenuEntry> {
    let ids: &[_] = match focus {
        TableFocus::Text => &CONTEXT_MENU,
        _ => &MENU_CLIPBOARD,
    };
    let mut entries = spelling.map(spelling_group).unwrap_or_default();
    entries.extend(command_entries(ids, selection));
    entries.push(MenuEntry::separator());
    entries.extend(command_entries(&TABLE_CONTEXT_MENU, selection));
    entries.push(MenuEntry::note(MenuNote::AfterClipboard));
    entries
}

/// The entry of each command of `ids`. Cut and copy show disabled with nothing
/// selected, and a separator closes each group of the text entries.
fn command_entries(ids: &[StaticKey<Commands>], selection: MenuSelection) -> Vec<MenuEntry> {
    let language = ambre_chrome::language();
    let grouped = ids.len() > MENU_CLIPBOARD.len();
    let mut entries = Vec::new();
    for command in ids
        .iter()
        .filter_map(|&id| ambre_commands::find(COMMANDS, id))
    {
        let mut entry = MenuEntry::command_chorded(command, &language);
        if let Some(icon) = super::icon_of(command) {
            entry = entry.icon(icon);
        }
        if selection == MenuSelection::Caret && [CUT, COPY].contains(&command.id) {
            entry = entry.disabled();
        }
        entries.push(entry);
        if grouped && MENU_GROUP_ENDS.contains(&command.id) {
            entries.push(MenuEntry::separator());
        }
    }
    entries
}

/// The entries of the page's context menu, in menu order. The clipboard
/// comes first, then the marks and the link, then the comment and clearing
/// the formatting. A separator closes each group, and the note ends the
/// menu. A caret alone shows the clipboard alone, as the mockup does with
/// nothing selected.
///
/// Over a misspelled word, the spelling group of that word comes first,
/// above the clipboard (`CHROME-634`, `PROSE-UI-464`).
#[must_use]
pub fn context_entries(
    selection: MenuSelection,
    spelling: Option<&SpellingMenu>,
) -> Vec<MenuEntry> {
    let ids: &[_] = match selection {
        MenuSelection::Text => &CONTEXT_MENU,
        MenuSelection::Caret => &MENU_CLIPBOARD,
    };
    let mut entries = spelling.map(spelling_group).unwrap_or_default();
    entries.extend(command_entries(ids, selection));
    entries.push(MenuEntry::note(match selection {
        MenuSelection::Text => MenuNote::AfterClipboard,
        MenuSelection::Caret => MenuNote::ClipboardOnly,
    }));
    entries
}

/// The entries of the context menu over a block with a menu of its own
/// (`PROSE-UI-640`, `PROSE-UI-645`). The clipboard comes first, then the
/// entries of `menu`. The delete ends the list.
fn block_entries(menu: &[StaticKey<Commands>], selection: MenuSelection) -> Vec<MenuEntry> {
    let mut entries = command_entries(&MENU_CLIPBOARD, selection);
    entries.push(MenuEntry::separator());
    entries.extend(command_entries(menu, selection));
    entries.insert(entries.len() - 1, MenuEntry::separator());
    entries.push(MenuEntry::note(MenuNote::AfterClipboard));
    entries
}

/// The entries of the page's context menu, by what holds the focus
/// (`CHROME-214`, `CHROME-355`).
///
/// A misspelled word under the pointer or the caret heads the menu with its
/// spelling group (`CHROME-634`). In a cell, the commands of the table end the
/// menu.
#[must_use]
pub fn page_entries(signals: ProseSignals) -> Vec<MenuEntry> {
    let (selection, contents, picture) = signals.toolbar.with(|bar| {
        let selection = if bar.visible() {
            MenuSelection::Text
        } else {
            MenuSelection::Caret
        };
        (selection, bar.contents, bar.picture)
    });
    if signals.menu_kind.get() == MenuKind::Block {
        let held = picture.is_some()
            || signals
                .place
                .with(|place| place.selected == TextSelected::Held);
        let selection = if held {
            MenuSelection::Text
        } else {
            MenuSelection::Caret
        };
        let mut entries = command_entries(&BLOCK_MENU, selection);
        entries.insert(2, MenuEntry::separator());
        return entries;
    }
    // Cut and copy act on the selected picture, with no text selected.
    if picture.is_some() {
        return block_entries(&PICTURE_MENU, MenuSelection::Text);
    }
    if contents.is_some() {
        return block_entries(&CONTENTS_MENU, MenuSelection::Caret);
    }
    signals.menu_entries(selection)
}

/// The entries of the context menu in a note: those of the page, then the
/// way back to its number and its deletion (`PROSE-UI-631`,
/// `PROSE-UI-632`). While the user suggests changes, the deletion shows
/// disabled: no suggestion can hold it.
#[must_use]
pub fn note_entries(
    selection: MenuSelection,
    spelling: Option<&SpellingMenu>,
    mode: crate::message::EditMode,
) -> Vec<MenuEntry> {
    let mut entries = context_entries(selection, spelling);
    entries.push(MenuEntry::separator());
    let language = ambre_chrome::language();
    entries.extend(NOTE_MENU.iter().filter_map(|&id| {
        let command = ambre_commands::find(COMMANDS, id)?;
        let mut entry = MenuEntry::command(command, &language);
        if let Some(icon) = super::icon_of(command) {
            entry = entry.icon(icon);
        }
        let off = id == DELETE_FOOTNOTE && mode == crate::message::EditMode::Suggesting;
        Some(if off { entry.disabled() } else { entry })
    }));
    entries
}

/// The spelling group of the misspelled word the menu names, as
/// [`spelling_rows`] lays it out, its suggestions in bold (`PROSE-UI-464`).
fn spelling_group(menu: &SpellingMenu) -> Vec<MenuEntry> {
    let locale = ambre_chrome::language();
    let command = |id| ambre_commands::find(SPELLING_COMMANDS, id);
    spelling_rows(menu)
        .into_iter()
        .filter_map(|row| match row {
            SpellingRow::Suggestion(id, word) => {
                command(id).map(|command| MenuEntry::suggestion(command, &word))
            }
            SpellingRow::Disabled(id) => {
                command(id).map(|command| MenuEntry::command(command, &locale).disabled())
            }
            SpellingRow::Verb(id) => {
                command(id).map(|command| MenuEntry::command(command, &locale))
            }
            SpellingRow::Separator => Some(MenuEntry::separator()),
        })
        .collect()
}
