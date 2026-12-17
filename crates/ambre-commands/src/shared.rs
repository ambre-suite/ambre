//! What every application shares, decided once: the clipboard identities and
//! the chords the universal operations answer (`ambre-spec-commands.md`,
//! `UI-THREAD-011`).

use super::{Key, KeyBinding, KeyChar, ModifierKeys};
use ambre_core::{Categories, Commands, StaticKey};

/// The gap between the selection and a context menu a key opens beside
/// it, as the shared chrome mockup leaves it (`CHROME-357`).
pub const MENU_GAP: ambre_core::Px<ambre_core::View> = ambre_core::Px::new(10.0);

/// The group of every command that acts on the document as a file: save,
/// import, export, share. Its home is the Ambre menu (`CHROME-154`).
pub const FILE: StaticKey<Categories> = StaticKey::<Categories>::new("file");
/// The group of every command that acts on the account or a preference
/// of the person. Its home is the avatar menu (`CHROME-156`).
pub const ACCOUNT: StaticKey<Categories> = StaticKey::<Categories>::new("account");
/// The group of every command that inserts a new object: a picture, a
/// table, a chart, a comment. Its home is the creation bar (`CHROME-152`).
pub const INSERT: StaticKey<Categories> = StaticKey::<Categories>::new("insert");
/// The group of every tool of the pointer. A tool is the mode the next
/// press on the content takes, as the pen of a board. Its home is the
/// creation bar (`CHROME-152`).
pub const TOOL: StaticKey<Categories> = StaticKey::<Categories>::new("tool");

/// The clipboard identities. One intent, one identity, in every
/// application: a menu entry, a toolbar button and the browser's own event
/// name the same command. A paste is one operation whichever raised it.
/// They carry no application prefix because they belong to no application.
pub const CUT: StaticKey<Commands> = StaticKey::<Commands>::new("clipboard.cut");
pub const COPY: StaticKey<Commands> = StaticKey::<Commands>::new("clipboard.copy");
pub const PASTE: StaticKey<Commands> = StaticKey::<Commands>::new("clipboard.paste");
/// Paste the plain text alone, whatever richer half the clipboard holds.
pub const PASTE_PLAIN: StaticKey<Commands> = StaticKey::<Commands>::new("clipboard.paste_plain");

/// The identities the browser services itself. It raises `cut`, `copy` and
/// `paste` with the clipboard attached, on the modern and the legacy chords
/// alike. A keymap therefore declares those chords and decodes none of them
/// (`ambre-spec-text-input.md`, `CHROME-021`).
/// The plain paste rides the same `paste` event. The host notes its chord
/// on the keydown, then strips the richer halves from the event.
pub const BROWSER_SERVICED: [StaticKey<Commands>; 4] = [CUT, COPY, PASTE, PASTE_PLAIN];

/// The command palette answers one chord in every application. The
/// header finds the palette command of a table by it, so the shell names
/// no command id of an application (`ARCH-018`).
pub const PALETTE_CHORD: KeyBinding = KeyBinding::primary(KeyChar::K);

/// The one picker of Import... answers one chord in every application
/// (`CHROME-304`).
pub const IMPORT_CHORDS: &[KeyBinding] = &[KeyBinding::primary(KeyChar::O)];

/// Undo answers one chord.
pub const UNDO_CHORDS: &[KeyBinding] = &[KeyBinding::primary(KeyChar::Z)];

/// Redo answers two: Ctrl+Shift+Z, and Ctrl+Y after Excel and Sheets. Both
/// reach the same identity, in every application.
pub const REDO_CHORDS: &[KeyBinding] = &[
    KeyBinding::primary_shift(KeyChar::Z),
    KeyBinding::primary(KeyChar::Y),
];

/// Cut: the modern chord, then the legacy one.
pub const CUT_CHORDS: &[KeyBinding] = &[
    KeyBinding::primary(KeyChar::X),
    KeyBinding::shift(Key::Delete),
];

/// Copy: the modern chord, then the legacy one.
pub const COPY_CHORDS: &[KeyBinding] = &[
    KeyBinding::primary(KeyChar::C),
    KeyBinding::new(ModifierKeys::PRIMARY, Key::Insert),
];

/// Paste: the modern chord, then the legacy one.
pub const PASTE_CHORDS: &[KeyBinding] = &[
    KeyBinding::primary(KeyChar::V),
    KeyBinding::shift(Key::Insert),
];

/// Paste as plain text: the chord Chrome, Edge, Firefox, Word and Google
/// Docs share.
pub const PASTE_PLAIN_CHORDS: &[KeyBinding] = &[KeyBinding::primary_shift(KeyChar::V)];

/// Collapse an open context panel to its rail, or open a collapsed one
/// (`CHROME-175`, `CHROME-176`). The panel is the shell's in every
/// application, so the chord is shared.
pub const PANEL_TOGGLE_CHORDS: &[KeyBinding] = &[KeyBinding::primary(KeyChar::new('.'))];

/// The chord the mockup shows beside Settings, in the avatar menu and in
/// the palette (`CHROME-314`, `CHROME-468`).
pub const SETTINGS_CHORD: KeyBinding = KeyBinding::primary(KeyChar::new(','));

/// The primary chord of Fit to window in every application that offers
/// it (`CHROME-387`). A menu row shows it. `Ctrl` with `0` alone stays the reset to one (`ZOOM-005`).
pub const FIT_CHORD: KeyBinding =
    KeyBinding::new(ModifierKeys::PRIMARY_ALT, Key::Char(KeyChar::new('0')));

/// The second chord of Fit to window. Windows reports AltGr as `Ctrl`
/// with `Alt`, and a French keyboard types `@` under AltGr and `0`, so
/// [`FIT_CHORD`] stays text there (`CHROME-387`).
pub const FIT_SHIFT_CHORD: KeyBinding = KeyBinding::primary_shift(KeyChar::new('0'));

/// The chords of Fit to window, the primary first, in every application
/// that offers it (`CHROME-387`).
pub const FIT_CHORDS: &[KeyBinding] = &[FIT_CHORD, FIT_SHIFT_CHORD];

/// The chord a row of Zoom in shows: the first [`zoom_step`] reads as a
/// step in (`ZOOM-004`, `TOILE-UI-462`). The step itself runs through
/// [`zoom_step`], never through a keymap.
pub const ZOOM_IN_CHORDS: &[KeyBinding] = &[KeyBinding::primary(KeyChar::new('='))];

/// The chord a row of Zoom out shows (`ZOOM-004`, `TOILE-UI-462`).
pub const ZOOM_OUT_CHORDS: &[KeyBinding] = &[KeyBinding::primary(KeyChar::new('-'))];

/// The chord a row of the zoom to one shows (`ZOOM-005`, `TOILE-UI-462`).
pub const ZOOM_RESET_CHORDS: &[KeyBinding] = &[KeyBinding::primary(KeyChar::new('0'))];

/// The zoom step a chord asks for, in every application (`ZOOM-004`,
/// `ZOOM-005`). `Ctrl` with `=` or `+` zooms in, and with `-` zooms out.
/// `Ctrl` with `0` returns to one. Shift is free for a step, as `+` is a shifted
/// `=` on most layouts. `Ctrl` with Shift and `0` is Fit to window, never the
/// reset ([`FIT_SHIFT_CHORD`]). Any other chord is `None`, so it stays the caller's.
#[must_use]
pub fn zoom_step(key: Key, mods: ambre_core::Flags<ModifierKeys>) -> Option<ambre_core::ZoomStep> {
    use ambre_core::ZoomStep;
    let held = mods.without(ModifierKeys::SHIFT);
    if held != ModifierKeys::PRIMARY {
        return None;
    }
    match key {
        Key::Char(c) => match c.get() {
            '=' | '+' => Some(ZoomStep::In),
            '-' => Some(ZoomStep::Out),
            '0' if !mods.contains(ModifierKeys::SHIFT) => Some(ZoomStep::Reset),
            _ => None,
        },
        _ => None,
    }
}
