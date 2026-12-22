//! Presentation sequence + playback for [`ToileState`](super::ToileState)
//! (`toile-presentation`). A presentation is not a separate app: a frame is an
//! ordinary element and this side panel orders frames into a slide thread.
//!
//! The split that drives this module. The **sequence** (which frames, in what
//! order) is **CRDT**: a `LoroMovableList<Id<Frame>>` under a `presentation` map,
//! shared and convergent. The **playback** (which slide this viewer is on, focus
//! mode) is **local/ephemeral**: a plain field on `ToileState`, never in Loro and
//! never synced. This mirrors the durable-intent vs momentary-gesture split
//! already used for presence (`toile-presence`).

use ambre_core::hash::HashSet;
use ambre_core::index::{Len, Pos};

use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Element, Frame, Id, User};
use ambre_core::{Char, char_len};
use loro::{LoroDoc, LoroMovableList, LoroText, LoroValue};

use kurbo::Rect;

#[cfg(feature = "pdf")]
use crate::logic::interop::{DeckPages, PageSize, PdfPage, PdfPagePlan};
#[cfg(feature = "pdf")]
use crate::ui::viewport::{FIT_PAD, ViewportTransform};

use crate::logic::command::{
    Broadcast, DeckFrame, DeckView, PlaybackState, PresencePayload, PresentFocus, PresentMode,
    Slide, SlideChange, SlidePosition, TextDelta, ToileError, ToileEvent, ToileOutcome,
};
use crate::logic::document::values::{ElementKind, NodeId};
use crate::logic::text_merge::{Merge, merge_edits};

use super::codec::has_type;
use super::codec::str_of;
use super::names::{ConfigKey, ElementKey, Fields, Root, config};
use super::{ToileState, write_edits};
use ambre_core::{FracMs, TimeSpan};

/// The slide transition length a fresh board is seeded with.
/// The deck's `transition_ms` register carries an editable value over it, and a
/// register holding anything else reads as this (`TOILE-FEAT-028`).
pub const DEFAULT_TRANSITION: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(300.0);

impl ToileState {
    // -- sequence (CRDT,) -------------------------------------------------

    /// Replace the shared slide sequence with `order`. Repeated frame ids are
    /// de-duplicated (idempotent membership). A dangling Id<Frame> is left in the
    /// list and skipped at derivation like a dangling connector, so no
    /// frame-existence check happens here. CRDT and undoable: one `doc.commit()`
    /// is one undo item. The local playback cursor is clamped to the new deck
    /// length.
    pub(super) fn set_slide_order(&mut self, order: &[Id<Frame>]) -> ToileOutcome {
        // De-duplicate, keeping first occurrence (idempotent membership).
        let mut target: Vec<&Id<Frame>> = Vec::new();
        for id in order {
            if !target.contains(&id) {
                target.push(id);
            }
        }

        let list = self.order_list();
        // Skip a no-op set so an unchanged order produces neither a commit nor a
        // delta (it would otherwise be a spurious undo item).
        let current = slide_order_of(&list);
        if current.len() == target.len() && current.iter().zip(&target).all(|(a, b)| a == *b) {
            return ToileOutcome::display_only(Vec::new());
        }
        // Clear then re-push: LoroMovableList merges concurrent replacements, and
        // the deck is small enough that a full rewrite is cheaper than diffing.
        if let LoroValue::List(items) = list.get_deep_value()
            && !items.is_empty()
        {
            let _ = list.delete(0, items.len());
        }
        for id in &target {
            let _ = list.push(id.as_str());
        }
        self.doc.commit();

        // Clamp the local cursor to the new deck length (empty deck -> 0).
        self.playback.active = self.playback.active.within(Len::of(target.len()));
        self.emit_with_update(vec![ToileEvent::DeckChanged])
    }

    /// The board's frames for the deck panel (`TOILE-FEAT-026`): the deck in
    /// playback order, then every other frame in paint order. A pure read -- no
    /// commit, no delta, no undo item.
    ///
    /// A slide naming a frame the board no longer holds is dropped here as well
    /// as at deletion (`TOILE-FEAT-027`). A deck merged from a peer that
    /// deleted a frame concurrently then still lists only frames the panel can
    /// show.
    pub(super) fn read_deck(&self) -> ToileOutcome {
        let deck = self.slide_order();
        let slides: Vec<DeckFrame> = deck
            .iter()
            .filter(|id| self.is_frame(&Id::<Element>::from((*id).clone())))
            .map(|id| self.deck_frame(id))
            .collect();
        let off_deck: Vec<DeckFrame> = self
            .layer_order()
            .iter()
            .filter_map(|node| match node {
                NodeId::Element(id) => self.frame(id),
                NodeId::Connector(_) => None,
            })
            .filter(|frame| !deck.contains(frame))
            .map(|frame| self.deck_frame(&frame))
            .collect();
        let show = if slides.is_empty() {
            self.show_order()
                .iter()
                .map(|f| self.deck_frame(f))
                .collect()
        } else {
            slides.clone()
        };
        ToileOutcome::display_only(vec![ToileEvent::DeckData(Box::new(DeckView {
            slides,
            off_deck,
            show,
        }))])
    }

    /// Whether `id` still names a frame on the board.
    pub(super) fn is_frame(&self, id: &Id<Element>) -> bool {
        self.element_map(id)
            .is_some_and(|em| has_type(&em, ElementKind::Frame))
    }

    /// The frame `id` names, or `None` when no element carries `id` or the
    /// element is not a frame. The one checked conversion from an element id
    /// to a frame id. `Id::<Frame>::from_text` decodes a stored text, and the
    /// engine checks the kind again where that id lands.
    pub fn frame(&self, id: &Id<Element>) -> Option<Id<Frame>> {
        self.is_frame(id)
            .then(|| Id::<Frame>::from_text(id.as_str().to_owned()))
    }

    /// One deck row: the frame's id, its title, empty until it is named, and
    /// how many elements it holds.
    fn deck_frame(&self, id: &Id<Frame>) -> DeckFrame {
        let element: Id<Element> = id.clone().into();
        let name = self
            .element_map(&element)
            .and_then(|em| str_of(&em, ElementKey::Name))
            .unwrap_or_default();
        DeckFrame {
            id: id.clone(),
            name,
            items: ambre_core::Count::<crate::message::Elements>::of(
                self.children_of(&element).len(),
            ),
        }
    }

    /// The shared slide sequence, in playback order. Empty if no deck exists.
    /// Test / integration accessor.
    pub fn slide_order(&self) -> Vec<Id<Frame>> {
        slide_order_of(&self.order_list())
    }

    // -- playback (local,) ------------------------------------------------

    /// Step to the next slide, saturating at the last. Local only. A
    /// manual navigation takes control: any active follow is cleared first
    /// ("Follow presenter"). Broadcasts the new position when broadcasting.
    pub(super) fn next_slide(&mut self) -> ToileOutcome {
        let old = self.playback.active;
        let next = old.next();
        if next < self.slide_len().as_end() {
            self.playback.active = next;
        }
        self.manual_nav_outcome(old)
    }

    /// Step to the previous slide, saturating at the first. Local only.
    /// Takes control (clears any follow) and broadcasts, like [`next_slide`].
    pub(super) fn prev_slide(&mut self) -> ToileOutcome {
        let old = self.playback.active;
        self.playback.active = old.prev().unwrap_or(Pos::<Slide>::ZERO);
        self.manual_nav_outcome(old)
    }

    /// Jump to `idx`, clamped to the deck length. Local only. Takes
    /// control (clears any follow) and broadcasts, like [`next_slide`].
    pub(super) fn goto_slide(&mut self, idx: Pos<Slide>) -> ToileOutcome {
        let old = self.playback.active;
        self.playback.active = idx.within(self.slide_len());
        self.manual_nav_outcome(old)
    }

    /// Build the outcome for a manual navigation from `old` to the just-updated
    /// `playback.active`. Emit the `SlideChanged` glide, clear any active
    /// follow first ("take control", prepending `FollowingChanged(None)`), and
    /// attach a broadcast sample when broadcasting.
    fn manual_nav_outcome(&mut self, old: Pos<Slide>) -> ToileOutcome {
        let mut display = Vec::new();
        if self.following.is_some() {
            self.following = None;
            display.push(ToileEvent::FollowingChanged(None));
        }
        let change = self.slide_change(Some(old), self.playback.active);
        display.push(ToileEvent::SlideChanged(Box::new(change)));
        ToileOutcome::display_and_ephemeral(display, self.slide_broadcast_sample())
    }

    /// Enter presentation (focus) mode, resetting to the first slide.
    /// Local only. Broadcasts slide 0 when already broadcasting.
    ///
    /// A board with no frame has nothing to show, and the entry is refused
    /// (`TOILE-FEAT-118`). The show is live from its first slide: entering
    /// starts the broadcast, which the Live switch stops (`TOILE-FEAT-119`).
    /// A show the Present menu set private before it starts with none
    /// (`TOILE-UI-494`).
    pub(super) fn enter_present(&mut self, focus: PresentFocus) -> ToileOutcome {
        self.enter_present_on(focus, Pos::<Slide>::ZERO)
    }

    /// Enter the show on the slide of the frame `frame` names, or on the
    /// first slide when it names no frame of the show (`TOILE-UI-468`).
    pub(super) fn enter_present_at(&mut self, frame: &Id<Element>) -> ToileOutcome {
        let start = self
            .frame(frame)
            .and_then(|f| self.show_order().iter().position(|s| *s == f))
            .map_or(Pos::<Slide>::ZERO, Pos::<Slide>::from_usize);
        self.enter_present_on(PresentFocus::Focus, start)
    }

    /// Enter the show on `start`, a slide inside the deck.
    fn enter_present_on(&mut self, focus: PresentFocus, start: Pos<Slide>) -> ToileOutcome {
        if self.slide_len().is_zero() {
            return ToileOutcome::display_only(vec![ToileEvent::Error(
                ToileError::NoFrameToPresent,
            )]);
        }
        let was = self.broadcasting;
        self.broadcasting = self.live_start;
        self.present = PresentMode::Presenting;
        self.playback.focus = focus;
        let start = start.within(self.slide_len());
        self.playback.active = start;
        // No source frame on entry: `from` is empty so the slide fades in.
        let change = self.slide_change(None, start);
        let mut display = vec![
            ToileEvent::PresentModeChanged(PresentMode::Presenting),
            ToileEvent::SlideChanged(Box::new(change)),
        ];
        if was != self.broadcasting {
            display.push(ToileEvent::PresentBroadcastChanged(self.broadcasting));
        }
        // A broadcast the private start ends says so on the wire, as the
        // switch does (`TOILE-UI-315`).
        let ephemeral = if self.broadcasting.is_on() {
            self.slide_broadcast_sample()
        } else if was.is_on() {
            silent_presence_frame()
        } else {
            None
        };
        ToileOutcome::display_and_ephemeral(display, ephemeral)
    }

    /// Choose whether the next show starts live (`TOILE-UI-494`). A choice
    /// made before the show sends nothing. A show in progress keeps its own
    /// broadcast, which the switch of the control bar drives.
    pub(super) fn set_live_start(&mut self, live: Broadcast) -> ToileOutcome {
        self.live_start = live;
        ToileOutcome::display_only(vec![ToileEvent::LiveStartChanged(live)])
    }

    /// Postcard-encode a presence sample carrying the current active slide
    /// index, but only when broadcasting is on ("Follow presenter"). The
    /// sample carries `present_slide: Some(active)` and no cursor / selection. It
    /// transiently clears this presenter's cursor halo on followers until the
    /// next cursor sample, which is acceptable (presenters emit cursor / laser
    /// continuously). `None` when not broadcasting or on an encode failure.
    fn slide_broadcast_sample(&self) -> Option<ambre_core::Payload<ambre_core::EphemeralBytes>> {
        if !self.broadcasting.is_on() {
            return None;
        }
        let payload = PresencePayload {
            present_slide: Some(self.playback.active),
            ..Default::default()
        };
        match postcard::to_allocvec(&payload) {
            Ok(bytes) => Some(ambre_core::Payload::<ambre_core::EphemeralBytes>::new(
                bytes,
            )),
            Err(e) => {
                tracing::warn!("Toile: slide broadcast encode failed: {e}");
                None
            }
        }
    }

    /// Toggle whether this viewer broadcasts its playback position. Local
    /// role only, no CRDT delta. When turning on while in present mode, the
    /// current slide is broadcast immediately so followers snap without waiting
    /// for the next navigation.
    /// Turning it off broadcasts one last sample carrying no slide. The peers
    /// then stop offering this viewer to follow at once, rather than at the
    /// presence timeout (`TOILE-UI-315`).
    pub(super) fn set_present_broadcast(&mut self, wanted: Broadcast) -> ToileOutcome {
        let was = self.broadcasting;
        self.broadcasting = wanted;
        let ephemeral = if wanted.is_on() {
            self.slide_broadcast_sample()
        } else if was.is_on() {
            silent_presence_frame()
        } else {
            None
        };
        ToileOutcome::display_and_ephemeral(
            vec![ToileEvent::PresentBroadcastChanged(wanted)],
            ephemeral,
        )
    }

    /// Follow the presenter `who` (or stop with `None`), a local role only. No CRDT
    /// delta. If `Some(u)` and a broadcast slide from `u` is already known, snap to
    /// it at once (glide via `SlideChanged`). Otherwise the follower snaps on the
    /// next inbound sample.
    pub(super) fn follow_presenter(&mut self, who: Option<Id<User>>) -> ToileOutcome {
        self.following = who;
        let mut display = vec![ToileEvent::FollowingChanged(who)];
        // Follow from outside the show enters it, on the presenter's slide
        // (`TOILE-UI-484`). The follower's own broadcast stays as it was: a
        // follower is no presenter to follow.
        let entering =
            who.is_some() && !self.present.is_presenting() && !self.slide_len().is_zero();
        if entering {
            self.present = PresentMode::Presenting;
            display.push(ToileEvent::PresentModeChanged(PresentMode::Presenting));
        }
        if let Some(u) = who {
            let old = self.playback.active;
            let target = self
                .peer_presence(&u)
                .and_then(|p| p.present_slide)
                .unwrap_or(old);
            let clamped = target.within(self.slide_len());
            if entering || clamped != old {
                self.playback.active = clamped;
                let from = (!entering).then_some(old);
                display.push(ToileEvent::SlideChanged(Box::new(
                    self.slide_change(from, clamped),
                )));
            }
        }
        ToileOutcome::display_only(display)
    }

    /// Build the [`SlideChange`] payload for a transition from `from_idx` (absent
    /// on `EnterPresent`) to `to_idx`. That is the two frame snapshots the Smart
    /// Animate solver tweens, plus the target frame's world rect the camera fits.
    /// An out-of-range or dangling index yields an empty snapshot / `None` rect,
    /// so a missing frame degrades to a plain fade rather than a panic.
    pub(super) fn slide_change(
        &self,
        from_idx: Option<Pos<Slide>>,
        to_idx: Pos<Slide>,
    ) -> SlideChange {
        let order = self.show_order();
        let slide = |i: Pos<Slide>| i.to_index().and_then(|i| order.get(i));
        let snap = |i: Pos<Slide>| {
            slide(i)
                .map(|f| self.frame_snapshot(&f.clone().into()))
                .unwrap_or_default()
        };
        let frame = slide(to_idx).cloned();
        SlideChange {
            position: SlidePosition::new(to_idx, Len::<Slide>::of(order.len())),
            from: from_idx.map(snap).unwrap_or_default(),
            to: snap(to_idx),
            to_rect: slide(to_idx).and_then(|f| self.element_rect(&f.clone().into())),
            // A slide with no notes shows none.
            notes: frame
                .as_ref()
                .and_then(|f| self.notes(f))
                .unwrap_or_default(),
            frame,
            transition: self.transition(),
            deck: order
                .iter()
                .map(|f| self.element_rect(&f.clone().into()))
                .collect(),
        }
    }

    /// Write the deck's transition length, for a test that needs a board
    /// configured otherwise. No command writes this register yet: the surface
    /// that would edit it is not built (this spec section 6).
    #[cfg(test)]
    pub(crate) fn set_transition_ms_for_test(&mut self, ms: f64) {
        let _ = config(&self.doc).insert(ConfigKey::TransitionMs, ms);
        self.doc.commit();
    }

    /// The deck's own transition length, in milliseconds (`TOILE-FEAT-028`).
    ///
    /// A config the board does not carry reads as the default. So does a value
    /// that is not a plain length. A negative or absurd one would make every
    /// slide change instant or unending, on a register any peer can write.
    pub(super) fn transition(&self) -> std::time::Duration {
        // The read keeps the value within `0..=10_000` ms, finite.
        std::time::Duration::from_secs_f64(self.transition_length().get() / 1000.0)
    }

    /// The `transition_ms` register as the document holds it, or the default
    /// (see [`Self::transition`]).
    pub(super) fn transition_length(&self) -> TimeSpan<FracMs> {
        const MAX_TRANSITION: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(10_000.0);
        config(&self.doc)
            .value(ConfigKey::TransitionMs)
            .and_then(|v| match v {
                LoroValue::Double(ms) => Some(ms),
                LoroValue::I64(ms) => Some(ms as f64),
                _ => None,
            })
            .map(TimeSpan::<FracMs>::new)
            .filter(|ms| ms.is_finite() && (TimeSpan::<FracMs>::ZERO..=MAX_TRANSITION).contains(ms))
            .unwrap_or(DEFAULT_TRANSITION)
    }

    /// Leave presentation mode. Local only. Broadcasting is turned off on
    /// exit (a viewer no longer presenting has no position to share), and a
    /// follow ends with the show.
    pub(super) fn exit_present(&mut self) -> ToileOutcome {
        self.present = PresentMode::Editing;
        let mut display = vec![ToileEvent::PresentModeChanged(PresentMode::Editing)];
        // A follower who leaves the show stops following, or the next slide
        // of the presenter would move a board being edited.
        if self.following.take().is_some() {
            display.push(ToileEvent::FollowingChanged(None));
        }
        if !self.broadcasting.is_on() {
            return ToileOutcome::display_only(display);
        }
        self.broadcasting = Broadcast::Private;
        display.push(ToileEvent::PresentBroadcastChanged(Broadcast::Private));
        // Say so on the wire too: a presenter who left the mode is no longer
        // one to follow (`TOILE-UI-315`).
        ToileOutcome::display_and_ephemeral(display, silent_presence_frame())
    }

    /// Number of slides the show plays (`0` on a board with no frame). Local
    /// read.
    pub(super) fn slide_len(&self) -> Len<Slide> {
        Len::<Slide>::of(self.show_order().len())
    }

    /// The deck a show plays: the written order when it names a slide, and
    /// otherwise every frame of the board in reading order (`TOILE-FEAT-117`).
    /// The reading order is derived on each read and never written, so
    /// presenting an unordered board leaves no undo item.
    pub(super) fn show_order(&self) -> Vec<Id<Frame>> {
        let written = self.slide_order();
        if !written.is_empty() {
            return written;
        }
        let mut frames: Vec<(Rect, Id<Frame>)> = self
            .layer_order()
            .iter()
            .filter_map(|node| match node {
                NodeId::Element(id) => Some((self.element_rect(id)?, self.frame(id)?)),
                NodeId::Connector(_) => None,
            })
            .collect();
        // Top to bottom by the top edge, then left to right: the order a page
        // is read in. `total_cmp` keeps a stored NaN from breaking the sort.
        frames.sort_by(|(a, _), (b, _)| a.y0.total_cmp(&b.y0).then(a.x0.total_cmp(&b.x0)));
        frames.into_iter().map(|(_, frame)| frame).collect()
    }

    /// Current playback state: the mode, then the slide and the focus.
    /// Test accessor.
    pub fn playback(&self) -> (PresentMode, PlaybackState) {
        (self.present, self.playback)
    }

    // -- speaker notes (CRDT,) --------------------------------------------

    /// Apply a char-CRDT splice to a frame's collaborative speaker notes. Notes
    /// are a `LoroText` in the frame element's payload, seeded lazily on the first
    /// edit (like the deck's `order` list). The splice indices are clamped to the
    /// current length, so an out-of-range editor edit is bounded rather than
    /// rejected. CRDT and undoable: one `doc.commit()` is one undo item. A missing
    /// element or a non-frame element (no `children` field) is a rejected no-op,
    /// mirroring `set_text`'s kind guard.
    ///
    /// The splice is measured against `base`, the note the panel held. When the
    /// stored note is still `base`, the splice applies as sent. Otherwise a peer
    /// wrote meanwhile: the typed note is merged into the stored one, and the
    /// panel is told the merged note (`TOILE-FEAT-088`).
    pub(super) fn edit_notes(
        &mut self,
        frame: &Id<Frame>,
        base: &str,
        delta: &TextDelta,
    ) -> ToileOutcome {
        let element = Id::<Element>::from(frame.clone());
        let Some(em) = self.element_map(&element) else {
            return self.err_no_element(&element);
        };
        // Only a frame carries notes; `children` is seeded at frame birth.
        if em.get(ElementKey::Children).is_none() {
            return ToileOutcome::display_only(vec![ToileEvent::Error(
                ToileError::ContentKindMismatch,
            )]);
        }
        // Skip a pure no-op so an empty delta produces neither a commit nor an
        // undo item.
        if delta.delete.is_zero() && delta.insert.is_empty() {
            return ToileOutcome::display_only(Vec::new());
        }
        let Some(text) = notes_text_or_seed(&em) else {
            return ToileOutcome::display_only(Vec::new());
        };
        let stored = text.to_string();
        if stored != base {
            let typed = splice(base, delta);
            let Merge {
                text: merged,
                edits,
            } = merge_edits(base, &stored, &typed);
            if edits.is_empty() {
                return ToileOutcome::display_only(Vec::new());
            }
            let _ = write_edits(&text, &edits);
            self.doc.commit();
            // The panel shows `typed`, and the note is now `merged`.
            let told = (merged != typed).then(|| ToileEvent::NotesChanged {
                frame: frame.clone(),
                notes: merged,
            });
            return self.emit_with_update(told.into_iter().collect());
        }
        // Clamp to the current length: `at` and the deletion span never run past
        // the end of the buffer.
        let (at, del) = delta.clamped(Len::<Char>::of(text.len_unicode()));
        if !del.is_zero() {
            let _ = text.delete(at.to_usize(), del.to_usize());
        }
        if !delta.insert.is_empty() {
            let _ = text.insert(at.to_usize(), &delta.insert);
        }
        self.doc.commit();
        self.emit_with_update(Vec::new())
    }

    /// Watch the notes of the frame `id` names, and answer with them
    /// (`TOILE-UI-491`). An id that names no frame, or `None`, watches nothing.
    pub(super) fn watch_notes(&mut self, id: Option<&Id<Element>>) -> ToileOutcome {
        self.watched_notes = id.and_then(|id| self.frame(id));
        let told = self.watched_notes.clone().map(|frame| {
            let notes = self.notes(&frame).unwrap_or_default();
            ToileEvent::NotesChanged { frame, notes }
        });
        ToileOutcome::display_only(told.into_iter().collect())
    }

    /// The current speaker notes of `frame` as a plain string, `None` when the
    /// frame has no notes yet or does not exist.
    pub fn notes(&self, frame: &Id<Frame>) -> Option<String> {
        self.element_map(&frame.clone().into())
            .and_then(|em| em.get(ElementKey::Notes))
            .and_then(|v| v.into_container().ok())
            .and_then(|c| c.into_text().ok())
            .map(|t| t.to_string())
    }

    // -- PDF export pages (toile-pdf-export) ----------------------------

    /// Build one [`PdfPage`] per presentation slide for an export at `page` size
    /// (`toile-pdf-export`). Each page's camera fits the frame's world rect into
    /// the page with the same `FIT_PAD` the on-screen present glide uses
    /// (`ui::view`). The page is clipped to that frame rect, so the PDF matches
    /// what the audience sees.
    ///
    /// A dangling `Id<Frame>` (present in the deck but with no element) is
    /// skipped like a dangling connector. An empty deck
    /// falls back to a single, unclipped page fitted to the whole board content.
    /// A board with no content at all yields no pages, and the caller's
    /// [`export_pdf`](crate::logic::interop::export_pdf) reports
    /// [`Empty`](crate::logic::interop::PdfExportError::Empty). Read-only: every
    /// page is derived through `derive_viewport_at`
    /// without touching `self.viewport`.
    #[cfg(feature = "pdf")]
    pub fn pdf_pages(&self, page: PageSize) -> Vec<PdfPage> {
        self.pdf_page_plans(page)
            .into_iter()
            .map(|plan| self.derive_pdf_page(plan))
            .collect()
    }

    /// The frame of each page of an export at `page` size, in deck order: the
    /// camera and the clip of [`pdf_pages`](Self::pdf_pages), with no content
    /// derived.
    #[cfg(feature = "pdf")]
    pub(crate) fn pdf_page_plans(&self, page: PageSize) -> Vec<PdfPagePlan> {
        match self.deck_pages(page) {
            DeckPages::Planned(plans) => plans,
            DeckPages::Slides(slides) => slides
                .iter()
                .filter_map(|frame| self.slide_plan(frame, page))
                .collect(),
        }
    }

    /// The pages of a deck export, framed no further than the request needs
    /// (`TOILE-IO-099`). Each slide whose frame the board holds is one page,
    /// read off the deck and the bounds cache: no element is read. An empty
    /// deck falls back to one unclipped page framing the whole board. A
    /// board with no content at all yields no page.
    #[cfg(feature = "pdf")]
    pub(crate) fn deck_pages(&self, page: PageSize) -> DeckPages {
        // A dangling `Id<Frame>` is skipped like a dangling connector. Every
        // frame has bounds, so the cache answers without the element map.
        let slides: Vec<Id<Element>> = self
            .slide_order()
            .into_iter()
            .map(Id::<Element>::from)
            .filter(|frame| self.bounds.contains_key(frame))
            .collect();
        if slides.is_empty() {
            return DeckPages::Planned(
                self.content_bounds()
                    .map(|bounds| PdfPagePlan {
                        camera: fit_page(bounds, page),
                        clip: None,
                    })
                    .into_iter()
                    .collect(),
            );
        }
        DeckPages::Slides(slides)
    }

    /// The page that frames slide `frame` at `page` size, clipped to the
    /// frame's rect. `None` when the board holds no such frame.
    #[cfg(feature = "pdf")]
    pub(crate) fn slide_plan(&self, frame: &Id<Element>, page: PageSize) -> Option<PdfPagePlan> {
        let rect = self.element_rect(frame)?;
        Some(PdfPagePlan {
            camera: fit_page(rect, page),
            clip: Some(rect),
        })
    }

    /// The page `plan` frames, its content derived from this board now.
    #[cfg(feature = "pdf")]
    pub(crate) fn derive_pdf_page(&self, plan: PdfPagePlan) -> PdfPage {
        PdfPage {
            viewport: self.derive_viewport_at(plan.camera.to_bus_viewport()),
            camera: plan.camera,
            clip: plan.clip,
        }
    }

    /// The address of each picture the pages `plans` frame draw, each once
    /// and sorted. It reads the image elements alone and derives no page
    /// (`TOILE-IO-099`, `TOILE-IO-100`).
    #[cfg(feature = "pdf")]
    pub(crate) fn pictures_of_plans(
        &self,
        plans: &[PdfPagePlan],
    ) -> Vec<ambre_core::Validated<ambre_core::ContentHash>> {
        self.pictures_at(plans.iter().map(|plan| plan.camera.to_bus_viewport()))
    }

    /// The address of each picture the pages `pages` frame at `page` size
    /// draw, each once and sorted. A board with no picture reads no frame:
    /// the request of its export then costs nothing per slide
    /// (`TOILE-IO-099`).
    #[cfg(feature = "pdf")]
    pub(crate) fn pictures_of_pages(
        &self,
        pages: &DeckPages,
        page: PageSize,
    ) -> Vec<ambre_core::Validated<ambre_core::ContentHash>> {
        if self.pictures.is_empty() {
            return Vec::new();
        }
        match pages {
            DeckPages::Planned(plans) => self.pictures_of_plans(plans),
            DeckPages::Slides(slides) => self.pictures_of_plans(
                &slides
                    .iter()
                    .filter_map(|frame| self.slide_plan(frame, page))
                    .collect::<Vec<_>>(),
            ),
        }
    }

    /// The page a PNG export of `scope` rasterizes (`toile-import-export`).
    /// It shows the whole board with a margin, unclipped. Or it shows one
    /// frame clipped to its rect, as a page of the deck is (`TOILE-IO-030`).
    /// Read-only, like
    /// [`pdf_pages`](Self::pdf_pages).
    ///
    /// # Errors
    ///
    /// [`PngExportError::Empty`] for a board with no element, and
    /// [`PngExportError::NoFrame`] for an id that names no frame.
    ///
    /// [`PngExportError::Empty`]: crate::logic::interop::PngExportError::Empty
    /// [`PngExportError::NoFrame`]: crate::logic::interop::PngExportError::NoFrame
    #[cfg(feature = "pdf")]
    pub fn png_page(
        &self,
        scope: &crate::message::PngScope,
    ) -> Result<crate::logic::interop::PngPage, crate::logic::interop::PngExportError> {
        self.png_page_within(scope, ambre_convert::RASTER_EDGE)
    }

    /// The page of [`png_page`](Self::png_page), its longest edge at most
    /// `edge` pixels: a picture of a slide asks for less than an export.
    #[cfg(feature = "pdf")]
    pub(super) fn png_page_within(
        &self,
        scope: &crate::message::PngScope,
        edge: ambre_core::Px<ambre_core::Image>,
    ) -> Result<crate::logic::interop::PngPage, crate::logic::interop::PngExportError> {
        use crate::logic::interop::{PngExportError, board_region, png_page};
        let (region, clip) = match scope {
            crate::message::PngScope::Board => {
                let content = self.content_bounds().ok_or(PngExportError::Empty)?;
                (board_region(content), None)
            }
            crate::message::PngScope::Frame(id) => {
                if !self.is_frame(id) {
                    return Err(PngExportError::NoFrame);
                }
                let rect = self.element_rect(id).ok_or(PngExportError::NoFrame)?;
                (rect, Some(rect))
            }
        };
        let empty = match scope {
            crate::message::PngScope::Board => PngExportError::Empty,
            crate::message::PngScope::Frame(_) => PngExportError::NoFrame,
        };
        png_page(region, clip, edge).ok_or(empty)
    }

    /// The union AABB of every element's world bounds, or `None` if the board
    /// holds no element. Frames the empty-deck PDF fallback page.
    #[cfg(feature = "pdf")]
    fn content_bounds(&self) -> Option<Rect> {
        self.bounds.values().copied().reduce(|acc, r| acc.union(r))
    }

    /// Drop every slide whose frame is in `deleted` (`TOILE-FEAT-027`), without
    /// committing. The caller owns the commit, so a deletion and the deck it
    /// prunes are one undo item and can never be seen apart.
    ///
    /// A deletion naming no slide writes nothing: deleting a note must leave
    /// the deck untouched, and an empty deck has nothing to prune.
    pub(super) fn drop_slides(&mut self, deleted: &HashSet<&Id<Element>>) -> bool {
        let list = self.order_list();
        let before = slide_order_of(&list);
        if before.is_empty() {
            return false;
        }
        let kept: Vec<&Id<Frame>> = before
            .iter()
            .filter(|id| !deleted.contains(&Id::<Element>::from((*id).clone())))
            .collect();
        if kept.len() == before.len() {
            return false;
        }
        if let LoroValue::List(items) = list.get_deep_value()
            && !items.is_empty()
        {
            let _ = list.delete(0, items.len());
        }
        for id in &kept {
            let _ = list.push(id.as_str());
        }
        // Clamp this viewer's cursor, as a shorter deck does anywhere else.
        self.playback.active = self.playback.active.within(Len::of(kept.len()));
        true
    }

    /// Append `frames` to the end of the deck and seed the notes of each,
    /// without committing: the import's own pass (`TOILE-IO-147`). A frame
    /// the deck already holds keeps its place.
    pub(super) fn append_slides_inner(&mut self, frames: &[(Id<Frame>, &str)]) {
        let list = self.order_list();
        let current = slide_order_of(&list);
        for (frame, notes) in frames {
            if !current.contains(frame) {
                let _ = list.push(frame.as_str());
            }
            if notes.is_empty() {
                continue;
            }
            if let Some(text) = self
                .element_map(&Id::<Element>::from(frame.clone()))
                .as_ref()
                .and_then(notes_text_or_seed)
            {
                let _ = text.insert(0, notes);
            }
        }
    }

    // -- container helpers -----------------------------------------------------

    /// The slide sequence: a root container, so it exists in every peer's
    /// document from the start and is created by nobody (`TOILE-029`).
    fn order_list(&self) -> LoroMovableList {
        self.doc.get_movable_list(Root::PresentationOrder.as_str())
    }
}

/// A presence sample carrying no slide: what a viewer sends when it stops
/// broadcasting (`TOILE-UI-315`). The peers read the whole live set, so a
/// sample naming no slide is what drops this viewer from the presenters.
fn silent_presence_frame() -> Option<ambre_core::Payload<ambre_core::EphemeralBytes>> {
    match postcard::to_allocvec(&PresencePayload::default()) {
        Ok(bytes) => Some(ambre_core::Payload::<ambre_core::EphemeralBytes>::new(
            bytes,
        )),
        Err(e) => {
            tracing::warn!("Toile: the end-of-broadcast frame failed to encode: {e}");
            None
        }
    }
}

/// Write the presentation defaults into the config root map (`TOILE-029`).
///
/// Called from board construction. The map is a root container, so this
/// writes registers into a container every peer already addresses, never a
/// container of its own.
pub(super) fn seed_presentation_config(doc: &LoroDoc) {
    let cfg = config(doc);
    if cfg.get(ConfigKey::TransitionMs).is_none() {
        let _ = cfg.insert(ConfigKey::TransitionMs, DEFAULT_TRANSITION.get());
        let _ = cfg.insert(ConfigKey::Autoplay, false);
        let _ = cfg.insert(ConfigKey::Loop, false);
    }
}

/// `base` with `delta` applied, its offsets clamped to `base` the way the
/// handler clamps them to the stored note.
fn splice(base: &str, delta: &TextDelta) -> String {
    let (at, del) = delta.clamped(char_len(base));
    let mut out: String = base.chars().take(at.to_usize()).collect();
    out.push_str(&delta.insert);
    out.extend(base.chars().skip((at + del).to_usize()));
    out
}

/// The frame's `notes` LoroText, seeding an empty one on first use. The
/// `em` map is already known to be a frame (checked by the caller). `None`
/// when the map holds no text and refuses a new one, and the edit is dropped.
fn notes_text_or_seed(em: &Fields<ElementKey>) -> Option<LoroText> {
    if let Some(text) = em
        .get(ElementKey::Notes)
        .and_then(|v| v.into_container().ok())
        .and_then(|c| c.into_text().ok())
    {
        return Some(text);
    }
    em.insert_container(ElementKey::Notes, LoroText::new()).ok()
}

/// Read the slide order's frame ids, in order.
/// The camera that frames `rect` into a page of `page` size, padded like
/// the live present glide so the slide never touches the page edge.
#[cfg(feature = "pdf")]
fn fit_page(rect: Rect, page: PageSize) -> ViewportTransform {
    let mut cam = ViewportTransform::new(ambre_draw::Size::new(
        f64::from(page.width.get()),
        f64::from(page.height.get()),
    ));
    cam.fit_bounds(rect, FIT_PAD);
    cam
}

fn slide_order_of(list: &LoroMovableList) -> Vec<Id<Frame>> {
    let mut out = Vec::new();
    if let LoroValue::List(items) = list.get_deep_value() {
        for v in items.iter() {
            if let LoroValue::String(s) = v {
                out.push(Id::<Frame>::from_text(s.to_string()));
            }
        }
    }
    out
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "presentation_frame_tests.rs"]
mod frame_tests;

/// The unit tests of this module.
#[cfg(test)]
#[cfg(feature = "pdf")]
#[path = "presentation_pdf_tests.rs"]
mod pdf_tests;
