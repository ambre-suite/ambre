// ambre-toile/src/ui/embed.rs
// ============================================================================
// Nested Ambre documents in the view layer (`toile-embeds`).
//
// A `doc_embed` element is a rectangle on the board whose content is another
// Ambre document with its own `Id<Document>`, `DocumentKey` and `LoroDoc`. This
// module holds the two things `ToileView` needs and nothing else:
//
//   - `visible_embeds`: the culled `doc_embed`s projected to screen space, which
//     the view PUBLISHES for `FrameHost`. `ambre-toile` cannot paint a child,
//     nor route input into one. Both need `AppView`, the closed enum that lives
//     in the launcher, downstream of every app crate (architecture / ARCH P2).
//     So the composition inverts -- the view describes its embeds, the launcher
//     acts on them.
//   - `to_child_space`: the pointer transform. Screen -> world -> the element's
//     unrotated local frame -> child pixels.
//
// Focus itself lives on `ToileView` (view-local state, never CRDT, never derived
// -- `derive.rs` always emits `focused: false`; a peer's focus is not ours).
//
// Pure geometry -- host-tested, no `cfg(wasm32)`, no GPU.
// ============================================================================

use ambre_core::hash::HashMap;

use crate::message::{
    DisplayElement, DisplayGeom, DisplayNode, DisplayViewport, ElementKind, InitContent,
    InputFocus, ToileCommand, WebAddress,
};
use ambre_bus::{DocType, LogicCommand};
use ambre_core::id::{Document, Element, Id};
use ambre_draw::{Affine, Point, Rect, Size};

use ambre_canvas::InputEvent;
use ambre_commands::Key;

use super::viewport::ViewportTransform;
use ambre_core::Flag as _;
use ambre_core::{FracMs, Instant, PageLoad, TimeSpan, Validated};

/// How long a `doc_embed` must stay out of the culled set before its child
/// document's sync session closes ("Opening the child").
///
/// Visibility comes from the Logic R-tree cull set, which flips on every pan.
/// Binding the session lifecycle straight to it would thrash the WebSocket. A
/// scroll oscillation would storm open and close, and each re-open costs a
/// members fetch, a key unwrap and a snapshot hydration. So an embed opens the
/// instant it enters the cull set, and only closes after staying out for this
/// long. Re-entering cancels the pending close.
pub const EMBED_CLOSE_DEBOUNCE: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(5_000.0);

/// One `doc_embed` in the current culled frame, projected to screen space and
/// published for `FrameHost` (`toile-embeds` "Render").
#[derive(Clone, Debug, PartialEq)]
pub struct VisibleEmbed {
    /// The board element carrying the reference (the focus / hit-test key).
    pub element: Id<Element>,
    /// The embedded document itself -- the key into `FrameHost`'s child views
    /// and the id the child's own commands carry.
    pub document_id: Id<Document>,
    pub doc_type: DocType,
    /// Where to paint the child, in screen pixels. The axis-aligned
    /// bounding box of the element's (possibly rotated) quad. `push_clip` is
    /// rect-only, so a rotated embed clips to its AABB -- accepted, see
    /// "Clip limitation".
    pub screen_rect: Rect,
    /// The child's own canvas size in logical pixels. A child pixel is a
    /// screen pixel by construction, since the camera's zoom scales both from
    /// world units. So this is the element's world size at the current zoom.
    pub child_size: Size,
    /// Child pixels -> screen pixels: what a painter pushes before
    /// drawing the child, so a rotated embed paints its child rotated
    /// (`TOILE-UI-096`). The exact inverse of [`to_child_space`], which is what
    /// makes the paint and the pointer agree. Translating to `screen_rect`'s
    /// corner instead puts the child straight, in the wrong place, while the
    /// pointer arrives as though the element had turned it.
    pub to_screen: Affine,
    /// View-local focus ("Input focus"): while `Entered`, `FrameHost` maps canvas
    /// input into this child and hands it to the child's own `handle_input`.
    pub focused: InputFocus,
}

/// Map a screen point into a `doc_embed`'s child pixel space.
///
/// * `screen -> world` undoes the camera.
/// * `world -> local` undoes the element's rotation. An element stores geometry
///   in the unrotated frame bounded by `bounds`, and `transform` is the
///   rotation about that AABB's center (see `hit.rs`).
/// * The child's origin is then `bounds.origin`, and its scale is the camera's
///   zoom.
///
/// Deltas need no equivalent: a child pixel *is* a screen pixel, since the same
/// `zoom` scales both. A wheel delta forwards verbatim.
pub fn to_child_space(elem: &DisplayElement, cam: &ViewportTransform, screen: Point) -> Point {
    let world = cam.screen_to_world() * screen;
    let local = elem.transform.inverse() * world;
    Point::new(
        (local.x - elem.bounds.x0) * cam.zoom.get(),
        (local.y - elem.bounds.y0) * cam.zoom.get(),
    )
}

/// Map the child's own pixel space onto the screen: the inverse of
/// [`to_child_space`] (`TOILE-UI-096`).
///
/// Read right to left:
///
/// * The zoom divides a child pixel into a world offset.
/// * The translation moves it to the element's unrotated origin.
/// * The element's own rotation turns it.
/// * The camera carries it to the screen.
pub fn to_screen(elem: &DisplayElement, cam: &ViewportTransform) -> Affine {
    cam.world_to_screen()
        * elem.transform
        * Affine::translate((elem.bounds.x0, elem.bounds.y0))
        * Affine::scale(1.0 / cam.zoom.get())
}

/// The child's canvas size in logical pixels at the current zoom.
pub fn child_size(elem: &DisplayElement, cam: &ViewportTransform) -> Size {
    Size::new(
        elem.bounds.width() * cam.zoom.get(),
        elem.bounds.height() * cam.zoom.get(),
    )
}

/// The screen-space AABB of an element's (possibly rotated) quad. This maps all
/// four corners, so a rotated embed yields the box that contains it -- unlike a
/// two-corner projection, which collapses under rotation.
pub fn screen_aabb(elem: &DisplayElement, cam: &ViewportTransform) -> Rect {
    let t = cam.world_to_screen() * elem.transform;
    let b = elem.bounds;
    let nw = t * Point::new(b.x0, b.y0);
    [
        t * Point::new(b.x1, b.y0),
        t * Point::new(b.x1, b.y1),
        t * Point::new(b.x0, b.y1),
    ]
    .into_iter()
    .fold(Rect::from_points(nw, nw), |r, p| r.union_pt(p))
}

/// The `doc_embed`s in `display`, projected for `FrameHost`. `focused` is the
/// view's own focused element, if any; at most one entry comes back focused.
///
/// Order follows the display walk, which is z-order (`derive.rs`), so a caller
/// painting these in sequence reproduces the board's stacking.
pub fn visible_embeds(
    display: &DisplayViewport,
    cam: &ViewportTransform,
    focused: Option<&Id<Element>>,
) -> Vec<VisibleEmbed> {
    display
        .nodes
        .iter()
        .filter_map(|node| {
            let DisplayNode::Element(e) = node else {
                return None;
            };
            let DisplayGeom::DocEmbed {
                document_id,
                doc_type,
                ..
            } = &e.geom
            else {
                return None;
            };
            Some(VisibleEmbed {
                element: e.id.clone(),
                document_id: *document_id,
                doc_type: *doc_type,
                screen_rect: screen_aabb(e, cam),
                child_size: child_size(e, cam),
                to_screen: to_screen(e, cam),
                focused: InputFocus::from_bool(focused == Some(&e.id)),
            })
        })
        .collect()
}

// -- Placing an embed ---------------------------------------------------------
//
// The gesture that puts an embed on the board (`TOILE-086`, `TOILE-087`). The
// shell owns both dialogs: the user types a web address, and the document list
// is the launcher's. So what crosses into the view is the answer, not the
// gesture, exactly as a dropped file does (`ui::interop::DroppedFile`).

/// The default world size of a freshly placed embed. A web page and a nested
/// document alike land at a readable width, rather than at a point the user
/// then has to drag open. The ratio is a browser window's, not a slide's.
pub const DEFAULT_EMBED_SIZE: Size = Size::new(640.0, 400.0);

/// What a placement dialog answered with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EmbedTarget {
    /// A web page, by an address already through [`WebAddress`].
    Web(Validated<WebAddress>),
    /// Another Ambre document, by reference (`TOILE-021`): the board stores the
    /// id and never the content.
    Document {
        document_id: Id<Document>,
        doc_type: DocType,
    },
}

/// An embed the shell resolved and the view has yet to place (`TOILE-086`,
/// `TOILE-087`). `at` is the drop point in logical pixels, or `None` when a
/// menu entry started the placement and there is no point to speak of. The
/// view then centres it on what the user is looking at, like a picker import.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedEmbed {
    pub target: EmbedTarget,
    pub at: Option<Point>,
}

/// The one write that puts `placed` on the board seen through `cam`
/// (`TOILE-086`, `TOILE-087`). The point the user aimed at is the embed's
/// centre, not its corner. With no drop point, a menu entry started it. It
/// then lands in the middle of what the viewer sees, like a picker import.
pub fn placement(placed: PlacedEmbed, cam: &ViewportTransform) -> ToileCommand {
    let screen = placed
        .at
        .unwrap_or(Point::new(cam.size.width / 2.0, cam.size.height / 2.0));
    let size = DEFAULT_EMBED_SIZE;
    let centre = cam.screen_to_world() * screen;
    let at = Point::new(centre.x - size.width / 2.0, centre.y - size.height / 2.0);
    let (kind, content) = match placed.target {
        EmbedTarget::Web(url) => (ElementKind::Embed, InitContent::Embed(url)),
        EmbedTarget::Document {
            document_id,
            doc_type,
        } => (
            ElementKind::DocEmbed,
            InitContent::DocEmbed {
                document_id,
                doc_type,
            },
        ),
    };
    ToileCommand::CreateElement {
        kind,
        at,
        size,
        content,
        fill: None,
        correlate: None,
    }
}

/// Whether an input event belongs to the focused embed's child rather than to
/// the board ("Input focus").
///
/// `inside` answers whether a screen point lands in the focused embed's quad,
/// and `last_pointer` is where the cursor was last seen. Splitting this out of
/// the view keeps the routing rule host-tested, since `ToileView` is not
/// natively constructible. Two rules matter here:
///
/// * `Escape` is never captured (`TOILE-UI-331`): the board needs it to blur,
///   and a child that swallowed it would trap the user inside the embed;
/// * a wheel is bound by the pointer, not by focus alone (`TOILE-UI-329`). It
///   carries no position of its own, so capturing it unconditionally made the
///   board impossible to pan or zoom while any embed held focus.
pub fn routes_to_child<F>(ev: &InputEvent, last_pointer: Point, inside: F) -> bool
where
    F: Fn(Point) -> bool,
{
    match ev {
        InputEvent::Key { key, .. } => *key != Key::Escape,
        // A release follows its press: the child that took the key takes it.
        InputEvent::KeyUp { .. } => true,
        // The child takes away what it showed under the pointer.
        InputEvent::PointerLeave => true,
        // Typing has no position at all: it follows focus, as a caret does.
        InputEvent::Text { .. }
        | InputEvent::CompositionUpdate { .. }
        | InputEvent::CompositionEnd { .. } => true,
        InputEvent::Wheel { .. } => inside(last_pointer),
        InputEvent::PointerDown { at, .. }
        | InputEvent::PointerUp { at, .. }
        | InputEvent::PointerMove { at }
        | InputEvent::DoubleClick { at } => {
            inside(Point::new(f64::from(at.x.get()), f64::from(at.y.get())))
        }
    }
}

/// One web `embed` in the current culled frame, projected to screen space for
/// the shell to place its frame over (`TOILE-088`). The board itself paints only
/// the placeholder box: a web page is DOM, and the canvas has no way to hold one.
#[derive(Clone, Debug, PartialEq)]
pub struct VisibleWebEmbed {
    /// The board element carrying the address: the shell's key for its frame.
    pub element: Id<Element>,
    /// The address, as stored. A peer may have written it, so the board read
    /// it back through [`WebAddress`] (`TOILE-267`).
    pub url: Validated<WebAddress>,
    /// Where the frame goes, in screen pixels: the AABB of the
    /// element's quad, like a nested document's. What the board clips to.
    pub screen_rect: Rect,
    /// The frame's own layout size, in world units -- the element's size, and
    /// **not** a function of the zoom.
    ///
    /// The browser lays a page out at this size once. The transform below then
    /// scales it, so zooming the board moves a frame rather than reflowing the
    /// page inside it. Sizing the frame in screen pixels instead would re-run the
    /// page's layout on every wheel notch, at a cost the board does not control.
    pub layout_size: Size,
    /// Layout units -> screen pixels: where the frame sits, turned by
    /// the element's own rotation. Screen pixels are CSS pixels (`CANVAS-032`).
    pub to_screen: Affine,
    /// View-local focus, on the same arbitration as a nested document's: a click
    /// enters, a drag moves. Until the user enters it, the frame must let the
    /// pointer through to the board, or no one could move or resize the embed.
    pub focused: InputFocus,
}

/// The web `embed`s of `display`, projected for the shell. Order follows the
/// display walk, which is z-order, so frames stacked in sequence reproduce the
/// board's own stacking.
pub fn visible_web_embeds(
    display: &DisplayViewport,
    cam: &ViewportTransform,
    focused: Option<&Id<Element>>,
) -> Vec<VisibleWebEmbed> {
    display
        .nodes
        .iter()
        .filter_map(|node| {
            let DisplayNode::Element(e) = node else {
                return None;
            };
            // An address the check refused derives as `None`: the placeholder
            // paints, and no frame loads anything.
            let DisplayGeom::Embed(Some(url)) = &e.geom else {
                return None;
            };
            Some(VisibleWebEmbed {
                element: e.id.clone(),
                url: url.clone(),
                screen_rect: screen_aabb(e, cam),
                layout_size: Size::new(e.bounds.width(), e.bounds.height()),
                to_screen: cam.world_to_screen()
                    * e.transform
                    * Affine::translate((e.bounds.x0, e.bounds.y0)),
                focused: InputFocus::from_bool(focused == Some(&e.id)),
            })
        })
        .collect()
}

/// How far the pointer may travel between press and release and still count
/// as a click. A click focuses a `doc_embed`, and a longer travel is a drag
/// that moves it ("Input focus"). The view reads the same slop for
/// click-to-edit (`toile-text-editing`).
pub const CLICK_SLOP: ambre_core::Px<ambre_core::View> =
    ambre_core::Px::<ambre_core::View>::new(4.0);

/// Which `doc_embed`, if any, holds input focus, and the press-to-release
/// arbitration that decides it ("Input focus"). View-local state, never
/// CRDT: a peer's focus is not ours, and `derive.rs` always emits
/// `focused: false`.
///
/// Pure: the view feeds it the press target, the release point and whatever
/// `Escape` and culling do. It answers only "did focus change", so the view can
/// mark itself dirty. Split out of `ToileView` because that type is not natively
/// constructible, and the click-vs-drag rule is the behavioural core of 3.c.
#[derive(Default)]
pub struct EmbedFocus {
    /// The focused embed's board element, if any.
    focused: Option<Id<Element>>,
    /// The embed under the last press (`None` = empty canvas / non-embed) and
    /// where it landed. The release settles focus, and only if the pointer
    /// barely moved. A drag that starts on an embed must still move it on the
    /// board, so entering a document is a distinct gesture from repositioning.
    ///
    /// The press records the hit even when it names the already-focused embed.
    /// A release there does nothing rather than blurring: a repeat click, for
    /// example the second of a double-click, must not kick focus out.
    press: Option<(Option<Id<Element>>, Point)>,
}

impl EmbedFocus {
    /// The focused element, for publishing and for the child input route.
    pub fn current(&self) -> Option<&Id<Element>> {
        self.focused.as_ref()
    }

    /// A press landed at `screen` over the embed `hit` (`None` = empty canvas or a
    /// non-embed element). Records it for the release to settle; consumes
    /// nothing, so the board's own gesture proceeds regardless.
    pub fn on_press(&mut self, hit: Option<&Id<Element>>, screen: Point) {
        self.press = Some((hit.cloned(), screen));
    }

    /// A release landed at `screen`. If the pointer stayed within [`CLICK_SLOP`]
    /// of the press it is a click. On an embed that click focuses the embed,
    /// and on empty canvas it returns focus to the board. Past the slop it is a
    /// drag (a move / resize / marquee) and focus stays put. Returns whether
    /// focus changed.
    pub fn on_release(&mut self, screen: Point) -> bool {
        let Some((hit, from)) = self.press.take() else {
            return false;
        };
        // A drag moved something on the board; the focus rides along with none of
        // it. Only a click settles focus either way.
        if (screen - from).hypot() > f64::from(CLICK_SLOP.get()) {
            return false;
        }
        match hit {
            // A click on an embed focuses it. On the already-focused one this is
            // a no-op -- crucially NOT a blur, or a repeat click would drop focus.
            Some(id) => {
                let changed = self.focused.as_ref() != Some(&id);
                self.focused = Some(id);
                changed
            }
            // A click on empty canvas / a non-embed element leaves the child.
            None => self.blur(),
        }
    }

    /// Return focus to the board (`Escape`, a document swap). Returns whether
    /// focus sat on an embed.
    pub fn blur(&mut self) -> bool {
        self.press = None;
        self.focused.take().is_some()
    }

    /// Drop focus if `still_present` reports the focused element gone from the
    /// culled frame. A peer deleted it, or it scrolled far enough for the cull
    /// to close it, and nothing remains to route input into. Returns whether
    /// focus changed.
    pub fn retain_if<F>(&mut self, still_present: F) -> bool
    where
        F: Fn(&Id<Element>) -> bool,
    {
        if self.focused.as_ref().is_some_and(|id| !still_present(id)) {
            self.focused = None;
            return true;
        }
        false
    }
}

/// The child sync sessions this board has open, and the debounce that keeps a
/// pan from thrashing them ("Opening the child").
///
/// Pure: the view tells it what is visible and what time it is, and it answers
/// with the session commands to send. `ToileView` owns one and forwards its
/// output.
#[derive(Default)]
pub struct EmbedSessions {
    /// Open children. `Some(deadline)` = out of the cull set, closing at that
    /// frame-clock reading; `None` = visible, nothing pending.
    open: HashMap<Id<Document>, Option<Instant<PageLoad>>>,
}

impl EmbedSessions {
    /// Reconcile against the culled frame at `now`, handing each session
    /// command to `send` and recording it only once `send` reports it left
    /// (`TOILE-UI-338`, `TOILE-UI-339`).
    ///
    /// The order is the whole point. Writing the open set first and sending
    /// afterwards loses a command for good on a full queue. The set already
    /// marks the work done, so no later frame retries it.
    ///
    /// * A dropped open leaves a blank placeholder until the user leaves the
    ///   board.
    /// * A dropped close leaks a child session nothing names any more.
    ///
    /// Recording on the answer instead makes both self-healing. The embed is
    /// still in the cull set next frame, so that frame offers the open again.
    /// The child is still in the open set, so the frame after its deadline
    /// offers the close again.
    ///
    /// `send` returns whether the command left. A caller that cannot send (a
    /// full queue, a disconnected one) returns `false` and the state stays as
    /// it was.
    pub fn sync<F>(&mut self, display: &DisplayViewport, now: Instant<PageLoad>, mut send: F)
    where
        F: FnMut(LogicCommand) -> bool,
    {
        for (document_id, doc_type) in embedded_docs(display).collect::<Vec<_>>() {
            match self.open.get_mut(&document_id) {
                // Back in view: cancel any pending close. Local, nothing to send.
                Some(pending) => *pending = None,
                None => {
                    if send(LogicCommand::OpenDocument {
                        document_id,
                        doc_type,
                    }) {
                        self.open.insert(document_id, None);
                    }
                }
            }
        }

        let gone: Vec<Id<Document>> = self
            .open
            .keys()
            .filter(|id| !references(display, id))
            .copied()
            .collect();
        for document_id in gone {
            // `gone` was read from `open`'s own keys, so the lookup always hits.
            let Some(&countdown) = self.open.get(&document_id) else {
                continue;
            };
            match countdown {
                // Deadline reached: close for real, if the queue takes it.
                Some(deadline) if now >= deadline => {
                    if send(LogicCommand::CloseDocument { document_id }) {
                        self.open.remove(&document_id);
                    }
                }
                // Counting down.
                Some(_) => {}
                // Just left the cull set: start the countdown.
                None => {
                    self.open
                        .insert(document_id, Some(now.after(EMBED_CLOSE_DEBOUNCE)));
                }
            }
        }
    }

    /// Close every child at once, with no debounce: the board itself is going
    /// away (a route change), so its embeds go with it. A child whose close
    /// `send` refuses stays in the set, so a caller that retries can still
    /// reclaim it (`TOILE-UI-339`).
    pub fn close_all<F>(&mut self, mut send: F)
    where
        F: FnMut(LogicCommand) -> bool,
    {
        self.open.retain(|document_id, _| {
            !send(LogicCommand::CloseDocument {
                document_id: *document_id,
            })
        });
    }

    /// Whether `document_id` currently has a session (open or closing).
    pub fn is_open(&self, document_id: &Id<Document>) -> bool {
        self.open.contains_key(document_id)
    }
}

/// Every nested document referenced by a `doc_embed` in the culled frame.
fn embedded_docs(display: &DisplayViewport) -> impl Iterator<Item = (Id<Document>, DocType)> + '_ {
    display.nodes.iter().filter_map(|node| match node {
        DisplayNode::Element(e) => match &e.geom {
            DisplayGeom::DocEmbed {
                document_id,
                doc_type,
                ..
            } => Some((*document_id, *doc_type)),
            _ => None,
        },
        _ => None,
    })
}

/// Whether the culled frame still references `document_id`.
fn references(display: &DisplayViewport, document_id: &Id<Document>) -> bool {
    embedded_docs(display).any(|(id, _)| &id == document_id)
}

/// The embed under a world point, if any: the topmost one whose bounds contain
/// it. Used to resolve a click to a focus target ("Input focus"). Mirrors
/// `hit::exact_hit`'s rule for this geometry (bounds in the local frame),
/// including the `locked` skip -- a locked embed is not interactive.
///
/// Both kinds, because the gesture is the same for both: a click enters, a drag
/// moves. What entering means differs: a nested document takes canvas events
/// through the board, while a web page takes DOM events directly from its
/// frame. Code downstream of this settles that difference.
pub fn embed_at(display: &DisplayViewport, world: Point) -> Option<&DisplayElement> {
    display
        .nodes
        .iter()
        .rev()
        .filter_map(|node| match node {
            DisplayNode::Element(e)
                if matches!(e.geom, DisplayGeom::DocEmbed { .. } | DisplayGeom::Embed(_)) =>
            {
                Some(e)
            }
            _ => None,
        })
        .find(|e| {
            e.locked == crate::message::LockState::Unlocked
                && e.bounds.contains(e.transform.inverse() * world)
        })
}

// -- Consent to load a web page (`TOILE-299` to `TOILE-305`) ----------------
// A frame that loads its page tells the site who watches the board, and when.
// So no frame loads until this user said so for that site. The decision is
// pure and lives here; the DOM prompt and the device store live in the shell.

/// The rule of a site a web page loads from: the host of a
/// [`WebAddress`], in lower case, with no port and no user part. A
/// `Validated<SiteHost>` keys the choice a user made for every page of that
/// site, on this device alone (`TOILE-301`). `Debug` prints its length alone:
/// the host names what the board holds.
pub enum SiteHost {}

/// Why a text is not a site.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteError {
    /// The text is empty, or holds a character no host holds.
    NoHost,
}

impl std::fmt::Display for SiteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("not a site")
    }
}

impl ambre_core::Rule for SiteHost {
    type Error = SiteError;

    fn admit(text: String) -> Result<String, SiteError> {
        let host = text.to_ascii_lowercase();
        let shaped = !host.is_empty()
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '[' | ']' | ':'));
        if shaped {
            Ok(host)
        } else {
            Err(SiteError::NoHost)
        }
    }
}

/// The site `url` loads from. `None` for an address with no host, which
/// the rule of [`WebAddress`] already refuses: a frame never reaches here
/// without one.
#[must_use]
pub fn site_of(url: &Validated<WebAddress>) -> Option<Validated<SiteHost>> {
    let rest = url.as_str().strip_prefix("https://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host_port = authority.rsplit('@').next()?;
    // An IPv6 literal keeps its brackets; any other host drops its port.
    let host = match host_port.strip_prefix('[') {
        Some(inner) => {
            let end = inner.find(']')?;
            host_port.get(..end + 2)?
        }
        None => host_port.split(':').next()?,
    };
    Validated::<SiteHost>::parse(host).ok()
}

/// What this user chose for every page of one site, on this device
/// (`TOILE-301`). The board never stores it and never sends it: a choice is
/// no part of the document, and a peer never learns it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SiteChoice {
    /// No choice yet: each embed of the site asks before it loads.
    #[default]
    Ask,
    /// Every page of the site loads once its embed shows.
    Always,
    /// No page of the site loads, and no embed of it asks.
    Never,
}

impl SiteChoice {
    /// The word the device store keeps, `None` for [`Self::Ask`]: the
    /// absence of a word is the default, so asking again clears the entry.
    #[must_use]
    pub fn stored(self) -> Option<&'static str> {
        match self {
            Self::Ask => None,
            Self::Always => Some("always"),
            Self::Never => Some("never"),
        }
    }

    /// The choice the device store holds. A missing, unreadable or unknown
    /// word reads as [`Self::Ask`], so a store that fails never loads a page
    /// (`TOILE-302`).
    #[must_use]
    pub fn from_stored(text: Option<&str>) -> Self {
        match text {
            Some("always") => Self::Always,
            Some("never") => Self::Never,
            _ => Self::Ask,
        }
    }
}

/// Whether the user asked to load one embed's page for this session alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LoadOnce {
    /// No such answer for this embed.
    #[default]
    NotGiven,
    /// The user pressed "Load once" on this embed.
    Given,
}

/// What the shell does for one visible web embed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameLoad {
    /// Mount the frame and point it at the page.
    Load,
    /// Mount no frame, and ask the user over the placeholder.
    Ask,
    /// Mount no frame, and say the site is refused on this device.
    Refused,
}

/// The decision for one embed, from the choice its site holds and the
/// answer its embed got this session (`TOILE-299`, `TOILE-300`). Only an
/// answer of the user loads a page: a pan that shows an embed never does.
#[must_use]
pub fn frame_load(choice: SiteChoice, once: LoadOnce) -> FrameLoad {
    match (choice, once) {
        (SiteChoice::Always, _) | (SiteChoice::Ask, LoadOnce::Given) => FrameLoad::Load,
        (SiteChoice::Ask, LoadOnce::NotGiven) => FrameLoad::Ask,
        (SiteChoice::Never, _) => FrameLoad::Refused,
    }
}

/// The unit tests of this module.
// -- Tests (host tier) -------------------------------------------------------
// Pure geometry + the session debounce. No GPU, no DOM: `ToileView` itself is
// not natively constructible, since it wants a `TextInput` and leptos signals.
// That is exactly why the decidable parts live here rather than inside it.
#[cfg(test)]
#[path = "embed_tests.rs"]
mod tests;

/// The unit tests of this module.
#[cfg(test)]
#[path = "embed_address_tests.rs"]
mod address_tests;

/// The unit tests of this module.
#[cfg(test)]
#[path = "embed_web_embed_tests.rs"]
mod web_embed_tests;

/// The unit tests of this module.
#[cfg(test)]
#[path = "embed_routing_tests.rs"]
mod routing_tests;

/// The unit tests of this module.
#[cfg(test)]
#[path = "embed_placement_tests.rs"]
mod placement_tests;

/// The unit tests of this module.
#[cfg(test)]
#[path = "embed_consent_tests.rs"]
mod consent_tests;
