// ambre-toile/src/chrome/menu.rs
// ============================================================================
// Right-click context-menu entry builder (`toile-menus`), wasm-only. Renders
// through the shared `ambre-chrome` `ContextMenu`, so it inherits the launcher's
// `.ambre-ctx-*` CSS with zero style additions -- pixel-identical to the Trame
// menu.
//
// The pure command surface it consumes (the `StaticKey<Commands>`s, the `CtxScope`
// descriptor, the id -> command resolver) lives in the always-compiled
// `ui::menu`. The label and icon of each row come from `ui::commands`
// (`UI-THREAD-019`). This file decides which rows apply, never what they say.
// ============================================================================

use crate::ui::arrow;
use crate::ui::commands as registry;
use crate::ui::menu::{self, ClickSite, CtxScope, context_menu_ids};
use ambre_chrome::{Checked, MenuEntry, MenuNote};
use ambre_core::{Commands, StaticKey};

/// The menu entry for one command, labelled and iconed from the registry.
/// `None` for an identity the registry does not describe, which no layout below
/// produces.
fn entry(id: StaticKey<Commands>) -> Option<MenuEntry> {
    let cmd = ambre_chrome::commands::find(registry::COMMANDS, id)?;
    let entry = MenuEntry::command_chorded(cmd, &ambre_chrome::language());
    // The one map of the board, which the panel and the bar read too
    // (`CHROME-450`).
    Some(match super::icon_of(cmd) {
        Some(icon) => entry.icon(icon),
        None => entry,
    })
}

/// The Toile right-click context-menu entries (`toile-menus`), iconed and
/// separated. Inapplicable rows are omitted per `scope`, the Trame pattern: on
/// empty canvas only Paste + Select-All. Over a selection it is the full command
/// set filtered to what applies. The omission decision itself is the host-tested
/// [`context_menu_ids`](crate::ui::menu::context_menu_ids); this file only maps
/// each id to its iconed entry.
///
/// On the empty canvas, cut and copy show disabled, and the note says that
/// only the clipboard applies (`CHROME-355`).
pub fn context_entries_for(scope: &CtxScope) -> Vec<MenuEntry> {
    let empty = scope.site == ClickSite::Canvas;
    context_menu_ids(scope)
        .into_iter()
        .filter_map(|id| match id {
            Some(id) if empty && (id == menu::CUT || id == menu::COPY) => {
                entry(id).map(MenuEntry::disabled)
            }
            // One element forms no group (`TOILE-UI-441`).
            Some(id) if id == menu::GROUP && !scope.multi() => entry(id).map(MenuEntry::disabled),
            // A row of the line of an arrow shows what the arrow holds.
            Some(id) if arrow::LINES.contains(&id) || arrow::HEADS.contains(&id) => {
                let on = scope.wire.is_some_and(|w| w.holds(id));
                entry(id).map(|e| e.checked(<Checked as ambre_core::Flag>::from_bool(on)))
            }
            Some(id) => entry(id),
            None => Some(MenuEntry::separator()),
        })
        .chain([MenuEntry::note(if empty {
            MenuNote::ClipboardOnly
        } else {
            MenuNote::AfterClipboard
        })])
        .collect()
}
