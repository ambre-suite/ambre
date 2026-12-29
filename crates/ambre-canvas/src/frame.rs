// ambre-canvas/src/frame.rs
// ============================================================================
// The decisions one animation frame takes, apart from the device that carries
// them out. The frame driver (`FrameHost`, in `ambre-app`) asks these, then
// encodes and presents. Kept here, on every target, so a host test reads them.
//
//   RafControl     the gate a modal closes to freeze the canvas.
//   drive_frame    one tick: the relay always, the frame only while running.
//   Tick           what a frame does once the process may be fatal.
//   Phases         which layers a repaint plan rebuilds, and the present.
//   paint_fatal    the terminal screen, on any drawing surface.
// ============================================================================

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use ambre_core::{Px, View};
use ambre_draw::{Affine, Alignment, Brush, Color, DrawSurface, Point, PositionedLayoutItem, Rect};
use parley::FontContext;

use crate::render::{ContentRepaint, LayerRepaint};
use crate::text_cache::TextCache;
use crate::theme::{FONT_BODY, FONT_HEADING};
use ambre_core::Flag as _;

/// What covers the canvas: its own document, or the launcher.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cover {
    Document,
    Launcher,
}

/// Handle to gate the rAF loop, so the chrome can freeze the canvas behind a
/// fullscreen `<dialog>` or the launcher. While suspended the loop keeps
/// ticking and draws nothing. The canvas holds its last frame, a
/// `backdrop-filter: blur()` over it is free, and the GPU stays idle. Behind a
/// modal the view still takes its answers ([`drive_frame`]).
///
/// Two writers share it, and neither may undo the other. The route sets
/// `away` while the launcher covers the canvas. Each open modal takes a hold
/// and releases it on close. The loop runs with no hold and not away, so a
/// modal closed at home leaves the loop suspended.
///
/// Backed by atomics so it is `Send + Sync` and can ride inside a Leptos
/// `Callback`. A literal `cancelAnimationFrame` would stop the loop, and
/// resuming it needs the `!Send` JS closure, which cannot cross that callback.
#[derive(Clone)]
pub struct RafControl {
    away: Arc<AtomicBool>,
    holds: Arc<AtomicU32>,
}

impl Default for RafControl {
    fn default() -> Self {
        Self::new()
    }
}

impl RafControl {
    /// A control that starts running: not away, no hold.
    pub fn new() -> Self {
        Self {
            away: Arc::new(AtomicBool::new(false)),
            holds: Arc::new(AtomicU32::new(0)),
        }
    }

    /// Record whether the launcher covers the canvas.
    pub fn set_cover(&self, cover: Cover) {
        self.away.store(cover == Cover::Launcher, Ordering::Relaxed);
    }

    /// Take a hold: an open modal freezes the canvas.
    pub fn hold(&self) {
        self.holds.fetch_add(1, Ordering::Relaxed);
    }

    /// Release one hold. A release with none taken stays at zero.
    pub fn release(&self) {
        let _ = self
            .holds
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                Some(n.saturating_sub(1))
            });
    }

    /// What the next tick does.
    pub fn state(&self) -> LoopState {
        if self.away.load(Ordering::Relaxed) {
            LoopState::Away
        } else if self.holds.load(Ordering::Relaxed) > 0 {
            LoopState::Held
        } else {
            LoopState::Running
        }
    }
}

/// What the loop does of a tick, past the relay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopState {
    /// The whole frame.
    Running,
    /// A modal covers the canvas: the view takes its answers and draws
    /// nothing.
    Held,
    /// The launcher covers the canvas, and no document shows.
    Away,
}

/// Run one tick of the loop.
///
/// The `relay` (Logic to Sync, the dispatcher, the route poll) runs on every
/// tick, paused or not. The `frame` drains the view's inbound queue and draws.
/// Paused, it runs not at all (`CANVAS-058`), so nothing is presented and the
/// last frame stays on screen (`CANVAS-012`).
///
/// Behind a modal, `hear` runs in its place (`CANVAS-119`). The view takes the
/// answers of the Logic thread and publishes what the reasons of a command
/// read. The palette is a modal, and its rows follow the document.
pub fn drive_frame(
    control: &RafControl,
    relay: impl FnOnce(),
    hear: impl FnOnce(),
    frame: impl FnOnce(),
) {
    relay();
    match control.state() {
        LoopState::Running => frame(),
        LoopState::Held => hear(),
        LoopState::Away => {}
    }
}

/// Run one timer tick of a page that may be hidden (`CANVAS-075`).
///
/// A hidden page gets no animation frame, so the relay would stop with it:
/// the threads would hear nothing until the page shows again. A timer runs
/// it then. A shown page leaves the relay to its frames.
pub fn drive_hidden(hidden: bool, relay: impl FnOnce()) {
    if hidden {
        relay();
    }
}

/// What a frame does, given the process-wide fatal latch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    /// The ordinary frame: dispatch, plan, paint, present.
    Render,
    /// The terminal screen, painted once in place of the last good frame.
    PaintFatal,
    /// Nothing: the terminal screen is already up.
    Idle,
}

/// Whether the process is still running, or has latched a fatal error
/// (`CANVAS-014`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    Running,
    Fatal,
}

/// Whether the terminal screen of a fatal process is up yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FatalScreen {
    #[default]
    Unpainted,
    Painted,
}

impl Tick {
    /// The frame to run. Fatal wins over everything, and the terminal screen
    /// is painted once (`CANVAS-014`). A fatal process never dispatches
    /// again: the thread feeding the view may be gone.
    pub fn of(health: Health, screen: FatalScreen) -> Self {
        match (health, screen) {
            (Health::Running, _) => Tick::Render,
            (Health::Fatal, FatalScreen::Unpainted) => Tick::PaintFatal,
            (Health::Fatal, FatalScreen::Painted) => Tick::Idle,
        }
    }
}

/// What a frame does with each layer, from its repaint plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Phases {
    /// Whether the content layer's CPU batch is rebuilt, and so uploaded.
    pub content: LayerRepaint,
    /// Whether the overlay layer's CPU batch is rebuilt, and so uploaded.
    pub overlay: LayerRepaint,
    /// Whether the composite is encoded and presented.
    pub present: Present,
}

ambre_core::define_flag! {
    /// Whether a frame encodes the composite and presents it.
    pub enum Present {
        /// The frame ends before the encode.
        Skip,
        /// The frame encodes the composite and presents it.
        Run,
    }
}

ambre_core::define_flag! {
    /// Whether the canvas shows what the layers hold.
    pub enum Shown {
        /// The last present shows the layers as they stand.
        Current,
        /// The canvas owes a present: nothing reached it yet, its drawing
        /// buffer was sized again, its context was restored, or its last
        /// present failed.
        Stale,
    }
}

impl Phases {
    /// The phases a plan asks for, given what the canvas shows. A layer
    /// planned `Reuse` is neither built nor uploaded (`CANVAS-003`).
    ///
    /// The frame presents when it rebuilds a layer, or when the canvas is
    /// `Stale` (`CANVAS-010`). A video is drawn only into a rebuilt layer, so
    /// a frame that draws one presents. Otherwise the frame ends before the
    /// encode (`CANVAS-093`). The browser then keeps the last frame on
    /// screen, as it does behind a paused loop (`CANVAS-094`).
    pub fn of<P>(content: ContentRepaint<P>, overlay: LayerRepaint, shown: Shown) -> Self {
        let content = match content {
            ContentRepaint::Reuse => LayerRepaint::Reuse,
            ContentRepaint::Full | ContentRepaint::Scroll { .. } => LayerRepaint::Redraw,
        };
        let build = content == LayerRepaint::Redraw || overlay == LayerRepaint::Redraw;
        Self {
            content,
            overlay,
            present: Present::from_bool(build || shown == Shown::Stale),
        }
    }

    /// Whether any layer is rebuilt this frame.
    pub fn any_build(self) -> bool {
        self.content == LayerRepaint::Redraw || self.overlay == LayerRepaint::Redraw
    }
}

/// The fatal screen's backdrop, which its frame also clears to.
pub const FATAL_BACKDROP: Color = Color::from_rgba8(0x1a, 0x1a, 0x2e, 255);

/// Paint the unrecoverable-error terminal screen over a logical surface of
/// `size`: a dark backdrop, a centered title and `message` below.
///
/// The colours are fixed, never the theme's: the fatal path reads no state
/// that a dead thread may have left half-written. It is the canvas twin of the
/// `window.ambreFatal` DOM overlay.
pub fn paint_fatal(
    surface: &mut impl DrawSurface,
    font_cx: &mut FontContext,
    cache: &mut TextCache,
    size: ambre_core::Size<ambre_core::Px<ambre_core::View>>,
    message: &str,
) {
    const TITLE: Color = Color::from_rgba8(0xe0, 0x5a, 0x5a, 255);
    const BODY: Color = Color::from_rgba8(0x9a, 0xa0, 0xa6, 255);
    let title_text = ambre_commands::tr!("Ambre encountered a fatal error and must reload.");

    let (width, height) = (size.width.get(), size.height.get());
    surface.fill_rect(
        Rect::new(0.0, 0.0, f64::from(width), f64::from(height)),
        FATAL_BACKDROP,
    );
    // A centered column at most 640 logical pixels wide, the stack centered.
    let column = Px::<View>::new((width * 0.8).min(640.0));
    let x = (f64::from(width) - f64::from(column.get())) / 2.0;
    let heading = FONT_HEADING;
    let body = FONT_BODY;
    let title_h = f64::from(text_height(font_cx, cache, title_text, heading, column).get());
    let body_h = f64::from(text_height(font_cx, cache, message, body, column).get());
    let gap = 16.0;
    let title_y = (f64::from(height) - (title_h + gap + body_h)) / 2.0;
    let lines = [
        (title_text, heading, title_y, TITLE),
        (message, body, title_y + title_h + gap, BODY),
    ];
    for (text, size, y, color) in lines {
        let place = Centered {
            size,
            column,
            origin: Point::new(x, y),
            color,
        };
        draw_centered(surface, font_cx, cache, text, place);
    }
}

/// Where and how `draw_centered` paints one text.
struct Centered {
    /// The font size.
    size: Px<View>,
    /// The width of the column the text centers in.
    column: Px<View>,
    /// The top-left of the column.
    origin: Point,
    /// The text color.
    color: Color,
}

/// The height `text` lays out to over a `width` column.
fn text_height(
    font_cx: &mut FontContext,
    cache: &mut TextCache,
    text: &str,
    size: Px<View>,
    width: Px<View>,
) -> Px<View> {
    let layout = cache.get_or_build(
        font_cx,
        text,
        crate::Look {
            align: Alignment::Center,
            ..crate::Look::body(size, width)
        },
    );
    Px::new(layout.height())
}

/// Draw `text` as centered glyph runs over the column of `place`.
fn draw_centered(
    surface: &mut impl DrawSurface,
    font_cx: &mut FontContext,
    cache: &mut TextCache,
    text: &str,
    place: Centered,
) {
    let Centered {
        size,
        column,
        origin,
        color,
    } = place;
    if text.is_empty() {
        return;
    }
    let layout = cache.get_or_build(
        font_cx,
        text,
        crate::Look {
            align: Alignment::Center,
            ..crate::Look::body(size, column)
        },
    );
    let brush = Brush::Solid(color);
    for line in layout.lines() {
        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(run) = item else {
                continue;
            };
            let at = (
                origin.x + f64::from(run.offset()),
                origin.y + f64::from(run.baseline()),
            );
            surface.draw_glyphs(
                &run,
                ambre_draw::LayoutText::whole(text),
                &brush,
                Affine::translate(at),
            );
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "frame_tests.rs"]
mod tests;
