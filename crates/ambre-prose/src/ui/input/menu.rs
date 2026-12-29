//! The slash menu from the keyboard: the text that opens and narrows it, and
//! the keys that move in it. It also holds the pick that sends its command
//! (`features/ambre-spec-prose-slash-command.md section 3`).

use super::ProseKey;
use crate::message::ProseCommand;
use crate::ui::state::{ProseUiState, SendResult};
use ambre_commands::ModifierKeys;
use ambre_core::index::Pos;
use ambre_core::{Flags, Point, Px, StepDirection, View};
use ambre_draw::Consumed;

/// The query of an open menu once `typed` follows `query`, key by key.
/// `None` when a key closes the menu.
///
/// A space stays in a query while an item still holds it, so `/heading 1`
/// reaches its item. A space right after the slash closes the menu: the
/// writer typed a slash, not a command (`PROSE-UI-061`).
fn query_after(query: &str, typed: &str) -> Option<String> {
    let mut query = query.to_owned();
    for key in typed.chars() {
        let after_slash = query.is_empty();
        query.push(key);
        if key.is_whitespace() && (after_slash || crate::ui::slash::filter(&query).is_empty()) {
            return None;
        }
    }
    Some(query)
}

impl ProseUiState {
    /// Type a run of text, and open, narrow or close the slash menu with it.
    ///
    /// The text always takes the ordinary path (`PROSE-UI-059`): the menu
    /// only watches it, and opening one writes nothing else (`PROSE-UI-092`).
    pub(super) fn type_into_menu(
        &mut self,
        text: &str,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> Consumed {
        let text: String = text
            .chars()
            .filter(|&c| crate::logic::document::body_keeps(c))
            .collect();
        let at = self.cursor.map(|c| (c.block_id, c.offset));
        let opens = self.slash.is_none()
            && self.selection().is_none()
            && text.starts_with('/')
            && at.is_some_and(|spot| self.opens_menu(spot));
        // The query the keys leave, or `None` once one of them closes the
        // menu. The keys held during a wait come as one text (`PROSE-UI-499`).
        let query = if opens {
            query_after("", text.strip_prefix('/').unwrap_or_default())
        } else {
            self.slash
                .as_ref()
                .and_then(|menu| query_after(&menu.query, &text))
        };
        if query.is_none() {
            self.slash = None;
        }
        let consumed = self.type_text(&text, send);
        let typed = self.cursor.map(|c| (c.block_id, c.offset)) != at;
        if !typed {
            return consumed;
        }
        let Some(query) = query else {
            return consumed;
        };
        let selected = Pos::<crate::ui::slash::SlashChoice>::ZERO;
        match (&mut self.slash, at) {
            (Some(menu), _) => {
                menu.query = query;
                menu.selected = selected;
            }
            (None, Some(origin)) => {
                self.slash = Some(crate::ui::slash::SlashMenu {
                    origin,
                    query,
                    selected,
                });
            }
            (None, None) => {}
        }
        consumed
    }

    /// A key while the slash menu is open. `None` leaves the key to the
    /// editor, once the menu has closed if the key closes it.
    /// Ask the host for the page menu, at the caret (`PROSE-UI-237`). The
    /// key moves no caret and sends no command.
    pub(super) fn open_menu_from_keys(&mut self) {
        self.slash = None;
        self.menu_at = Some(self.keyboard_menu_anchor());
    }

    /// Where a menu key opens the page menu, on the canvas
    /// (`PROSE-UI-238`). Over a selection, it is beside the selection, as
    /// the mockup places it (`CHROME-357`). Otherwise it is the lower-left
    /// corner of the caret the last paint drew, so the menu reads under the
    /// caret. With no caret on the screen, it is the centre of the canvas.
    /// The point is held inside the canvas.
    pub(crate) fn keyboard_menu_anchor(&self) -> Point<Px<View>> {
        let (width, height) = (self.viewport.width.get(), self.viewport.height.get());
        if let Some(side) = self.selection_side() {
            return Point::new(
                Px::<View>::new(side.x.get().clamp(0.0, width.max(0.0))),
                Px::<View>::new(side.y.get().clamp(0.0, height.max(0.0))),
            );
        }
        self.caret_drawn.map_or(
            Point::new(Px::<View>::new(width / 2.0), Px::<View>::new(height / 2.0)),
            // A canvas pixel is an `f32` on the page.
            |bar| {
                Point::new(
                    Px::<View>::new((bar.x0 as f32).clamp(0.0, width.max(0.0))),
                    Px::<View>::new((bar.y1 as f32).clamp(0.0, height.max(0.0))),
                )
            },
        )
    }

    pub(super) fn menu_key(
        &mut self,
        key: ProseKey,
        mods: Flags<ModifierKeys>,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> Option<Consumed> {
        let menu = self.slash.as_mut()?;
        match key {
            ProseKey::Up | ProseKey::Down
                if !mods.contains(ModifierKeys::SHIFT) && !mods.contains(ModifierKeys::PRIMARY) =>
            {
                self.step_menu(if key == ProseKey::Down {
                    StepDirection::Forward
                } else {
                    StepDirection::Backward
                });
                Some(Consumed::Yes)
            }
            ProseKey::Enter if !crate::ui::slash::filter(&menu.query).is_empty() => {
                let selected = menu.selected;
                Some(self.pick(selected, send))
            }
            ProseKey::Escape => {
                self.slash = None;
                Some(Consumed::Yes)
            }
            // The Backspace over the slash closes the menu; one over the
            // query narrows it less. Both delete like any Backspace.
            ProseKey::Backspace
                if super::delete::erased_by(key, mods) == super::delete::Erased::Grapheme
                    && menu.query.pop().is_some() =>
            {
                menu.selected = Pos::<crate::ui::slash::SlashChoice>::ZERO;
                None
            }
            _ => {
                self.slash = None;
                None
            }
        }
    }

    /// Confirm an item. The slash and the query leave the origin block, then
    /// the item's one command is sent (`PROSE-UI-060`, `PROSE-UI-093`). The
    /// menu closes (`PROSE-UI-175`).
    pub(super) fn pick(
        &mut self,
        index: Pos<crate::ui::slash::SlashChoice>,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> Consumed {
        let Some(menu) = self.slash.take() else {
            return Consumed::No;
        };
        let Some(item) = crate::ui::slash::filter(&menu.query).get(index).copied() else {
            self.slash = Some(menu);
            return Consumed::Yes;
        };
        let erase = ProseCommand::DeleteText {
            block_id: menu.origin.0,
            range: menu.span(),
        };
        if !send(erase).accepted() {
            return Consumed::Yes;
        }
        self.set_caret(menu.origin);
        if item.command == crate::ui::slash::SlashCommand::Table {
            // The slash item opens the size picker under the caret
            // (`PROSE-UI-486`).
            self.open_table_picker();
            return Consumed::Yes;
        }
        if item.command == crate::ui::slash::SlashCommand::Reference {
            self.open_ref_picker(send);
            return Consumed::Yes;
        }
        if item.command == crate::ui::slash::SlashCommand::Sign {
            self.open_sign_picker();
            return Consumed::Yes;
        }
        if let crate::ui::slash::SlashCommand::Break(kind) = item.command {
            self.insert_break(kind, send);
            return Consumed::Yes;
        }
        if let Some(command) = item.command.resolve(menu.origin.0) {
            send(command);
        }
        Consumed::Yes
    }
}
