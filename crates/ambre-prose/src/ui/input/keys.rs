//! The keys the view acts on, read from a key and its modifiers.

use ambre_commands::{FunctionKey, Key, KeyChar, ModifierKeys, TextChord};
use ambre_core::Flags;

use crate::ui::zoom::ZoomStep;

/// A key the view acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProseKey {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Backspace,
    Delete,
    Enter,
    Escape,
    /// Tab, or Shift with Tab: a tab in the text, or a nesting step in a
    /// list (`PROSE-UI-367`, `PROSE-UI-368`).
    Tab,
    SelectAll,
    /// `Ctrl+Z`; with `Shift` it redoes (`UNDO-010`, `UNDO-011`).
    Undo,
    /// `Ctrl+Y`, the second redo chord.
    Redo,
    /// The context-menu key, alone or with `Shift`, or `Shift+F10`: the page
    /// menu opens at the caret (`PROSE-UI-237`).
    Menu,
    /// `F7` or `Shift+F7`: the next or the previous misspelled word, its
    /// spelling menu open (`PROSE-UI-468`).
    Spelling(crate::ui::annotate::SpellingStep),
    /// `Ctrl` with `=`, `-` or `0`: the zoom steps one preset, or returns to
    /// a hundred per cent (`PROSE-UI-250`).
    Zoom(ZoomStep),
}

impl ProseKey {
    /// What the key does with `mods` in a text, on the keyboard of the page
    /// (`UI-THREAD-096`).
    pub(super) fn chord(self, mods: Flags<ModifierKeys>) -> Option<TextChord> {
        let key = match self {
            Self::Left => Key::ArrowLeft,
            Self::Right => Key::ArrowRight,
            Self::Up => Key::ArrowUp,
            Self::Down => Key::ArrowDown,
            Self::Backspace => Key::Backspace,
            Self::Delete => Key::Delete,
            _ => return None,
        };
        ambre_commands::text_chord(key, mods)
    }

    /// The key a pressed key stands for under the chord's modifiers.
    /// `None` for a key the view leaves to the host.
    #[must_use]
    pub fn from_key(key: Key, mods: Flags<ModifierKeys>) -> Option<Self> {
        let ctrl = mods.contains(ModifierKeys::PRIMARY);
        // A plain `F10` and a chord with `Ctrl` stay the browser's, as on
        // the board and in the message list.
        if let (Key::ContextMenu, ModifierKeys::NONE | ModifierKeys::SHIFT)
        | (Key::F(FunctionKey::F10), ModifierKeys::SHIFT) = (key, mods)
        {
            return Some(Self::Menu);
        }
        // `Ctrl+.` stays the toggle of the context panel (`CHROME-175`), so
        // the spelling keys are the ones Word gives its spelling: `F7`.
        match (key, mods) {
            (Key::F(FunctionKey::F7), ModifierKeys::NONE) => {
                return Some(Self::Spelling(crate::ui::annotate::SpellingStep::Next));
            }
            (Key::F(FunctionKey::F7), ModifierKeys::SHIFT) => {
                return Some(Self::Spelling(crate::ui::annotate::SpellingStep::Previous));
            }
            // The two chords that move a block are commands of the keymap
            // (`PROSE-UI-700`), and move no caret.
            (Key::ArrowUp | Key::ArrowDown, ModifierKeys::ALT_SHIFT) => return None,
            // The chord of a page break is one too (`PROSE-UI-770`), and parts
            // no paragraph.
            (Key::Enter, ModifierKeys::PRIMARY) => return None,
            _ => {}
        }
        // The zoom chords are the suite's, decided once (`ZOOM-004`).
        if let Some(step) = ambre_commands::shared::zoom_step(key, mods) {
            return Some(Self::Zoom(step));
        }
        Some(match key {
            Key::ArrowLeft => Self::Left,
            Key::ArrowRight => Self::Right,
            Key::ArrowUp => Self::Up,
            Key::ArrowDown => Self::Down,
            Key::Home => Self::Home,
            Key::End => Self::End,
            Key::PageUp => Self::PageUp,
            Key::PageDown => Self::PageDown,
            Key::Backspace => Self::Backspace,
            Key::Delete => Self::Delete,
            Key::Enter => Self::Enter,
            Key::Escape => Self::Escape,
            // `Ctrl+Tab` reaches the page too: in a cell it types a tab, and
            // elsewhere the page hands it back to the browser
            // (`PROSE-FEAT-430`).
            Key::Tab => Self::Tab,
            Key::Char(KeyChar::A) if ctrl => Self::SelectAll,
            // `Ctrl+Alt+Shift+Z` is the chord of suggestion mode, never a
            // history step (`PROSE-UI-332`).
            Key::Char(KeyChar::Z) if ctrl && !mods.contains(ModifierKeys::ALT) => Self::Undo,
            Key::Char(KeyChar::Y) if ctrl => Self::Redo,
            _ => return None,
        })
    }
}
