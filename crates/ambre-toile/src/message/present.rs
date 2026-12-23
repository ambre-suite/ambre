//! The deck, the playback of a viewer and the Smart Animate snapshots
//! (`toile-presentation`).

use ambre_core::Elements;
use ambre_core::Rgba;
use ambre_core::id::{Element, Frame, Id};
use ambre_core::index::{Axis, Len, Numbered, Pos, Shown};
use kurbo::Rect;
use serde::{Deserialize, Serialize};
use std::fmt;

// -----------------------------------------------------------------------------
// Deck (`toile-presentation`) -- the projection the ordering panel reads.
// -----------------------------------------------------------------------------

/// One frame the deck panel lists (`toile-presentation`). `name` is the frame's
/// title, empty until the user names one. The panel then labels an unnamed
/// frame from its rank, a presentation concern that stays out of the engine.
/// `Debug` prints the length of the name alone.
#[derive(Clone, PartialEq)]
pub struct DeckFrame {
    pub id: Id<Frame>,
    pub name: String,
    /// How many elements the frame holds, which the frames section of the
    /// context panel shows (`CHROME-251`).
    pub items: ambre_core::Count<Elements>,
}

impl fmt::Debug for DeckFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeckFrame")
            .field("id", &self.id)
            .field("name", &ambre_core::RedactedChars::of(&self.name))
            .field("items", &self.items)
            .finish()
    }
}

/// The board's frames, split by whether the deck names them
/// (`toile-presentation`): the answer to a [`ReadDeck`](super::ToileCommand::ReadDeck).
/// `slides` is the deck in playback order. A slide whose frame is gone drops
/// out, so the deck holds only live frames (`TOILE-FEAT-027`). `off_deck`
/// is every other frame, in paint order, so the panel can offer them for adding
/// without deriving an order of its own. `show` is what the show plays: the
/// deck, or every frame in reading order when the deck is empty
/// (`TOILE-FEAT-117`). The presenter view's strip lists it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeckView {
    pub slides: Vec<DeckFrame>,
    pub off_deck: Vec<DeckFrame>,
    pub show: Vec<DeckFrame>,
}

/// Per-viewer presentation playback (`toile-presentation`). Purely local,
/// momentary-gesture state: which slide this viewer is on and whether focus
/// (present) mode hides the chrome. Never a CRDT value and never synced -- only
/// the slide *sequence* (which frames, in what order) travels between peers
/// (`toile-presentation`). Mirrors the durable-intent vs
/// momentary-gesture split already used for presence (`toile-presence`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlaybackState {
    /// Index into the shared slide `order`; clamped to the deck length.
    pub active: Pos<Slide>,
    /// Whether the presentation hides the editing chrome.
    pub focus: PresentFocus,
}

/// A slide's zero-based rank in the shared slide order
/// (`toile-presentation`). The deck names frames by id, and this rank
/// only says which of them a viewer is on.
#[derive(PartialEq, Eq)]
pub enum Slide {}

impl Axis for Slide {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Slide");
}

/// The number a person reads for a slide: the first slide is 1. It is the
/// count of slides up to and with this one, so it saturates with the axis.
impl Numbered for Slide {
    type Number = Len<Slide>;

    fn number_of(pos: Pos<Slide>) -> Len<Slide> {
        Len::through(pos)
    }
}

/// A deck shows its number of slides to a reader.
impl Shown for Slide {}

/// Whether a presentation hides the editing chrome (`toile-presentation`,
/// `EnterPresent { focus }`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PresentFocus {
    /// The editing chrome stays on screen around the slide.
    #[default]
    WithChrome,
    /// Focus mode: the UI hides its chrome and fits the active frame.
    Focus,
}

/// Animatable properties of one element captured for a slide
/// (`toile-presentation`). A frame's snapshot holds one of these per
/// declared child, in `children` order. Pure data. It lives here so the enriched
/// [`SlideChange`] event can carry both frame snapshots across `AppEvent::Toile`
/// to the render thread, which owns no board state. The `smart_animate` solver
/// that consumes these stays in the engine (`ambre_toile::logic::animate`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SnapElement {
    pub id: Id<Element>,
    /// Position + size, world space (the element AABB).
    pub bounds: Rect,
    /// The rotation (the element `rot` field).
    pub rotation: ambre_core::Radians,
    /// Opacity (from [`ElementStyle::opacity`](super::ElementStyle::opacity)).
    pub opacity: ambre_core::Bounded<ambre_core::Opacity>,
    /// Fill color, `None` = no fill (from [`ElementStyle::fill`](super::ElementStyle::fill)).
    pub fill: Option<Rgba>,
}

/// The animatable set of a frame for a transition: its declared children as
/// [`SnapElement`]s. Derived by the engine (`ToileState::frame_snapshot`), fed
/// to the Smart Animate solver.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FrameSnapshot {
    pub elements: Vec<SnapElement>,
}

impl FrameSnapshot {
    /// The captured element with `id`, if this frame contains it. Linear scan --
    /// the test-facing accessor mirroring the `toile-presentation`
    /// pseudo-code.
    pub fn by_id(&self, id: &Id<Element>) -> Option<&SnapElement> {
        self.elements.iter().find(|e| &e.id == id)
    }
}

/// Whether this viewer edits the board or presents it (`toile-presentation`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PresentMode {
    /// The board is open for editing.
    #[default]
    Editing,
    /// The board is in presentation (focus) mode.
    Presenting,
}

impl PresentMode {
    /// The board is in presentation mode.
    pub fn is_presenting(self) -> bool {
        self == Self::Presenting
    }
}

/// Whether this viewer shares its slide position with its peers
/// (`toile-presentation`, "Follow presenter").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Broadcast {
    /// The position stays on this client.
    #[default]
    Private,
    /// Each slide change travels to the peers.
    Broadcasting,
}

impl Broadcast {
    /// The position travels to the peers.
    pub fn is_on(self) -> bool {
        self == Self::Broadcasting
    }
}

/// The slide on screen: a zero-based index into a deck of `count` slides.
/// The index is below the count, and both read 0 on an empty deck.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SlidePosition {
    index: Pos<Slide>,
    count: Len<Slide>,
}

impl SlidePosition {
    /// Slide `index` of a deck of `count`, the index pulled back into the deck.
    pub fn new(index: Pos<Slide>, count: Len<Slide>) -> Self {
        Self {
            index: index.within(count),
            count,
        }
    }

    /// The zero-based index of the slide on screen.
    pub fn index(self) -> Pos<Slide> {
        self.index
    }

    /// How many slides the deck holds.
    pub fn count(self) -> Len<Slide> {
        self.count
    }
}

/// Payload of a [`ToileEvent::SlideChanged`]: everything the `toile-presentation` camera
/// pass needs to glide to the new slide and Smart Animate its content
/// (`toile-presentation`). The Logic thread owns the
/// board, so it captures the two frame snapshots and the target frame rect here
/// in one shot. The UI holds no board state and cannot derive them itself. Local
/// view state, never crosses the wire.
///
/// [`ToileEvent::SlideChanged`]: super::ToileEvent::SlideChanged
#[derive(Clone, Default, PartialEq)]
pub struct SlideChange {
    /// The new active slide and the deck's length: the presenter panel's
    /// `k / n` counter (`toile-presentation`).
    pub position: SlidePosition,
    /// The previously active frame's children (empty on `EnterPresent`, or when
    /// the source frame is absent / dangling).
    pub from: FrameSnapshot,
    /// The new active frame's children.
    pub to: FrameSnapshot,
    /// The new active frame element's world rect: the camera fit target. `None`
    /// when the slide has no resolvable frame (dangling id), leaving the camera
    /// where it is.
    pub to_rect: Option<Rect>,
    /// The new active frame, or `None` when the slide has no resolvable frame
    /// (dangling id / empty deck). The presenter panel uses it as the target
    /// of `EditNotes`.
    pub frame: Option<Id<Frame>>,
    /// The new active frame's speaker notes as plain text, seeding the presenter
    /// panel's editor (`toile-presentation`). Empty when the frame has no
    /// notes yet or is absent.
    pub notes: String,
    /// How long this transition lasts: the deck's own `transition_ms`, read
    /// off the document (`TOILE-FEAT-028`). The render thread holds no board
    /// data, so the length rides the event like the snapshots beside it.
    pub transition: std::time::Duration,
    /// The world box of every slide, in show order, `None` for a slide with
    /// no frame to resolve. The slide grid of the show lays them out
    /// (`TOILE-UI-478`).
    pub deck: Vec<Option<Rect>>,
}

// The speaker notes are the author's: a log carries their length alone.
impl fmt::Debug for SlideChange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SlideChange")
            .field("position", &self.position)
            .field("from", &self.from)
            .field("to", &self.to)
            .field("to_rect", &self.to_rect)
            .field("frame", &self.frame)
            .field("notes", &ambre_core::RedactedChars::of(&self.notes))
            .field("transition", &self.transition)
            .field("deck", &self.deck.len())
            .finish()
    }
}

/// The theme of the page, which a picture of a slide paints with
/// (`TOILE-UI-495`). The view maps its canvas theme to it, so the Logic
/// thread reads no view type.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PageTheme {
    /// The dark palette, the one the app boots in.
    #[default]
    Dark,
    /// The light palette, the one an export paints with.
    Light,
}

/// The size a picture of a slide is drawn at (`TOILE-UI-495`). Each names the
/// longest edge of the raster, so a tall frame and a wide one cost alike.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlidePictureSize {
    /// A row of the Slides section and a cell of the presenter's strip.
    Thumb,
    /// The current slide and the next one of the presenter view.
    Stage,
}

impl SlidePictureSize {
    /// The longest edge of the raster, in pixels: twice the width the
    /// picture takes on screen, so it stays sharp on a dense display.
    #[must_use]
    pub const fn edge(self) -> ambre_core::Px<ambre_core::Image> {
        match self {
            Self::Thumb => ambre_core::Px::new(256),
            Self::Stage => ambre_core::Px::new(1280),
        }
    }
}
