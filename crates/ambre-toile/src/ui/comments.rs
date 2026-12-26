// ambre-toile/src/ui/comments.rs
// ============================================================================
// The comment pins and the panel's pure model (toile-comments). A pin is a
// screen-space marker over the board: one badge per thread whose anchor
// resolves in the current camera. The badge carries the message count and the
// resolved state the derived viewport hands it, never a body (`TOILE-205`).
//
// * A pin keeps one screen size through the whole zoom range (`TOILE-UI-022`).
// * A pin paints after every content and overlay pass, so nothing on the board
//   hides it (`TOILE-UI-306`).
// * The pick answers before the element hit-test, so a pin over a note takes
//   the click and the note under it stays unselected (`TOILE-UI-308`).
//
// Pure over `DrawSurface` and over plain geometry. The painter is therefore
// host-testable against `RecordingSurface` with no GPU, and the pick and the
// badge are ordinary unit tests. The wasm-only Leptos panel (`chrome::comments`)
// consumes the model types declared here.
// ============================================================================

use super::tool::Tool;
use crate::message::{CommentAnchor, CommentPin, DisplayViewport, TextDelta, ThreadMessage};
use ambre_canvas::{Palette, TextCache};
use ambre_core::id::{Id, Thread};
use ambre_core::index::Pos;
use ambre_draw::{
    Affine, Brush, Color, DrawSurface, FontContext, Point, PositionedLayoutItem, Rect, Stroke,
};
use kurbo::{Circle, Shape};

/// Pin radius in logical pixels. Constant in screen space: the marker keeps one
/// size whatever the zoom (`TOILE-UI-022`).
const PIN_RADIUS: ambre_core::Px<ambre_core::View> = ambre_core::Px::<ambre_core::View>::new(11.0);
/// Badge font size, in logical pixels.
const PIN_FONT_SIZE: ambre_core::Px<ambre_core::View> =
    ambre_core::Px::<ambre_core::View>::new(11.0);
/// The pin's tail: the marker sits this far above and right of its anchor point,
/// so it flags the anchor instead of covering it.
const PIN_OFFSET: ambre_core::Px<ambre_core::View> = ambre_core::Px::<ambre_core::View>::new(10.0);

/// What the badge of a pin reads (`TOILE-UI-024`): the message count, or a check
/// mark once a reader resolves the thread. Readable from the board alone,
/// without opening the thread or the panel.
///
/// A count over 9 reads `9+`: the marker is a constant 22 logical pixels across,
/// and three digits do not fit in it.
pub fn pin_badge(pin: &CommentPin) -> String {
    if pin.resolved == ambre_core::ThreadState::Resolved {
        return "v".to_string();
    }
    match pin.messages.get() {
        count @ 0..=9 => count.to_string(),
        _ => "9+".to_string(),
    }
}

/// The pin's screen-space circle for `at` (world), under camera transform `w2s`.
/// The radius is in screen pixels, so it does not scale with the zoom
/// (`TOILE-UI-022`).
pub fn pin_circle(at: Point, w2s: &Affine) -> Circle {
    let p = *w2s * at;
    let offset = f64::from(PIN_OFFSET.get());
    Circle::new(
        Point::new(p.x + offset, p.y - offset),
        f64::from(PIN_RADIUS.get()),
    )
}

/// The thread whose pin covers `screen`, topmost last-painted first, or `None`
/// when the click missed every pin.
///
/// The caller runs this **before** the element hit-test. A pin over a note
/// therefore takes the click, and the note under it stays unselected
/// (`TOILE-UI-082`, `TOILE-UI-308`).
pub fn hit_pin(pins: &[CommentPin], w2s: &Affine, screen: Point) -> Option<Id<Thread>> {
    pins.iter()
        .rev()
        .find(|pin| {
            let c = pin_circle(pin.at, w2s);
            (screen - c.center).hypot() <= c.radius
        })
        .map(|pin| pin.thread.clone())
}

/// What a left press on the board resolves to before any gesture starts
/// (`TOILE-UI-082`, `TOILE-UI-308`). A pin answers first, so a press on one
/// opens its thread and never reaches the element under it. Everything else is
/// the board's own press.
#[derive(Clone, Debug, PartialEq)]
pub enum BoardPress {
    /// The press landed on this thread's pin.
    Thread(Id<Thread>),
    /// The press is the board's: a gesture, a selection, a placement.
    Board,
}

/// Resolve a press at `screen`. Only a left press with the Select tool picks a
/// pin. A creation tool still places where it clicks, and the right button
/// opens the menu. Pure, so a host test covers the order the view applies,
/// rather than the pointer path burying it.
pub fn press_target(
    tool: Tool,
    button: ambre_canvas::PointerButton,
    pins: &[CommentPin],
    w2s: &Affine,
    screen: Point,
) -> BoardPress {
    if tool != Tool::Select || button != ambre_canvas::PointerButton::Primary {
        return BoardPress::Board;
    }
    match hit_pin(pins, w2s, screen) {
        Some(thread) => BoardPress::Thread(thread),
        None => BoardPress::Board,
    }
}

/// Paint every pin of the frame. Called last in the overlay pass, so no board
/// content and no other overlay covers a pin (`TOILE-UI-306`). Pure over
/// `DrawSurface`: host-testable.
pub fn paint_pins<S: DrawSurface>(
    surface: &mut S,
    vp: &DisplayViewport,
    w2s: &Affine,
    font_cx: &mut FontContext,
    text_cache: &mut TextCache,
    palette: &Palette,
) {
    for pin in &vp.pins {
        paint_pin(surface, pin, w2s, font_cx, text_cache, palette);
    }
}

/// One pin: a filled disc with a hairline border, and its badge centred in it.
fn paint_pin<S: DrawSurface>(
    surface: &mut S,
    pin: &CommentPin,
    w2s: &Affine,
    font_cx: &mut FontContext,
    text_cache: &mut TextCache,
    palette: &Palette,
) {
    let circle = pin_circle(pin.at, w2s);
    let path = circle.to_path(0.1);
    // A resolved thread reads as background, an open one as an accent. The
    // board therefore says which is which at a glance (`TOILE-UI-024`).
    let fill = if pin.resolved == ambre_core::ThreadState::Resolved {
        palette.header_bg
    } else {
        palette.selection
    };
    surface.fill_path(&path, &Brush::Solid(fill));
    surface.stroke_path(
        &path,
        &Brush::Solid(palette.header_border),
        &Stroke::new(1.0),
    );

    let label = pin_badge(pin);
    let layout = text_cache.get_or_build(
        font_cx,
        &label,
        ambre_canvas::Look::body(
            PIN_FONT_SIZE,
            ambre_core::Px::<ambre_core::View>::new(1000.0),
        ),
    );
    let (w, h) = (layout.width() as f64, layout.height() as f64);
    let origin = Point::new(circle.center.x - w / 2.0, circle.center.y - h / 2.0);
    let brush = Brush::Solid(badge_color(palette, pin.resolved));
    for line in layout.lines() {
        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(run) = item else {
                continue;
            };
            let tx = origin.x + run.offset() as f64;
            let ty = origin.y + run.baseline() as f64;
            surface.draw_glyphs(
                &run,
                ambre_draw::LayoutText::whole(&label),
                &brush,
                Affine::translate((tx, ty)),
            );
        }
    }
}

/// The badge colour over each of the two pin fills.
fn badge_color(palette: &Palette, state: ambre_core::ThreadState) -> Color {
    if state == ambre_core::ThreadState::Resolved {
        palette.cell_text
    } else {
        // The open fill is the accent, so the badge takes the content ground
        // back: the two are the theme's own contrasting pair.
        palette.content_bg
    }
}

/// A thread the panel offers, filtered by the panel's open / resolved switch
/// (`toile-comments` section 4). Pure so the filter is host-tested rather than
/// buried in the wasm-only component.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ThreadFilter {
    /// Every thread of the board.
    #[default]
    All,
    /// The threads still open.
    Open,
    /// The threads already resolved.
    Resolved,
}

impl ThreadFilter {
    /// Whether a thread in `state` belongs in the filtered list.
    pub fn keeps(self, state: ThreadState) -> bool {
        match self {
            ThreadFilter::All => true,
            ThreadFilter::Open => state == ThreadState::Open,
            ThreadFilter::Resolved => state == ThreadState::Resolved,
        }
    }
}

/// Where a thread stands, as the panel's filter reads it.
pub use ambre_core::ThreadState;

/// A composer the comment tool just opened at a click (`TOILE-UI-307`). It
/// carries where the thread will hang, and where on screen the field must
/// appear, so the user types where they clicked. Local view state: the thread
/// exists only once the user posts the first message.
#[derive(Clone, Debug, PartialEq)]
pub struct CommentDraft {
    pub anchor: CommentAnchor,
    /// The composer's top-left in CSS pixels, for the DOM field.
    pub at: Point,
}

/// What the panel and the composer ask the canvas view to do
/// (`TOILE-UI-023`). The DOM holds no board state, so the view drains every
/// intent: it owns the camera and the command queue.
#[derive(Clone, PartialEq)]
pub enum CommentIntent {
    /// Post the draft composer's first message, opening the thread.
    Post(String),
    /// Abandon the draft composer without opening a thread.
    Discard,
    /// Append a message to an open thread.
    Reply { thread: Id<Thread>, body: String },
    /// Correct the message of the user at index `message` of a thread
    /// (`TOILE-UI-565`).
    Edit {
        thread: Id<Thread>,
        message: Pos<ThreadMessage>,
        delta: TextDelta,
    },
    /// Resolve a thread, or reopen it.
    Resolve {
        thread: Id<Thread>,
        state: ThreadState,
    },
    /// Open a thread from the board-wide list, bringing the camera to its anchor
    /// (`TOILE-UI-309`).
    Focus {
        thread: Id<Thread>,
        anchor: CommentAnchor,
    },
}

/// A message body prints as its length alone (`ZK-006`).
impl std::fmt::Debug for CommentIntent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use ambre_core::Redacted;
        match self {
            Self::Post(body) => f.debug_tuple("Post").field(&Redacted::new(body)).finish(),
            Self::Discard => f.write_str(ambre_commands::tr!("Discard")),
            Self::Reply { thread, body } => f
                .debug_struct("Reply")
                .field("thread", thread)
                .field("body", &Redacted::new(body))
                .finish(),
            Self::Edit {
                thread,
                message,
                delta,
            } => f
                .debug_struct("Edit")
                .field("thread", thread)
                .field("message", message)
                .field("delta", delta)
                .finish(),
            Self::Resolve { thread, state } => f
                .debug_struct("Resolve")
                .field("thread", thread)
                .field("state", state)
                .finish(),
            Self::Focus { thread, anchor } => f
                .debug_struct("Focus")
                .field("thread", thread)
                .field("anchor", anchor)
                .finish(),
        }
    }
}

/// The signals the canvas view and the DOM panel share (`toile-comments`
/// section 4). The panel holds no board state of its own (`TOILE-UI-023`). The
/// view writes what it read back from Logic, and reads the intents the panel
/// emits, exactly like the style inspector's model / restyle pair.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy)]
pub struct CommentSignals {
    /// Whether the panel is open (the View menu and a pin click set it).
    pub panel: leptos::prelude::RwSignal<super::PanelState>,
    /// The board-wide thread list, re-read on every change.
    pub list: leptos::prelude::RwSignal<Vec<crate::message::CommentSummary>>,
    /// The thread the panel currently shows whole, bodies included.
    pub open: leptos::prelude::RwSignal<Option<crate::message::CommentThread>>,
    /// The composer the comment tool just dropped (`TOILE-UI-307`).
    pub draft: leptos::prelude::RwSignal<Option<CommentDraft>>,
    /// The panel's next intent, drained by the view each frame.
    pub intent: leptos::prelude::RwSignal<Option<CommentIntent>>,
}

/// The screen rectangle a pin occupies, for the tests and for any caller that
/// needs the marker's box rather than its circle.
pub fn pin_rect(at: Point, w2s: &Affine) -> Rect {
    let c = pin_circle(at, w2s);
    Rect::new(
        c.center.x - c.radius,
        c.center.y - c.radius,
        c.center.x + c.radius,
        c.center.y + c.radius,
    )
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "comments_tests.rs"]
mod tests;
