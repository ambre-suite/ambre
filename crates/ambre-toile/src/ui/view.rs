// ambre-toile/src/ui/view.rs
// ============================================================================
// ToileView: the Toile app's `AppView` variant. It owns the local view state
// (camera, selection, active tool, last DisplayViewport) and the UI<->Logic
// queues. It exposes the inherent driver methods the `FrameHost` dispatches
// every frame (`ambre-app/src/host`). Those methods are update, plan_repaint,
// paint_content, paint_overlay, resize, handle_input, clipboard and
// set_document.
//
// Mirrors `ambre_trame::ui::TrameView` but with a true world<->screen camera
// (`ViewportTransform`) instead of a virtual-scroll grid. Holds NO document data
// -- every mutation leaves as a `ToileCommand`; the board lives in `LoroDoc` on
// the Logic thread (`toile-board-rendering`).
// ============================================================================

use ambre_commands::{ClipboardWrite, FunctionKey, Key, KeyChar, ModifierKeys};
use ambre_core::Flags;
use ambre_core::hash::{HashMap, HashSet};
#[cfg(any(test, target_arch = "wasm32"))]
use ambre_core::{Commands, StaticKey};
use std::cell::Cell;

#[cfg(any(test, target_arch = "wasm32"))]
use crate::message::CommentAnchor;
use crate::message::{
    ClipboardPayload as ToileClipboardPayload, DisplayConnector, DisplayElement, DisplayGeom,
    DisplayNode, DisplayViewport, ElementCreation, ElementKind, End, LinkTarget, PresencePayload,
    PresentMode, StatsRequestKind, ToileCommand, ToileError, ToileEvent, Viewport,
};
use ambre_core::id::{Connector, Document, Element, Id, Thread};

/// What the user is told when an edit is lost with its target
/// (`TOILE-UI-387`, `TOILE-UI-388`, `TOILE-UI-389`).
const EDIT_LOST: ambre_commands::TitleWords = ambre_commands::words!(
    "Someone deleted what you were editing. Your edit was not saved.",
    "Quelqu'un a supprim\u{e9} ce que vous modifiiez. Votre modification n'a pas \u{e9}t\u{e9} enregistr\u{e9}e."
);
/// What the user is told when a frame entry finds no frame to act on
/// (`TOILE-UI-153`).
#[cfg(any(test, target_arch = "wasm32"))]
const NO_FRAME_CONTAINS: ambre_commands::TitleWords = ambre_commands::words!(
    "No frame contains the selection, so nothing was added.",
    "Aucun cadre ne contient la s\u{e9}lection\u{a0}: rien n'a \u{e9}t\u{e9} ajout\u{e9}."
);
#[cfg(any(test, target_arch = "wasm32"))]
const NO_FRAME_HOLDS: ambre_commands::TitleWords = ambre_commands::words!(
    "The selection is in no frame, so nothing was removed.",
    "La s\u{e9}lection n'est dans aucun cadre\u{a0}: rien n'a \u{e9}t\u{e9} retir\u{e9}."
);
/// What the user is told when the Text entry finds no text to open: only a
/// note and a text hold one (`CHROME-338`).
#[cfg(any(test, target_arch = "wasm32"))]
const NO_TEXT_HERE: ambre_commands::TitleWords = ambre_commands::words!(
    "Only a note or a text holds text to edit.",
    "Seuls une note ou un texte ont un texte \u{e0} modifier."
);
/// What the user is told when a fit to the selection has nothing to fit
/// (`TOILE-UI-160`).
#[cfg(any(test, target_arch = "wasm32"))]
const NOTHING_TO_ZOOM: ambre_commands::TitleWords = ambre_commands::words!(
    "Nothing is selected, so there is nothing to zoom to.",
    "Rien n'est s\u{e9}lectionn\u{e9}\u{a0}: il n'y a rien sur quoi zoomer."
);
use ambre_bus::interop::InteropAnswer;
use ambre_bus::{Feed, LogicCommand, LossyOutcome, Outbox, Port, SendOutcome, UiEvent};
use ambre_canvas::{
    BusyLevel, BusyPublisher, ContentRepaint, FrameStats, InputEvent, LayerRepaint,
    NoticePublisher, PerfPublisher, PerfSnapshot, PointerButton, RepaintPlan, TextCache, TextInput,
    Theme, ThemeControl, WHEEL_LINE, WheelDelta,
};
use ambre_core::{Board, Css, Px, Vector, View};
use ambre_draw::kinetic::{Release, ScrollStep};
use ambre_draw::{Consumed, FontContext, Point, Rect, Vec2};

use crate::logic::animate::AnimatedElement;
use crate::logic::text_merge::merge_text;

#[cfg(any(test, target_arch = "wasm32"))]
use super::PanelState;
use super::arrow;
#[cfg(target_arch = "wasm32")]
use super::comments::CommentIntent;
use super::comments::{self, CommentDraft};
#[cfg(target_arch = "wasm32")]
use super::deck::{self, DeckIntent};
use super::edit::{EditIntent, EditTarget, InlineEditor};
use super::embed;
use super::hit::hit_topmost;
use super::kinetic::FingerRole;
use super::label;
use super::link::{self, LinkAction};
use super::presence::{PeerCursors, PresenceSender};
use super::present::Transition;
use super::reactions;
use super::render::{self, Marks, Scene};
use super::tool::{
    GestureCursor, Preview, Tool, ToolMachine, ToolOutcome, is_group, resolve_group_target,
    world_rect_to_screen,
};
use super::viewport::ViewportTransform;
use super::walk::BoardWalk;
// The child modules reach these modules of `ui` as `super::grid` and the like.
use super::{a11y, grid, hit, kinetic, menu, palette, present, tool, viewport, walk};
#[cfg(any(test, target_arch = "wasm32"))]
use super::{floatbar, menu_bar, style};
#[cfg(target_arch = "wasm32")]
use super::{interop, panel, status};
#[cfg(target_arch = "wasm32")]
use ambre_core::Authored;
use ambre_core::{FracMs, Instant, PageLoad, TimeSpan};

// Context-menu bridge (`toile-menus`): the DOM `ContextMenu` reads the
// published selection scope and writes back the chosen `StaticKey<Commands>`. Both ends
// are leptos signals, so the handles and their access traits are wasm-only.
use ambre_bus::PasteSource;
#[cfg(target_arch = "wasm32")]
use leptos::prelude::{GetUntracked, RwSignal, Set};

/// The bridges to the chrome: context menu, style surfaces and zoom.
mod bridge;
/// The commands of the context menu and the keyboard.
mod commands;
/// The inline text editor.
mod editor;
/// The nested documents and web pages on the board.
mod embeds;
/// The commands the view sends, and its presence.
mod emit;
/// The bridges of import, export, links, clipboard and document switch.
mod exchange;
/// The driver methods `AppView` dispatches every frame.
mod frame;
/// The wheel, touch and tool input.
mod input;
/// The intake of the Logic thread's events.
mod intake;
/// The keyboard input.
mod keys;
/// The bridges to the comments panel and the deck panel.
mod panels;
/// The fields of `ToileView`.
mod state;
/// The wiring of a view and its constructor.
mod wiring;

pub use state::ToileView;
#[cfg(target_arch = "wasm32")]
pub use wiring::ToileSignals;
pub use wiring::ToileWiring;

/// Hand one child-session control command to the outbox, and report whether
/// it is on its way (`TOILE-UI-338`, `TOILE-UI-339`).
///
/// A free function rather than a method: the reconciliation borrows the session
/// registry mutably, so the outbox it calls cannot also borrow the whole view.
/// An open or a close is a control command, so it takes the lossless path
/// (`BUS-011`). A full queue holds it, and the registry records it as sent.
/// The answer is what makes the reconciliation self-healing -- the registry
/// records no refused command, so a later frame offers it again.
///
/// `fatal` reports success on a send nobody made. The view is tearing down and
/// no later frame will retry. A `false` here would keep a dead registry asking
/// for ever instead of letting it go.
fn send_session(outbox: &mut Outbox<ToileCommand>, fatal: bool, cmd: LogicCommand) -> bool {
    if fatal {
        return true;
    }
    // A session command carries no document command, so it retypes as any.
    let outcome = outbox.send(cmd.map(|never| match never {}));
    match outcome {
        SendOutcome::Sent => {}
        SendOutcome::Held => {
            tracing::warn!("Toile: UI->Logic channel full, embed session command held");
        }
        SendOutcome::Refused => {
            // The registry records nothing, so a later frame offers it again.
            tracing::warn!("Toile: the outbox is full, embed session command deferred");
        }
        SendOutcome::Disconnected => {
            tracing::error!("Toile: UI->Logic channel disconnected");
        }
    }
    outcome.accepted()
}

/// A wheel `|dy|` at or above this (logical px, a pixel-mode delta) reads as
/// a discrete mouse notch rather than a fine trackpad glide. This is the auto
/// heuristic's mouse threshold (`toile-tools`).
const WHEEL_MOUSE_NOTCH: Px<Css> = Px::<Css>::new(40.0);

/// A point of the canvas, as the shared kinetic model reads it.
fn view_point(screen: Point) -> ambre_core::Point<ambre_core::Px<ambre_core::View>> {
    ambre_core::Point::new(
        ambre_core::Px::<ambre_core::View>::new(screen.x as f32),
        ambre_core::Px::<ambre_core::View>::new(screen.y as f32),
    )
}

/// A point of the open editor's layout, from the `f64` the camera mapped it to.
fn doc_point(local: Point) -> ambre_core::Point<ambre_core::Px<ambre_core::Doc>> {
    ambre_core::Point::new(
        ambre_core::Px::<ambre_core::Doc>::new(local.x as f32),
        ambre_core::Px::<ambre_core::Doc>::new(local.y as f32),
    )
}

/// The screen point a pointer event names, in the `f64` the camera maps.
fn on_screen(at: ambre_core::Point<ambre_core::Px<ambre_core::View>>) -> Point {
    Point::new(f64::from(at.x.get()), f64::from(at.y.get()))
}

/// The device a wheel event reads as (`toile-viewport`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum WheelDevice {
    /// A notched mouse wheel: the wheel zooms.
    Mouse,
    /// A trackpad: two fingers pan.
    Trackpad,
}

/// Pure device classifier for one wheel event in `Auto` mode
/// (`toile-viewport`).
/// `None` = signal too weak to change the latched guess. Three signals, strongest first. A line or page
/// step is a classic wheel. A non-zero `dx` is a two-axis trackpad glide. A
/// large `|dy|` with no `dx` is a discrete mouse notch.
///
/// The deltas are pixels, read from the event's own unit first.
fn wheel_device(delta: WheelDelta, px: Vector<Px<Css>>) -> Option<WheelDevice> {
    if delta.is_step() {
        Some(WheelDevice::Mouse)
    } else if px.dx != Px::<Css>::ZERO {
        Some(WheelDevice::Trackpad)
    } else if px.dy.abs() >= WHEEL_MOUSE_NOTCH {
        Some(WheelDevice::Mouse)
    } else {
        None
    }
}

/// How the wheel navigates the board (`toile-viewport`). A whiteboard is a 2D
/// infinite plane, so the natural gesture differs by device.
///
/// * On a mouse the wheel zooms, map-like.
/// * On a trackpad two-finger scroll pans, and pinch zooms.
/// * `Auto` classifies the device per event from the `WheelEvent` signature.
/// * `Mouse` and `Trackpad` force a mode and freeze that detection: the user
///   chose in the View menu, and the view obeys.
///
/// Dragging always pans as well (Hand tool / Space-drag).
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum PointerMode {
    /// Detect the device per event; fall back to trackpad behaviour until a
    /// confident mouse signature latches (the gentler wrong default).
    #[default]
    Auto,
    /// The wheel always zooms about the cursor, with or without Ctrl.
    Mouse,
    /// The wheel pans; only Ctrl+wheel / pinch zooms.
    Trackpad,
}

/// Keyboard-nudge step in world units: a fine 1-unit tap, or a coarse 10-unit
/// jump with Shift held (`toile-elements`).
const NUDGE_SMALL: Px<Board> = Px::<Board>::new(1.0);
const NUDGE_LARGE: Px<Board> = Px::<Board>::new(10.0);

/// How far an arrow nudges the selection (`TOILE-UI-426`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NudgeSize {
    /// A bare arrow: the next grid line, or one unit off the grid.
    Grid,
    /// `Shift`: ten grid lines, or ten units off the grid.
    Large,
    /// `Ctrl`, or `Cmd` on a Mac: one unit on any board.
    Fine,
}

/// Inline-edit caret blink half-period: the caret shows for one interval,
/// hides for the next (`toile-tools`). ~530 ms is the familiar desktop
/// cadence.
const CARET_BLINK_PERIOD: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(530.0);

/// How many trailing samples of an in-flight freehand stroke ride a presence
/// sample (`TOILE-UI-217`). The relay forwards presence and forgets it, and a
/// stroke can run to thousands of samples. A peer needs to see where the pen
/// is, and the finished stroke reaches them as a CRDT delta when it commits.
const LIVE_STROKE_TAIL: usize = 64;

/// Hand `data` to the browser as a download named `filename`
/// (`TOILE-IO-085`). A `Blob` behind an object URL, clicked through a detached
/// anchor: the same path Trame's CSV export takes, because the browser offers no
/// other. Best effort -- the view logs a blob the browser refuses, never fails.
#[cfg(target_arch = "wasm32")]
fn trigger_download(
    filename: &ambre_client_core::ExportFilename,
    data: &ambre_core::Payload<ambre_client_core::FileBytes>,
) {
    use wasm_bindgen::JsCast;
    let array = js_sys::Uint8Array::from(data.as_bytes());
    let parts = js_sys::Array::new();
    parts.push(&array.buffer());
    let blob = match web_sys::Blob::new_with_u8_array_sequence(&parts) {
        Ok(b) => b,
        Err(e) => {
            tracing::warn!("Toile: download blob failed: {e:?}");
            return;
        }
    };
    let url = match web_sys::Url::create_object_url_with_blob(&blob) {
        Ok(u) => u,
        Err(e) => {
            tracing::warn!("Toile: download URL failed: {e:?}");
            return;
        }
    };
    let anchor = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.create_element("a").ok())
        .and_then(|e| e.dyn_into::<web_sys::HtmlAnchorElement>().ok());
    if let Some(anchor) = anchor {
        anchor.set_href(&url);
        anchor.set_download(filename.as_str());
        anchor.click();
    }
    let _ = web_sys::Url::revoke_object_url(&url);
}

/// Host-build stub: no DOM to download into outside the browser. Kept so the
/// exhaustive event dispatch compiles in the headless tests. A host test reads
/// back each file the view handed over (`PDF-014`).
#[cfg(not(target_arch = "wasm32"))]
fn trigger_download(
    filename: &ambre_client_core::ExportFilename,
    data: &ambre_core::Payload<ambre_client_core::FileBytes>,
) {
    #[cfg(test)]
    DOWNLOADS.with(|d| {
        d.borrow_mut()
            .push((filename.to_string(), data.as_bytes().to_vec()))
    });
    #[cfg(not(test))]
    let _ = (filename, data);
}

#[cfg(all(test, not(target_arch = "wasm32")))]
thread_local! {
    /// Each file the host stub was handed, in order: its name and its bytes.
    pub(crate) static DOWNLOADS: std::cell::RefCell<Vec<(String, Vec<u8>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
    /// The last point a key opened the context menu at, on the canvas.
    pub(crate) static MENU_AT: Cell<Option<ambre_core::Point<Px<View>>>> =
        const { Cell::new(None) };
}

impl ToileView {
    fn handle_pointer_down(
        &mut self,
        screen: Point,
        button: PointerButton,
        mods: Flags<ModifierKeys>,
    ) -> Consumed {
        self.last_pointer = screen;
        // A press in the canvas returns keyboard focus to the transparent text
        // pipe (Trame parity, `trame-cell-editing`). After the user touches the
        // DOM chrome, for example to pick a sticky colour in the palette, focus
        // sits on a chrome button. Without this, the board would feel one click
        // behind: the first canvas click would only refocus, and the second
        // would act. The gesture still runs in this same call, so a single
        // click both refocuses and places.
        self.text_input.focus();
        // Right button: select under the cursor and publish the menu scope
        // (`toile-menus`). The DOM `contextmenu` listener opens the menu;
        // pointerdown fires first, so the scope signal is fresh when the entry
        // `Memo` recomputes.
        if button == PointerButton::Secondary {
            self.select_all_pending = false;
            self.handle_right_click(screen);
            return Consumed::Yes;
        }
        // Follow a link (`toile-links`), before any gesture. A click on the
        // badge always follows. A click on the element follows only when it
        // asks to: a modifier, or presentation mode, where editing is off.
        // A plain click with the select tool falls through and selects, which is
        // what keeps a linked element editable (`TOILE-112`).
        if button == PointerButton::Primary && self.follow_link_under(screen, mods) {
            return Consumed::Yes;
        }
        // Space-drag or Hand tool or middle button: begin a pan.
        if self.space_down
            || self.machine.tool() == Tool::Hand
            || button == PointerButton::Auxiliary
        {
            self.panning = Some(screen);
            return Consumed::Yes;
        }
        // A pin answers before the board does (`TOILE-UI-082`): a click on it
        // opens its thread, and the element under it stays unselected
        // (`TOILE-UI-308`). Only the Select tool picks pins -- a creation tool
        // still places where it clicks.
        if let comments::BoardPress::Thread(thread) = comments::press_target(
            self.machine.tool(),
            button,
            &self.display.pins,
            &self.cam.world_to_screen(),
            screen,
        ) {
            self.open_thread(thread);
            self.publish_cursor(screen);
            return Consumed::Yes;
        }
        let world = self.cam.screen_to_world() * screen;
        // Arm a possible embed focus (`toile-embeds`). Consumes nothing: the
        // board's own gesture runs below either way, and the release settles
        // the grant. A drag from here moves the embed instead of entering it.
        self.arm_embed_press(world, screen);
        // Capture the selection before the click settles it, to detect a press on
        // an already-selected element (the click-to-edit trigger,
        // `toile-text-editing`).
        // A press on an endpoint handle of the selected arrow starts a re-aim
        // and consumes the event. The board's own gesture must not also run
        // (`toile-connectors`).
        if button == PointerButton::Primary
            && self.machine.tool() == Tool::Select
            && self.grab_arrow_handle(world)
        {
            self.publish_cursor(screen);
            self.needs_full = true;
            return Consumed::Yes;
        }
        // A press that the tool takes changes the selection. A select-all
        // answer that comes after it must not overwrite it (`TOILE-UI-396`).
        self.select_all_pending = false;
        let prev_selection = self.selection.clone();
        let out = self.machine.pointer_down(
            world,
            screen,
            &self.selection,
            &self.display,
            &self.cam,
            self.group_scope.as_ref(),
        );
        self.apply_outcome(out);
        // Click-to-edit (Miro-style, `toile-text-editing`): a left press on a
        // Sticky / Text element that was ALREADY the sole selection arms an edit.
        // A first click only selects, and arms nothing, because the element did
        // not carry the selection before. A second click enters edit on
        // release, unless a drag turns it into a move.
        //
        // Settle the arrow selection against what the click landed on. An
        // element always wins, because the user sees it on top. An arrow is
        // selected only where the press found nothing else. A prior element
        // selection does not stop it, and the arrow empties it
        // (`TOILE-UI-350`, `TOILE-UI-354`).
        if button == PointerButton::Primary && self.machine.tool() == Tool::Select {
            self.arrow = if self.machine.pressed_empty_board() {
                label::connector_at(&self.display.nodes, world, self.pick())
            } else {
                None
            };
            if self.arrow.is_some() {
                self.selection.clear();
            }
        }
        self.click_edit_candidate = (button == PointerButton::Primary
            && self.machine.tool() == Tool::Select)
            .then(|| match self.selection.as_slice() {
                [id] if *prev_selection == *self.selection && self.is_text_editable(id) => {
                    Some((id.clone(), screen))
                }
                _ => None,
            })
            .flatten();
        self.publish_cursor(screen);
        self.overlay_dirty = true;
        Consumed::Yes
    }

    // -- The selected arrow (`toile-connectors`) ------------------------------

    /// Start a re-aim when `world` presses an endpoint handle of the selected
    /// arrow. The handle radius is a screen distance, so it is taken back into
    /// world units by the zoom. A handle is equally easy to grab at any scale.
    fn grab_arrow_handle(&mut self, world: Point) -> bool {
        let Some(id) = self.arrow.clone() else {
            return false;
        };
        let Some(path) = arrow::path_of(&self.display, &id) else {
            return false;
        };
        let tol = self.cam.to_board(arrow::HANDLE_R);
        let Some(end) = arrow::handle_at(path, world, tol) else {
            return false;
        };
        // The preview runs from the end that stays put to the pointer, which is
        // the same rubber band the connector tool draws.
        let anchored = match arrow::endpoints(path) {
            Some((from, to)) => match end {
                End::From => to,
                End::To => from,
            },
            None => world,
        };
        self.preview = Some(Preview::Connector {
            from: anchored,
            to: world,
        });
        self.arrow_drag = Some((id, end));
        true
    }

    /// Drag the grabbed endpoint. Returns whether a re-aim is in flight.
    fn drag_arrow_handle(&mut self, world: Point) -> bool {
        if self.arrow_drag.is_none() {
            return false;
        }
        if let Some(Preview::Connector { to, .. }) = self.preview.as_mut() {
            *to = world;
        }
        self.needs_full = true;
        true
    }

    /// Finish a re-aim: the endpoint moves to the element under the pointer. A
    /// release over empty board leaves the arrow where it was rather than
    /// breaking it. Returns whether a re-aim was in flight.
    fn release_arrow_handle(&mut self, world: Point) -> bool {
        let Some((id, end)) = self.arrow_drag.take() else {
            return false;
        };
        self.preview = None;
        if let Some(cmd) = arrow::retarget_on_release(&id, end, &self.display, world, self.pick()) {
            self.send_edit(cmd);
        }
        self.needs_full = true;
        true
    }

    /// Whether an element id resolves to an element that carries a body: a
    /// note, a text or a shape with an area (`TOILE-UI-184`).
    fn is_text_editable(&self, id: &Id<Element>) -> bool {
        self.find_element(id).is_some_and(|e| e.kind.carries_body())
    }

    fn handle_pointer_move(&mut self, screen: Point) -> Consumed {
        self.last_pointer = screen;
        if let Some(prev) = self.panning {
            // A mouse held on the board drags it one for one and leaves no
            // flick (`KINETIC-001`).
            self.cam
                .pan_by_screen(ScrollStep::dragged(view_point(prev), view_point(screen)));
            self.panning = Some(screen);
            self.queue_viewport();
            return Consumed::Yes;
        }
        if self.arrow_drag.is_some() {
            let world = self.cam.screen_to_world() * screen;
            self.drag_arrow_handle(world);
            self.publish_cursor(screen);
            return Consumed::Yes;
        }
        if self.machine.is_active() {
            let world = self.cam.screen_to_world() * screen;
            let out = self.machine.pointer_move(world);
            self.apply_outcome(out);
            self.publish_cursor(screen);
            self.overlay_dirty = true;
            return Consumed::Yes;
        }
        // At rest: refresh the directional resize cursor from the hovered edge /
        // corner (`toile-tools`). No repaint -- only the DOM
        // cursor changes.
        self.publish_cursor(screen);
        Consumed::No
    }

    fn handle_pointer_up(&mut self, screen: Point) -> Consumed {
        self.last_pointer = screen;
        // Consume any click-to-edit arming this release, whatever path is taken.
        let edit_candidate = self.click_edit_candidate.take();
        if self.panning.take().is_some() {
            return Consumed::Yes;
        }
        // Settle the embed focus armed at press time (`toile-embeds`):
        // a click on an embed enters it, a release anywhere else returns focus to
        // the board. Runs before the gesture end below so a click that only
        // focuses still lets the Select tool finish its selection normally.
        self.settle_embed_press(screen);
        if self.arrow_drag.is_some() {
            let world = self.cam.screen_to_world() * screen;
            self.release_arrow_handle(world);
            self.publish_cursor(screen);
            return Consumed::Yes;
        }
        let mut consumed = Consumed::No;
        if self.machine.is_active() {
            let world = self.cam.screen_to_world() * screen;
            let out = self.machine.pointer_up(world, &self.display);
            self.apply_outcome(out);
            self.publish_cursor(screen);
            self.overlay_dirty = true;
            consumed = Consumed::Yes;
        }
        // Click-to-edit (Miro-style, `toile-text-editing`): a press on an
        // already-selected Sticky / Text element released without a drag (a click,
        // not a move) enters inline edit. Checked after the gesture settles, so a
        // real move does not trigger it and the selection is still the armed
        // element.
        if let Some((id, down)) = edit_candidate
            && self.editor.is_none()
            && self.selection.as_slice() == std::slice::from_ref(&id)
            && (screen - down).hypot() <= f64::from(super::embed::CLICK_SLOP.get())
        {
            self.open_editor(id);
            self.needs_full = true;
            return Consumed::Yes;
        }
        consumed
    }

    fn handle_double_click(&mut self, screen: Point) -> Consumed {
        self.last_pointer = screen;
        let world = self.cam.screen_to_world() * screen;
        // Select tool: a double-click on a Sticky / Text element opens the inline
        // editor on it (`toile-text-editing`), taking precedence over group
        // entering.
        if self.machine.tool() == Tool::Select {
            let nodes = &self.display.nodes;
            // A body inside a group the scope has not entered is not yet the
            // target: the double-click enters the group first (`TOILE-UI-444`).
            let edit = super::tool::double_click_edit(nodes, screen, &self.cam, |hit| {
                self.find_element(hit)
                    .is_some_and(|e| e.kind.carries_body())
                    && resolve_group_target(hit.clone(), &self.display, self.group_scope.as_ref())
                        == *hit
            });
            match edit {
                Some(super::tool::DoubleClickEdit::FrameTitle(frame)) => {
                    self.open_frame_title_editor(frame);
                    return Consumed::Yes;
                }
                Some(super::tool::DoubleClickEdit::Body(hit)) => {
                    self.open_editor(hit);
                    return Consumed::Yes;
                }
                Some(super::tool::DoubleClickEdit::Caption(c)) => {
                    self.open_label_editor(c);
                    self.needs_full = true;
                    return Consumed::Yes;
                }
                None => {}
            }
        }
        let out = self.machine.double_click(world);
        // Select tool: a double-click on a grouped element enters its scope,
        // peeling one nesting level so the next click selects a member
        // (`toile-groups` / `toile-selection`). Only when the
        // tool produced nothing of its own, for example a pen finish.
        if matches!(out, ToolOutcome::None)
            && self.machine.tool() == Tool::Select
            && let Some(hit) = self.element_at(world)
        {
            let target =
                resolve_group_target(hit.clone(), &self.display, self.group_scope.as_ref());
            if is_group(&target, &self.display) {
                self.group_scope = Some(target.clone());
                // Select the member one level inside the freshly-entered scope.
                self.selection = vec![resolve_group_target(hit, &self.display, Some(&target))];
            }
        }
        self.apply_outcome(out);
        self.needs_full = true;
        Consumed::Yes
    }
}

/// The author's wall clock in milliseconds, stamped on a comment command
/// (`toile-comments` section 5). The Logic thread holds no clock, and nothing
/// orders by this one (`TOILE-FEAT-012`): the reader sees it, and that is all.
#[cfg(target_arch = "wasm32")]
fn wall_clock() -> Instant<Authored> {
    // `Date.now()` is a whole, non-negative count of milliseconds.
    Instant::<Authored>::new(js_sys::Date::now() as u64)
}

/// The canvas element's top-left client offset (CSS px), so a canvas-local anchor
/// maps into viewport coordinates for a `position: fixed` overlay
/// (`toile-board-rendering`).
/// The canvas sits below the header / toolbar chrome, so this offset is non-zero.
/// Off the web, or before the canvas mounts, it is `(0, 0)`.
#[cfg(target_arch = "wasm32")]
fn canvas_client_offset() -> ambre_core::Point<ambre_core::Px<ambre_core::Css>> {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.query_selector(".ambre-canvas").ok().flatten())
        .map(|el| {
            let r = el.get_bounding_client_rect();
            // The DOM measures in `f64`; a CSS pixel is an `f32`.
            ambre_core::Point::new(
                Px::<Css>::new(r.left() as f32),
                Px::<Css>::new(r.top() as f32),
            )
        })
        .unwrap_or_default()
}

/// The board view driven as the host drives it, host-only.
// Host-only: the view drives a detached text pipe, which the browser build
// replaces by its DOM input elements.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "view_tests.rs"]
mod view_tests;

/// The unit tests of this module.
#[cfg(test)]
#[path = "view_wheel_tests.rs"]
mod wheel_tests;
