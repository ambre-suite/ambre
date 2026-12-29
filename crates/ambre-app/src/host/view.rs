//! The closed registry of views over the document types, and the handle the
//! router swaps the active document through.

use super::dom::{TouchPhase, composer_margins, desktop};
use std::rc::Rc;

use parley::FontContext;

use crate::host::MurmureView;
use crate::host::ProseView;
use crate::host::THREAD_CANVAS;
use crate::input_gate::Typed;
use ambre_bus::PasteSource;
use ambre_canvas::{FrameStats, InputEvent, RepaintPlan, TextCache, WgpuSurface};
use ambre_chrome::commands::ClipboardWrite;
use ambre_core::Instant;
use ambre_core::PageLoad;
use ambre_core::id::{Document, Element, Id};
use ambre_core::{CanvasCss, Canvases, Px, StaticKey, View};
use ambre_draw::{Consumed, Point, Rect};
use ambre_toile::ui::ToileView;
use ambre_toile::ui::embed::{VisibleEmbed, VisibleWebEmbed};
use ambre_trame::ui::TrameView;

// -----------------------------------------------------------------------------
// AppView -- the closed per-app view registry
// -----------------------------------------------------------------------------

/// The active document's view. A closed sum over document types: adding an app
/// is one variant here plus its inherent driver methods below. No trait object,
/// no `Box<dyn Any>`, exhaustiveness checked by the compiler, symmetric to
/// `AppCommand`/`DocState`. The driver (`FrameHost`) dispatches over it by
/// `match`; each variant's view exposes the same inherent method set.
#[expect(
    clippy::large_enum_variant,
    reason = "the page holds one view at a time, so a box would save nothing"
)]
pub enum AppView {
    /// A Trame (spreadsheet) document.
    Trame(TrameView),
    /// A Toile (whiteboard) document.
    Toile(ToileView),
    /// A Prose (text) document.
    Prose(ProseView),
    /// A Murmure page: its channels, not one document.
    Murmure(MurmureView),
}

impl AppView {
    /// Pump inbound state before painting (drain Logic->UI, set dirty flags).
    /// Take the answers of the Logic thread behind a modal, and draw nothing
    /// (`CANVAS-119`). A fatal process takes no more of them (`CANVAS-014`).
    pub(super) fn hear(&mut self) {
        if ambre_canvas::fatal_message().is_some() {
            return;
        }
        match self {
            AppView::Trame(v) => v.hear(),
            AppView::Toile(v) => v.hear(),
            AppView::Prose(v) => v.hear(),
            // The update of a list takes its answers and does nothing else.
            AppView::Murmure(v) => v.update(),
        }
    }

    pub(super) fn update(&mut self) {
        match self {
            AppView::Trame(v) => v.update(),
            AppView::Toile(v) => v.update(),
            AppView::Prose(v) => v.update(),
            AppView::Murmure(v) => v.update(),
        }
    }

    /// Decide what to repaint this frame and clear the dirty flags.
    pub(super) fn plan_repaint(
        &mut self,
        now: Instant<PageLoad>,
        hud_tick: ambre_canvas::HudTick,
    ) -> RepaintPlan {
        match self {
            AppView::Trame(v) => v.plan_repaint(now, hud_tick),
            AppView::Toile(v) => v.plan_repaint(now, hud_tick),
            AppView::Prose(v) => v.plan_repaint(now, hud_tick),
            AppView::Murmure(v) => v.plan_repaint(now, hud_tick),
        }
    }

    /// Paint the persistent content layer (`strip` = scroll repaint rect).
    pub(super) fn paint_content(
        &mut self,
        surface: &mut WgpuSurface<'_>,
        font_cx: &mut FontContext,
        text_cache: &mut TextCache,
        strip: Option<Rect>,
    ) {
        match self {
            AppView::Trame(v) => v.paint_content(surface, font_cx, text_cache, strip),
            AppView::Toile(v) => v.paint_content(surface, font_cx, text_cache, strip),
            AppView::Prose(v) => v.paint_content(surface, font_cx, text_cache, strip),
            AppView::Murmure(v) => v.paint_content(surface, font_cx, text_cache, strip),
        }
    }

    /// Paint the transient overlay layer (`stats` feeds the debug HUD).
    pub(super) fn paint_overlay(
        &mut self,
        surface: &mut WgpuSurface<'_>,
        font_cx: &mut FontContext,
        text_cache: &mut TextCache,
        stats: &FrameStats,
    ) {
        match self {
            AppView::Trame(v) => v.paint_overlay(surface, font_cx, text_cache, stats),
            AppView::Toile(v) => v.paint_overlay(surface, font_cx, text_cache, stats),
            AppView::Prose(v) => v.paint_overlay(surface, font_cx, text_cache, stats),
            AppView::Murmure(v) => {
                v.paint_overlay(surface, font_cx, text_cache, stats);
                // The render runtime draws each video of a call over its tile (`CALL-015`). A
                // video is screen state, which no primitive of the drawing surface takes.
                for picture in v.video_tiles() {
                    surface.draw_video(picture.slot, picture.dest, picture.facing, picture.fit);
                }
                // The names, the mute and the speaker ring sit over the pictures.
                v.paint_marks(surface, font_cx, text_cache);
            }
        }
    }

    /// Canvas resized to `size` logical pixels (`CANVAS-044`).
    pub(super) fn resize(&mut self, size: ambre_core::Size<Px<CanvasCss>>) {
        match self {
            AppView::Trame(v) => v.resize(size),
            AppView::Toile(v) => v.resize(size),
            AppView::Prose(v) => v.resize(size),
            AppView::Murmure(v) => {
                v.resize(size);
                v.set_width(ambre_murmure::ui::view::WindowWidth::desktop_if(desktop()));
                if let Some(margins) = composer_margins() {
                    v.set_margins(margins);
                }
            }
        }
    }

    /// Handle an input event; `Consumed::Yes` asks for `preventDefault()`.
    pub(super) fn handle_input(&mut self, ev: &InputEvent) -> Consumed {
        match self {
            AppView::Trame(v) => v.handle_input(ev),
            AppView::Toile(v) => v.handle_input(ev),
            AppView::Prose(v) => v.handle_input(ev),
            AppView::Murmure(v) => v.handle_input(ev),
        }
    }

    /// Resolve a `copy`/`cut` synchronously inside the native clipboard event
    /// ([`CopyOutcome`](ambre_bus::CopyOutcome)). `Text` is for an in-cell/inline
    /// selection the view holds. `Deferred` is for a payload being built on the
    /// Logic thread, drained a frame later by
    /// [`poll_clipboard`](Self::poll_clipboard). `Nothing` lets the browser
    /// default proceed. Each app applies its own cut policy behind this call.
    pub(super) fn clipboard_write(&mut self, write: ClipboardWrite) -> ambre_bus::CopyOutcome {
        match self {
            AppView::Trame(v) => v.clipboard_write(write),
            AppView::Toile(v) => v.clipboard_write(write),
            AppView::Prose(v) => v.clipboard_write(write),
            // The list's text is read-only: a cut leaves it where it is, and
            // copies nothing. The composer's draft is cut like any text.
            AppView::Murmure(v) => match v.clipboard(write) {
                Some(text) => ambre_bus::CopyOutcome::Text(text),
                None => ambre_bus::CopyOutcome::Nothing,
            },
        }
    }

    /// Drain any clipboard blob built since the last frame, from an authoritative
    /// `Clipboard` reply. The host can then mirror it to the OS clipboard within
    /// the transient user-activation window. `None` when no copy is pending.
    pub(super) fn poll_clipboard(&mut self) -> Option<ambre_bus::ClipboardBlob> {
        match self {
            AppView::Trame(v) => v.poll_clipboard(),
            AppView::Toile(v) => v.poll_clipboard(),
            AppView::Prose(v) => v.poll_clipboard(),
            AppView::Murmure(_) => None,
        }
    }

    /// The steps of a copy as a picture since the last frame. A sheet alone
    /// copies one (`UI-THREAD-095`).
    pub(super) fn take_picture_steps(&mut self) -> Vec<ambre_bus::PictureStep> {
        match self {
            AppView::Trame(v) => v.take_picture_steps(),
            AppView::Toile(_) | AppView::Prose(_) | AppView::Murmure(_) => Vec::new(),
        }
    }

    /// Which answer of its copy the last blob drained was. A picture of Prose
    /// alone answers twice.
    pub(super) fn copy_turn(&self) -> ambre_bus::CopyTurn {
        match self {
            AppView::Prose(v) => v.copy_turn(),
            AppView::Trame(_) | AppView::Toile(_) | AppView::Murmure(_) => {
                ambre_bus::CopyTurn::First
            }
        }
    }

    /// Service a `paste` from the shared [`ClipboardBlob`](ambre_bus::ClipboardBlob)
    /// transport; each view decodes its own app-specific payload behind the opaque
    /// bytes. `source` is `Own` when the clipboard still carries this tab's
    /// synchronous ownership token. The view then pastes the copy it kept in memory
    /// at full fidelity, rather than trusting the (possibly failed) OS mirror.
    pub(super) fn paste_clipboard(&mut self, blob: ambre_bus::ClipboardBlob, source: PasteSource) {
        match self {
            AppView::Trame(v) => v.paste_clipboard(blob, source),
            AppView::Toile(v) => v.paste_clipboard(blob, source),
            AppView::Prose(v) => v.paste_clipboard(blob, source),
            // The composer takes the text mirror. The host hands it the files
            // of a paste apart (`UI-THREAD-092`).
            AppView::Murmure(v) => v.paste(&blob.text),
        }
    }

    /// What a paste inserts now.
    pub(super) fn paste_intake(&self) -> ambre_bus::PasteIntake {
        match self {
            AppView::Trame(v) => v.paste_intake(),
            AppView::Toile(v) => v.paste_intake(),
            AppView::Prose(_) => ambre_bus::PasteIntake::Richest,
            AppView::Murmure(_) => ambre_bus::PasteIntake::TextOrFiles,
        }
    }

    /// Text dropped at a canvas point. Only Prose takes it.
    pub(super) fn drop_text(&mut self, at: ambre_core::Point<Px<View>>, text: String) -> Consumed {
        match self {
            AppView::Trame(_) | AppView::Toile(_) | AppView::Murmure(_) => Consumed::No,
            AppView::Prose(v) => v.drop_text(at, text),
        }
    }

    /// A finger on the canvas. Every application takes it apart from the
    /// mouse.
    pub(super) fn touch(
        &mut self,
        phase: TouchPhase,
        at: ambre_core::Point<Px<View>>,
        now: Instant<PageLoad>,
    ) -> Consumed {
        match self {
            AppView::Toile(v) => match phase {
                TouchPhase::Down => v.touch_down(at, now),
                TouchPhase::Move => v.touch_move(at, now),
                TouchPhase::Up => v.touch_up(at, now),
                TouchPhase::Cancel => v.touch_cancel(),
            },
            AppView::Trame(v) => {
                match phase {
                    TouchPhase::Down => v.touch_down(at, now),
                    TouchPhase::Move => v.touch_move(at, now),
                    TouchPhase::Up => v.touch_up(now),
                    TouchPhase::Cancel => v.touch_cancel(),
                }
                Consumed::Yes
            }
            AppView::Prose(v) => v.touch(phase, at, now),
            AppView::Murmure(v) => {
                match phase {
                    TouchPhase::Down => v.touch_down(at, now),
                    TouchPhase::Move => {
                        v.touch_move(at, now);
                    }
                    TouchPhase::Up => {
                        v.touch_up(now);
                    }
                    TouchPhase::Cancel => v.touch_cancel(),
                }
                Consumed::Yes
            }
        }
    }

    /// Whether a consumed press captures the pointer, and a finger pans
    /// rather than selects. Every application does.
    pub(super) fn captures_pointer(&self) -> bool {
        true
    }

    /// Whether a press began a drag across read-only text. The view leaves
    /// the press to the browser, yet the host captures the pointer, so the
    /// drag keeps its moves past the canvas edge.
    pub(super) fn drags_text(&self) -> bool {
        match self {
            AppView::Murmure(v) => v.drags_text(),
            AppView::Trame(_) | AppView::Toile(_) | AppView::Prose(_) => false,
        }
    }

    /// Whether the page's text pipe writes into this view now. Only a Murmure
    /// region shares the pipe with another canvas.
    pub(super) fn takes_text(&self) -> bool {
        match self {
            AppView::Murmure(v) => v.composer().focused(),
            AppView::Trame(_) | AppView::Toile(_) | AppView::Prose(_) => false,
        }
    }

    /// Another canvas of the page took the text pipe.
    pub(super) fn leave_text(&mut self) {
        match self {
            AppView::Murmure(v) => v.leave_composer(),
            AppView::Trame(_) | AppView::Toile(_) | AppView::Prose(_) => {}
        }
    }

    /// The shell sent the open of the active document. A view that fetches
    /// its window asks it again: a fetch sent before the open was dropped.
    pub(super) fn document_opened(&mut self) {
        match self {
            AppView::Trame(v) => v.document_opened(),
            AppView::Toile(v) => v.document_opened(),
            AppView::Prose(_) | AppView::Murmure(_) => {}
        }
    }

    /// Serve what the formula bar holds, before a command of the chrome
    /// (`trame-cell-editing`). Only Trame has a formula bar.
    pub(super) fn serve_formula_bar(&mut self) {
        match self {
            AppView::Trame(v) => v.serve_formula_bar(),
            AppView::Toile(_) | AppView::Prose(_) | AppView::Murmure(_) => {}
        }
    }

    /// Whether the view shows the content of its document (`CHROME-673`). A
    /// Murmure page binds none, and never waits.
    pub(super) fn shows_content(&self) -> bool {
        match self {
            AppView::Trame(v) => v.shows_content(),
            AppView::Toile(v) => v.shows_content(),
            AppView::Prose(v) => v.shows_content(),
            AppView::Murmure(_) => true,
        }
    }

    /// Put the caret where an opened document takes its first letter
    /// (`CHROME-676`). A sheet starts with its first cell selected.
    pub(super) fn start_caret(&mut self) {
        match self {
            AppView::Prose(v) => v.start_caret(),
            AppView::Trame(_) | AppView::Toile(_) | AppView::Murmure(_) => {}
        }
    }

    /// Swap the active document in place, keeping the GPU surface.
    pub(super) fn set_document(&mut self, document_id: Id<Document>) {
        match self {
            AppView::Trame(v) => v.set_document(document_id),
            AppView::Toile(v) => v.set_document(document_id),
            AppView::Prose(v) => v.set_document(document_id),
            AppView::Murmure(v) => v.set_document(document_id),
        }
    }

    /// The page left the document for the home, which draws no frame: a board
    /// closes its nested documents now.
    pub(super) fn leave_document(&mut self) {
        match self {
            AppView::Toile(v) => v.close_all_embeds(),
            AppView::Trame(_) | AppView::Prose(_) | AppView::Murmure(_) => {}
        }
    }

    /// The nested `doc_embed`s this view wants painted, projected to screen space
    /// (`toile-embeds`, "Render"). Only a Toile embeds documents; every
    /// other app returns an empty set, so `FrameHost` owns no children for it.
    pub(super) fn visible_embeds(&self) -> Vec<VisibleEmbed> {
        match self {
            AppView::Toile(v) => v.visible_embeds(),
            AppView::Trame(_) | AppView::Prose(_) | AppView::Murmure(_) => Vec::new(),
        }
    }

    /// The web pages this view wants framed, projected to screen space
    /// (`TOILE-088`). Only a Toile embeds a page; every other app returns an
    /// empty set, so the shell mounts no frame for it.
    pub(super) fn visible_web_embeds(&self) -> Vec<VisibleWebEmbed> {
        match self {
            AppView::Toile(v) => v.visible_web_embeds(),
            AppView::Trame(_) | AppView::Prose(_) | AppView::Murmure(_) => Vec::new(),
        }
    }

    /// The embed element the last input event was routed into
    /// (`toile-embeds`, "Input focus"), for `FrameHost` to forward the remapped
    /// event to. The element rather than its document: two embeds of one
    /// document are two child views (`TOILE-UI-097`). `None` off a Toile, or
    /// when the board itself consumed the event.
    pub(super) fn child_route(&self) -> Option<Id<Element>> {
        match self {
            AppView::Toile(v) => v.child_route(),
            AppView::Trame(_) | AppView::Prose(_) | AppView::Murmure(_) => None,
        }
    }

    /// The ids of the canvases this view shows beside the content canvas, each
    /// in a cell of its own (`CANVAS-070`). Only Murmure shows one: its thread.
    pub(super) fn cell_ids(&self) -> &'static [StaticKey<Canvases>] {
        match self {
            AppView::Murmure(_) => &[THREAD_CANVAS],
            AppView::Trame(_) | AppView::Toile(_) | AppView::Prose(_) => &[],
        }
    }

    /// The view of the cell named `id`, at `size` logical pixels. `None` for
    /// an id this view does not show.
    pub(super) fn cell_view(
        &self,
        id: StaticKey<Canvases>,
        size: ambre_core::Size<Px<CanvasCss>>,
    ) -> Option<AppView> {
        match self {
            AppView::Murmure(v) if id == THREAD_CANVAS => Some(AppView::Murmure(v.region(size))),
            _ => None,
        }
    }

    /// Map a logical screen point into the focused embed's child pixel space
    /// (`toile-embeds`). `None` off a Toile or when nothing is focused.
    pub(super) fn embed_to_child_space(&self, screen: Point) -> Option<Point> {
        match self {
            AppView::Toile(v) => v.embed_to_child_space(screen),
            AppView::Trame(_) | AppView::Prose(_) | AppView::Murmure(_) => None,
        }
    }
}

// -----------------------------------------------------------------------------
// DocSwitcher -- route-driven document swap handle
// -----------------------------------------------------------------------------

/// A cloneable handle that swaps the active document on the live canvas without
/// recreating the GPU surface. Returned by [`run_with`] so the SPA shell (Leptos
/// router) can point the persistent canvas at the routed document on navigation.
/// Main-thread only (`!Send`), like every canvas handle.
#[derive(Clone)]
pub struct DocSwitcher {
    pub(super) set: Rc<dyn Fn(Id<Document>)>,
    pub(super) leave: Rc<dyn Fn()>,
    pub(super) opened: Rc<dyn Fn()>,
    pub(super) serve_bar: Rc<dyn Fn()>,
    pub(super) close_input: Rc<dyn Fn(Typed)>,
    pub(super) open_input: Rc<dyn Fn() -> bool>,
    pub(super) drop_input: Rc<dyn Fn()>,
}

impl DocSwitcher {
    /// Point the canvas at `document_id`. A no-op if it is already current.
    pub fn set_document(&self, document_id: Id<Document>) {
        (self.set)(document_id);
    }

    /// Say that the page left the active document and shows none.
    pub fn leave_document(&self) {
        (self.leave)();
    }

    /// Say that the shell sent the open of the active document. The open
    /// waits for the kept pins (`SYNC-240`), so it may follow the view's
    /// first requests.
    pub fn document_opened(&self) {
        (self.opened)();
    }

    /// Stop every input of the view: its document opens (`CHROME-675`).
    pub fn close_input(&self, typed: Typed) {
        (self.close_input)(typed);
    }

    /// Give the view its input back if it shows its document. Answers
    /// whether it does.
    pub fn open_input(&self) -> bool {
        (self.open_input)()
    }

    /// The document will not open: drop what was typed for it.
    pub fn drop_input(&self) {
        (self.drop_input)();
    }

    /// Serve what the formula bar holds, before a command of the chrome
    /// leaves (`trame-cell-editing`).
    pub fn serve_formula_bar(&self) {
        (self.serve_bar)();
    }
}

/// The measures of a Toile note body against the mockup.
#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
