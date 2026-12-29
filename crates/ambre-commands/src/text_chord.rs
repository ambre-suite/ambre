// ambre-commands/src/text_chord.rs
// ============================================================================
// What a chord does in a text under edit, on the keyboard of the machine.
//
// The command table never asks which machine it runs on. A text does. A Mac
// moves by word with Option, and to the ends of a line with Command. Any other
// keyboard moves by word with Ctrl. This is the one place that decides, and a
// text reads it (`ambre-spec-commands.md`, `UI-THREAD-096`).
// ============================================================================

use crate::{Key, ModifierKeys};
use ambre_core::{Flags, StepDirection};

/// The keyboard the page runs on. It chooses the chords of a text, and
/// nothing else reads it (`UI-THREAD-097`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Keyboard {
    /// A keyboard with Option and Command.
    Mac,
    /// Any other keyboard.
    #[default]
    Other,
}

thread_local! {
    // The boot of the page writes it once. The UI thread alone hears keys, so
    // the cell is the thread's own, as the interface language is.
    static KEYBOARD: std::cell::Cell<Keyboard> = const { std::cell::Cell::new(Keyboard::Other) };
}

/// Set the keyboard of the page, once at its boot. Answers the one it held,
/// which a test puts back.
pub fn set_keyboard(keyboard: Keyboard) -> Keyboard {
    KEYBOARD.replace(keyboard)
}

/// How far a chord goes in a text.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum TextReach {
    /// To the stop of a word.
    Word,
    /// To the end of the line drawn.
    Line,
    /// To the end of the whole text.
    Text,
}

/// What a chord does in a text under edit. Shift keeps its own meaning: it
/// extends the selection of a move.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum TextChord {
    /// The caret moves.
    Move(StepDirection, TextReach),
    /// The text beside the caret goes.
    Erase(StepDirection, TextReach),
    /// The chord is the browser's: the text does nothing and leaves the key.
    Browser,
}

/// What `key` with `mods` does in a text, on the keyboard of the page. `None`
/// for a key that does what it does alone, or that is no chord of a text.
#[must_use]
pub fn text_chord(key: Key, mods: Flags<ModifierKeys>) -> Option<TextChord> {
    chord_on(KEYBOARD.get(), key, mods)
}

/// What `key` with `mods` does in a text on `keyboard`.
fn chord_on(keyboard: Keyboard, key: Key, mods: Flags<ModifierKeys>) -> Option<TextChord> {
    let alt = match mods.without(ModifierKeys::SHIFT) {
        ModifierKeys::PRIMARY => false,
        ModifierKeys::ALT => true,
        _ => return None,
    };
    let (back, forth) = (StepDirection::Backward, StepDirection::Forward);
    let by = match (keyboard, alt) {
        (Keyboard::Other, true) => {
            return match key {
                Key::ArrowLeft | Key::ArrowRight | Key::Backspace | Key::Delete => {
                    Some(TextChord::Browser)
                }
                _ => None,
            };
        }
        (Keyboard::Other, false) | (Keyboard::Mac, true) => TextReach::Word,
        (Keyboard::Mac, false) => TextReach::Line,
    };
    Some(match key {
        Key::ArrowLeft => TextChord::Move(back, by),
        Key::ArrowRight => TextChord::Move(forth, by),
        Key::Backspace => TextChord::Erase(back, by),
        // A Mac gives Command with Delete no meaning of its own.
        Key::Delete if by == TextReach::Word => TextChord::Erase(forth, by),
        Key::ArrowUp if by == TextReach::Line => TextChord::Move(back, TextReach::Text),
        Key::ArrowDown if by == TextReach::Line => TextChord::Move(forth, TextReach::Text),
        _ => return None,
    })
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "text_chord_tests.rs"]
mod tests;
