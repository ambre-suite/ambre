//! What a key, a press or a run of typed text does to the view, and which
//! command it sends (`features/ambre-spec-prose-text-editing.md section 3`,
//! `features/ambre-spec-prose-selection.md section 2`).
//!
//! The host translates its own events into [`ProseInput`] and hands a send
//! function in. Every mutation leaves through that function (`PROSE-UI-004`);
//! the view writes its draft and its caret, and nothing else.

pub use press::MULTI_PRESS_WINDOW;
pub(crate) use press::Press;

/// The wait for the page of the caret, when the view does not hold it.
pub(in crate::ui) mod caret_page;
/// The copy, the paste and the drop of text, through the clipboard of the host.
pub(super) mod clipboard;
pub use clipboard::outlives_its_document;
/// Backspace and Delete, by grapheme or by word.
mod delete;
/// The keys and the inputs the host hands in, and the command each sends.
mod dispatch;
/// What the host hands the view, one input at a time.
mod event;
/// The keys the view acts on, read from a key and its modifiers.
mod keys;
/// The marker typed at the start of a paragraph, which starts a list.
mod list_marker;
/// The keys and the text the slash menu watches, and the pick that ends it.
mod menu;
/// A press on the canvas, counted in a run of presses in one place.
mod press;
/// What the view remembers of each command it sent.
pub(in crate::ui) mod sent;
/// The Tab key: a tab in the text, a nesting step in a list, and the way out.
mod tab;
/// The punctuation that takes its typographic form as it is typed.
mod typeset;

pub use event::ProseInput;
pub use keys::ProseKey;
pub(crate) use tab::TabKey;
