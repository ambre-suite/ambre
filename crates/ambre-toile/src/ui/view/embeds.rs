//! The nested documents and web pages on the board (`toile-embeds`).

use super::*;

impl ToileView {
    // -- Nested document embeds (`toile-embeds`) --------------------

    /// The visible `doc_embed`s in screen space, for `FrameHost`
    /// (`toile-embeds`, "Render").
    /// It owns the child `AppView`s. It paints each one clipped to
    /// `screen_rect` over this view's content pass. For the focused one it maps
    /// canvas input into the child and calls the child's own `handle_input`.
    /// This view can do neither, because both need `AppView`, which it cannot
    /// name (ARCH P2).
    pub fn visible_embeds(&self) -> Vec<embed::VisibleEmbed> {
        embed::visible_embeds(&self.display, &self.cam, self.embed_focus.current())
    }

    /// The web `embed`s in screen space, for the shell to place its frames over
    /// (`TOILE-087`, `TOILE-088`). A web page is DOM, and the canvas has no way
    /// to hold one. The board paints its placeholder box and publishes where
    /// the page goes, exactly as it publishes its nested documents.
    pub fn visible_web_embeds(&self) -> Vec<embed::VisibleWebEmbed> {
        embed::visible_web_embeds(&self.display, &self.cam, self.embed_focus.current())
    }

    /// Map a screen point into the focused embed's child pixel space, if the
    /// focused element is still in the culled frame. `FrameHost` calls this to
    /// rewrite pointer coordinates before handing an event to the child.
    pub fn embed_to_child_space(&self, screen: Point) -> Option<Point> {
        let id = self.embed_focus.current()?;
        let elem = self.find_element(id)?;
        Some(embed::to_child_space(elem, &self.cam, screen))
    }

    /// The `doc_embed` element currently holding input focus
    /// (`toile-embeds`). `None` when the board itself has focus, or when the
    /// focused element is not an embed.
    ///
    /// The **element**, not the document it points at. Two embeds of one
    /// document are two child views, each sized to its own box. Only the one
    /// under the pointer may take the event (`TOILE-UI-097`).
    pub fn focused_child(&self) -> Option<Id<Element>> {
        let id = self.embed_focus.current()?;
        matches!(self.find_element(id)?.geom, DisplayGeom::DocEmbed { .. }).then(|| id.clone())
    }

    /// The child the last `handle_input` routed into, for `FrameHost` to forward
    /// the (coordinate-remapped) event to (`toile-embeds`, "Input
    /// focus"). Cleared at the start of every `handle_input`, so it reflects only
    /// the latest event.
    pub fn child_route(&self) -> Option<Id<Element>> {
        self.child_route.clone()
    }

    /// Whether `screen` lands inside the focused embed's (rotated) quad. Used to
    /// decide that a pointer event belongs to the child rather than the board.
    fn screen_in_focused_embed(&self, screen: Point, id: &Id<Element>) -> bool {
        let Some(e) = self.find_element(id) else {
            return false;
        };
        let world = self.cam.screen_to_world() * screen;
        e.bounds.contains(e.transform.inverse() * world)
    }

    /// Decide whether the just-arrived event belongs to the focused embed `id`,
    /// and so goes to the child instead of the board (`toile-embeds`, "Input
    /// focus"). A keystroke, a text run and a composition go to the child while
    /// it holds focus. `Escape` never does, because the board needs it to blur
    /// (see `handle_key`). A pointer event goes to the child only while the
    /// cursor is inside its quad. A click that lands outside still returns
    /// focus to the board.
    ///
    /// A wheel carries no position of its own, so the last pointer position
    /// binds it (`TOILE-UI-329`). Capturing it unconditionally left the board
    /// impossible to pan or zoom while any embed held focus. The wheel scrolled
    /// the child wherever the cursor was, and only a click outside gave the
    /// board its own navigation back.
    pub(super) fn route_to_child(&self, ev: &InputEvent, id: &Id<Element>) -> bool {
        embed::routes_to_child(ev, self.last_pointer, |p| {
            self.screen_in_focused_embed(p, id)
        })
    }

    /// A press landed at `world` / `screen`: arm a possible focus grant if it is
    /// over an unfocused `doc_embed`. Consumes nothing -- the board's own
    /// gesture proceeds regardless, and the release settles the grant.
    pub(super) fn arm_embed_press(&mut self, world: Point, screen: Point, mode: PressMode) {
        // Under `Shift` the click selects the embed and enters nothing.
        let hit = embed::embed_at(&self.display, world)
            .filter(|_| mode == PressMode::Replace)
            .map(|e| &e.id);
        self.embed_focus.on_press(hit, screen);
    }

    /// A release landed at `screen`: settle the armed press (a click focuses the
    /// embed, a release elsewhere returns focus to the board). The click that
    /// focuses does not reach the child (`toile-embeds`, "Input focus"). So
    /// entering a document never lands a stray edit on the first cell it
    /// happens to hit.
    pub(super) fn settle_embed_press(&mut self, screen: Point) {
        if self.embed_focus.on_release(screen) {
            self.needs_full = true;
        }
    }

    /// Return focus to the board (`Escape`, a document swap). Reports whether
    /// anything held focus.
    pub(super) fn blur_embed(&mut self) -> bool {
        let had = self.embed_focus.blur();
        if had {
            self.needs_full = true;
        }
        had
    }

    /// Open every `doc_embed` that entered the culled set and close those that
    /// have stayed out past the debounce (`toile-embeds`, "Opening the
    /// child"). Driven from `plan_repaint`, the one per-frame hook carrying the
    /// frame clock.
    pub(super) fn drive_embed_lifecycle(&mut self, now: Instant<PageLoad>) {
        // The session set records only what the queue actually took, so the
        // next frame offers a refused command again rather than losing it
        // (`TOILE-UI-338`, `TOILE-UI-339`). `fatal` is the one case that
        // reports success on a send nobody made. The view is tearing down and
        // no later frame will run, so retrying for ever would be the leak.
        let (outbox, fatal) = (&mut self.outbox, self.fatal);
        self.embed_sessions
            .sync(&self.display, now, |cmd| send_session(outbox, fatal, cmd));
        // Focus cannot outlive the element that held it. An embed a peer
        // deleted, or one scrolled far enough away to close, leaves the board
        // with nothing to route input into.
        let present: Vec<Id<Element>> = self
            .display
            .nodes
            .iter()
            .filter_map(|n| match n {
                DisplayNode::Element(e) => Some(e.id.clone()),
                _ => None,
            })
            .collect();
        if self.embed_focus.retain_if(|id| present.contains(id)) {
            self.needs_full = true;
        }
    }

    /// Close every child session this view opened (`toile-embeds`:
    /// "Closing the Toile closes every child immediately, no debounce").
    pub(super) fn close_all_embeds(&mut self) {
        let (outbox, fatal) = (&mut self.outbox, self.fatal);
        self.embed_sessions
            .close_all(|cmd| send_session(outbox, fatal, cmd));
        self.embed_focus.blur();
    }
}
