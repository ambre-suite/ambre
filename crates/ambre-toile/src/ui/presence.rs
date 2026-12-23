// ambre-toile/src/ui/presence.rs
// ============================================================================
// Multi-user presence overlay (toile-presence). Remote presence arrives as
// `ToileEvent::PeerPresence` (ephemeral, `toile-presence`), keyed by the
// sender's canonical `Id<User>`. This module owns the render-thread mirror of
// every peer's latest presence and paints it in the top overlay pass, above
// all content and never culled:
//
//   * selection ghosts -- the peer's selected elements outlined in their colour;
//   * live stroke       -- an in-flight freehand stroke, streamed before commit;
//   * laser trail       -- a short, fading highlighter trail (a ring buffer of
//                          the last laser samples, alpha-decayed by recency);
//   * cursor + label    -- the peer's pointer with a name chip in their colour.
//
// Every peer's colour comes from the shared cross-app `ambre_draw::peer_color`
// hashed over the canonical `Id<User>`, so a collaborator keeps one colour across
// Prose, Trame and Toile. The paint entry point is a pure function over
// `DrawSurface`, so it is host-testable against `RecordingSurface` with no GPU.
//
// Remote samples reach this thread keyed by the `Id<User>` that `ambre-sync`
// resolves from the signing key (`PRESENCE-003`). The Logic thread drops a
// sample of the local user first, so no peer painted here is the user, on any
// device (`PRESENCE-018`).
// ============================================================================

use ambre_core::hash::HashMap;
use std::collections::VecDeque;

use crate::message::{DisplayNode, DisplayViewport, PresencePayload, PresenceUpdate};
use ambre_canvas::TextCache;
use ambre_core::id::{Element, Id, User};
use ambre_core::{DisplayName, Validated};
use ambre_draw::{
    Affine, BezPath, Brush, Color, DrawSurface, FontContext, Point, PositionedLayoutItem, Rect,
    Stroke, peer_color,
};

use super::viewport::ViewportTransform;
use ambre_core::{FracMs, Instant, PageLoad, TimeSpan};

/// Maximum laser-trail samples kept per peer. The painter strokes the ring
/// buffer as a fading polyline, and older samples decay to transparent. The
/// trail "melts" behind the moving highlighter without any wall-clock timer.
const LASER_TRAIL_MAX: usize = 24;

/// Screen size of a remote cursor arrow, in logical pixels.
const CURSOR_SIZE: ambre_core::Px<ambre_core::View> = ambre_core::Px::<ambre_core::View>::new(14.0);

/// Name-label font size, in logical pixels.
const LABEL_FONT_SIZE: ambre_core::Px<ambre_core::View> =
    ambre_core::Px::<ambre_core::View>::new(12.0);

/// How long a laser sample stays visible. Long enough to read a
/// gesture across the board, short enough that a highlighter held still leaves
/// nothing behind (`TOILE-UI-077`).
const LASER_FADE: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(1_200.0);

/// How often the local peer sends a sample while nothing changes. The heartbeat keeps this client in the others' live set
/// (`PRESENCE-009`), and it advances the Logic thread's only clock. It MUST
/// stay well under `PRESENCE_TTL`, since the network may drop several
/// heartbeats before a peer ages out.
pub const PRESENCE_HEARTBEAT: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(2_000.0);

/// The broadcast schedule for this peer's own presence (`TOILE-UI-073`). Pure:
/// it decides whether the sample built this frame is worth sending, and holds
/// nothing else.
///
/// A sample goes out when it differs from the last one, or when the heartbeat
/// falls due. A moved pointer, a changed selection, a stroke sample and a laser
/// point all differ. The gesture path carries the latency, and the heartbeat
/// only says "still here".
#[derive(Default)]
pub struct PresenceSender {
    last: Option<PresencePayload>,
    last_sent: Instant<PageLoad>,
}

impl PresenceSender {
    /// The sample to broadcast this frame, or `None` when nothing changed and
    /// the heartbeat is not due yet.
    pub fn due(
        &mut self,
        sample: PresencePayload,
        now: Instant<PageLoad>,
    ) -> Option<PresencePayload> {
        let changed = !self
            .last
            .as_ref()
            .is_some_and(|last| same_sample(last, &sample));
        let heartbeat = now - self.last_sent >= PRESENCE_HEARTBEAT;
        if !changed && !heartbeat {
            return None;
        }
        self.last = Some(sample.clone());
        self.last_sent = now;
        Some(sample)
    }

    /// Forget the last sample, so the next frame sends afresh. The seam for a
    /// document swap: the board these samples described is not the one the view
    /// is about to paint.
    pub fn reset(&mut self) {
        self.last = None;
        self.last_sent = Instant::<PageLoad>::new(0.0);
    }
}

/// How far a world cursor may drift and still be the same sample. The cursor
/// is derived from the screen pointer each frame, so a zoom about the pointer
/// leaves rounding behind it. That rounding must not broadcast the zoom
/// (`ZOOM-008`). It is far below a visible move at any zoom the board allows.
const CURSOR_GRAIN: f64 = 1e-6;

/// Whether two samples say the same thing, the cursor's rounding aside.
/// Destructured, so a field added to the payload must be compared here.
fn same_sample(last: &PresencePayload, now: &PresencePayload) -> bool {
    let PresencePayload {
        name,
        cursor,
        selection,
        live_stroke,
        laser,
        present_slide,
    } = now;
    let cursors = match (last.cursor, *cursor) {
        (Some(a), Some(b)) => (a - b).hypot() <= CURSOR_GRAIN,
        (a, b) => a == b,
    };
    cursors
        && last.name == *name
        && last.selection == *selection
        && last.live_stroke == *live_stroke
        && last.laser == *laser
        && last.present_slide == *present_slide
}

/// The render-thread mirror of every peer's latest presence. Fed by
/// `ToileEvent::PeerPresence`, drained each overlay frame by [`Self::paint`].
#[derive(Default)]
pub struct PeerCursors {
    peers: HashMap<Id<User>, PeerState>,
}

/// One peer's latest presence plus the derived laser trail. The payload carries
/// a single laser point, and the render thread accumulates the trail.
struct PeerState {
    presence: PresencePayload,
    /// Laser samples with the frame clock each arrived at. The trail therefore
    /// fades by age rather than by rank (`TOILE-UI-077`): a highlighter held
    /// still melts away instead of freezing its tail.
    laser_trail: VecDeque<(Point, Instant<PageLoad>)>,
}

impl PeerCursors {
    /// Adopt the whole live peer set (`PRESENCE-009`). Every entry replaces that
    /// peer's presence, and this drops a peer absent from the set, trail
    /// included. That is how the overlay paints a departure without a departure
    /// signal (`TOILE-UI-075`, `TOILE-185`).
    ///
    /// A laser point extends the peer's trail, a ring buffer capped at
    /// `LASER_TRAIL_MAX` whose samples each carry `now`. `laser = None`
    /// clears it, so the trail vanishes as soon as the peer lifts the
    /// highlighter.
    pub fn adopt(&mut self, peers: Vec<PresenceUpdate>, now: Instant<PageLoad>) {
        self.peers
            .retain(|id, _| peers.iter().any(|p| &p.user_id == id));
        for PresenceUpdate { user_id, presence } in peers {
            let state = self.peers.entry(user_id).or_insert_with(|| PeerState {
                presence: PresencePayload::default(),
                laser_trail: VecDeque::new(),
            });
            match presence.laser {
                Some(p) => {
                    state.laser_trail.push_back((p, now));
                    while state.laser_trail.len() > LASER_TRAIL_MAX {
                        state.laser_trail.pop_front();
                    }
                }
                None => state.laser_trail.clear(),
            }
            state.presence = presence;
        }
    }

    /// Forget every peer (document swap).
    pub fn clear(&mut self) {
        self.peers.clear();
    }

    /// True when no peer presence has arrived, so the view may skip the overlay
    /// pass.
    pub fn is_empty(&self) -> bool {
        self.peers.is_empty()
    }

    /// Paint every known peer's presence into the top overlay pass, in screen
    /// space above all content. `now` is the frame clock, which ages the
    /// laser trails (`TOILE-UI-077`). Pure over `DrawSurface`: host-testable.
    pub fn paint<S: DrawSurface>(
        &self,
        surface: &mut S,
        vp: &DisplayViewport,
        cam: &ViewportTransform,
        font_cx: &mut FontContext,
        text_cache: &mut TextCache,
        now: Instant<PageLoad>,
    ) {
        let w2s = cam.world_to_screen();
        // Deterministic peer order so the overlay draw log is stable for tests
        // and the paint order does not flicker frame to frame.
        let mut peers: Vec<(&Id<User>, &PeerState)> = self.peers.iter().collect();
        peers.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
        for (user_id, state) in peers {
            let color = peer_color(user_id);
            let peer = Peer {
                user_id,
                state,
                color: &color,
            };
            paint_peer(surface, peer, vp, &w2s, font_cx, text_cache, now);
        }
    }
}

impl PeerCursors {
    /// Paint the laser of each peer alone, with a dot on its newest point.
    /// The show draws no cursor and no ghost, yet a follower sees the
    /// presenter's laser (`TOILE-UI-485`).
    pub fn paint_lasers<S: DrawSurface>(
        &self,
        surface: &mut S,
        cam: &ViewportTransform,
        now: Instant<PageLoad>,
    ) {
        let w2s = cam.world_to_screen();
        for (user_id, state) in &self.peers {
            paint_laser(surface, &state.laser_trail, &peer_color(user_id), &w2s, now);
            if let Some((at, sampled)) = state.laser_trail.back()
                && laser_alpha(*sampled, now)
                    > ambre_core::Bounded::<ambre_core::Opacity>::TRANSPARENT
            {
                super::stage::paint_laser_dot(surface, w2s * *at);
            }
        }
    }
}

/// One peer as its overlay paints it: who it is, what it shares, and the
/// colour it paints in.
struct Peer<'p> {
    user_id: &'p Id<User>,
    state: &'p PeerState,
    color: &'p Color,
}

/// Paint one peer's overlay: selection ghosts, live stroke, laser trail, cursor.
fn paint_peer<S: DrawSurface>(
    surface: &mut S,
    peer: Peer<'_>,
    vp: &DisplayViewport,
    w2s: &Affine,
    font_cx: &mut FontContext,
    text_cache: &mut TextCache,
    now: Instant<PageLoad>,
) {
    let Peer {
        user_id,
        state,
        color,
    } = peer;
    let p = &state.presence;

    // 1. Selection ghosts: outline each of the peer's selected elements that is
    // in the culled set, in the peer's colour. The boxes are indexed once,
    // and a selection past the bound draws its first ghosts alone: a peer
    // sizes the list (`TOILE-320`, audit `W446`).
    let bounds = element_bounds(vp);
    let shown = usize::try_from(PRESENCE_MAX_GHOSTS.get()).unwrap_or(usize::MAX);
    for id in p.selection.iter().take(shown) {
        if let Some(&wb) = bounds.get(id) {
            surface.stroke_rect(
                rect_to_screen(wb, w2s),
                *color,
                ambre_core::Px::<ambre_core::Surface>::new(1.5),
            );
        }
    }

    // 2. Live stroke: the in-flight freehand polyline, before it commits.
    if let Some(pts) = &p.live_stroke
        && pts.len() >= 2
    {
        let path = screen_polyline(
            pts.iter()
                .map(|s| Point::new(s.x.widened().get(), s.y.widened().get())),
            w2s,
        );
        surface.stroke_path(&path, &Brush::Solid(*color), &Stroke::new(2.0));
    }

    // 3. Laser trail: a fading highlighter trail, oldest -> newest, each segment
    // a touch more opaque so the trail melts behind the moving point.
    paint_laser(surface, &state.laser_trail, color, w2s, now);

    // 4. Cursor + name chip at the peer's pointer, if the pointer is on-board.
    if let Some(cursor) = p.cursor {
        let screen = *w2s * cursor;
        let label = peer_label(user_id, p.name.as_ref());
        paint_cursor(surface, screen, &label, color, font_cx, text_cache);
    }
}

/// Stroke the laser ring buffer as an age-faded polyline. A segment's alpha
/// falls with how long ago it arrived, and this skips one older than
/// [`LASER_FADE`]. Fading by age rather than by rank is what makes a
/// highlighter held still fade out instead of freezing its tail
/// (`TOILE-UI-077`).
fn paint_laser<S: DrawSurface>(
    surface: &mut S,
    trail: &VecDeque<(Point, Instant<PageLoad>)>,
    color: &Color,
    w2s: &Affine,
    now: Instant<PageLoad>,
) {
    if trail.len() < 2 {
        return;
    }
    for i in 1..trail.len() {
        let (pa, _) = trail[i - 1];
        let (pb, tb) = trail[i];
        let alpha = laser_alpha(tb, now);
        if alpha <= ambre_core::Bounded::<ambre_core::Opacity>::TRANSPARENT {
            continue;
        }
        let a = *w2s * pa;
        let b = *w2s * pb;
        surface.stroke_line(
            ambre_draw::Line::new((a.x, a.y), (b.x, b.y)),
            color.with_alpha(alpha.get()),
            ambre_core::Px::<ambre_core::Surface>::new(3.0),
        );
    }
}

/// The alpha of a laser segment that arrived at `sampled_at`, read at `now`:
/// opaque when fresh, zero once `LASER_FADE` has passed. A sample from the
/// future (a clock that stepped back) reads as fresh rather than as invisible.
pub fn laser_alpha(
    sampled_at: Instant<PageLoad>,
    now: Instant<PageLoad>,
) -> ambre_core::Bounded<ambre_core::Opacity> {
    let age = (now - sampled_at).max(TimeSpan::<FracMs>::ZERO);
    if age >= LASER_FADE {
        return ambre_core::Bounded::<ambre_core::Opacity>::TRANSPARENT;
    }
    ambre_core::Bounded::<ambre_core::Opacity>::clamped((1.0 - age / LASER_FADE) as f32)
}

/// What a peer's chip reads (`TOILE-UI-076`). It is the display name their
/// sample carried, then the short handle of the id the transport resolved.
/// A sample with no name reads the handle alone. The sender writes
/// the name, so the handle keeps two peers under one name apart
/// (`PRESENCE-017`). A blank name is no name: the sample's decode drops it,
/// as it would paint an empty chip.
pub fn peer_label(
    user_id: &Id<User>,
    name: Option<&Validated<DisplayName>>,
) -> Validated<DisplayName> {
    ambre_core::attributed_label(user_id, name)
}

/// Draw the pointer arrow and a name chip next to it, both in the peer colour.
fn paint_cursor<S: DrawSurface>(
    surface: &mut S,
    at: Point,
    label: &Validated<DisplayName>,
    color: &Color,
    font_cx: &mut FontContext,
    text_cache: &mut TextCache,
) {
    // Arrowhead: a filled triangle whose tip sits on the pointer, opening down-
    // right (a conventional cursor silhouette), drawn in screen space.
    let s = f64::from(CURSOR_SIZE.get());
    let mut arrow = BezPath::new();
    arrow.move_to((at.x, at.y));
    arrow.line_to((at.x, at.y + s));
    arrow.line_to((at.x + s * 0.30, at.y + s * 0.72));
    arrow.line_to((at.x + s * 0.72, at.y + s * 0.72));
    arrow.close_path();
    surface.fill_path(&arrow, &Brush::Solid(*color));

    // Name chip: the peer's label in their colour, right of the pointer. What
    // the label reads is `peer_label`; it decides nothing (`PRESENCE-004`).
    let layout = text_cache.get_or_build(
        font_cx,
        label.as_str(),
        ambre_canvas::Look {
            weight: ambre_canvas::FaceWeight::Bold,
            ..ambre_canvas::Look::body(
                LABEL_FONT_SIZE,
                ambre_core::Px::<ambre_core::View>::new(200.0),
            )
        },
    );
    let pad = 4.0;
    let chip_x = at.x + s * 0.8;
    let chip_y = at.y + s * 0.9;
    let text_w = layout.width() as f64;
    let text_h = layout.height() as f64;
    surface.fill_rect(
        Rect::new(
            chip_x,
            chip_y,
            chip_x + text_w + 2.0 * pad,
            chip_y + text_h + 2.0 * pad,
        ),
        *color,
    );
    let brush = Brush::Solid(Color::from_rgba8(255, 255, 255, 255));
    for line in layout.lines() {
        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(run) = item else {
                continue;
            };
            let tx = chip_x + pad + run.offset() as f64;
            let ty = chip_y + pad + run.baseline() as f64;
            surface.draw_glyphs(
                &run,
                ambre_draw::LayoutText::whole(label.as_str()),
                &brush,
                Affine::translate((tx, ty)),
            );
        }
    }
}

/// The most selection ghosts one peer draws in a frame (`TOILE-320`).
pub(crate) const PRESENCE_MAX_GHOSTS: ambre_core::Count<Ghosts> =
    ambre_core::Count::<Ghosts>::new(1_024);

/// The selection ghosts of one peer.
pub(crate) enum Ghosts {}

impl ambre_core::NarrowCount for Ghosts {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Ghosts");
}

/// The world-space AABB of each displayed element, by id. An id not in the
/// culled set has no box this frame, so an off-screen ghost draws nothing.
fn element_bounds(vp: &DisplayViewport) -> ambre_core::hash::HashMap<&Id<Element>, Rect> {
    vp.nodes
        .iter()
        .filter_map(|n| match n {
            DisplayNode::Element(e) => Some((&e.id, e.bounds)),
            _ => None,
        })
        .collect()
}

/// Map a world-space rectangle to a screen-space rectangle through `w2s`.
fn rect_to_screen(b: Rect, w2s: &Affine) -> Rect {
    let tl = *w2s * Point::new(b.x0, b.y0);
    let br = *w2s * Point::new(b.x1, b.y1);
    Rect::new(tl.x, tl.y, br.x, br.y)
}

/// Build a screen-space open polyline from world-space points through `w2s`.
fn screen_polyline(pts: impl Iterator<Item = Point>, w2s: &Affine) -> BezPath {
    let mut path = BezPath::new();
    let mut started = false;
    for wp in pts {
        let sp = *w2s * wp;
        if started {
            path.line_to(sp);
        } else {
            path.move_to(sp);
            started = true;
        }
    }
    path
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "presence_tests.rs"]
mod tests;
