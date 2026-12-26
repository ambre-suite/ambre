// ambre-toile/src/ui/deck.rs
// ============================================================================
// The deck panel's pure model (toile-presentation). The engine can already write
// a slide sequence (`SetSlideOrder`), and this is what turns a click into one.
// Every edit here answers with the WHOLE new order, because that is the only
// shape the command takes. The deck is small, and a full rewrite converges where
// a positional patch would not.
//
// No DOM and no Loro, so each edit is an ordinary unit test. The wasm-only
// Leptos panel (`chrome::deck`) is a thin renderer over these functions and the
// signals declared at the bottom.
// ============================================================================

use crate::message::{DeckFrame, DeckView, Slide, TextDelta};
use ambre_core::id::{Frame, Id};
use ambre_core::index::Pos;

/// What a deck row reads (`TOILE-UI-317`). The frame's title, or its rank when
/// the frame has never been named, so a deck of unnamed frames is still
/// navigable. `rank` is 0-based and shown 1-based, like the slide counter.
pub fn deck_label(frame: &DeckFrame, rank: Pos<Slide>) -> String {
    let name = frame.name.trim();
    if name.is_empty() {
        ambre_commands::trf!("Frame {}", rank.number())
    } else {
        name.to_owned()
    }
}

/// Append `frame` to the deck, or answer `None` when the deck already names
/// it. The engine de-duplicates, and a no-op write would only cost an undo
/// item.
pub fn add(order: &[Id<Frame>], frame: &Id<Frame>) -> Option<Vec<Id<Frame>>> {
    if order.contains(frame) {
        return None;
    }
    let mut next = order.to_vec();
    next.push(frame.clone());
    Some(next)
}

/// Drop the slide at `at` from the deck, or `None` when `at` names no slide.
/// The frame itself is untouched: leaving the deck is not a deletion.
pub fn remove(order: &[Id<Frame>], at: Pos<Slide>) -> Option<Vec<Id<Frame>>> {
    let at = at.to_index().filter(|at| *at < order.len())?;
    let mut next = order.to_vec();
    next.remove(at);
    Some(next)
}

/// Swap the slide at `at` with its neighbour one step towards `to`
/// (`Move::Up` earlier, `Move::Down` later), or `None` when it is already at
/// that end. One swap is one `SetSlideOrder`, so one reorder is one undo item.
pub fn shift(order: &[Id<Frame>], at: Pos<Slide>, to: Move) -> Option<Vec<Id<Frame>>> {
    let other = match to {
        Move::Up => at.prev()?,
        Move::Down => at.next(),
    };
    let len = order.len();
    let at = at.to_index().filter(|at| *at < len)?;
    let other = other
        .to_index()
        .filter(|other| *other < len && *other != at)?;
    let mut next = order.to_vec();
    next.swap(at, other);
    Some(next)
}

/// Move the slide at `from` to the rank `to`, and close up the others. `None`
/// when either rank names no slide or the two are the same. A
/// drag of a slide row lands as this one order, so it is one undo item
/// (`TOILE-UI-490`).
pub fn move_to(order: &[Id<Frame>], from: Pos<Slide>, to: Pos<Slide>) -> Option<Vec<Id<Frame>>> {
    let len = order.len();
    let from = from.to_index().filter(|at| *at < len)?;
    let to = to.to_index().filter(|at| *at < len && *at != from)?;
    let mut next = order.to_vec();
    let moved = next.remove(from);
    next.insert(to, moved);
    Some(next)
}

/// The reorder a key pressed on a slide row asks for: `Alt+Up` earlier and
/// `Alt+Down` later (`TOILE-UI-490`). Any other key, or an arrow with no
/// `Alt`, asks for none, so the arrows alone keep moving the focus.
pub fn row_step(chord: ambre_commands::KeyBinding) -> Option<Move> {
    if chord.mods != ambre_commands::ModifierKeys::ALT {
        return None;
    }
    match chord.key {
        ambre_commands::Key::ArrowUp => Some(Move::Up),
        ambre_commands::Key::ArrowDown => Some(Move::Down),
        _ => None,
    }
}

/// The rows of the Slides section: the frames the show plays, in its order
/// (`TOILE-UI-342`). With no written order, every frame in reading order.
pub fn rows(view: &DeckView) -> &[DeckFrame] {
    &view.show
}

/// The frames the show leaves out, which the section offers to add. With no
/// written order the show plays every frame, so it leaves none out.
pub fn pool(view: &DeckView) -> &[DeckFrame] {
    if view.slides.is_empty() {
        &[]
    } else {
        &view.off_deck
    }
}

/// Which way a reorder moves a slide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Up,
    Down,
}

/// What the deck panel asks the canvas view to do (`TOILE-FEAT-026`). The DOM
/// holds no board state, so every intent is drained by the view, which owns the
/// command queue. The view turns each into one `SetSlideOrder`, except
/// `Goto`, which is local playback.
#[derive(Clone, PartialEq)]
pub enum DeckIntent {
    /// Add a frame the deck does not name yet, at the end.
    Add(Id<Frame>),
    /// Drop the slide at this rank.
    Remove(Pos<Slide>),
    /// Move the slide at this rank one step.
    Shift(Pos<Slide>, Move),
    /// Move this viewer's playback to a slide (`TOILE-FEAT-081`).
    Goto(Pos<Slide>),
    /// Name a frame, deck member or not (`TOILE-247`). It names the frame
    /// rather than a rank, because the panel's second list holds frames no
    /// rank addresses.
    Rename(Id<Frame>, String),
    /// Select a frame, from the frames section of the context panel
    /// (`CHROME-251`).
    Select(Id<Frame>),
    /// Move the slide at the first rank to the second, from a drag of its
    /// row (`TOILE-UI-490`).
    MoveTo(Pos<Slide>, Pos<Slide>),
    /// Drop the written order, so the show plays every frame in reading
    /// order (`TOILE-FEAT-117`).
    ByPosition,
    /// Add a slide of this shape after the current one, from the button of the
    /// Slides section (`TOILE-UI-552`).
    NewSlide(crate::message::SlideFormat),
    /// Splice the speaker notes of a frame, from the notes of the context
    /// panel (`TOILE-UI-491`). `base` is the text the splice is measured
    /// against, as the presenter's editor sends it (`TOILE-UI-088`).
    EditNotes {
        frame: Id<Frame>,
        base: String,
        delta: TextDelta,
    },
}

/// The speaker notes of the frame the context panel shows (`TOILE-UI-491`).
#[derive(Clone, PartialEq)]
pub struct FrameNotes {
    /// The frame they belong to.
    pub frame: Id<Frame>,
    /// Their text, as the board last told it or as the user typed it.
    pub text: String,
}

/// The notes print as their length alone (`ZK-006`).
impl std::fmt::Debug for FrameNotes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FrameNotes")
            .field("frame", &self.frame)
            .field("text", &ambre_core::RedactedChars::of(&self.text))
            .finish()
    }
}

/// A frame name prints as its length alone (`ZK-006`).
impl std::fmt::Debug for DeckIntent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Add(frame) => f.debug_tuple("Add").field(frame).finish(),
            Self::Remove(at) => f.debug_tuple("Remove").field(at).finish(),
            Self::Shift(at, step) => f.debug_tuple("Shift").field(at).field(step).finish(),
            Self::Goto(at) => f.debug_tuple("Goto").field(at).finish(),
            Self::Rename(frame, name) => f
                .debug_tuple("Rename")
                .field(frame)
                .field(&ambre_core::Redacted::new(name))
                .finish(),
            Self::Select(frame) => f.debug_tuple("Select").field(frame).finish(),
            Self::MoveTo(from, to) => f.debug_tuple("MoveTo").field(from).field(to).finish(),
            Self::ByPosition => f.write_str("ByPosition"),
            Self::NewSlide(format) => f.debug_tuple("NewSlide").field(format).finish(),
            Self::EditNotes { frame, base, .. } => f
                .debug_struct("EditNotes")
                .field("frame", frame)
                .field("base", &ambre_core::RedactedChars::of(base))
                .finish_non_exhaustive(),
        }
    }
}

/// The signals the canvas view and the DOM panel share (`toile-presentation`
/// section 4). The panel holds no board state of its own. The view writes what
/// it read back from Logic, and reads the intents the panel emits, exactly like
/// the comments panel.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy)]
pub struct DeckSignals {
    /// Whether the panel is open (the Present menu sets it).
    pub panel: leptos::prelude::RwSignal<super::PanelState>,
    /// The board's frames, deck first: re-read on every deck change.
    pub view: leptos::prelude::RwSignal<crate::message::DeckView>,
    /// The panel's next intent, drained by the view each frame.
    pub intent: leptos::prelude::RwSignal<Option<DeckIntent>>,
    /// What the control bar of the show draws pressed: the grid and the
    /// laser. The view writes it on each change (`TOILE-UI-473`).
    pub show_bar: leptos::prelude::RwSignal<super::show::ShowBar>,
    /// The bar's next grid or laser press, drained by the view each frame.
    pub show_intent: leptos::prelude::RwSignal<Option<super::show::ShowIntent>>,
    /// The motion of the page, which the control bar reads on entering the
    /// show and the view at each slide change (`TOILE-UI-474`).
    pub motion: leptos::prelude::RwSignal<super::show::Motion>,
    /// Whether the presenter view's window is open (`TOILE-UI-487`).
    pub presenter_view: leptos::prelude::RwSignal<super::PanelState>,
    /// The speaker notes of the lone selected frame, which the context panel
    /// edits (`TOILE-UI-491`). `None` while no lone frame is selected.
    pub notes: leptos::prelude::RwSignal<Option<FrameNotes>>,
    /// The pictures of the slides, which the Slides section and the
    /// presenter view draw (`TOILE-UI-495`).
    pub pictures: leptos::prelude::RwSignal<SlidePictures>,
}

/// How long the board stays quiet before the pictures of the slides are
/// drawn again (`TOILE-UI-495`). A burst of typing draws them once, after it.
pub const PICTURE_QUIET: ambre_core::TimeSpan<ambre_core::FracMs> =
    ambre_core::TimeSpan::<ambre_core::FracMs>::new(600.0);

/// When the pictures of the slides are due again (`TOILE-UI-495`). Each
/// change of the board pushes the moment back by [`PICTURE_QUIET`], so the
/// pictures follow the board without drawing on every keystroke.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PictureClock {
    changed: Option<ambre_core::Instant<ambre_core::PageLoad>>,
}

impl PictureClock {
    /// The board changed at `now`: the pictures are due once it settles.
    pub fn arm(&mut self, now: ambre_core::Instant<ambre_core::PageLoad>) {
        self.changed = Some(now);
    }

    /// Whether the pictures are due at `now`. A `true` disarms the clock, so
    /// one settled change draws them once.
    pub fn fire(&mut self, now: ambre_core::Instant<ambre_core::PageLoad>) -> bool {
        match self.changed {
            Some(changed) if now - changed >= PICTURE_QUIET => {
                self.changed = None;
                true
            }
            _ => false,
        }
    }
}

/// One picture of a slide: the bytes of a PNG file (`TOILE-UI-495`). Two
/// pictures are equal when they share their bytes, so a signal that holds
/// one compares it without reading a pixel.
#[derive(Clone)]
pub struct SlidePng(std::sync::Arc<ambre_core::Payload<ambre_client_core::FileBytes>>);

impl SlidePng {
    /// Wrap the bytes the Logic thread answered.
    pub fn new(png: ambre_core::Payload<ambre_client_core::FileBytes>) -> Self {
        Self(std::sync::Arc::new(png))
    }

    /// The bytes of the PNG file.
    pub fn bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

impl PartialEq for SlidePng {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }
}

impl core::fmt::Debug for SlidePng {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("SlidePng").field(&self.0).finish()
    }
}

/// The pictures of one theme, by frame and size.
type Held = std::collections::BTreeMap<(Id<Frame>, crate::message::SlidePictureSize), SlidePng>;

/// The pictures of the slides this viewer holds, by theme, frame and size
/// (`TOILE-UI-495`). A new picture replaces the one it redraws. The reads
/// answer from the theme the page shows. A switch back to a theme shows its
/// pictures at once, while they are drawn again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SlidePictures {
    shown: crate::message::PageTheme,
    dark: Held,
    light: Held,
}

impl SlidePictures {
    /// The pictures of `theme`.
    fn of(&self, theme: crate::message::PageTheme) -> &Held {
        match theme {
            crate::message::PageTheme::Dark => &self.dark,
            crate::message::PageTheme::Light => &self.light,
        }
    }

    /// Read the pictures of `theme` from now on: the page shows it.
    pub fn show(&mut self, theme: crate::message::PageTheme) {
        self.shown = theme;
    }

    /// Hold `png` as the picture of `frame` at `size`, painted in `theme`.
    pub fn insert(
        &mut self,
        frame: &Id<Frame>,
        (size, theme): (crate::message::SlidePictureSize, crate::message::PageTheme),
        png: SlidePng,
    ) {
        let held = match theme {
            crate::message::PageTheme::Dark => &mut self.dark,
            crate::message::PageTheme::Light => &mut self.light,
        };
        held.insert((frame.clone(), size), png);
    }

    /// The picture of `frame` at `size` in the theme shown, if one landed.
    pub fn get(
        &self,
        frame: &Id<Frame>,
        size: crate::message::SlidePictureSize,
    ) -> Option<&SlidePng> {
        self.of(self.shown).get(&(frame.clone(), size))
    }

    /// The best picture of `frame`: the stage one, else the thumbnail.
    pub fn best(&self, frame: &Id<Frame>) -> Option<&SlidePng> {
        use crate::message::SlidePictureSize::{Stage, Thumb};
        self.get(frame, Stage).or_else(|| self.get(frame, Thumb))
    }

    /// Drop the pictures of every frame `keep` does not name: a frame that
    /// left the deck holds no memory.
    pub fn retain(&mut self, keep: &[DeckFrame]) {
        for held in [&mut self.dark, &mut self.light] {
            held.retain(|(frame, _), _| keep.iter().any(|row| row.id == *frame));
        }
    }
}

/// The frames whose stage pictures the presenter view shows at `at`: the
/// current slide and the next one (`TOILE-UI-495`).
pub fn stage_frames(show: &[Id<Frame>], at: Pos<Slide>) -> Vec<Id<Frame>> {
    show.iter().skip(at.to_usize()).take(2).cloned().collect()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "deck_tests.rs"]
mod tests;
