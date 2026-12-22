// ambre-toile/src/ui/presenter.rs
// ============================================================================
// Pure model for the presenter overlay panel (toile-presentation). Two host-
// testable helpers the wasm-only `chrome::PresenterPanel` builds on:
//   - `slide_counter_label`: the "k / n" slide counter text.
//   - `notes_delta`: a full-textarea replacement reduced to one char-CRDT splice
//     (`TextDelta`). It is computed over unicode codepoints, so its indices line
//     up with the loro `LoroText` positions the Logic engine clamps
//     (presentation.rs `edit_notes`). A `<textarea>` only exposes its whole value
//     on `input`, so the panel diffs the old and new strings into the minimal
//     splice here.
// No DOM, no Loro: this stays in `ui` and is host-tested, like `ui::find`.
// ============================================================================

use ambre_core::index::{Len, Pos};
use ambre_core::{Char, Px, Utf16, View, char_len, char_to_utf16, utf16_to_char};

use crate::message::{Broadcast, PresentMode};
use ambre_core::id::{Id, User};

use crate::logic::command::{Slide, SlidePosition, TextDelta};
use ambre_core::Redacted;

/// An intent emitted by the presenter panel. The launcher maps each variant to a
/// `ToileCommand` sent to Logic. `Prev`/`Next` -> `PrevSlide`/`NextSlide`,
/// `Exit` -> `ExitPresent`, and `EditNotes` -> `EditNotes { frame, base, delta }`, the
/// launcher supplying the active `frame` from the last slide change. Then
/// `ToggleBroadcast` -> `SetPresentBroadcast`, `LiveStart` -> `SetLiveStart`, and
/// `Follow` -> `FollowPresenter` ("Follow presenter").
#[derive(Clone, PartialEq, Eq)]
pub enum PresenterIntent {
    Prev,
    Next,
    /// A row of the slide strip of the presenter view (`TOILE-UI-487`).
    Goto(Pos<Slide>),
    Exit,
    /// A splice, and the note it was measured against (`TOILE-FEAT-088`).
    EditNotes {
        base: String,
        delta: TextDelta,
    },
    /// Toggle whether this viewer broadcasts its playback position to peers.
    ToggleBroadcast(Broadcast),
    /// Whether the next show starts live: the Live switch of the Present
    /// menu (`TOILE-UI-494`).
    LiveStart(Broadcast),
    /// Follow the given presenter (`Some`) or stop following (`None`).
    Follow(Option<Id<User>>),
}

/// The note and the splice's insert print as their lengths alone (`ZK-006`).
impl std::fmt::Debug for PresenterIntent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Prev => f.write_str(ambre_commands::tr!("Prev", "Pr\u{e9}c.")),
            Self::Next => f.write_str(ambre_commands::tr!("Next", "Suivant")),
            Self::Goto(at) => f.debug_tuple("Goto").field(at).finish(),
            Self::Exit => f.write_str(ambre_commands::tr!("Exit", "Quitter")),
            Self::EditNotes { base, delta } => f
                .debug_struct("EditNotes")
                .field("base", &Redacted::new(base))
                .field("at", &delta.at)
                .field("delete", &delta.delete)
                .field("insert", &Redacted::new(&delta.insert))
                .finish(),
            Self::ToggleBroadcast(b) => f.debug_tuple("ToggleBroadcast").field(b).finish(),
            Self::LiveStart(b) => f.debug_tuple("LiveStart").field(b).finish(),
            Self::Follow(who) => f.debug_tuple("Follow").field(who).finish(),
        }
    }
}

/// The presenter panel's slide counter, `1`-based for humans: `"3 / 10"`. An
/// empty deck reads `"0 / 0"` rather than `"1 / 0"`.
pub fn slide_counter_label(slide: SlidePosition) -> String {
    let count = slide.count();
    let human = if count.is_zero() {
        Len::<Slide>::ZERO
    } else {
        slide.index().number()
    };
    format!("{human} / {count}")
}

/// Reduce a full-textarea replacement (`old` -> `new`) to the single minimal
/// splice that turns one into the other. `None` when they are equal, a no-op the
/// caller skips, matching `edit_notes`' empty-delta guard. The splice is
/// expressed in **unicode codepoints**, not bytes. A common-prefix and a
/// common-suffix are trimmed, and what remains in the middle is the deleted span
/// (`old`) and the inserted text (`new`). This yields one contiguous edit, which
/// is exactly what a typed keystroke or a paste produces. It is not a minimal
/// edit script for arbitrary rewrites, but the panel only ever sees incremental
/// textarea input.
pub fn notes_delta(old: &str, new: &str) -> Option<TextDelta> {
    if old == new {
        return None;
    }
    let old: Vec<char> = old.chars().collect();
    let new: Vec<char> = new.chars().collect();

    // Common prefix length (in codepoints).
    let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();

    // Common suffix length, not overlapping the shared prefix on either side.
    let suffix = old
        .iter()
        .skip(prefix)
        .rev()
        .zip(new.iter().skip(prefix).rev())
        .take_while(|(a, b)| a == b)
        .count();

    let delete = old.len() - prefix - suffix;
    let insert: String = new
        .iter()
        .skip(prefix)
        .take(new.len() - prefix - suffix)
        .collect();
    Some(TextDelta {
        at: Pos::<Char>::from_usize(prefix),
        delete: Len::<Char>::of(delete),
        insert,
    })
}

/// Where a caret sits once the text area turns from `before` to `after`
/// under a write the user did not type (`TOILE-UI-316`). Offsets are UTF-16
/// units, as a `<textarea>` counts them. A caret before the change stays, a
/// caret after it shifts with it, and one inside a removed run lands after
/// what replaced it.
pub fn caret_through(before: &str, caret: Pos<Utf16>, after: &str) -> Pos<Utf16> {
    let Some(delta) = notes_delta(before, after) else {
        return caret;
    };
    let pos = utf16_to_char(before, caret);
    let inserted = char_len(&delta.insert);
    let moved = if pos <= delta.at {
        pos
    } else if pos >= delta.at + delta.delete {
        pos - delta.delete + inserted
    } else {
        delta.at + inserted
    };
    char_to_utf16(after, moved)
}

/// The smallest size the notes of the presenter view take (`TOILE-UI-489`).
pub const NOTES_MIN: Px<View> = Px::new(14.0);
/// The largest size the notes of the presenter view take.
pub const NOTES_MAX: Px<View> = Px::new(40.0);
/// The size the notes open at.
pub const NOTES_START: Px<View> = Px::new(20.0);
/// What one press of a size button adds or takes.
const NOTES_STEP: Px<View> = Px::new(2.0);

/// The way a size button of the notes moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sizing {
    Smaller,
    Larger,
}

/// The size of the notes after one press of `way`, kept inside
/// [`NOTES_MIN`] and [`NOTES_MAX`] (`TOILE-UI-489`).
#[must_use]
pub fn notes_size(now: Px<View>, way: Sizing) -> Px<View> {
    let next = match way {
        Sizing::Smaller => now - NOTES_STEP,
        Sizing::Larger => now + NOTES_STEP,
    };
    next.clamp(NOTES_MIN, NOTES_MAX)
}

/// The elapsed time of the presenter view: what ran before the last pause,
/// and when the current run started (`TOILE-UI-487`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Elapsed {
    banked: std::time::Duration,
    running_since: Option<ambre_core::Instant<ambre_core::PageLoad>>,
}

impl Elapsed {
    /// A clock that starts running at `now`.
    #[must_use]
    pub fn started(now: ambre_core::Instant<ambre_core::PageLoad>) -> Self {
        Self {
            banked: std::time::Duration::ZERO,
            running_since: Some(now),
        }
    }

    /// The time run up to `now`.
    #[must_use]
    pub fn at(self, now: ambre_core::Instant<ambre_core::PageLoad>) -> std::time::Duration {
        let run = self
            .running_since
            .map_or(std::time::Duration::ZERO, |since| {
                let ms = (now - since).get().max(0.0);
                std::time::Duration::try_from_secs_f64(ms / 1000.0).unwrap_or_default()
            });
        self.banked + run
    }

    /// Whether the clock runs.
    #[must_use]
    pub fn is_running(self) -> bool {
        self.running_since.is_some()
    }

    /// Pause a running clock, or run a paused one, at `now`.
    #[must_use]
    pub fn toggled(self, now: ambre_core::Instant<ambre_core::PageLoad>) -> Self {
        match self.running_since {
            Some(_) => Self {
                banked: self.at(now),
                running_since: None,
            },
            None => Self {
                banked: self.banked,
                running_since: Some(now),
            },
        }
    }

    /// Back to zero, running or paused as before.
    #[must_use]
    pub fn reset(self, now: ambre_core::Instant<ambre_core::PageLoad>) -> Self {
        Self {
            banked: std::time::Duration::ZERO,
            running_since: self.running_since.map(|_| now),
        }
    }
}

/// A span as the presenter view prints it: `m:ss`, or `h:mm:ss` past an
/// hour.
#[must_use]
pub fn clock_label(span: std::time::Duration) -> String {
    let secs = span.as_secs();
    let (h, m, s) = (secs / 3600, (secs / 60) % 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Whether the show of this viewer holds the whole screen (`TOILE-UI-469`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    #[default]
    Windowed,
    Whole,
}

/// Whether a change of the screen ends the show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShowEnds {
    Stays,
    Ends,
}

/// What the screen turning `now` means, for a show that held `held` in
/// `mode` (`TOILE-UI-469`). Leaving a whole screen the show held ends the
/// show. A browser that refused the whole screen leaves the show running.
pub fn after_screen_change(held: Screen, now: Screen, mode: PresentMode) -> (Screen, ShowEnds) {
    match (held, now) {
        (Screen::Whole, Screen::Windowed) if mode.is_presenting() => {
            (Screen::Windowed, ShowEnds::Ends)
        }
        (_, now) => (now, ShowEnds::Stays),
    }
}

/// Whether the control bar of the show is on screen (`TOILE-UI-471`). At
/// rest it is hidden, and so is the pointer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BarShown {
    #[default]
    Hidden,
    Shown,
}

impl BarShown {
    /// Whether the bar is on screen.
    pub fn is_shown(self) -> bool {
        self == Self::Shown
    }
}

/// How long the bar stays once the pointer stops off it (`TOILE-UI-472`).
pub const BAR_LINGER: std::time::Duration = std::time::Duration::from_secs(2);

/// What a pointer move at height `y`, on a screen `height` tall, does to the
/// bar (`TOILE-UI-472`). A move in the lower third shows it. Any other move
/// leaves it as it is, and the linger timer hides it.
pub fn bar_after_move(y: Px<View>, height: Px<View>, now: BarShown) -> BarShown {
    let (y, height) = (y.get(), height.get());
    if y.is_finite() && height.is_finite() && y * 3.0 >= height * 2.0 {
        BarShown::Shown
    } else {
        now
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "presenter_tests.rs"]
mod tests;
