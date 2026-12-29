//! What a host hands the editor and reads back from it. An intent carries
//! no font, so input handling records it before the paint has a context.

use ambre_core::index::{Pos, Span};
use ambre_core::{Byte, Doc, Px, StepDirection, View};
use ambre_draw::Color;

/// Caret bar width in screen pixels.
pub const CARET_WIDTH: Px<View> = Px::<View>::new(1.5);

/// What a caret motion does to the selection: the caret moves alone, or the
/// selection extends with it (Shift).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extend {
    Move,
    Select,
}

impl Extend {
    /// `Select` when `shift` holds, `Move` otherwise.
    pub fn select_if(shift: bool) -> Self {
        if shift { Extend::Select } else { Extend::Move }
    }
}

/// How far a horizontal caret motion steps: one character, or one word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stride {
    Char,
    Word,
}

impl Stride {
    /// `Word` when `word` holds, `Char` otherwise.
    pub fn word_if(word: bool) -> Self {
        if word { Stride::Word } else { Stride::Char }
    }
}

impl EditIntent {
    /// What a chord of a text does to an editor, `None` for one it leaves to
    /// the browser (`UI-THREAD-096`).
    #[must_use]
    pub fn of_chord(chord: ambre_commands::TextChord, select: Extend) -> Option<Self> {
        use ambre_commands::{TextChord, TextReach};
        let word = Stride::Word;
        Some(match chord {
            TextChord::Move(StepDirection::Backward, TextReach::Word) => {
                Self::Left { select, word }
            }
            TextChord::Move(StepDirection::Forward, TextReach::Word) => {
                Self::Right { select, word }
            }
            TextChord::Move(StepDirection::Backward, TextReach::Line) => Self::LineStart { select },
            TextChord::Move(StepDirection::Forward, TextReach::Line) => Self::LineEnd { select },
            TextChord::Move(StepDirection::Backward, TextReach::Text) => Self::TextStart { select },
            TextChord::Move(StepDirection::Forward, TextReach::Text) => Self::TextEnd { select },
            TextChord::Erase(StepDirection::Backward, TextReach::Line | TextReach::Text) => {
                Self::EraseLine
            }
            TextChord::Erase(direction, _) => Self::EraseWord(direction),
            TextChord::Browser => return None,
        })
    }
}

/// A font-free editing action recorded at input time and applied at paint time,
/// when the `FontContext` is available. Pointer coordinates are already mapped
/// into the editor's local (text-top-left-relative) screen frame.
#[derive(Clone, Debug)]
pub enum EditIntent {
    /// Insert committed text at the caret (latin typing / paste / IME commit).
    Insert(String),
    /// Insert a hard line break (Enter in a multi-line body).
    Newline,
    Backspace,
    Delete,
    /// Delete the selection, else as far as a caret move by word goes, within
    /// the paragraph. At the edge of the paragraph, what `Backspace` or
    /// `Delete` takes.
    EraseWord(StepDirection),
    /// Delete the selection, else back to the start of the line drawn. At the
    /// start of the line, what `Backspace` takes.
    EraseLine,
    /// Delete the current selection (cut). No-op when the selection is collapsed.
    DeleteSelection,
    /// Horizontal caret motion; `select` extends the selection (Shift), `word`
    /// jumps by word (Ctrl/Alt).
    Left {
        select: Extend,
        word: Stride,
    },
    Right {
        select: Extend,
        word: Stride,
    },
    /// Vertical caret motion across wrapped lines; `select` extends (Shift).
    Up {
        select: Extend,
    },
    Down {
        select: Extend,
    },
    /// Caret to the start / end of the current visual line; `select` extends.
    LineStart {
        select: Extend,
    },
    LineEnd {
        select: Extend,
    },
    /// Caret to the start / end of the whole text; `select` extends.
    TextStart {
        select: Extend,
    },
    TextEnd {
        select: Extend,
    },
    SelectAll,
    /// Place the caret at a local-space point (single click / drag start).
    PointerDown(ambre_core::Point<Px<Doc>>),
    /// Extend the selection to a local-space point (drag / shift-click).
    PointerDrag(ambre_core::Point<Px<Doc>>),
    /// Select the word under a local-space point (double click).
    WordAt(ambre_core::Point<Px<Doc>>),
    /// Live IME composition preview for this pass (replaces the previous).
    Compose(String),
    /// IME composition committed: finalize the preedit as real text.
    ComposeEnd(String),
    /// Replace the bytes `start..end` of the buffer with `text`, the caret
    /// after it. A range off a char boundary changes nothing.
    Replace {
        start: Pos<Byte>,
        end: Pos<Byte>,
        text: String,
    },
    /// Put this text in front of the buffer, unless the buffer already opens
    /// on it. The caret, the selection and a composition stay on the letters
    /// they were on.
    Lead(String),
    /// Hand the buffer and its selection to a function, and take the text and
    /// the selection it gives back. `None` changes nothing, and neither does
    /// a function met while a composition holds.
    Rewrite(Rewrite),
}

/// What [`EditIntent::Rewrite`] runs: the text and its selection, in bytes,
/// to the new text and its own.
pub type Rewrite = fn(&str, Span<Byte>) -> Option<(String, Span<Byte>)>;

/// The pinned visual style of an edit, captured by the host at open and re-applied
/// to the editor's default style each frame. The in-edit body then matches the
/// committed look. `base_size` is in world units (zoom is applied per paint);
/// `family` resolves to a face through [`registered_face`](crate::text_cache::registered_face).
#[derive(Clone, Debug, PartialEq)]
pub struct TextEditorStyle {
    pub weight: ambre_core::Bounded<ambre_core::FontWeight>,
    pub italic: ambre_core::Slant,
    pub family: ambre_core::FontFamily,
    pub base_size: ambre_core::Px<ambre_core::Doc>,
    pub color: Color,
    /// Draw a 1px underline under the body (`TOILE-UI-187`). Pinned from the
    /// host element's style so the in-edit body matches the committed look.
    pub underline: ambre_core::Underline,
    /// Draw a 1px strikethrough through the body (`TOILE-UI-187`).
    pub strikethrough: ambre_core::Strikethrough,
    /// How far apart the lines are set, as the committed body sets them.
    pub line_height: crate::text_cache::LineHeight,
}

/// Whether a draw of the editor shows its caret bar: the phase of the blink
/// the caller keeps on a timer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Caret {
    /// The bar is drawn.
    Shown,
    /// The bar is not drawn: the blink is in its off phase, or the editor is
    /// not focused.
    Hidden,
}

impl Caret {
    /// The caret shown when `visible` holds, hidden otherwise.
    #[must_use]
    pub const fn shown_if(visible: bool) -> Self {
        if visible { Self::Shown } else { Self::Hidden }
    }
}

/// One range of the buffer drawn in a look of its own, over the pinned style.
/// The host pins the spans as it pins the style, and the core keeps none of
/// its own (`CANVAS-042`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextSpan {
    /// The bytes of the buffer the span covers.
    pub range: Span<Byte>,
    /// A weight in place of the pinned one.
    pub weight: Option<ambre_core::Bounded<ambre_core::FontWeight>>,
    pub italic: ambre_core::Slant,
    /// A family in place of the pinned one, resolved the same way.
    pub family: Option<ambre_core::FontFamily>,
    /// An ink in place of the pinned one.
    pub color: Option<Color>,
    pub underline: ambre_core::Underline,
    pub strikethrough: ambre_core::Strikethrough,
    /// A tint drawn behind the range.
    pub background: Option<Color>,
    /// How far right each paragraph holding bytes of the range starts,
    /// before the zoom (`CANVAS-085`).
    pub indent: Px<Doc>,
    /// A size in place of the pinned one, before the zoom (`CANVAS-112`).
    pub size: Option<Px<Doc>>,
    /// The alignment of each paragraph holding bytes of the range
    /// (`CANVAS-113`).
    pub align: Option<ambre_core::TextAlign>,
}
