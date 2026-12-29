use super::TextChord::{Browser, Erase, Move};
use super::TextReach::{Line, Text, Word};
use super::{Keyboard, TextChord, chord_on, set_keyboard, text_chord};
use crate::{Key, KeyChar, ModifierKeys};
use ambre_core::StepDirection::{Backward, Forward};

const PRIMARY: ambre_core::Flags<ModifierKeys> = ModifierKeys::PRIMARY;
const ALT: ambre_core::Flags<ModifierKeys> = ModifierKeys::ALT;

/// `UI-THREAD-096`: each chord of a text, on the two keyboards. Shift changes
/// none of them, and a key alone is no chord.
#[test]
fn each_keyboard_has_its_chords_of_a_text() {
    let rows: [(Key, [Option<TextChord>; 4]); 7] = [
        // Ctrl elsewhere, Alt elsewhere, Command on a Mac, Option on a Mac.
        (
            Key::ArrowLeft,
            [
                Some(Move(Backward, Word)),
                Some(Browser),
                Some(Move(Backward, Line)),
                Some(Move(Backward, Word)),
            ],
        ),
        (
            Key::ArrowRight,
            [
                Some(Move(Forward, Word)),
                Some(Browser),
                Some(Move(Forward, Line)),
                Some(Move(Forward, Word)),
            ],
        ),
        (Key::ArrowUp, [None, None, Some(Move(Backward, Text)), None]),
        (
            Key::ArrowDown,
            [None, None, Some(Move(Forward, Text)), None],
        ),
        (
            Key::Backspace,
            [
                Some(Erase(Backward, Word)),
                Some(Browser),
                Some(Erase(Backward, Line)),
                Some(Erase(Backward, Word)),
            ],
        ),
        (
            Key::Delete,
            [
                Some(Erase(Forward, Word)),
                Some(Browser),
                None,
                Some(Erase(Forward, Word)),
            ],
        ),
        (Key::Char(KeyChar::A), [None; 4]),
    ];
    for (key, wanted) in rows {
        let held = [
            (Keyboard::Other, PRIMARY),
            (Keyboard::Other, ALT),
            (Keyboard::Mac, PRIMARY),
            (Keyboard::Mac, ALT),
        ];
        for ((keyboard, mods), wanted) in held.into_iter().zip(wanted) {
            for mods in [mods, mods.with(ModifierKeys::SHIFT)] {
                assert_eq!(
                    chord_on(keyboard, key, mods),
                    wanted,
                    "{keyboard:?} {key:?}"
                );
            }
            for mods in [ModifierKeys::NONE, ModifierKeys::SHIFT] {
                assert_eq!(chord_on(keyboard, key, mods), None);
            }
            assert_eq!(chord_on(keyboard, key, ModifierKeys::PRIMARY_ALT), None);
        }
    }
}

/// `UI-THREAD-096`: the page reads the keyboard its boot set.
#[test]
fn the_boot_sets_the_keyboard_the_chords_read() {
    assert_eq!(text_chord(Key::ArrowLeft, ALT), Some(Browser));
    assert_eq!(set_keyboard(Keyboard::Mac), Keyboard::Other);
    assert_eq!(text_chord(Key::ArrowLeft, ALT), Some(Move(Backward, Word)));
    assert_eq!(set_keyboard(Keyboard::Other), Keyboard::Mac);
}
