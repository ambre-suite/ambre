//! The board view driven the way the host drives it. Input events go in and
//! the commands for the Logic thread come out. The Logic thread's answers are
//! fed back through the inbound channel. No DOM and no GPU: the text pipe is
//! detached, and a frame paints into a recording surface.

use super::super::super::PanelState;
use super::super::super::edit::EditIntent;
use super::super::super::viewport::ViewportTransform;
use super::super::wiring::ToileWiring;
use super::*;
use crate::message::ClipboardPayload as ToileClipboardPayload;
use crate::message::CommentAnchor;
use crate::message::DisplayConnector;
use crate::message::DisplayElement;
use crate::message::DisplayNode;
use crate::message::DisplayViewport;
use crate::message::ElementKind;
use crate::message::LinkTarget;
use crate::message::NodeId;
use crate::message::PresencePayload;
use crate::message::StatsRequestKind;
use crate::message::ToileEvent;
use crate::message::Viewport;
use crate::message::{Anchor, ElementStyle, PresenceUpdate, PresentMode, ShapeKind};
use crate::message::{LookEdit, PlaceField};
use crate::ui::kinetic::FingerRole;
use crate::ui::panel::PanelEdit;
use crate::ui::tool::ArrowPick;
use ambre_bus::PasteSource;
use ambre_bus::UiEvent;
use ambre_bus::conduit::Receiver;
use ambre_bus::{Instant, PageLoad};
use ambre_canvas::BusyPublisher;
use ambre_canvas::ContentRepaint;
use ambre_canvas::FrameStats;
use ambre_canvas::InputEvent;
use ambre_canvas::LayerRepaint;
use ambre_canvas::NoticePublisher;
use ambre_canvas::PerfPublisher;
use ambre_canvas::TextCache;
use ambre_canvas::TextInput;
use ambre_canvas::ThemeControl;
use ambre_commands::ClipboardWrite;
use ambre_commands::Key;
use ambre_commands::{FunctionKey, KeyChar};
use ambre_core::Count;
use ambre_core::Rgba;
use ambre_core::id::Connector;
use ambre_core::id::Document;
use ambre_core::id::Thread;
use ambre_core::id::User;
use ambre_core::index::Len;
use ambre_core::{Board, Px, StoredBoard};
use ambre_core::{Commands, StaticKey};
use ambre_draw::FontContext;
use kurbo::Rect;

/// A pointer at screen `(x, y)`, as the canvas hands it over.
fn pointer(x: f64, y: f64) -> ambre_core::Point<ambre_core::Px<ambre_core::View>> {
    ambre_core::Point::new(
        ambre_core::Px::<ambre_core::View>::new(x as f32),
        ambre_core::Px::<ambre_core::View>::new(y as f32),
    )
}

/// One board view and the far ends of its two channels.
struct Rig {
    view: ToileView,
    to_logic: Receiver<LogicCommand<ToileCommand>>,
    /// The Logic thread's side of the view's inbound channel.
    from_logic: ambre_bus::conduit::Sender<UiEvent<ToileEvent>>,
    /// What the view asked the shell to tell the user.
    notices: NoticePublisher,
}

impl Rig {
    fn new() -> Self {
        Self::with_queue(ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<256>())
    }

    /// A board whose queue to the Logic thread holds `capacity` commands.
    fn with_queue(capacity: ambre_core::Bounded<ambre_bus::conduit::ChannelSlots>) -> Self {
        let (tx, to_logic) = ambre_bus::conduit::local(capacity);
        let (from_logic, rx) = ambre_bus::conduit::local(ambre_core::Bounded::<
            ambre_bus::conduit::ChannelSlots,
        >::of::<256>());
        let notices = NoticePublisher::new();
        let view = ToileView::new(
            Id::<Document>::mint(),
            ambre_core::Size::new(
                ambre_core::Px::<ambre_core::Surface>::new(1200.0),
                ambre_core::Px::<ambre_core::Surface>::new(800.0),
            ),
            ToileWiring {
                to_logic: ambre_bus::Port::direct(tx),
                from_logic: ambre_bus::Feed::direct(rx),
                text_input: TextInput::detached(),
                embedding: ambre_canvas::Embedding::Standalone,
                perf_pub: PerfPublisher::new(),
                busy_pub: BusyPublisher::new(),
                notices: notices.clone(),
                theme_ctl: ThemeControl::default(),
            },
        );
        // The tests place their points about the world origin, at the centre
        // of the canvas and at 1x. So the rig sets that camera in place of
        // the opening one, and drops the opening fit (`TOILE-UI-431`).
        let mut rig = Self {
            view,
            to_logic,
            from_logic,
            notices,
        };
        let opening = rig.sent();
        assert_eq!(opening.len(), 1, "the opening fit alone: {opening:?}");
        rig.view.pending_fit = false;
        rig.view.cam = ViewportTransform::new(rig.view.cam.size);
        rig
    }

    /// A board as it opens: the opening camera, and its fit request still
    /// in the queue.
    fn opened() -> Self {
        let (tx, to_logic) = ambre_bus::conduit::local(ambre_core::Bounded::<
            ambre_bus::conduit::ChannelSlots,
        >::of::<256>());
        let (from_logic, rx) = ambre_bus::conduit::local(ambre_core::Bounded::<
            ambre_bus::conduit::ChannelSlots,
        >::of::<256>());
        let notices = NoticePublisher::new();
        let view = ToileView::new(
            Id::<Document>::mint(),
            ambre_core::Size::new(
                ambre_core::Px::<ambre_core::Surface>::new(1200.0),
                ambre_core::Px::<ambre_core::Surface>::new(800.0),
            ),
            ToileWiring {
                to_logic: ambre_bus::Port::direct(tx),
                from_logic: ambre_bus::Feed::direct(rx),
                text_input: TextInput::detached(),
                embedding: ambre_canvas::Embedding::Standalone,
                perf_pub: PerfPublisher::new(),
                busy_pub: BusyPublisher::new(),
                notices: notices.clone(),
                theme_ctl: ThemeControl::default(),
            },
        );
        Self {
            view,
            to_logic,
            from_logic,
            notices,
        }
    }

    /// A board showing one sticky per entry, in the frame and in the
    /// selection data alike, with the commands of the boot drained.
    fn with_stickies(stickies: &[(&str, Rect)]) -> Self {
        let mut rig = Self::new();
        rig.show(
            stickies
                .iter()
                .map(|(id, bounds)| DisplayNode::Element(sticky(id, *bounds)))
                .collect(),
        );
        rig.sent();
        rig
    }

    /// A fresh frame from the Logic thread holding these nodes and no other.
    fn show(&mut self, nodes: Vec<DisplayNode>) {
        self.answer(ToileEvent::ViewportData(DisplayViewport {
            version: ambre_core::Seq::ZERO,
            grid_unit: Px::<Board>::new(20.0),
            ground: crate::message::BoardGround::Theme,
            pins: Vec::new(),
            slides: Default::default(),
            reactions: Default::default(),
            viewport: Viewport::default(),
            nodes,
        }));
    }

    fn type_text(&mut self, text: &str) {
        self.input(InputEvent::Text {
            text: text.to_owned(),
        });
    }

    fn key(&mut self, key: Key, mods: Flags<ModifierKeys>) -> bool {
        self.view
            .handle_input(&InputEvent::Key { key, mods })
            .is_yes()
    }

    fn input(&mut self, ev: InputEvent) -> bool {
        self.view.handle_input(&ev).is_yes()
    }

    /// The screen point over the world point (x, y).
    fn screen(&self, x: f64, y: f64) -> (f64, f64) {
        let p = self.view.cam.world_to_screen() * kurbo::Point::new(x, y);
        (p.x, p.y)
    }

    fn press(&mut self, at: (f64, f64)) {
        self.press_with(at, ModifierKeys::NONE);
    }

    fn press_with(&mut self, (x, y): (f64, f64), mods: Flags<ModifierKeys>) {
        self.input(InputEvent::PointerDown {
            at: pointer(x, y),
            button: PointerButton::Primary,
            mods,
        });
    }

    /// A click at a world point with `Shift` held.
    fn shift_click(&mut self, x: f64, y: f64) {
        let at = self.screen(x, y);
        self.press_with(at, ModifierKeys::SHIFT);
        self.release(at);
    }

    /// A drag between two world points with `Shift` held.
    fn shift_drag(&mut self, from: (f64, f64), to: (f64, f64)) {
        let from = self.screen(from.0, from.1);
        let to = self.screen(to.0, to.1);
        self.press_with(from, ModifierKeys::SHIFT);
        self.input(InputEvent::PointerMove {
            at: pointer(to.0, to.1),
        });
        self.release(to);
    }

    fn release(&mut self, (x, y): (f64, f64)) {
        self.input(InputEvent::PointerUp {
            at: pointer(x, y),
            button: PointerButton::Primary,
            mods: ModifierKeys::NONE,
        });
    }

    /// A press and a release at the world point (x, y), with no move between.
    fn click(&mut self, x: f64, y: f64) {
        let at = self.screen(x, y);
        self.press(at);
        self.release(at);
    }

    /// A drag from empty board between two world points.
    fn marquee(&mut self, from: (f64, f64), to: (f64, f64)) {
        let from = self.screen(from.0, from.1);
        let to = self.screen(to.0, to.1);
        self.press(from);
        self.input(InputEvent::PointerMove {
            at: pointer(to.0, to.1),
        });
        self.release(to);
    }

    fn double_click(&mut self, x: f64, y: f64) {
        let (x, y) = self.screen(x, y);
        self.input(InputEvent::DoubleClick { at: pointer(x, y) });
    }

    /// Deliver a Logic-thread answer the way the host does: queued on the
    /// inbound channel, drained by the frame's `update`.
    fn answer(&mut self, ev: ToileEvent) {
        self.land(ev);
        self.view.update();
    }

    /// Leave an answer in the inbound channel, and run no frame.
    fn land(&mut self, ev: ToileEvent) {
        let sent = self.from_logic.try_send(UiEvent::Viewport {
            document_id: self.view.document_id,
            event: ev,
        });
        assert!(sent.is_ok(), "the inbound channel has room");
    }

    /// Plan one frame, where the view sends what a changed selection asks for.
    fn frame(&mut self) {
        self.view
            .plan_repaint(Instant::<PageLoad>::new(0.0), ambre_canvas::HudTick::Idle);
    }

    /// Run one frame's paint into a recording surface. A deferred editor
    /// close lands here, as it does in the host's frame.
    fn paint(&mut self) -> ambre_draw::testing::RecordingSurface {
        let mut surface = ambre_draw::testing::RecordingSurface::new();
        let mut font_cx = FontContext::new();
        let mut cache = TextCache::new();
        self.view
            .paint_content(&mut surface, &mut font_cx, &mut cache, None);
        self.view.paint_overlay(
            &mut surface,
            &mut font_cx,
            &mut cache,
            &FrameStats::default(),
        );
        surface
    }

    /// The board commands the view sent since the last call, in order.
    fn sent(&mut self) -> Vec<ToileCommand> {
        self.view.outbox.flush();
        self.to_logic
            .try_iter()
            .filter_map(|msg| match msg {
                LogicCommand::App { command: cmd, .. } => Some(cmd),
                _ => None,
            })
            .collect()
    }
}

fn eid(s: &str) -> Id<Element> {
    Id::<Element>::from_text(s.to_owned())
}

fn sticky(id: &str, bounds: Rect) -> DisplayElement {
    DisplayElement {
        id: eid(id),
        kind: ElementKind::Sticky,
        transform: kurbo::Affine::IDENTITY,
        bounds,
        locked: crate::message::LockState::Unlocked,
        style: Default::default(),
        geom: crate::message::DisplayGeom::Text("hi".into()),
        link: None,
        group: None,
        frame: None,
        laid: None,
        placed_by: Default::default(),
    }
}

fn arrow(id: &str) -> DisplayConnector {
    let mut path = kurbo::BezPath::new();
    path.move_to((0.0, 300.0));
    path.line_to((400.0, 300.0));
    DisplayConnector {
        id: Id::<Connector>::from_text(id.to_owned()),
        path,
        path_type: Default::default(),
        style: Default::default(),
        arrows: crate::message::EndCaps {
            start: crate::message::Cap::Plain,
            end: crate::message::Cap::Arrow,
        },
        label: "yes".to_owned(),
    }
}

fn lost(error: crate::message::ToileError) -> ToileEvent {
    ToileEvent::Error(error)
}

const A: Rect = Rect::new(0.0, 0.0, 200.0, 120.0);
const B: Rect = Rect::new(300.0, 0.0, 500.0, 120.0);

#[test]
fn a_click_selects_and_a_click_on_empty_board_clears() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    assert_eq!(rig.view.selection, [eid("a")]);
    rig.click(900.0, 600.0);
    assert!(rig.view.selection.is_empty());
}

#[test]
fn a_click_on_a_selected_element_keeps_the_whole_selection() {
    let mut rig = Rig::with_stickies(&[("a", A), ("b", B)]);
    rig.marquee((-20.0, -20.0), (600.0, 300.0));
    assert_eq!(rig.view.selection, [eid("a"), eid("b")]);
    let on_a = rig.screen(50.0, 50.0);
    rig.press(on_a);
    assert_eq!(rig.view.selection, [eid("a"), eid("b")], "the press");
    rig.release(on_a);
    assert_eq!(rig.view.selection, [eid("a"), eid("b")], "the release");
}

/// `TOILE-UI-031`: a marquee takes the element it covers and leaves the one it
/// does not.
#[test]
fn a_marquee_takes_what_it_covers() {
    let mut rig = Rig::with_stickies(&[("a", A), ("b", B)]);
    rig.marquee((-20.0, -20.0), (250.0, 300.0));
    assert_eq!(rig.view.selection, [eid("a")]);
}

#[test]
fn an_untouched_editor_closes_without_a_write() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    assert!(rig.view.editor.is_some(), "the editor opened");
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.paint();
    assert!(rig.view.editor.is_none(), "the editor closed");
    assert!(rig.sent().is_empty(), "and wrote nothing");
}

/// `TOILE-UI-393`: the keyboard pipe of a board is typed text only while an
/// editor is open. Before and after, a bare key reaches the keymap and arms
/// its tool.
#[test]
fn the_pipe_is_typed_text_only_while_an_editor_is_open() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.view
        .plan_repaint(Instant::<PageLoad>::new(0.0), ambre_canvas::HudTick::Idle);
    assert!(!rig.view.pipe_typing(), "a board with no editor");
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    rig.view
        .plan_repaint(Instant::<PageLoad>::new(16.0), ambre_canvas::HudTick::Idle);
    assert!(rig.view.pipe_typing(), "an open editor takes the keys");
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.paint();
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.view
        .plan_repaint(Instant::<PageLoad>::new(32.0), ambre_canvas::HudTick::Idle);
    assert!(!rig.view.pipe_typing(), "a closed editor gives them back");
}

#[test]
fn a_double_click_keeps_the_body_and_a_close_writes_it_once() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    let opened = rig
        .view
        .editor
        .as_ref()
        .map(|e| e.opened().text().to_owned());
    assert_eq!(opened.as_deref(), Some("hi"), "the body is kept");
    rig.input(InputEvent::Text {
        text: "!".to_owned(),
    });
    rig.input(InputEvent::Text {
        text: "?".to_owned(),
    });
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.paint();
    assert!(rig.view.editor.is_none());
    // The caret sat at the end: the keystrokes extend the body, and the two
    // of them leave as one whole-body write.
    assert!(matches!(
        rig.sent().as_slice(),
        [ToileCommand::SetText { id, base, text }]
            if id == &eid("a") && base.text() == "hi" && text.text() == "hi!?"
    ));
}

#[test]
fn an_editor_on_an_element_a_peer_deleted_closes_without_a_write_and_says_so() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    rig.answer(ToileEvent::SelectionData {
        elements: vec![sticky("a", A)],
        framed: Vec::new(),
        missing: Vec::new(),
        own: Default::default(),
        texts: Vec::new(),
    });
    rig.type_text("!");
    rig.paint();
    // The peer's delete: the frame loses the element, then the refetch
    // answers that the board no longer holds it.
    rig.show(Vec::new());
    rig.answer(ToileEvent::BoardChanged);
    rig.paint();
    assert!(rig.view.editor.is_some(), "the editor waits for the answer");
    rig.answer(ToileEvent::SelectionData {
        elements: Vec::new(),
        framed: Vec::new(),
        missing: vec![eid("a")],
        own: Default::default(),
        texts: Vec::new(),
    });
    rig.paint();
    assert!(rig.view.editor.is_none());
    assert!(
        !rig.sent()
            .iter()
            .any(|c| matches!(c, ToileCommand::SetText { .. })),
        "no write names the lost element"
    );
    assert_eq!(rig.notices.take().len(), 1, "the user is told once");
}

#[test]
fn a_caption_editor_on_an_arrow_a_peer_deleted_closes_without_a_write_and_says_so() {
    let mut rig = Rig::new();
    rig.show(vec![DisplayNode::Connector(arrow("c"))]);
    rig.view
        .open_label_editor(Id::<Connector>::from_text("c".to_owned()));
    assert!(rig.view.editor.is_some());
    rig.type_text("!");
    rig.paint();
    rig.answer(ToileEvent::ArrowsGone(vec![Id::<Connector>::from_text(
        "c".to_owned(),
    )]));
    rig.show(Vec::new());
    rig.paint();
    assert!(rig.view.editor.is_none());
    assert!(
        !rig.sent()
            .iter()
            .any(|c| matches!(c, ToileCommand::SetConnectorLabel { .. })),
        "no write names the lost arrow"
    );
    assert_eq!(rig.notices.take().len(), 1, "the user is told once");
}

/// A frame `id` over `bounds`, and `inner` as a member of it.
fn framed_board(bounds: Rect, inner: Rect) -> Vec<DisplayNode> {
    let frame = |id: &str, bounds| {
        let mut frame = sticky(id, bounds);
        frame.kind = ElementKind::Frame;
        frame.geom = crate::message::DisplayGeom::Frame("Plan".to_owned());
        frame
    };
    let mut member = sticky("member", inner);
    member.frame = Some(eid("f"));
    // A locked member travels with its frame, as in the engine.
    member.locked = crate::message::LockState::Locked;
    vec![
        DisplayNode::Element(frame("f", bounds)),
        DisplayNode::Element(member),
        DisplayNode::Element(frame("g", bounds + kurbo::Vec2::new(300.0, 0.0))),
        DisplayNode::Element(sticky("s", Rect::new(0.0, 0.0, 40.0, 40.0))),
    ]
}

/// `TOILE-UI-518`, `TOILE-UI-519`: a dragged element outlines the frame that
/// would take it, and that one alone. `Escape` ends the drag, drops the
/// outline and writes nothing.
#[test]
fn a_drag_outlines_the_frame_that_takes_it_and_escape_drops_it() {
    let mut rig = Rig::new();
    rig.show(framed_board(
        Rect::new(100.0, 0.0, 300.0, 200.0),
        Rect::new(110.0, 10.0, 130.0, 30.0),
    ));
    rig.sent();
    let outlined = |rig: &Rig| match &rig.view.preview {
        Some(Preview::Frames { taking, .. }) => taking.clone(),
        _ => Vec::new(),
    };
    let on = rig.screen(20.0, 20.0);
    rig.press(on);
    assert!(outlined(&rig).is_empty(), "a press drops nothing");
    for (x, takes) in [(95.0, None), (105.0, Some("f")), (420.0, Some("g"))] {
        let (x, y) = rig.screen(x, 20.0);
        rig.input(InputEvent::PointerMove { at: pointer(x, y) });
        assert_eq!(
            outlined(&rig),
            takes.map(eid).into_iter().collect::<Vec<_>>()
        );
    }
    rig.key(Key::Escape, ModifierKeys::NONE);
    assert!(rig.view.preview.is_none());
    assert!(rig.view.gesture_overrides.is_empty());
    let off = rig.screen(420.0, 20.0);
    rig.release(off);
    assert!(
        !rig.sent()
            .iter()
            .any(|c| matches!(c, ToileCommand::MoveElements { .. })),
        "an abandoned drag writes nothing"
    );

    // An element moved inside its own frame changes frame nowhere.
    let mut board = framed_board(
        Rect::new(100.0, 0.0, 300.0, 200.0),
        Rect::new(110.0, 10.0, 130.0, 30.0),
    );
    let mut held = sticky("held", Rect::new(140.0, 40.0, 160.0, 60.0));
    held.frame = Some(eid("f"));
    board.push(DisplayNode::Element(held));
    rig.show(board);
    let on = rig.screen(150.0, 50.0);
    rig.press(on);
    let (x, y) = rig.screen(190.0, 90.0);
    rig.input(InputEvent::PointerMove { at: pointer(x, y) });
    assert!(rig.view.gesture_overrides.contains_key(&eid("held")));
    assert!(outlined(&rig).is_empty(), "its frame holds it already");
}

/// `TOILE-UI-520`: a dragged frame paints all it holds at its new place, and
/// takes no part of itself.
#[test]
fn a_dragged_frame_paints_its_members_with_it() {
    let mut rig = Rig::new();
    let inner = Rect::new(110.0, 10.0, 130.0, 30.0);
    rig.show(framed_board(Rect::new(100.0, 0.0, 300.0, 200.0), inner));
    let from = rig.screen(200.0, 150.0);
    rig.press(from);
    let (x, y) = rig.screen(200.0, 190.0);
    rig.input(InputEvent::PointerMove { at: pointer(x, y) });
    let moved = &rig.view.gesture_overrides;
    assert_eq!(moved.len(), 2);
    assert_eq!(
        moved[&eid("member")].bounds,
        inner + kurbo::Vec2::new(0.0, 40.0)
    );
    assert!(rig.view.preview.is_none());
}

/// `TOILE-UI-390`: a title editor fetches its frame on its own, so a pan that
/// culls the frame keeps it open and writes no rename. The board's word that
/// the frame is gone closes it with no write and one notice.
#[test]
fn a_title_editor_outlives_a_pan_and_leaves_with_the_board() {
    let mut rig = Rig::new();
    let mut frame = sticky("f", A);
    frame.kind = ElementKind::Frame;
    frame.geom = crate::message::DisplayGeom::Frame("Plan".to_owned());
    rig.show(vec![DisplayNode::Element(frame.clone())]);
    rig.sent();
    rig.view.open_frame_title_editor(eid("f"));
    assert!(
        rig.sent()
            .iter()
            .any(|c| matches!(c, ToileCommand::RequestSelectionData { ids } if ids == &[eid("f")])),
        "the editor fetches its frame"
    );
    rig.answer(ToileEvent::SelectionData {
        elements: vec![frame],
        framed: Vec::new(),
        missing: Vec::new(),
        own: Default::default(),
        texts: Vec::new(),
    });
    assert!(
        rig.view.selection_data.is_empty(),
        "the frame is not selected"
    );
    rig.type_text("!");
    rig.paint();
    rig.show(Vec::new());
    rig.paint();
    assert!(rig.view.editor.is_some(), "culled, not deleted");
    assert!(
        !rig.sent()
            .iter()
            .any(|c| matches!(c, ToileCommand::RenameFrame { .. })),
        "a pan renames nothing"
    );
    rig.answer(ToileEvent::BoardChanged);
    assert!(
        rig.sent()
            .iter()
            .any(|c| matches!(c, ToileCommand::RequestSelectionData { ids } if ids == &[eid("f")])),
        "a board change fetches the frame again"
    );
    rig.answer(ToileEvent::SelectionData {
        elements: Vec::new(),
        framed: Vec::new(),
        missing: vec![eid("f")],
        own: Default::default(),
        texts: Vec::new(),
    });
    rig.paint();
    assert!(rig.view.editor.is_none(), "the board lost it");
    assert!(
        !rig.sent()
            .iter()
            .any(|c| matches!(c, ToileCommand::RenameFrame { .. })),
        "no write names the lost frame"
    );
    assert_eq!(rig.notices.take().len(), 1, "the user is told once");
}

/// `TOILE-UI-386`: a selected arrow, and a caption editor open on it, outlive
/// the arrow leaving the frame. Only the board's word that it lost the arrow
/// drops them, and another arrow's loss drops neither.
#[test]
fn a_selected_arrow_outlives_the_frame_and_leaves_with_the_board() {
    let mut rig = Rig::new();
    rig.show(vec![DisplayNode::Connector(arrow("c"))]);
    rig.click(200.0, 300.0);
    assert_eq!(
        rig.view.arrows,
        [Id::<Connector>::from_text("c".to_owned())]
    );
    rig.view
        .open_label_editor(Id::<Connector>::from_text("c".to_owned()));
    rig.show(Vec::new());
    rig.paint();
    assert_eq!(
        rig.view.arrows,
        [Id::<Connector>::from_text("c".to_owned())],
        "culled, not deleted"
    );
    assert!(rig.view.editor.is_some(), "the caption editor stays open");
    rig.answer(ToileEvent::ArrowsGone(vec![Id::<Connector>::from_text(
        "d".to_owned(),
    )]));
    assert!(!rig.view.arrows.is_empty() && rig.view.editor.is_some());
    rig.answer(ToileEvent::ArrowsGone(vec![Id::<Connector>::from_text(
        "c".to_owned(),
    )]));
    assert!(rig.view.arrows.is_empty(), "the board lost it");
    assert!(rig.view.editor.is_none());
}

#[test]
fn a_write_refused_for_its_lost_target_is_told_and_another_refusal_is_not() {
    // The peer's delete lands before the first selection answer, so the
    // editor reads the target as gone and its close writes blind.
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    rig.type_text("!");
    rig.paint();
    rig.show(Vec::new());
    rig.paint();
    assert!(rig.view.editor.is_none());
    assert!(matches!(
        rig.sent().as_slice(),
        [.., ToileCommand::SetText { id, .. }] if id == &eid("a")
    ));
    use crate::message::ToileError;
    rig.answer(lost(ToileError::NoSuchElement(eid("b"))));
    assert!(
        rig.notices.take().is_empty(),
        "another id's refusal says nothing"
    );
    rig.answer(lost(ToileError::NoSuchElement(eid("a"))));
    assert_eq!(rig.notices.take().len(), 1, "the user is told once");
    rig.answer(lost(ToileError::NoSuchElement(eid("a"))));
    assert!(rig.notices.take().is_empty(), "and only once");
}

#[test]
fn a_peer_deletion_reaches_the_selection_through_update() {
    let mut rig = Rig::with_stickies(&[("a", A), ("b", B)]);
    rig.marquee((-20.0, -20.0), (600.0, 300.0));
    rig.answer(ToileEvent::SelectionData {
        elements: Vec::new(),
        framed: Vec::new(),
        missing: vec![eid("b")],
        own: Default::default(),
        texts: Vec::new(),
    });
    assert_eq!(rig.view.selection, [eid("a")]);
}

#[test]
fn a_board_change_refetches_the_selection_data_and_a_camera_move_does_not() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.frame();
    rig.sent();
    rig.answer(ToileEvent::ViewportData(DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: Px::<Board>::new(20.0),
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Viewport::default(),
        nodes: vec![DisplayNode::Element(sticky("a", A))],
    }));
    rig.frame();
    let asks = |sent: &[ToileCommand]| {
        sent.iter()
            .any(|c| matches!(c, ToileCommand::RequestSelectionData { ids } if ids == &[eid("a")]))
    };
    assert!(!asks(&rig.sent()), "a fresh frame alone asks nothing");
    rig.answer(ToileEvent::BoardChanged);
    rig.frame();
    assert!(asks(&rig.sent()), "a board change asks again");
    rig.frame();
    assert!(!asks(&rig.sent()), "once");
}

/// `TOILE-UI-491`: selecting one element asks for its notes, which the board
/// answers for a frame alone, and leaving it stops the watch. The same
/// selection asks once.
#[test]
fn a_lone_selection_watches_its_notes() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.frame();
    let watches = |sent: &[ToileCommand]| {
        sent.iter()
            .filter_map(|c| match c {
                ToileCommand::WatchNotes(id) => Some(id.clone()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(watches(&rig.sent()), vec![Some(eid("a"))]);
    rig.frame();
    assert!(
        watches(&rig.sent()).is_empty(),
        "the same selection asks once"
    );
    rig.view.selection.clear();
    rig.frame();
    assert_eq!(
        watches(&rig.sent()),
        vec![None],
        "leaving it stops the watch"
    );
}

#[test]
fn the_undo_chords_reach_the_logic_thread() {
    let mut rig = Rig::new();
    rig.sent();
    assert!(rig.key(Key::Char(KeyChar::Z), ModifierKeys::PRIMARY));
    assert!(rig.key(Key::Char(KeyChar::Z), ModifierKeys::PRIMARY_SHIFT));
    assert!(rig.key(Key::Char(KeyChar::Y), ModifierKeys::PRIMARY));
    assert!(matches!(
        rig.sent().as_slice(),
        [ToileCommand::Undo, ToileCommand::Redo, ToileCommand::Redo]
    ));
}

#[test]
fn escape_leaves_the_scope_and_clears_the_selection_in_one_press() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.view.group_scope = Some(eid("g"));
    assert!(rig.key(Key::Escape, ModifierKeys::NONE));
    assert!(rig.view.selection.is_empty());
    assert_eq!(rig.view.group_scope, None);
}

/// `TOILE-094`: the ungroup chord sends one command over the whole selection,
/// so the gesture is one undo item.
#[test]
fn the_ungroup_chord_sends_one_command_over_the_selection() {
    let mut rig = Rig::with_stickies(&[("a", A), ("b", B)]);
    rig.marquee((-20.0, -20.0), (600.0, 300.0));
    rig.sent();
    assert!(rig.key(Key::Char(KeyChar::G), ModifierKeys::PRIMARY_SHIFT));
    assert!(matches!(
        rig.sent().as_slice(),
        [ToileCommand::UngroupElements { groups }] if groups == &[eid("a"), eid("b")]
    ));
}

/// A board holding sticky `a` and the frame `f`, with `a` selected and its
/// selection data in hand. `framed` lists the selected ids a frame holds.
fn selected_in(frame_bounds: Rect, framed: &[&str]) -> Rig {
    let frame = DisplayElement {
        kind: ElementKind::Frame,
        ..sticky("f", frame_bounds)
    };
    let mut rig = Rig::new();
    rig.show(vec![
        DisplayNode::Element(frame),
        DisplayNode::Element(sticky("a", A)),
    ]);
    rig.click(50.0, 50.0);
    rig.frame();
    rig.answer(ToileEvent::SelectionData {
        elements: vec![sticky("a", A)],
        framed: framed.iter().map(|id| eid(id)).collect(),
        missing: Vec::new(),
        own: Default::default(),
        texts: Vec::new(),
    });
    rig.sent();
    rig
}

const AWAY: Rect = Rect::new(1000.0, 1000.0, 1100.0, 1100.0);
const AROUND: Rect = Rect::new(-50.0, -50.0, 400.0, 400.0);

#[test]
fn add_to_frame_with_no_frame_around_says_so_and_sends_nothing() {
    let mut rig = selected_in(AWAY, &[]);
    rig.view.apply_menu_command(crate::ui::menu::ADD_TO_FRAME);
    assert!(rig.sent().is_empty());
    assert_eq!(rig.notices.take().len(), 1, "the user is told why");

    let mut rig = selected_in(AROUND, &[]);
    rig.view.apply_menu_command(crate::ui::menu::ADD_TO_FRAME);
    assert!(matches!(
        rig.sent().as_slice(),
        [ToileCommand::SetFrameChildren { frame, add, .. }]
            if frame == &eid("f") && add == &[eid("a")]
    ));
    assert!(rig.notices.take().is_empty(), "a done entry says nothing");
}

#[test]
fn remove_from_frame_outside_any_frame_says_so_and_sends_nothing() {
    let mut rig = selected_in(AWAY, &[]);
    rig.view
        .apply_menu_command(crate::ui::menu::REMOVE_FROM_FRAME);
    assert!(rig.sent().is_empty());
    assert_eq!(rig.notices.take().len(), 1, "the user is told why");

    let mut rig = selected_in(AROUND, &["a"]);
    rig.view
        .apply_menu_command(crate::ui::menu::REMOVE_FROM_FRAME);
    assert!(!rig.sent().is_empty(), "a framed selection is removed");
    assert!(rig.notices.take().is_empty(), "a done entry says nothing");
}

#[test]
fn zoom_to_selection_with_nothing_selected_says_so() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.view
        .apply_menu_command(crate::ui::menu_bar::ZOOM_TO_SELECTION);
    assert!(rig.sent().is_empty());
    assert_eq!(rig.notices.take().len(), 1, "the user is told why");

    rig.click(50.0, 50.0);
    rig.frame();
    rig.sent();
    rig.view
        .apply_menu_command(crate::ui::menu_bar::ZOOM_TO_SELECTION);
    assert!(matches!(
        rig.sent().as_slice(),
        [ToileCommand::RequestSelectionStats { ids, .. }] if ids == &[eid("a")]
    ));
    assert!(rig.notices.take().is_empty(), "a done entry says nothing");
}

/// `ZOOM-007`, `ZOOM-009`, `ZOOM-010`: a zoom to the selection frames the
/// box the board answers, inside the range, and leaves the selection as it
/// was. A box with no area moves the camera nowhere.
#[test]
fn a_zoom_to_the_selection_frames_it_and_keeps_the_selection() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.frame();
    rig.sent();
    let before = rig.view.selection.clone();
    rig.view
        .apply_menu_command(crate::ui::menu_bar::ZOOM_TO_SELECTION);
    rig.sent();
    let target = Rect::new(-20.0, 10.0, 180.0, 90.0);
    rig.answer(fit_reply(Some(target)));
    let seen = rig.view.cam.visible_world();
    assert!(
        seen.contains(target.origin()) && seen.contains(Point::new(target.x1, target.y1)),
        "{seen:?} frames {target:?}"
    );
    let zoom = rig.view.cam.zoom;
    assert!(zoom >= crate::ui::viewport::MIN_ZOOM && zoom <= crate::ui::viewport::MAX_ZOOM);
    assert_eq!(rig.view.selection, before, "the selection stays as it was");

    let cam = rig.view.cam;
    rig.view
        .apply_menu_command(crate::ui::menu_bar::ZOOM_TO_SELECTION);
    rig.sent();
    rig.answer(fit_reply(Some(Rect::new(40.0, 40.0, 40.0, 40.0))));
    assert_eq!(rig.view.cam, cam, "an empty box moves nothing");
    assert_eq!(rig.view.selection, before);
}

/// An element of a copy, with one of the fields a board stores.
fn copied_note() -> crate::message::ClipElement {
    crate::message::ClipElement {
        fields: vec![(
            crate::message::ElementKey::Locked,
            crate::message::ClipValue::Bool(false),
        )],
        notes: None,
        chart: None,
    }
}

/// The bytes Toile's own copy reply leaves in a blob, standing in for a
/// payload whose `origin` names where it came from.
fn clip(origin: Rect) -> ambre_bus::ClipboardBlob {
    let payload = ToileClipboardPayload {
        elements: vec![copied_note()],
        connectors: Vec::new(),
        membership: Vec::new(),
        origin,
        pictures: Vec::new(),
    };
    ambre_bus::ClipboardBlob {
        text: "mirror".to_owned(),
        html: None,
        ambre: postcard::to_allocvec(&payload)
            .ok()
            .map(ambre_core::Payload::<ambre_core::ClipboardBytes>::new),
        form: ambre_core::PasteForm::Rich,
    }
}

/// The origin of the payload one `PasteElements` carried, which names the rung
/// that answered.
fn pasted(sent: &[ToileCommand]) -> Option<Rect> {
    match sent {
        [ToileCommand::PasteElements { payload, .. }] => Some(payload.origin),
        _ => None,
    }
}

/// Covers `UI-THREAD-045`: with the Logic thread gone, the copy is refused, so
/// the cut deletes nothing and the selection stays.
#[test]
fn a_cut_whose_copy_went_nowhere_deletes_nothing() {
    let Rig {
        mut view,
        to_logic,
        from_logic: _f,
        notices: _n,
    } = Rig::with_stickies(&[("a", A)]);
    drop(to_logic);
    view.selection = vec![eid("a")];
    assert_eq!(
        view.clipboard_write(ClipboardWrite::Cut),
        ambre_bus::CopyOutcome::Nothing
    );
    assert_eq!(view.selection, [eid("a")], "the cut kept the selection");
}

/// `TOILE-330`: a cut copies the selection, then sends the command that also
/// removes what the copy took, the members of a frame included.
#[test]
fn a_cut_copies_then_removes_what_it_copied() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.view.selection = vec![eid("a")];
    rig.view.clipboard_write(ClipboardWrite::Cut);
    assert!(matches!(
        rig.sent().as_slice(),
        [
            ToileCommand::CopyElements { ids: copied, .. },
            ToileCommand::CutElements { ids: cut },
        ] if copied == cut && *cut == [eid("a")]
    ));
    assert!(rig.view.selection.is_empty());
}

/// Covers `UI-THREAD-010` and `UI-THREAD-044`: a copy of a selection that
/// reaches past the viewport names every id, and sends nothing else.
#[test]
fn a_copy_names_the_whole_selection_and_sends_nothing_else() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    assert!(rig.key(Key::Char(KeyChar::A), ModifierKeys::PRIMARY));
    rig.answer(ToileEvent::BoardIds(vec![eid("a"), eid("far")]));
    rig.sent();
    assert_eq!(
        rig.view.clipboard_write(ClipboardWrite::Copy),
        ambre_bus::CopyOutcome::Deferred
    );
    assert!(matches!(
        rig.sent().as_slice(),
        [ToileCommand::CopyElements { ids, .. }] if ids == &[eid("a"), eid("far")]
    ));
    assert_eq!(rig.view.selection.len(), 2, "a copy leaves the selection");
}

/// `UI-THREAD-087`: a copy from a chord and one from the menu each carry their
/// own ticket. The board keeps the answer to the last one alone.
#[test]
fn the_board_keeps_the_answer_to_its_last_copy_alone() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.view.selection = vec![eid("a")];
    rig.sent();
    let _ = rig.view.clipboard_write(ClipboardWrite::Copy);
    rig.view.apply_menu_command(crate::ui::menu::COPY);
    let tickets: Vec<_> = rig
        .sent()
        .into_iter()
        .filter_map(|c| match c {
            ToileCommand::CopyElements { ticket, .. } => ticket,
            _ => None,
        })
        .collect();
    let [first, second] = tickets[..] else {
        panic!("two copies left: {tickets:?}");
    };
    let empty = || ToileClipboardPayload {
        elements: Vec::new(),
        connectors: Vec::new(),
        membership: Vec::new(),
        origin: A,
        pictures: Vec::new(),
    };
    rig.answer(ToileEvent::Clipboard(Some(first), empty()));
    assert_eq!(rig.view.poll_clipboard(), None, "the second is under way");
    rig.answer(ToileEvent::Clipboard(Some(second), empty()));
    assert!(rig.view.poll_clipboard().is_some());
}

/// `TOILE-UI-033`: each select-all asks Logic for the board's ids, so an
/// element created after the open is in it. An answer no select-all asked
/// for selects nothing.
#[test]
fn each_select_all_asks_for_the_board_as_it_is_now() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.answer(ToileEvent::BoardIds(vec![eid("a")]));
    assert!(rig.view.selection.is_empty(), "an unasked answer selected");

    for board in [vec![eid("a")], vec![eid("a"), eid("new")]] {
        assert!(rig.key(Key::Char(KeyChar::A), ModifierKeys::PRIMARY));
        assert!(
            rig.sent()
                .iter()
                .any(|c| matches!(c, ToileCommand::RequestBoardIds)),
            "the select-all asked for nothing"
        );
        rig.answer(ToileEvent::BoardIds(board.clone()));
        assert_eq!(rig.view.selection, board);
    }
}

/// `TOILE-UI-396`: an `Escape` or a press that comes before the select-all
/// answer wins. The answer that follows selects nothing.
#[test]
fn a_selection_change_before_the_select_all_answer_wins() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    assert!(rig.key(Key::Char(KeyChar::A), ModifierKeys::PRIMARY));
    assert!(rig.key(Key::Escape, ModifierKeys::NONE));
    rig.answer(ToileEvent::BoardIds(vec![eid("a")]));
    assert!(rig.view.selection.is_empty(), "the answer undid the Escape");

    assert!(rig.key(Key::Char(KeyChar::A), ModifierKeys::PRIMARY));
    rig.click(A.x1 + 400.0, A.y1 + 400.0);
    rig.answer(ToileEvent::BoardIds(vec![eid("a")]));
    assert!(rig.view.selection.is_empty(), "the answer undid the click");
}

/// One thing a user does right behind a select-all.
type Act = fn(&mut Rig);

/// `TOILE-UI-541`: what comes right behind a select-all acts on the whole
/// board, and not on the selection it replaces. Each act runs before the
/// answer, against a real Logic state, and again after it: both boards agree.
#[test]
fn an_act_right_behind_a_select_all_takes_the_whole_board() {
    let copy: Act = |rig| {
        assert_eq!(
            rig.view.clipboard_write(ClipboardWrite::Copy),
            ambre_bus::CopyOutcome::Deferred
        );
    };
    let acts: [(&str, Act); 7] = [
        ("Delete", |rig| {
            rig.key(Key::Delete, ModifierKeys::NONE);
        }),
        ("an arrow", |rig| {
            rig.key(Key::ArrowRight, ModifierKeys::NONE);
        }),
        ("Ctrl+D", |rig| {
            rig.key(Key::Char(KeyChar::D), ModifierKeys::PRIMARY);
        }),
        ("Ctrl+G", |rig| {
            rig.key(Key::Char(KeyChar::G), ModifierKeys::PRIMARY);
        }),
        ("a copy", copy),
        ("a cut", |rig| {
            assert_eq!(
                rig.view.clipboard_write(ClipboardWrite::Cut),
                ambre_bus::CopyOutcome::Deferred
            );
        }),
        ("an arrow, then Delete, then a press", |rig| {
            rig.key(Key::ArrowRight, ModifierKeys::NONE);
            rig.key(Key::Delete, ModifierKeys::NONE);
            rig.click(900.0, 700.0);
        }),
    ];
    // What a board holds: the boxes of its elements, and the copy it kept.
    let outcome = |act: Act, early: bool| {
        let mut wired = Wired::selecting(1);
        wired.rig.view.poll_clipboard();
        wired.rig.key(Key::Char(KeyChar::A), ModifierKeys::PRIMARY);
        if !early {
            wired.settle();
        }
        act(&mut wired.rig);
        for _ in 0..3 {
            wired.settle();
        }
        let boxes: Vec<_> = wired
            .elements()
            .iter()
            .map(|e| (e.kind, format!("{:?}", e.bounds)))
            .collect();
        let copied = wired.rig.view.poll_clipboard().map(|blob| blob.text);
        (boxes, copied, wired.rig.view.selection.len())
    };
    for (name, act) in acts {
        assert_eq!(outcome(act, true), outcome(act, false), "{name}");
    }
    let (boxes, ..) = outcome(acts[0].1, true);
    assert!(boxes.is_empty(), "the delete left {boxes:?}");
    assert!(outcome(copy, true).1.is_some(), "the copy was answered");
}

/// `TOILE-UI-541`: a board switched before the answer holds no key back.
#[test]
fn a_select_all_left_behind_by_a_switch_holds_no_key() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.key(Key::Char(KeyChar::A), ModifierKeys::PRIMARY);
    rig.view.set_document(Id::<Document>::mint());
    rig.show(vec![DisplayNode::Element(sticky("a", A))]);
    rig.click(50.0, 50.0);
    rig.sent();
    rig.key(Key::Delete, ModifierKeys::NONE);
    assert!(matches!(
        writes(rig.sent()).as_slice(),
        [ToileCommand::DeleteElements { .. }]
    ));
}

/// `CHROME-102`: a press on the board gives the keyboard focus to the pipe,
/// on an element and on empty board alike.
#[test]
fn a_press_on_the_board_focuses_the_pipe() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    let before = rig.view.text_input.focus_requests();
    rig.click(A.center().x, A.center().y);
    rig.click(A.x1 + 400.0, A.y1 + 400.0);
    assert_eq!(
        rig.view.text_input.focus_requests(),
        before.plus(ambre_core::Count::new(2))
    );
}

/// Covers `UI-THREAD-022` and `UI-THREAD-046`: the kept copy answers when the
/// token is ours, and the clipboard's own bytes answer when it is not.
#[test]
fn a_paste_takes_the_highest_rung_it_can_serve() {
    let mut rig = Rig::new();
    let kept = Rect::new(1.0, 1.0, 2.0, 2.0);
    let read = Rect::new(5.0, 5.0, 6.0, 6.0);
    let ticket = rig.view.copies.ticket();
    rig.view.copies.asked(ticket);
    let payload = ToileClipboardPayload {
        elements: vec![copied_note()],
        connectors: Vec::new(),
        membership: Vec::new(),
        origin: kept,
        pictures: Vec::new(),
    };
    rig.answer(ToileEvent::Clipboard(Some(ticket), payload));
    rig.sent();
    rig.view.paste_clipboard(clip(read), PasteSource::Own);
    assert_eq!(
        pasted(&rig.sent()),
        Some(kept),
        "own copy: the kept payload"
    );
    rig.view.paste_clipboard(clip(read), PasteSource::Foreign);
    assert_eq!(
        pasted(&rig.sent()),
        Some(read),
        "another copy: the bytes read"
    );
}

/// Covers `UI-THREAD-046`: an open editor is the highest rung, so the text
/// goes in at the caret and no element is pasted.
#[test]
fn a_paste_into_an_open_editor_inserts_the_text() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    rig.view.paste_clipboard(clip(B), PasteSource::Foreign);
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.paint();
    assert!(matches!(
        rig.sent().as_slice(),
        [ToileCommand::SetText { text, .. }] if text.text() == "himirror"
    ));
}

/// Covers `UI-THREAD-047`: a paste leaves no blob for the host to write.
#[test]
fn a_paste_writes_nothing_back() {
    let mut rig = Rig::new();
    rig.view.paste_clipboard(clip(B), PasteSource::Foreign);
    assert_eq!(rig.view.poll_clipboard(), None);
}

/// Covers `CHROME-062`: in an open editor, a printable key, the space
/// included, is left to the text path.
#[test]
fn a_printable_key_in_an_editor_is_not_consumed() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    for key in [
        Key::Char(KeyChar::A),
        Key::Char(KeyChar::new('Z')),
        Key::Char(KeyChar::new('é')),
        Key::Space,
        Key::Char(KeyChar::new('1')),
    ] {
        assert!(!rig.key(key, ModifierKeys::NONE), "{key:?} was consumed");
    }
}

/// Covers `CHROME-007`: in an open editor the pipe sits on the caret inside
/// the element and follows it as the text grows. A closed editor holds none.
#[test]
fn the_pipe_follows_the_caret_inside_the_element() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.paint();
    assert_eq!(rig.view.caret_drawn, None, "no editor, no caret");
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    rig.paint();
    let first = rig.view.caret_drawn.expect("the editor drew a caret");
    let (left, top) = rig.screen(A.x0, A.y0);
    let (right, bottom) = rig.screen(A.x1, A.y1);
    let on_screen = Rect::new(left, top, right, bottom);
    assert!(
        on_screen.contains(Point::new(first.x0, first.y0)),
        "inside the element: {first:?}"
    );
    rig.input(InputEvent::Text {
        text: "!!!".to_owned(),
    });
    rig.paint();
    let later = rig.view.caret_drawn.expect("the editor drew a caret");
    assert!(later.x0 > first.x0, "the caret moved right: {later:?}");
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.paint();
    assert_eq!(rig.view.caret_drawn, None, "the editor closed");
}

/// A find step asks for the geometry of its focus, which may sit far outside
/// the camera, and the answer brings it into view. A reply that no step asked
/// for moves nothing (`FIND-004`).
#[test]
fn the_current_match_is_brought_into_view() {
    use crate::message::{Elements, FindResults, SelectionStats};
    let far = Rect::new(1.0e6, 1.0e6, 1.0e6 + 100.0, 1.0e6 + 80.0);
    let mut rig = Rig::with_stickies(&[("a", A)]);
    assert!(!rig.view.cam.visible_world().contains(far.center()));
    let stats = |kind| {
        ToileEvent::SelectionStats(SelectionStats {
            count: Count::<Elements>::new(1),
            bounds: Some(far),
            kind,
        })
    };

    rig.answer(stats(StatsRequestKind::FindFocus));
    assert!(
        !rig.view.cam.visible_world().contains(far.center()),
        "an unasked reply moves nothing"
    );

    rig.answer(ToileEvent::FindResults(FindResults {
        hits: vec![eid("a"), eid("far")],
        focus: Some(eid("far")),
    }));
    assert!(matches!(
        rig.sent().as_slice(),
        [ToileCommand::RequestSelectionStats { ids, kind: StatsRequestKind::FindFocus }]
            if ids == &[eid("far")]
    ));
    rig.answer(stats(StatsRequestKind::FindFocus));
    assert!(
        rig.view.cam.visible_world().contains(far.center()),
        "the focus is in view"
    );
}

/// A press reaches the editor in its own frame, never in screen space. The
/// note sits far from the screen origin, so a press at its left edge is a
/// small local x. Read as a screen point, it would land past the end of the
/// text (`CANVAS-039`).
#[test]
fn a_press_reaches_the_editor_in_its_own_frame() {
    let far = Rect::new(600.0, 400.0, 800.0, 520.0);
    let mut rig = Rig::with_stickies(&[("b", far)]);
    rig.click(700.0, 460.0);
    rig.double_click(700.0, 460.0);
    rig.paint();
    rig.click(far.x0 + 2.0, 460.0);
    rig.type_text("X");
    rig.paint();
    let ed = rig.view.editor.as_ref().expect("still open");
    assert_eq!(
        ed.committed().as_ref().map(crate::message::Body::text),
        Some("Xhi")
    );
}

/// The board's editor reimplements no caret motion and no selection. A gesture
/// goes through the view, and its intent goes into a bare core. After each
/// step, both hold the same text and selection (`CANVAS-037`).
#[test]
fn the_board_editor_drives_the_shared_core() {
    use ambre_canvas::TextEditor;
    let key = |key: Key, mods: Flags<ModifierKeys>| InputEvent::Key { key, mods };
    let text = |s: &str| InputEvent::Text { text: s.to_owned() };
    let left = |select: ambre_canvas::Extend, word: ambre_canvas::Stride| EditIntent::Left {
        select,
        word,
    };
    let right = |select: ambre_canvas::Extend, word: ambre_canvas::Stride| EditIntent::Right {
        select,
        word,
    };
    let corpus: Vec<(InputEvent, EditIntent)> = vec![
        (text(" ab cd"), EditIntent::Insert(" ab cd".to_owned())),
        (
            key(Key::ArrowLeft, ModifierKeys::NONE),
            left(ambre_canvas::Extend::Move, ambre_canvas::Stride::Char),
        ),
        (
            key(Key::ArrowLeft, ModifierKeys::SHIFT),
            left(ambre_canvas::Extend::Select, ambre_canvas::Stride::Char),
        ),
        (
            key(Key::Backspace, ModifierKeys::NONE),
            EditIntent::Backspace,
        ),
        (
            key(Key::ArrowLeft, ModifierKeys::PRIMARY),
            left(ambre_canvas::Extend::Move, ambre_canvas::Stride::Word),
        ),
        (
            key(Key::ArrowRight, ModifierKeys::PRIMARY_SHIFT),
            right(ambre_canvas::Extend::Select, ambre_canvas::Stride::Word),
        ),
        (text("X"), EditIntent::Insert("X".to_owned())),
        (
            key(Key::Home, ModifierKeys::NONE),
            EditIntent::LineStart {
                select: ambre_canvas::Extend::Move,
            },
        ),
        (key(Key::Delete, ModifierKeys::NONE), EditIntent::Delete),
        (
            key(Key::End, ModifierKeys::SHIFT),
            EditIntent::LineEnd {
                select: ambre_canvas::Extend::Select,
            },
        ),
        (
            key(Key::ArrowRight, ModifierKeys::NONE),
            right(ambre_canvas::Extend::Move, ambre_canvas::Stride::Char),
        ),
        (
            key(Key::Home, ModifierKeys::SHIFT),
            EditIntent::LineStart {
                select: ambre_canvas::Extend::Select,
            },
        ),
        (
            InputEvent::Key {
                key: Key::Char(KeyChar::A),
                mods: ModifierKeys::PRIMARY,
            },
            EditIntent::SelectAll,
        ),
        (text("new"), EditIntent::Insert("new".to_owned())),
    ];

    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    rig.key(Key::End, ModifierKeys::NONE);
    rig.paint();
    let style = rig.view.editor.as_ref().expect("open").style().clone();
    let mut core = TextEditor::new("hi", style);
    let mut font_cx = FontContext::new();
    core.flush(
        &mut font_cx,
        ambre_core::Px::<ambre_core::View>::new(1000.0),
        ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::ONE,
    );

    for (step, (event, intent)) in corpus.into_iter().enumerate() {
        rig.input(event);
        rig.paint();
        core.push(intent);
        core.flush(
            &mut font_cx,
            ambre_core::Px::<ambre_core::View>::new(1000.0),
            ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::ONE,
        );
        let ed = rig.view.editor.as_ref().expect("still open");
        let board_text = ed.committed().unwrap_or_else(|| ed.opened().clone());
        assert_eq!(board_text.text(), core.text(), "text after step {step}");
        assert_eq!(
            ed.selected_text(),
            core.selected_text(),
            "selection after step {step}"
        );
    }
}

/// A finished export reaches the browser as one download, and nothing else
/// happens. No command leaves the view, the selection holds and the board
/// paints the same pixels (`PDF-014`).
#[test]
fn a_finished_export_is_handed_to_the_browser_and_nothing_else() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.frame();
    let _ = rig.sent();
    let selection = rig.view.selection.clone();
    assert_eq!(selection, [eid("a")]);
    let before = rig.paint();
    DOWNLOADS.with(|d| d.borrow_mut().clear());

    rig.answer(ToileEvent::Interop(
        ambre_bus::interop::InteropAnswer::ExportReady {
            file: ambre_bus::interop::ExportedFile {
                filename: ambre_client_core::ExportFilename::named(
                    "deck",
                    ambre_client_core::ExportExtension::Pdf,
                ),
                media_type: ambre_core::MediaType::from("application/pdf"),
                data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(
                    b"%PDF-1.7".to_vec(),
                ),
            },
            report: crate::message::ToileReport::new(
                ambre_bus::interop::Direction::Export,
                ambre_bus::interop::FileFormat::Pdf,
            ),
        },
    ));
    rig.frame();

    let handed = DOWNLOADS.with(|d| d.borrow().clone());
    assert_eq!(handed, [("deck.pdf".to_owned(), b"%PDF-1.7".to_vec())]);
    assert!(rig.sent().is_empty(), "the handoff sent a command");
    assert_eq!(rig.view.selection, selection);
    assert_eq!(rig.paint().ops(), before.ops(), "the board changed");
}

/// A frame from the Logic thread at `version`, holding these nodes alone.
fn frame_at(version: u64, nodes: Vec<DisplayNode>) -> ToileEvent {
    ToileEvent::ViewportData(DisplayViewport {
        version: ambre_core::Seq::nth(version),
        grid_unit: Px::<Board>::new(20.0),
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        viewport: Viewport::default(),
        nodes,
    })
}

/// The ids of the elements the view paints from.
fn shown(rig: &Rig) -> Vec<Id<Element>> {
    rig.view
        .display
        .nodes
        .iter()
        .filter_map(|n| match n {
            DisplayNode::Element(e) => Some(e.id.clone()),
            _ => None,
        })
        .collect()
}

/// `BUS-017`: an answer older than the one the view holds is dropped, and an
/// answer at the same version still lands.
#[test]
fn a_stale_viewport_answer_is_dropped_by_its_version() {
    let mut rig = Rig::new();
    rig.answer(frame_at(5, vec![DisplayNode::Element(sticky("new", A))]));
    rig.answer(frame_at(3, vec![DisplayNode::Element(sticky("old", A))]));
    assert_eq!(shown(&rig), vec![eid("new")], "the older answer is dropped");
    rig.answer(frame_at(5, vec![DisplayNode::Element(sticky("same", A))]));
    assert_eq!(shown(&rig), vec![eid("same")], "the same version lands");
}

/// `BUS-012`: two camera moves inside one frame leave the view as one
/// `SetViewport`, for the camera the second move left.
#[test]
fn two_camera_moves_in_one_frame_send_one_viewport_request() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    for dy in [40.0, 60.0] {
        rig.input(InputEvent::Wheel {
            delta: ambre_canvas::WheelDelta::pixels(ambre_core::Vector::new(
                ambre_canvas::WheelAmount::new(0.0),
                ambre_canvas::WheelAmount::new(dy),
            )),
            mods: ModifierKeys::NONE,
        });
    }
    let last = rig.view.cam.to_bus_viewport();
    rig.view.update();
    let requests: Vec<_> = rig
        .sent()
        .into_iter()
        .filter_map(|c| match c {
            ToileCommand::SetViewport(vp) => Some(vp),
            _ => None,
        })
        .collect();
    assert_eq!(requests, vec![last], "one request, for the last camera");
}

/// `ARCH-008`, `ARCH-009`: a fatal event from the Logic thread reaches the
/// page's fatal latch, and the view sends nothing after it.
#[test]
fn a_fatal_event_latches_the_page_and_silences_the_view() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    let sent = rig.from_logic.try_send(UiEvent::FatalError {
        cause: ambre_bus::FatalCause::DoorbellTaken,
    });
    assert!(sent.is_ok(), "the inbound channel has room");
    rig.view.update();
    assert!(rig.view.fatal, "the view is inert");
    assert!(ambre_canvas::fatal_message().is_some(), "the page is told");
    rig.key(Key::Char(KeyChar::Z), ModifierKeys::PRIMARY);
    assert!(rig.sent().is_empty(), "an inert view sends nothing");
}

/// `ARCH-008`: a Logic thread that dropped its end without a word is as
/// fatal to the view as one that said so.
#[test]
fn a_vanished_logic_thread_latches_the_page() {
    let Rig {
        mut view,
        from_logic,
        ..
    } = Rig::with_stickies(&[("a", A)]);
    drop(from_logic);
    view.update();
    assert!(view.fatal, "the view is inert");
    assert!(ambre_canvas::fatal_message().is_some(), "the page is told");
}

// -----------------------------------------------------------------------------
// Arrows driven through the view (`toile-connectors`)
// -----------------------------------------------------------------------------

fn cid(s: &str) -> Id<Connector> {
    Id::<Connector>::from_text(s.to_owned())
}

/// A board holding the arrow `c`, from (0, 300) to (400, 300), and these
/// stickies, with the commands of the boot drained.
fn with_arrow(stickies: &[(&str, Rect)]) -> Rig {
    let mut rig = Rig::new();
    let mut nodes = vec![DisplayNode::Connector(arrow("c"))];
    nodes.extend(
        stickies
            .iter()
            .map(|(id, bounds)| DisplayNode::Element(sticky(id, *bounds))),
    );
    rig.show(nodes);
    rig.sent();
    rig
}

/// A press at one world point, a move and a release at another.
fn drag(rig: &mut Rig, from: (f64, f64), to: (f64, f64)) {
    let from = rig.screen(from.0, from.1);
    let to = rig.screen(to.0, to.1);
    rig.press(from);
    rig.input(InputEvent::PointerMove {
        at: pointer(to.0, to.1),
    });
    rig.release(to);
}

fn creates_a_connector(sent: &[ToileCommand]) -> bool {
    sent.iter()
        .any(|c| matches!(c, ToileCommand::CreateConnector { .. }))
}

/// `TOILE-UI-214`: a connector drag released over the element it started on
/// sends nothing.
#[test]
fn an_arrow_to_its_own_source_sends_nothing() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.view.set_tool(Tool::Connector(ArrowPick::LastUsed));
    drag(&mut rig, (190.0, 60.0), (60.0, 60.0));
    assert!(!creates_a_connector(&rig.sent()));
}

/// `TOILE-UI-215`: a connector drag sends the one create on release, and
/// moves, resizes or selects nothing on the way.
#[test]
fn a_connector_drag_writes_only_its_create() {
    let mut rig = Rig::with_stickies(&[("a", A), ("b", B)]);
    rig.view.set_tool(Tool::Connector(ArrowPick::LastUsed));
    let from = rig.screen(190.0, 60.0);
    let to = rig.screen(320.0, 60.0);
    rig.press(from);
    rig.input(InputEvent::PointerMove {
        at: pointer(to.0, to.1),
    });
    assert!(rig.sent().is_empty(), "the preview is local");
    rig.release(to);
    assert!(matches!(
        rig.sent().as_slice(),
        [ToileCommand::CreateConnector { from, to, .. }] if from == &eid("a") && to == &eid("b")
    ));
    assert!(rig.view.selection.is_empty(), "the source is not selected");
    assert_eq!(shown_bounds(&rig, "a"), Some(A), "the source did not move");
}

fn shown_bounds(rig: &Rig, id: &str) -> Option<Rect> {
    rig.view.display.nodes.iter().find_map(|n| match n {
        DisplayNode::Element(e) if e.id == eid(id) => Some(e.bounds),
        _ => None,
    })
}

/// `TOILE-UI-344`: a double-click on an arrow opens the caption editor on
/// that arrow, seeded with its caption.
#[test]
fn a_double_click_on_an_arrow_opens_its_caption_editor() {
    let mut rig = with_arrow(&[]);
    rig.double_click(200.0, 300.0);
    let ed = rig.view.editor.as_ref().expect("the editor opened");
    assert_eq!(ed.target().connector(), Some(&cid("c")));
    assert_eq!(ed.opened().text(), "yes");
}

/// `TOILE-UI-345`: leaving the caption editor sends the caption once.
#[test]
fn leaving_the_caption_editor_sends_the_caption() {
    let mut rig = with_arrow(&[]);
    rig.double_click(200.0, 300.0);
    rig.type_text("!");
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.paint();
    assert!(rig.view.editor.is_none());
    assert!(matches!(
        rig.sent().as_slice(),
        [ToileCommand::SetConnectorLabel { id, base, text }]
            if id == &cid("c") && base == "yes" && text == "yes!"
    ));
}

/// `TOILE-UI-363`: leaving the caption editor with the caption as it opened
/// sends nothing.
#[test]
fn an_untouched_caption_editor_sends_nothing() {
    let mut rig = with_arrow(&[]);
    rig.double_click(200.0, 300.0);
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.paint();
    assert!(rig.view.editor.is_none());
    assert!(
        !rig.sent()
            .iter()
            .any(|c| matches!(c, ToileCommand::SetConnectorLabel { .. })),
        "an unchanged caption is not written"
    );
}

/// `TOILE-UI-350`: a click on an arrow with nothing else under it selects
/// the arrow.
#[test]
fn a_click_on_a_bare_arrow_selects_it() {
    let mut rig = with_arrow(&[]);
    rig.click(200.0, 300.0);
    assert_eq!(rig.view.arrows, [cid("c")]);
}

/// `TOILE-UI-359`: a click on an element lying over an arrow takes the
/// element, and the arrow under it stays unselected.
#[test]
fn a_click_on_an_element_over_an_arrow_takes_the_element() {
    let mut rig = with_arrow(&[("s", Rect::new(150.0, 250.0, 250.0, 350.0))]);
    rig.click(200.0, 300.0);
    assert_eq!(rig.view.selection, [eid("s")]);
    assert!(rig.view.arrows.is_empty());
}

/// `TOILE-UI-352`: dragging the far handle of the selected arrow onto a
/// shape re-aims that end at the shape, on the side the pointer aimed at.
#[test]
fn an_endpoint_dragged_onto_a_shape_re_aims_that_end() {
    let mut rig = with_arrow(&[("b", Rect::new(500.0, 250.0, 700.0, 350.0))]);
    rig.click(200.0, 300.0);
    rig.sent();
    drag(&mut rig, (400.0, 300.0), (510.0, 300.0));
    assert!(matches!(
        rig.sent().as_slice(),
        [ToileCommand::RetargetConnector { id, endpoint: End::To, to, anch: Anchor::Left }]
            if id == &cid("c") && to == &eid("b")
    ));
}

/// `TOILE-UI-372`: an endpoint handle released over empty board sends
/// nothing, and the arrow stays selected.
#[test]
fn an_endpoint_released_over_empty_board_leaves_the_arrow() {
    let mut rig = with_arrow(&[]);
    rig.click(200.0, 300.0);
    rig.sent();
    drag(&mut rig, (400.0, 300.0), (900.0, 600.0));
    assert!(
        !rig.sent()
            .iter()
            .any(|c| matches!(c, ToileCommand::RetargetConnector { .. })),
        "a release over nothing re-aims nothing"
    );
    assert_eq!(rig.view.arrows, [cid("c")]);
}

/// `TOILE-UI-354`: selecting an arrow empties the element selection, an
/// element click drops the arrow, and a marquee over both takes the
/// element alone.
#[test]
fn a_click_takes_an_arrow_or_an_element_never_both() {
    let mut rig = with_arrow(&[("a", A)]);
    rig.click(50.0, 50.0);
    assert_eq!(rig.view.selection, [eid("a")]);
    rig.click(300.0, 300.0);
    assert_eq!(rig.view.arrows, [cid("c")]);
    assert!(rig.view.selection.is_empty(), "the arrow empties it");
    rig.click(50.0, 50.0);
    assert!(
        rig.view.arrows.is_empty(),
        "the element click drops the arrow"
    );
    // A click on empty board clears the arrow.
    rig.click(300.0, 300.0);
    rig.click(-300.0, -300.0);
    assert!(rig.view.arrows.is_empty());
}

/// The deletes and the moves in the paint order the view sent.
fn node_writes(sent: Vec<ToileCommand>) -> Vec<Vec<NodeId>> {
    sent.into_iter()
        .filter_map(|c| match c {
            ToileCommand::DeleteNodes { nodes } | ToileCommand::ReorderAll { nodes, .. } => {
                Some(nodes)
            }
            _ => None,
        })
        .collect()
}

/// `BUS-051`: a note dragged just before the user lost the right to write is
/// drawn moved. The gate takes the command, and the note goes back.
#[test]
fn a_move_the_gate_took_goes_back() {
    let mut wired = Wired::selecting(1);
    wired.rig.view.selection.clear();
    drag(&mut wired.rig, (50.0, 40.0), (90.0, 90.0));
    assert!(
        !wired.rig.view.gesture_overrides.is_empty(),
        "the view draws ahead"
    );
    wired.rig.sent();
    for event in wired.state.whole_state() {
        wired.rig.answer(event);
    }
    wired.rig.view.update();
    assert!(wired.rig.view.gesture_overrides.is_empty());
}

/// `BUS-050`: a reader drags a note, and it goes back once the drag ends. A
/// double-click opens no editor, and a click still selects.
#[test]
fn a_reader_moves_nothing_and_opens_no_editor() {
    let mut rig = Rig::with_stickies(&[("a", A), ("b", B)]);
    let (tx, rx) = ambre_bus::conduit::local(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<64>(),
    );
    let lane = ambre_bus::Lane::new(tx);
    lane.set_role(rig.view.document_id, ambre_core::Role::Viewer);
    rig.view.outbox = ambre_bus::Outbox::new(lane.port());
    rig.to_logic = rx;
    drag(&mut rig, (50.0, 50.0), (90.0, 90.0));
    assert!(
        rig.view.gesture_overrides.is_empty(),
        "the note stays moved"
    );
    assert!(lane.take_read_only_attempt());
    rig.double_click(50.0, 50.0);
    assert!(rig.view.editor.is_none(), "an editor opened");
    rig.click(50.0, 50.0);
    assert_eq!(rig.view.selection, [eid("a")]);
    assert!(rig.sent().iter().all(|command| !command.is_mutating()));
}

/// `TOILE-UI-521`: `Shift` with a click adds an element, and takes it out the
/// second time. A press that moves drags the whole selection instead.
#[test]
fn a_shift_click_adds_an_element_and_takes_it_out() {
    let mut rig = Rig::with_stickies(&[("a", A), ("b", B)]);
    rig.click(50.0, 50.0);
    rig.shift_click(350.0, 50.0);
    assert_eq!(rig.view.selection, [eid("a"), eid("b")]);
    rig.sent();
    rig.shift_drag((350.0, 50.0), (380.0, 90.0));
    assert!(
        matches!(
            rig.sent().as_slice(),
            [.., ToileCommand::MoveElements { ids, .. }] if ids == &[eid("a"), eid("b")]
        ),
        "a drag under Shift moves, on both axes"
    );
    assert_eq!(rig.view.selection, [eid("a"), eid("b")]);
    rig.shift_click(50.0, 50.0);
    assert_eq!(rig.view.selection, [eid("b")]);
    // One element more, dragged in the same gesture.
    rig.sent();
    rig.shift_drag((50.0, 50.0), (60.0, 60.0));
    assert!(matches!(
        rig.sent().as_slice(),
        [.., ToileCommand::MoveElements { ids, .. }] if ids == &[eid("b"), eid("a")]
    ));
}

/// `TOILE-UI-522`: `Shift` with a marquee adds what it covers and takes
/// nothing out, and a click on empty board under `Shift` clears nothing.
#[test]
fn a_shift_marquee_adds_what_it_covers() {
    let mut rig = Rig::with_stickies(&[("a", A), ("b", B)]);
    rig.click(50.0, 50.0);
    rig.shift_drag((900.0, 700.0), (290.0, -20.0));
    assert_eq!(rig.view.selection, [eid("a"), eid("b")]);
    rig.shift_drag((-20.0, -20.0), (290.0, 300.0));
    assert_eq!(rig.view.selection, [eid("a"), eid("b")], "it adds only");
    rig.shift_click(-300.0, -300.0);
    assert_eq!(rig.view.selection, [eid("a"), eid("b")]);
    rig.marquee((900.0, 700.0), (290.0, -20.0));
    assert_eq!(rig.view.selection, [eid("b")], "without Shift it replaces");
}

/// `TOILE-UI-523`: `Shift` with a click adds an arrow beside the selected
/// elements and takes it out. Its end handles leave with the first neighbour.
#[test]
fn a_shift_click_adds_an_arrow_and_takes_it_out() {
    let mut rig = with_arrow(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.shift_click(300.0, 300.0);
    assert_eq!(rig.view.selection, [eid("a")]);
    assert_eq!(rig.view.arrows, [cid("c")]);
    // A plain click on a selected element keeps the whole selection.
    rig.click(50.0, 50.0);
    assert_eq!(rig.view.arrows, [cid("c")]);
    assert!(rig.view.editor.is_none(), "it is not the sole selection");
    rig.shift_click(300.0, 300.0);
    assert!(rig.view.arrows.is_empty());
    assert_eq!(rig.view.selection, [eid("a")]);
}

/// `TOILE-UI-524`: a marquee takes the arrows whose half-way point it holds,
/// and `Shift` adds them to what was selected.
#[test]
fn a_marquee_takes_the_arrows_it_covers() {
    let mut rig = with_arrow(&[("a", A)]);
    rig.marquee((-20.0, -20.0), (900.0, 700.0));
    assert_eq!(rig.view.selection, [eid("a")]);
    assert_eq!(rig.view.arrows, [cid("c")]);
    rig.marquee((-20.0, -20.0), (210.0, 210.0));
    assert!(rig.view.arrows.is_empty(), "one end is not the arrow");
    rig.shift_drag((900.0, 700.0), (190.0, 250.0));
    assert_eq!(rig.view.selection, [eid("a")]);
    assert_eq!(rig.view.arrows, [cid("c")]);
}

/// `TOILE-UI-525`: a delete and a move in the paint order take the elements
/// and the arrows in one command.
#[test]
fn a_mixed_selection_deletes_and_reorders_as_one() {
    let both = [NodeId::Element(eid("a")), NodeId::Connector(cid("c"))];
    let mut rig = with_arrow(&[("a", A)]);
    rig.marquee((-20.0, -20.0), (900.0, 700.0));
    rig.sent();
    rig.view.apply_menu_command(super::super::menu::SEND_BACK);
    assert_eq!(node_writes(rig.sent()), [both.to_vec()]);
    rig.key(Key::Delete, ModifierKeys::NONE);
    assert_eq!(node_writes(rig.sent()), [both.to_vec()]);
    assert!(rig.view.selection.is_empty() && rig.view.arrows.is_empty());

    rig.marquee((-20.0, -20.0), (900.0, 700.0));
    rig.sent();
    rig.view.apply_menu_command(super::super::menu::DELETE);
    assert_eq!(node_writes(rig.sent()), [both.to_vec()]);
    assert!(rig.view.selection.is_empty() && rig.view.arrows.is_empty());
}

/// `TOILE-UI-526`: a click under `Shift` on the selected note opens no
/// editor, and a drawing or a resize under `Shift` is the plain one.
#[test]
fn shift_opens_nothing_and_changes_no_other_gesture() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.shift_click(50.0, 50.0);
    assert!(rig.view.editor.is_none() && rig.view.selection.is_empty());

    let geometry = |sent: Vec<ToileCommand>| {
        let boxes: Vec<Rect> = sent
            .into_iter()
            .filter_map(|c| match c {
                ToileCommand::ResizeElement { new, .. } => Some(new),
                ToileCommand::DrawShape { area, .. } => Some(area.rect),
                _ => None,
            })
            .collect();
        assert_eq!(boxes.len(), 1);
        boxes
    };
    let corner = (A.x1, A.y1);
    let to = (A.x1 + 40.0, A.y1 + 10.0);
    let mut seen = Vec::new();
    for shift in [false, true] {
        let mut rig = Rig::with_stickies(&[("a", A)]);
        rig.click(50.0, 50.0);
        rig.sent();
        if shift {
            rig.shift_drag(corner, to);
        } else {
            drag(&mut rig, corner, to);
        }
        let resized = geometry(rig.sent());
        rig.view
            .set_tool(Tool::Shape(crate::message::DrawnShape::Rectangle));
        if shift {
            rig.shift_drag((400.0, 200.0), (460.0, 220.0));
        } else {
            drag(&mut rig, (400.0, 200.0), (460.0, 220.0));
        }
        seen.push((resized, geometry(rig.sent())));
    }
    assert_eq!(seen[0], seen[1]);
}

/// `TOILE-UI-526`: a click under `Shift` selects an embed and leaves the focus
/// on the board, where a plain click enters it.
#[test]
fn a_shift_click_selects_an_embed_and_enters_nothing() {
    let embed = DisplayElement {
        kind: ElementKind::DocEmbed,
        geom: crate::message::DisplayGeom::DocEmbed {
            document_id: Id::<Document>::mint(),
            doc_type: ambre_core::DocType::Trame,
            focused: crate::message::InputFocus::Board,
        },
        ..sticky("d", A)
    };
    let mut rig = Rig::new();
    rig.show(vec![DisplayNode::Element(embed)]);
    rig.shift_click(50.0, 50.0);
    assert_eq!(rig.view.selection, [eid("d")]);
    assert!(rig.view.embed_focus.current().is_none());
    rig.click(50.0, 50.0);
    assert_eq!(rig.view.embed_focus.current(), Some(&eid("d")));
}

/// `TOILE-352`: the style of the panel goes to every selected arrow in one
/// command, and to the elements alone when the selection holds both.
#[test]
fn a_style_reaches_every_selected_arrow() {
    let mut rig = Rig::new();
    let mut second = arrow("d");
    second.path = kurbo::Affine::translate((0.0, 100.0)) * second.path;
    second.style.stroke_w = Px::new(9.0);
    rig.show(vec![
        DisplayNode::Connector(arrow("c")),
        DisplayNode::Connector(second),
        DisplayNode::Element(sticky("a", A)),
    ]);
    rig.marquee((-20.0, 250.0), (900.0, 700.0));
    assert_eq!(rig.view.arrows, [cid("c"), cid("d")]);
    let shown = rig.view.panel_model().expect("arrows carry a style");
    assert_eq!(shown.mixed.stroke_w, crate::ui::style::Mix::Mixed);
    rig.sent();
    write_look(&mut rig, LookEdit::Fill(None));
    assert!(matches!(
        rig.sent().as_slice(),
        [ToileCommand::RestyleConnectors { ids, .. }] if ids == &[cid("c"), cid("d")]
    ));
    rig.shift_click(50.0, 50.0);
    rig.answer(ToileEvent::SelectionData {
        elements: vec![sticky("a", A)],
        framed: Vec::new(),
        missing: Vec::new(),
        own: Default::default(),
        texts: Vec::new(),
    });
    rig.sent();
    write_look(&mut rig, LookEdit::Fill(None));
    assert!(matches!(
        rig.sent().as_slice(),
        [ToileCommand::RestyleElements { ids, .. }] if ids == &[eid("a")]
    ));
}

/// The live stroke each presence sample sent since the last call carried.
fn live_strokes(sent: &[ToileCommand]) -> Vec<Option<usize>> {
    sent.iter()
        .filter_map(|c| match c {
            ToileCommand::Presence { payload, .. } => {
                Some(payload.live_stroke.as_ref().map(Vec::len))
            }
            _ => None,
        })
        .collect()
}

/// `TOILE-106`: while a user draws, each frame's presence sample carries the
/// stroke as it grows, and the sample after the release carries none.
#[test]
fn each_frame_offers_the_stroke_being_drawn_to_the_others() {
    let mut rig = Rig::new();
    rig.sent();
    rig.view.set_tool(Tool::Draw);
    let start = rig.screen(0.0, 0.0);
    rig.press(start);
    let mut t = 100.0;
    let mut seen = Vec::new();
    for i in 1..4 {
        let (x, y) = rig.screen(i as f64 * 10.0, 0.0);
        rig.input(InputEvent::PointerMove { at: pointer(x, y) });
        rig.view
            .plan_repaint(Instant::<PageLoad>::new(t), ambre_canvas::HudTick::Idle);
        t += 16.0;
        seen.extend(live_strokes(&rig.sent()));
    }
    assert_eq!(
        seen,
        [Some(2), Some(3), Some(4)],
        "one growing sample a frame"
    );
    let end = rig.screen(40.0, 0.0);
    rig.release(end);
    rig.view
        .plan_repaint(Instant::<PageLoad>::new(t), ambre_canvas::HudTick::Idle);
    assert_eq!(live_strokes(&rig.sent()), [None], "the trail ends");
}

// -- The inline editor (`toile-text-editing`) --------------------------------

/// The commands that change the document. Reads, presence and the viewport
/// the view asks for are left out.
fn writes(sent: Vec<ToileCommand>) -> Vec<ToileCommand> {
    sent.into_iter()
        .filter(|c| {
            !matches!(
                c,
                ToileCommand::RequestSelectionStats { .. }
                    | ToileCommand::RequestSelectionData { .. }
                    | ToileCommand::RequestBoardIds
                    | ToileCommand::RequestMedia { .. }
                    | ToileCommand::SetViewport { .. }
                    | ToileCommand::Presence { .. }
                    | ToileCommand::ReadComments { .. }
                    | ToileCommand::WatchNotes(_)
                    | ToileCommand::PictureSlides { .. }
                    | ToileCommand::ReadDeck
            )
        })
        .collect()
}

/// The element the open editor writes to.
fn editing(rig: &Rig) -> Option<Id<Element>> {
    rig.view
        .editor
        .as_ref()
        .and_then(|ed| ed.target().element().cloned())
}

/// A picture: an element that carries no body.
fn picture(id: &str, bounds: Rect) -> DisplayElement {
    DisplayElement {
        kind: ElementKind::Image,
        geom: crate::message::DisplayGeom::Image(None),
        ..sticky(id, bounds)
    }
}

/// A rectangle that holds `label`, its body (`TOILE-309`).
fn labelled(id: &str, bounds: Rect, label: &str) -> DisplayElement {
    DisplayElement {
        kind: ElementKind::Shape(crate::message::ShapeKind::Rect),
        geom: crate::message::DisplayGeom::Rect(label.into()),
        ..sticky(id, bounds)
    }
}

/// A rectangle shape that holds no label.
fn shape(id: &str, bounds: Rect) -> DisplayElement {
    DisplayElement {
        kind: ElementKind::Shape(crate::message::ShapeKind::Rect),
        geom: crate::message::DisplayGeom::Rect(String::new().into()),
        ..sticky(id, bounds)
    }
}

/// `TOILE-UI-059`, `TOILE-UI-193`: a note placed with the tool opens its
/// editor once the board answers with it, and the tool is back on select.
/// Another create's reply claims nothing.
#[test]
fn a_placed_note_opens_its_editor_and_the_tool_returns_to_select() {
    let mut rig = Rig::new();
    rig.sent();
    rig.view
        .set_tool(Tool::Sticky(Rgba::from_bits(0xffeb_3bff)));
    rig.click(600.0, 400.0);
    let token = rig.sent().iter().find_map(|c| match c {
        ToileCommand::CreateElement {
            kind: ElementKind::Sticky,
            correlate,
            ..
        } => Some(*correlate),
        _ => None,
    });
    assert_eq!(rig.view.machine.tool(), Tool::Select, "one note a click");
    let token = token.expect("the click places a note");
    rig.answer(ToileEvent::ElementCreated {
        id: eid("n"),
        correlate: token,
    });
    assert_eq!(editing(&rig), None, "no geometry yet");
    rig.show(vec![DisplayNode::Element(sticky("n", A))]);
    assert_eq!(editing(&rig), Some(eid("n")));
}

/// `TOILE-UI-198`, `TOILE-UI-196`, `TOILE-UI-201`: a second click on the
/// sole selection opens its editor. The open writes nothing and moves no
/// camera, and the body it opens on is the committed one.
#[test]
fn a_second_click_on_the_sole_selection_opens_its_editor() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    assert_eq!(editing(&rig), None, "the first click only selects");
    let cam = (rig.view.cam.zoom, rig.view.cam.world_to_screen());
    rig.sent();
    rig.click(50.0, 50.0);
    assert_eq!(editing(&rig), Some(eid("a")));
    rig.frame();
    rig.paint();
    assert!(writes(rig.sent()).is_empty(), "entering is not editing");
    assert_eq!((rig.view.cam.zoom, rig.view.cam.world_to_screen()), cam);
    let opened = rig
        .view
        .editor
        .as_ref()
        .map(|e| e.opened().text().to_owned());
    assert_eq!(opened.as_deref(), Some("hi"));
    assert_eq!(shown_bounds(&rig, "a"), Some(A));
}

/// `TOILE-UI-199`: a press on the selected note that travels before its
/// release is a move, and opens nothing.
#[test]
fn a_drag_over_the_selected_note_opens_no_editor() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    drag(&mut rig, (50.0, 50.0), (90.0, 80.0));
    assert_eq!(editing(&rig), None);
}

/// `TOILE-UI-200`: a double-click inside a wider selection opens the editor
/// and narrows the selection to the element under edit.
#[test]
fn an_open_editor_is_the_whole_selection() {
    let mut rig = Rig::with_stickies(&[("a", A), ("b", B)]);
    rig.marquee((-20.0, -20.0), (600.0, 300.0));
    assert_eq!(rig.view.selection, [eid("a"), eid("b")]);
    rig.double_click(50.0, 50.0);
    assert_eq!(editing(&rig), Some(eid("a")));
    assert_eq!(rig.view.selection, [eid("a")]);
}

/// `TOILE-UI-184`: a shape carries no body. A second click, a double-click
/// and a typed key each leave it without an editor.
#[test]
fn an_element_without_a_body_opens_no_editor() {
    let mut rig = Rig::new();
    rig.show(vec![DisplayNode::Element(picture("s", A))]);
    rig.click(50.0, 50.0);
    assert_eq!(rig.view.selection, [eid("s")]);
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    rig.key(Key::Char(KeyChar::X), ModifierKeys::NONE);
    assert!(rig.view.editor.is_none());
}

/// `TOILE-UI-060`, `TOILE-UI-202`, `TOILE-UI-203`: a printable key over one
/// selected note opens its editor and is not consumed. The character then
/// replaces the body rather than extending it.
#[test]
fn a_typed_character_opens_the_editor_and_replaces_the_body() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.sent();
    assert!(
        !rig.key(Key::Char(KeyChar::X), ModifierKeys::NONE),
        "the key reaches the text pipe"
    );
    assert_eq!(editing(&rig), Some(eid("a")));
    rig.type_text("x");
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.paint();
    assert!(matches!(
        writes(rig.sent()).as_slice(),
        [ToileCommand::SetText { id, base, text }]
            if id == &eid("a") && base.text() == "hi" && text.text() == "x"
    ));
}

/// `TOILE-UI-060`, `TOILE-UI-393`: a letter that also names a tool is text
/// while one element takes it, and a tool key over anything else. The pipe
/// says so before the key comes, since the keymap reads it first.
#[test]
fn a_tool_letter_is_text_over_one_selected_note() {
    let mut rig = Rig::new();
    rig.show(vec![
        DisplayNode::Element(sticky("a", A)),
        DisplayNode::Element(sticky("b", B)),
        DisplayNode::Element(picture("s", Rect::new(0.0, 200.0, 100.0, 260.0))),
    ]);
    assert!(!rig.view.pipe_typing(), "nothing is selected");
    rig.click(50.0, 50.0);
    assert!(rig.view.pipe_typing(), "one note takes the letter");
    rig.click(50.0, 230.0);
    assert!(!rig.view.pipe_typing(), "a picture carries no text");
    rig.marquee((-20.0, -20.0), (600.0, 150.0));
    assert_eq!(rig.view.selection, [eid("a"), eid("b")]);
    assert!(!rig.view.pipe_typing(), "two notes");
}

/// `TOILE-UI-533`, `TOILE-UI-060`: a letter right behind the `Escape` of an
/// editor opens it again, and is the whole body.
#[test]
fn a_letter_behind_the_escape_of_an_editor_replaces_the_body() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.click(50.0, 50.0);
    rig.key(Key::Escape, ModifierKeys::NONE);
    assert!(rig.view.pipe_typing());
    assert!(
        !rig.key(Key::Char(KeyChar::N), ModifierKeys::NONE),
        "the browser hands the letter next"
    );
    rig.type_text("n");
    rig.paint();
    rig.frame();
    assert_eq!(editing(&rig), Some(eid("a")));
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.paint();
    assert!(matches!(
        writes(rig.sent()).as_slice(),
        [ToileCommand::SetText { text, .. }] if text.text() == "n"
    ));
}

/// `TOILE-UI-204`: the space bar over a selected note arms the pan.
#[test]
fn the_space_bar_opens_no_editor() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    assert!(
        rig.key(Key::Space, ModifierKeys::NONE),
        "space is the board's"
    );
    assert!(rig.view.editor.is_none());
}

/// `TOILE-UI-205`: with no selection, two notes, or a shape selected, a
/// typed key opens nothing.
#[test]
fn a_key_over_anything_but_one_note_opens_no_editor() {
    let mut rig = Rig::new();
    rig.show(vec![
        DisplayNode::Element(sticky("a", A)),
        DisplayNode::Element(sticky("b", B)),
        DisplayNode::Element(picture("s", Rect::new(0.0, 200.0, 100.0, 260.0))),
    ]);
    rig.key(Key::Char(KeyChar::X), ModifierKeys::NONE);
    assert!(rig.view.editor.is_none(), "nothing selected");
    rig.marquee((-20.0, -20.0), (600.0, 150.0));
    assert_eq!(rig.view.selection, [eid("a"), eid("b")]);
    rig.key(Key::Char(KeyChar::X), ModifierKeys::NONE);
    assert!(rig.view.editor.is_none(), "two notes");
    rig.click(50.0, 230.0);
    assert_eq!(rig.view.selection, [eid("s")]);
    rig.key(Key::Char(KeyChar::X), ModifierKeys::NONE);
    assert!(rig.view.editor.is_none(), "a picture");
}

/// `TOILE-UI-184`, `TOILE-UI-061`: a rectangle carries a label. A
/// double-click, `Enter` and a typed key each open its editor, and a close
/// writes the label once.
#[test]
fn a_shape_opens_its_label_like_a_note() {
    let mut rig = Rig::new();
    rig.show(vec![DisplayNode::Element(labelled("r", A, "Discovery"))]);
    rig.sent();
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    assert_eq!(editing(&rig), Some(eid("r")), "a double-click");
    assert_eq!(
        rig.view
            .editor
            .as_ref()
            .map(|ed| ed.opened().text().to_owned()),
        Some("Discovery".to_owned()),
        "the label is kept"
    );
    rig.type_text("!");
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.paint();
    assert!(matches!(
        writes(rig.sent()).as_slice(),
        [ToileCommand::SetText { id, base, text }]
            if id == &eid("r") && base.text() == "Discovery" && text.text() == "Discovery!"
    ));
    assert_eq!(rig.view.selection, [eid("r")]);
    assert!(rig.key(Key::Enter, ModifierKeys::NONE), "Enter opens it");
    assert_eq!(editing(&rig), Some(eid("r")));
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.paint();
    rig.sent();
    assert!(!rig.key(Key::Char(KeyChar::X), ModifierKeys::NONE));
    assert_eq!(editing(&rig), Some(eid("r")), "a typed key");
}

/// `TOILE-UI-206`, `TOILE-UI-064`, `TOILE-UI-208`: an edit of many keystrokes
/// leaves as one body write and nothing else. The element stays selected,
/// and the camera and the tool are as they were.
#[test]
fn a_close_writes_the_body_once_and_keeps_the_element_selected() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    let cam = (rig.view.cam.zoom, rig.view.cam.world_to_screen());
    rig.sent();
    for ch in ["a", "b", "c"] {
        rig.type_text(ch);
        rig.paint();
    }
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.paint();
    rig.frame();
    assert!(rig.view.editor.is_none());
    assert!(matches!(
        writes(rig.sent()).as_slice(),
        [ToileCommand::SetText { text, .. }] if text.text() == "hiabc"
    ));
    assert_eq!(rig.view.selection, [eid("a")]);
    assert_eq!((rig.view.cam.zoom, rig.view.cam.world_to_screen()), cam);
    assert_eq!(rig.view.machine.tool(), Tool::Select);
    assert_eq!(shown_bounds(&rig, "a"), Some(A));
}

/// Where each glyph run a paint drew lands on screen, in order. The pushed
/// transforms around a run are folded into its own, rounded to a millipixel.
fn glyph_runs(surface: &ambre_draw::testing::RecordingSurface) -> Vec<[i64; 6]> {
    use ambre_draw::testing::DrawOp;
    let mut stack = vec![kurbo::Affine::IDENTITY];
    let mut runs = Vec::new();
    for op in surface.ops() {
        let top = stack.last().copied().unwrap_or_default();
        match op {
            DrawOp::PushTransform { transform } => stack.push(top * *transform),
            DrawOp::PopTransform => {
                stack.pop();
            }
            DrawOp::Glyphs { transform, .. } => {
                runs.push(
                    (top * *transform)
                        .as_coeffs()
                        .map(|c| (c * 1000.0).round() as i64),
                );
            }
            _ => {}
        }
    }
    runs
}

/// `TOILE-UI-189`, `TOILE-UI-191`: the editor paints its body where the
/// committed body was, and the committed body is not painted under it.
#[test]
fn the_body_under_edit_replaces_the_committed_one_in_place() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    let committed = glyph_runs(&rig.paint());
    assert!(!committed.is_empty());
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    let edited = glyph_runs(&rig.paint());
    assert_eq!(edited, committed, "one body, at the same origin");
}

/// `TOILE-310`, `TOILE-UI-443`: a label sits centred in its shape, both
/// ways, and the editor paints it where the board did, within half a pixel.
#[test]
fn a_label_under_edit_stays_centred_in_its_shape() {
    let mut rig = Rig::new();
    rig.show(vec![DisplayNode::Element(labelled("r", A, "Discovery"))]);
    let committed = glyph_runs(&rig.paint());
    let [run] = committed.as_slice() else {
        panic!("one line of label, read {committed:?}");
    };
    // The run starts well right of the left edge, and its baseline sits
    // halfway down: the label is centred, not set at the top-left corner.
    let (x, y) = (run[4] as f64 / 1000.0, run[5] as f64 / 1000.0);
    let ((x0, y0), (_, y1)) = (rig.screen(A.x0, A.y0), rig.screen(A.x1, A.y1));
    assert!(
        x > x0 + 40.0,
        "centred across, read x {x} in a box from {x0}"
    );
    assert!(
        y > y0 + 50.0 && y < y1 - 20.0,
        "centred down, read y {y} in a box from {y0} to {y1}"
    );
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    assert_eq!(editing(&rig), Some(eid("r")));
    let edited = glyph_runs(&rig.paint());
    assert_eq!(
        edited.len(),
        committed.len(),
        "one label on screen, not two"
    );
    for (e, c) in edited.iter().zip(&committed) {
        assert!(
            e.iter().zip(c).all(|(a, b)| (a - b).abs() <= 500),
            "the label moved under edit: {e:?} against {c:?}"
        );
    }
}

/// `TOILE-311`, `TOILE-312`: a label draws in the mockup's ink for its fill.
/// An automatic size draws at 14 pixels, and the editor keeps both. A fill
/// off the panel takes a dark shade of its hue, and a dark fill the light
/// ink.
#[test]
fn a_label_draws_in_the_ink_and_size_of_the_mockup() {
    use crate::ui::walk::{TextHost, resolved_text_ink, sticky_or_style_font_size};
    let apricot = Rgba::from_bits(0xFBE7_D2FF);
    let mut rect = labelled("r", A, "Discovery");
    rect.style = ElementStyle {
        fill: Some(apricot),
        ..ElementStyle::for_kind(ElementKind::Shape(ShapeKind::Rect))
    };
    let mut rig = Rig::new();
    rig.show(vec![DisplayNode::Element(rect.clone())]);
    let inks: Vec<[u8; 4]> = rig
        .paint()
        .ops()
        .iter()
        .filter_map(|op| match op {
            ambre_draw::testing::DrawOp::Glyphs { color, .. } => {
                color.map(|c| c.to_rgba8().to_u8_array())
            }
            _ => None,
        })
        .collect();
    assert_eq!(inks, vec![[0x5B, 0x34, 0x12, 0xFF]], "the mockup's ink");
    let size = sticky_or_style_font_size(TextHost::Shape, &rect.style, A);
    assert_eq!(size, Px::<ambre_core::Doc>::new(14.0), "the mockup's size");
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    let pinned = rig
        .view
        .editor
        .as_ref()
        .map(|ed| ed.style().clone())
        .expect("an editor");
    assert_eq!(pinned.base_size, size, "the size under edit");
    assert_eq!(
        pinned.color.to_rgba8().to_u8_array(),
        [0x5B, 0x34, 0x12, 0xFF]
    );
    // A fill off the panel: a dark shade of its hue, which reads.
    let coral = Rgba::from_bits(0xF4A0_90FF);
    let shade = resolved_text_ink(TextHost::Shape, None, Some(coral)).expect("an ink");
    let [r, g, b, _] = shade.channels();
    assert!(r > g && r > b && r < 0x80, "a dark red shade, read {shade}");
    assert!(crate::ui::walk::contrast(shade, coral) >= 4.5);
    // A dark fill: the light ink a note takes.
    assert_eq!(
        resolved_text_ink(TextHost::Shape, None, Some(Rgba::from_bits(0x2020_20FF))),
        Some(crate::ui::walk::STICKY_INK_ON_DARK)
    );
}

/// `TOILE-315`: a label draws at the medium weight of the mockup, and keeps
/// it under edit. A note keeps the regular weight, and a bold label the bold
/// one.
#[test]
fn a_label_draws_at_the_medium_weight_of_the_mockup() {
    use crate::ui::walk::TextHost;
    use ambre_canvas::FaceWeight;
    use ambre_core::{Bounded, FontWeight};
    let regular = Bounded::<FontWeight>::REGULAR;
    let bold = Bounded::<FontWeight>::BOLD;
    assert_eq!(TextHost::Shape.face_weight(regular), FaceWeight::Medium);
    assert_eq!(TextHost::Shape.face_weight(bold), FaceWeight::Bold);
    assert_eq!(TextHost::Sticky.face_weight(regular), FaceWeight::Regular);
    assert_eq!(TextHost::Text.face_weight(regular), FaceWeight::Regular);
    assert_eq!(TextHost::Shape.editor_weight(bold), bold);
    let rect = labelled("r", A, "Discovery");
    let mut rig = Rig::new();
    rig.show(vec![DisplayNode::Element(rect)]);
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    let pinned = rig
        .view
        .editor
        .as_ref()
        .map(|ed| ed.style().weight)
        .expect("an editor");
    assert_eq!(
        pinned,
        Bounded::<FontWeight>::MEDIUM,
        "the weight under edit"
    );
}

/// `TOILE-UI-192`: the caret shows for one half of the cycle and hides for
/// the other.
#[test]
fn the_caret_blinks() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    let ops_at = |rig: &mut Rig, t: f64| {
        rig.view
            .plan_repaint(Instant::<PageLoad>::new(t), ambre_canvas::HudTick::Idle);
        rig.paint().ops().len()
    };
    let on = ops_at(&mut rig, 0.0);
    let off = ops_at(&mut rig, 600.0);
    assert_eq!(on, off + 1, "the caret is one op");
    assert_eq!(ops_at(&mut rig, 1100.0), on, "and back within the second");
}

/// `TOILE-UI-190`: a rotated note keeps its rotation under the editor. Each
/// run lands where the committed run did, rotation included.
#[test]
fn a_rotated_note_keeps_its_rotation_while_edited() {
    let mut note = sticky("a", A);
    let c = A.center().to_vec2();
    note.transform = kurbo::Affine::translate(c)
        * kurbo::Affine::rotate(std::f64::consts::FRAC_PI_6)
        * kurbo::Affine::translate(-c);
    let mut rig = Rig::new();
    rig.show(vec![DisplayNode::Element(note)]);
    let committed = glyph_runs(&rig.paint());
    assert!(committed.iter().all(|r| r[1] != 0), "the body is rotated");
    rig.click(100.0, 60.0);
    rig.double_click(100.0, 60.0);
    assert_eq!(editing(&rig), Some(eid("a")));
    assert_eq!(glyph_runs(&rig.paint()), committed);
}

/// `TOILE-UI-115`, `TOILE-UI-116`: a step asks for the
/// focus box and recentres on it when the answer lands. The zoom and the
/// selection are as they were before the search.
#[test]
fn a_find_step_recentres_without_a_zoom_or_a_selection() {
    use crate::message::{Elements, FindResults, SelectionStats};
    let far = Rect::new(5000.0, 4000.0, 5100.0, 4080.0);
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    let zoom = rig.view.cam.zoom;
    rig.sent();
    rig.answer(ToileEvent::FindResults(FindResults {
        hits: vec![eid("a"), eid("far")],
        focus: Some(eid("far")),
    }));
    assert!(matches!(
        rig.sent().as_slice(),
        [ToileCommand::RequestSelectionStats { ids, kind: StatsRequestKind::FindFocus }]
            if ids == &[eid("far")]
    ));
    rig.answer(ToileEvent::SelectionStats(SelectionStats {
        count: Count::<Elements>::new(1),
        bounds: Some(far),
        kind: StatsRequestKind::FindFocus,
    }));
    let centre = rig.view.cam.visible_world().center();
    assert!((centre - far.center()).hypot() < 1e-6, "on the match");
    assert_eq!(rig.view.cam.zoom, zoom, "the zoom is kept");
    assert_eq!(rig.view.selection, [eid("a")], "a match is not selected");
}

fn wheel(rig: &mut Rig, (dx, dy): (f64, f64), delta_mode: u32, mods: Flags<ModifierKeys>) {
    rig.input(InputEvent::Wheel {
        delta: ambre_canvas::WheelDelta::new(
            ambre_core::Vector::new(
                ambre_canvas::WheelAmount::new(dx),
                ambre_canvas::WheelAmount::new(dy),
            ),
            ambre_canvas::WheelDeltaMode::from_dom(delta_mode),
        ),
        mods,
    });
}

fn viewport_requests(sent: Vec<ToileCommand>) -> Vec<Viewport> {
    sent.into_iter()
        .filter_map(|c| match c {
            ToileCommand::SetViewport(vp) => Some(vp),
            _ => None,
        })
        .collect()
}

/// `TOILE-UI-282`, `TOILE-UI-283`: a wheel pan moves the centre alone. The
/// zoom and the selection stay, and the view asks for the place it landed.
#[test]
fn a_pan_keeps_the_zoom_and_the_selection_and_asks_where_it_landed() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.view.update();
    rig.sent();
    let (zoom, centre) = (rig.view.cam.zoom, rig.view.cam.center);
    wheel(&mut rig, (30.0, 40.0), 0, ModifierKeys::NONE);
    assert_ne!(rig.view.cam.center, centre, "the board moved");
    assert_eq!(rig.view.cam.zoom, zoom);
    assert_eq!(rig.view.selection, [eid("a")]);
    rig.view.update();
    assert_eq!(
        viewport_requests(rig.sent()),
        vec![rig.view.cam.to_bus_viewport()]
    );
}

/// `TOILE-UI-289`: in the trackpad mode the wheel pans both axes, and the
/// content moves against the delta, as a page scrolls.
#[test]
fn the_trackpad_mode_pans_both_axes_against_the_delta() {
    let mut rig = Rig::new();
    rig.view.pointer_mode = PointerMode::Trackpad;
    let before = rig.screen(0.0, 0.0);
    wheel(&mut rig, (12.0, 18.0), 0, ModifierKeys::NONE);
    let after = rig.screen(0.0, 0.0);
    assert_eq!(rig.view.cam.zoom.get(), 1.0);
    assert!(
        after.0 < before.0 && after.1 < before.1,
        "{before:?} {after:?}"
    );
}

/// `TOILE-UI-288`: a mouse notch latches the mouse, and a fine glide with no
/// side delta is too weak to change it. A two-axis glide latches the
/// trackpad, and the fine glide then pans.
#[test]
fn an_ambiguous_wheel_keeps_the_latched_guess() {
    let mut rig = Rig::new();
    wheel(&mut rig, (0.0, 120.0), 0, ModifierKeys::NONE);
    assert!(rig.view.detected_mouse, "a notch is a mouse");
    let zoom = rig.view.cam.zoom;
    wheel(&mut rig, (0.0, 2.0), 0, ModifierKeys::NONE);
    assert!(rig.view.detected_mouse);
    assert_ne!(rig.view.cam.zoom, zoom, "the mouse guess still zooms");
    wheel(&mut rig, (3.0, 2.0), 0, ModifierKeys::NONE);
    assert!(!rig.view.detected_mouse, "a side delta is a trackpad");
    let zoom = rig.view.cam.zoom;
    wheel(&mut rig, (0.0, 2.0), 0, ModifierKeys::NONE);
    assert!(!rig.view.detected_mouse);
    assert_eq!(rig.view.cam.zoom, zoom, "the trackpad guess still pans");
}

/// `TOILE-UI-028`: `Ctrl` with the wheel zooms in every pointer mode, and a
/// pinch is that same event.
#[test]
fn ctrl_and_the_pinch_zoom_in_every_mode() {
    for mode in [PointerMode::Auto, PointerMode::Mouse, PointerMode::Trackpad] {
        let mut rig = Rig::new();
        rig.view.pointer_mode = mode;
        // A trackpad glide first, so the auto guess is not the mouse.
        wheel(&mut rig, (3.0, 2.0), 0, ModifierKeys::NONE);
        let zoom = rig.view.cam.zoom;
        wheel(&mut rig, (0.0, -30.0), 0, ModifierKeys::PRIMARY);
        assert!(rig.view.cam.zoom > zoom, "a pinch out zooms in");
    }
}

/// `ZOOM-003`, `ZOOM-004`: `Ctrl` with the wheel zooms about the pointer
/// through the one engine. The board point under the pointer stays there,
/// and the factor stays inside the board's range however far it turns.
#[test]
fn a_ctrl_wheel_zooms_about_the_pointer() {
    let mut rig = Rig::new();
    rig.input(InputEvent::PointerMove {
        at: pointer(300.0, 220.0),
    });
    let under = rig.view.cam.screen_to_world() * kurbo::Point::new(300.0, 220.0);
    for dy in [-120.0, -400.0, 90.0, 5000.0, -9000.0] {
        wheel(&mut rig, (0.0, dy), 0, ModifierKeys::PRIMARY);
        let (x, y) = rig.screen(under.x, under.y);
        assert!(
            (x - 300.0).abs() < 1e-3 && (y - 220.0).abs() < 1e-3,
            "{x} {y}"
        );
        let zoom = rig.view.cam.zoom;
        assert!(zoom >= crate::ui::viewport::MIN_ZOOM && zoom <= crate::ui::viewport::MAX_ZOOM);
    }
}

/// `ZOOM-008`: a zoom reaches no collaborator. The presence sample holds
/// world coordinates alone. The sample built after a zoom about the pointer
/// is the one built before it, so nothing new is broadcast.
#[test]
fn a_zoom_about_the_pointer_broadcasts_no_presence_sample() {
    let mut rig = Rig::new();
    rig.input(InputEvent::PointerMove {
        at: pointer(300.0, 220.0),
    });
    rig.view
        .plan_repaint(Instant::<PageLoad>::new(100.0), ambre_canvas::HudTick::Idle);
    let first = rig.sent();
    assert!(
        first
            .iter()
            .any(|c| matches!(c, ToileCommand::Presence { .. })),
        "the pointer's first sample goes out: {first:?}"
    );
    let mut t = 116.0;
    for dy in [-120.0, -400.0, 90.0, -60.0] {
        wheel(&mut rig, (0.0, dy), 0, ModifierKeys::PRIMARY);
        rig.view
            .plan_repaint(Instant::<PageLoad>::new(t), ambre_canvas::HudTick::Idle);
        t += 16.0;
    }
    assert_ne!(rig.view.cam.zoom.get(), 1.0, "the wheel zoomed");
    let after = rig.sent();
    assert!(
        !after
            .iter()
            .any(|c| matches!(c, ToileCommand::Presence { .. })),
        "a zoom broadcast {after:?}"
    );
}

/// `TOILE-UI-029`: a mode the user picked ignores the device signature. A
/// line wheel pans in the trackpad mode, and a glide zooms in the mouse
/// mode. Neither moves the auto latch.
#[test]
fn a_picked_mode_ignores_a_contrary_wheel() {
    let mut rig = Rig::new();
    rig.view.pointer_mode = PointerMode::Trackpad;
    wheel(&mut rig, (0.0, 3.0), 1, ModifierKeys::NONE);
    assert_eq!(rig.view.cam.zoom.get(), 1.0, "a line wheel pans");
    assert!(!rig.view.detected_mouse, "the latch is untouched");

    let mut rig = Rig::new();
    rig.view.pointer_mode = PointerMode::Mouse;
    rig.view.detected_mouse = false;
    wheel(&mut rig, (4.0, 6.0), 0, ModifierKeys::NONE);
    assert_ne!(rig.view.cam.zoom.get(), 1.0, "a glide zooms");
    assert!(!rig.view.detected_mouse, "the latch is untouched");
}

/// `TOILE-UI-378`, `TOILE-UI-379`: the view's hit test feeds the finger
/// rule. The empty board pans with the select tool; an element, a handle
/// or a drawing tool keeps the finger as the mouse.
#[test]
fn a_finger_pans_only_the_empty_board() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    let empty = rig.screen(900.0, 600.0);
    assert!(
        rig.view
            .touch_down(pointer(empty.0, empty.1), Instant::<PageLoad>::new(0.0))
            .is_yes()
    );
    assert_eq!(rig.view.finger, Some(FingerRole::Pans));
    let centre = rig.view.cam.center;
    let _ = rig.view.touch_move(
        pointer(empty.0 - 60.0, empty.1),
        Instant::<PageLoad>::new(16.0),
    );
    let _ = rig.view.touch_move(
        pointer(empty.0 - 120.0, empty.1),
        Instant::<PageLoad>::new(32.0),
    );
    assert!(rig.view.cam.center.x > centre.x, "the finger pans");
    let _ = rig.view.touch_cancel();

    let on_a = rig.screen(50.0, 50.0);
    let _ = rig
        .view
        .touch_down(pointer(on_a.0, on_a.1), Instant::<PageLoad>::new(100.0));
    assert_eq!(
        rig.view.finger,
        Some(FingerRole::ActsAsMouse),
        "an element is grabbed"
    );
    let _ = rig
        .view
        .touch_up(pointer(on_a.0, on_a.1), Instant::<PageLoad>::new(110.0));
    assert_eq!(rig.view.selection, [eid("a")]);

    let (x0, y0) = rig.screen(A.x0, A.y0);
    let (x1, y1) = rig.screen(A.x1, A.y1);
    // A corner square, a handle a note offers.
    let corner = Rect::new(x0, y0, x1, y1);
    let _ = rig.view.touch_down(
        pointer(corner.x1, corner.y1),
        Instant::<PageLoad>::new(200.0),
    );
    assert_eq!(
        rig.view.finger,
        Some(FingerRole::ActsAsMouse),
        "a handle is grabbed"
    );
    let _ = rig.view.touch_cancel();

    rig.view.set_tool(Tool::Pen);
    let _ = rig
        .view
        .touch_down(pointer(empty.0, empty.1), Instant::<PageLoad>::new(300.0));
    assert_eq!(
        rig.view.finger,
        Some(FingerRole::ActsAsMouse),
        "a drawing tool draws"
    );
}

/// `TOILE-UI-380`: a drag held in the right-hand band pans the board right
/// once a frame. The screen step is the same at 1x and at 2x, and the view
/// asks for the place it reached.
#[test]
fn a_drag_held_at_an_edge_pans_the_board_each_frame() {
    let screen_step = |zoom: f64| {
        let mut rig = Rig::with_stickies(&[("a", A)]);
        rig.view.cam.zoom =
            ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(zoom);
        rig.press(rig.screen(50.0, 50.0));
        rig.input(InputEvent::PointerMove {
            at: pointer(1195.0, 400.0),
        });
        rig.view.plan_repaint(
            Instant::<PageLoad>::new(1000.0),
            ambre_canvas::HudTick::Idle,
        );
        let x = rig.view.cam.center.x;
        rig.view.plan_repaint(
            Instant::<PageLoad>::new(1016.0),
            ambre_canvas::HudTick::Idle,
        );
        let moved = rig.view.cam.center.x - x;
        rig.view.update();
        assert!(!viewport_requests(rig.sent()).is_empty(), "zoom {zoom}");
        moved * zoom
    };
    let (one, two) = (screen_step(1.0), screen_step(2.0));
    assert!(one > 0.0, "the board pans towards the edge");
    assert!((one - two).abs() < 1e-6, "{one} at 1x, {two} at 2x");
}

/// `TOILE-UI-296`, `TOILE-UI-297`, `TOILE-UI-298`: a resize keeps the centre
/// and the zoom, and asks for the new canvas. A canvas with no extent is
/// the smallest one, and the camera still inverts.
#[test]
fn a_resize_keeps_the_camera_and_asks_for_the_new_canvas() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.view.cam.center = kurbo::Point::new(40.0, -25.0);
    rig.view.cam.zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(1.5);
    rig.view.update();
    rig.sent();
    rig.view
        .resize(ambre_core::Size::new(Px::new(1600), Px::new(900)));
    assert_eq!(rig.view.cam.center, kurbo::Point::new(40.0, -25.0));
    assert_eq!(rig.view.cam.zoom.get(), 1.5);
    rig.view.update();
    let asked = viewport_requests(rig.sent());
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].size, kurbo::Size::new(1600.0, 900.0));

    rig.view.resize(ambre_core::Size::new(Px::ZERO, Px::ZERO));
    assert_eq!(rig.view.cam.size, kurbo::Size::new(1.0, 1.0));
    let back = rig.view.cam.screen_to_world() * kurbo::Point::new(0.5, 0.5);
    assert!(back.x.is_finite() && back.y.is_finite());
    // The host hands whole pixels; the camera floors a negative extent too.
    rig.view.cam.set_size(ambre_draw::Size::new(-4.0, -9.0));
    assert_eq!(rig.view.cam.size, kurbo::Size::new(1.0, 1.0));
}

fn stats_requests(sent: &[ToileCommand]) -> Vec<Vec<Id<Element>>> {
    sent.iter()
        .filter_map(|c| match c {
            ToileCommand::RequestSelectionStats {
                ids,
                kind: StatsRequestKind::Band,
            } => Some(ids.clone()),
            _ => None,
        })
        .collect()
}

fn board_count_requests(sent: &[ToileCommand]) -> usize {
    sent.iter()
        .filter(|c| {
            matches!(c, ToileCommand::RequestSelectionStats {
                ids,
                kind: StatsRequestKind::BoardCount,
            } if ids.is_empty())
        })
        .count()
}

/// `TOILE-UI-055`, `TOILE-UI-109`, `TOILE-UI-110`: a new selection asks for
/// its aggregates once. A frame with the same selection asks for nothing.
/// An emptied selection clears the band. It asks once for the count of the
/// board, its ids empty.
#[test]
fn the_band_asks_once_per_selection_change() {
    let mut rig = Rig::with_stickies(&[("a", A), ("b", B)]);
    rig.click(50.0, 50.0);
    rig.frame();
    assert_eq!(stats_requests(&rig.sent()), vec![vec![eid("a")]]);
    rig.frame();
    assert!(rig.sent().is_empty(), "the same selection asks for nothing");
    rig.marquee((-20.0, -20.0), (600.0, 300.0));
    rig.frame();
    assert_eq!(stats_requests(&rig.sent()), vec![vec![eid("a"), eid("b")]]);
    rig.click(900.0, 600.0);
    rig.frame();
    let sent = rig.sent();
    assert!(
        stats_requests(&sent).is_empty(),
        "an empty one asks for no aggregate of a selection"
    );
    assert_eq!(
        board_count_requests(&sent),
        1,
        "it asks for the board count"
    );
    assert!(
        rig.view.selection_data.is_empty(),
        "and the band data is cleared"
    );
    rig.frame();
    assert!(
        rig.sent().is_empty(),
        "the same empty selection asks nothing"
    );
}

/// `TOILE-UI-435`: a board change while nothing is selected asks for the
/// count of the board once, whatever number of changes landed. A board change
/// under a selection asks for no count of the board.
#[test]
fn a_board_change_with_nothing_selected_asks_for_the_board_count_once() {
    let mut rig = Rig::with_stickies(&[("a", A), ("b", B)]);
    rig.answer(ToileEvent::BoardChanged);
    rig.answer(ToileEvent::BoardChanged);
    rig.frame();
    assert_eq!(board_count_requests(&rig.sent()), 1);
    rig.frame();
    assert_eq!(board_count_requests(&rig.sent()), 0, "one change, one ask");
    rig.click(50.0, 50.0);
    rig.frame();
    rig.sent();
    rig.answer(ToileEvent::BoardChanged);
    rig.frame();
    assert_eq!(
        board_count_requests(&rig.sent()),
        0,
        "a selection shows its own count"
    );
}

fn plan(rig: &mut Rig) -> (bool, bool) {
    let p = rig
        .view
        .plan_repaint(Instant::<PageLoad>::new(0.0), ambre_canvas::HudTick::Idle);
    (
        matches!(p.content, ContentRepaint::Full),
        matches!(p.overlay, LayerRepaint::Redraw),
    )
}

/// `TOILE-UI-021`, `TOILE-UI-271`: a quiet frame plans no draw. New board
/// data repaints the content, and a selection change the overlay alone.
#[test]
fn a_frame_repaints_only_what_changed() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    plan(&mut rig);
    assert_eq!(plan(&mut rig), (false, false), "nothing changed");
    rig.show(vec![DisplayNode::Element(sticky("a", B))]);
    assert_eq!(plan(&mut rig), (true, true), "the content changed");
    assert_eq!(plan(&mut rig), (false, false));
    rig.click(400.0, 50.0);
    assert_eq!(plan(&mut rig), (false, true), "the overlay alone");
    rig.marquee((-20.0, 200.0), (100.0, 300.0));
    assert_eq!(plan(&mut rig), (false, true), "a marquee is overlay");
    // A move paints the element at its override, in the content pass.
    rig.press(rig.screen(400.0, 50.0));
    let (x, y) = rig.screen(430.0, 80.0);
    rig.input(InputEvent::PointerMove { at: pointer(x, y) });
    assert_eq!(plan(&mut rig), (true, true), "a move is content");
}

/// `TOILE-UI-272`: an open editor and a gesture in flight keep the overlay
/// repainting each frame, with no other change.
#[test]
fn an_editor_or_a_gesture_keeps_the_overlay_repainting() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    assert!(rig.view.editor.is_some());
    for _ in 0..3 {
        assert!(plan(&mut rig).1, "the editor keeps the overlay live");
    }
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.paint();
    plan(&mut rig);

    rig.press(rig.screen(50.0, 50.0));
    let (x, y) = rig.screen(80.0, 70.0);
    rig.input(InputEvent::PointerMove { at: pointer(x, y) });
    for _ in 0..3 {
        assert!(plan(&mut rig).1, "the gesture keeps the overlay live");
    }
}

/// A group node over `bounds`, itself a member of `parent` when one is given.
fn group_node(id: &str, bounds: Rect, parent: Option<&str>) -> DisplayNode {
    DisplayNode::Element(DisplayElement {
        geom: crate::message::DisplayGeom::Group,
        group: parent.map(eid),
        frame: None,
        laid: None,
        placed_by: Default::default(),
        ..shape(id, bounds)
    })
}

/// `TOILE-UI-032`: a double-click enters one nesting level of the group
/// under it, never more. The first one enters the outer group and selects
/// the inner one; the second enters the inner group and selects the leaf.
#[test]
fn a_double_click_enters_one_nesting_level() {
    let mut rig = Rig::new();
    let leaf = DisplayElement {
        group: Some(eid("inner")),
        frame: None,
        laid: None,
        placed_by: Default::default(),
        ..shape("a", A)
    };
    rig.show(vec![
        group_node("outer", A, None),
        group_node("inner", A, Some("outer")),
        DisplayNode::Element(leaf),
    ]);
    rig.double_click(50.0, 50.0);
    assert_eq!(rig.view.group_scope, Some(eid("outer")));
    assert_eq!(rig.view.selection, [eid("inner")]);
    rig.double_click(50.0, 50.0);
    assert_eq!(rig.view.group_scope, Some(eid("inner")));
    assert_eq!(rig.view.selection, [eid("a")]);
    // `TOILE-UI-444`: the shape's label opens once the scope holds it.
    assert!(rig.view.editor.is_none(), "no label opened on the way in");
    rig.double_click(50.0, 50.0);
    assert_eq!(editing(&rig), Some(eid("a")));
}

/// `TOILE-UI-240`: a double-click on an element in no group leaves the scope
/// as it was, entered or not.
#[test]
fn a_double_click_on_an_ungrouped_element_keeps_the_scope() {
    let mut rig = Rig::new();
    rig.show(vec![DisplayNode::Element(shape("a", A))]);
    rig.double_click(50.0, 50.0);
    assert_eq!(rig.view.group_scope, None);
    rig.view.group_scope = Some(eid("g"));
    rig.double_click(50.0, 50.0);
    assert_eq!(rig.view.group_scope, Some(eid("g")));
}

/// A board showing one sticky at `A` that links to the frame "f".
fn linked_to_a_frame() -> Rig {
    let mut rig = Rig::new();
    let mut linked = sticky("a", A);
    linked.link = Some(LinkTarget::Frame(eid("f")));
    rig.show(vec![DisplayNode::Element(linked)]);
    rig.sent();
    rig
}

fn ctrl_click(rig: &mut Rig, x: f64, y: f64) {
    let (x, y) = rig.screen(x, y);
    rig.input(InputEvent::PointerDown {
        at: pointer(x, y),
        button: PointerButton::Primary,
        mods: ModifierKeys::PRIMARY,
    });
    rig.input(InputEvent::PointerUp {
        at: pointer(x, y),
        button: PointerButton::Primary,
        mods: ModifierKeys::PRIMARY,
    });
}

/// Whether `sent` is the one fit request a jump to the frame "f" makes.
fn asks_for_the_frame(sent: &[ToileCommand]) -> bool {
    matches!(
        sent,
        [ToileCommand::RequestSelectionStats { ids, kind: StatsRequestKind::Fit }]
            if ids == &[eid("f")]
    )
}

/// The reply a fit request gets: the frame's box, or none for an id the
/// board no longer holds.
fn fit_reply(bounds: Option<Rect>) -> ToileEvent {
    ToileEvent::SelectionStats(crate::message::SelectionStats {
        count: ambre_core::Count::<crate::message::Elements>::new(u32::from(bounds.is_some())),
        bounds,
        kind: StatsRequestKind::Fit,
    })
}

/// `TOILE-112`: a plain click on a linked element selects it and follows
/// nothing. A modified click follows, a plain click on the badge follows, and
/// so does a plain click once editing is off for a presentation.
#[test]
fn a_plain_click_selects_a_linked_element_and_a_modified_click_follows() {
    let mut rig = linked_to_a_frame();
    rig.click(50.0, 50.0);
    assert_eq!(rig.view.selection, [eid("a")]);
    assert!(
        !rig.sent().iter().any(
            |c| matches!(c, ToileCommand::RequestSelectionStats { ids, .. } if ids == &[eid("f")])
        ),
        "a plain click follows nothing"
    );

    let mut rig = linked_to_a_frame();
    ctrl_click(&mut rig, 50.0, 50.0);
    assert!(asks_for_the_frame(&rig.sent()), "a modified click follows");
    assert!(rig.view.selection.is_empty(), "and selects nothing");

    let mut rig = linked_to_a_frame();
    let badge =
        crate::ui::link::badge_rect(crate::ui::tool::world_rect_to_screen(A, &rig.view.cam))
            .center();
    rig.press((badge.x, badge.y));
    rig.release((badge.x, badge.y));
    assert!(asks_for_the_frame(&rig.sent()), "the badge follows");
    assert!(rig.view.selection.is_empty(), "and selects nothing");

    let mut rig = linked_to_a_frame();
    rig.view.present = PresentMode::Presenting;
    rig.click(50.0, 50.0);
    assert!(
        asks_for_the_frame(&rig.sent()),
        "presenting, a click follows"
    );
}

/// `TOILE-113`: the board answers the frame's box, off screen too, and the
/// camera fits to it.
#[test]
fn a_jump_fits_the_camera_to_the_frames_box() {
    let mut rig = linked_to_a_frame();
    ctrl_click(&mut rig, 50.0, 50.0);
    rig.sent();
    let far = Rect::new(5000.0, 5000.0, 5400.0, 5300.0);
    rig.answer(fit_reply(Some(far)));
    let seen = rig.view.cam.visible_world();
    assert!(
        seen.contains(far.origin()) && seen.contains(Point::new(far.x1, far.y1)),
        "{seen:?} frames {far:?}"
    );
    assert!(
        seen.width() < 2.0 * far.width(),
        "fitted, not merely panned"
    );
}

/// `TOILE-064`: a jump to a frame the board no longer holds gets no box. The
/// camera stays, nothing is sent, and the user is told nothing.
#[test]
fn a_jump_to_a_frame_nobody_holds_does_nothing_and_says_nothing() {
    let mut rig = linked_to_a_frame();
    let before = rig.view.cam;
    ctrl_click(&mut rig, 50.0, 50.0);
    assert!(asks_for_the_frame(&rig.sent()));
    rig.answer(fit_reply(None));
    rig.frame();
    assert_eq!(rig.view.cam, before, "the camera stays");
    assert!(rig.notices.take().is_empty(), "no error is reported");
    assert!(
        !rig.sent()
            .iter()
            .any(|c| matches!(c, ToileCommand::SetViewport(_))),
        "and no frame is asked for"
    );
}

/// `TOILE-115`: a `Ctrl+Z` after a jump sends one undo for the last edit.
/// The camera stays where the link put it: the jump is not in the history.
#[test]
fn an_undo_after_a_jump_reverts_the_edit_and_not_the_jump() {
    let mut rig = linked_to_a_frame();
    ctrl_click(&mut rig, 50.0, 50.0);
    rig.sent();
    rig.answer(fit_reply(Some(Rect::new(5000.0, 5000.0, 5400.0, 5300.0))));
    rig.frame();
    rig.sent();
    let jumped = rig.view.cam;
    assert!(rig.key(Key::Char(KeyChar::Z), ModifierKeys::PRIMARY));
    assert!(matches!(rig.sent().as_slice(), [ToileCommand::Undo]));
    assert_eq!(rig.view.cam, jumped, "the camera stays on the frame");
}

/// A right press and release at the world point (x, y).
fn right_click(rig: &mut Rig, x: f64, y: f64) {
    let (x, y) = rig.screen(x, y);
    rig.input(InputEvent::PointerDown {
        at: pointer(x, y),
        button: PointerButton::Secondary,
        mods: ModifierKeys::NONE,
    });
    rig.input(InputEvent::PointerUp {
        at: pointer(x, y),
        button: PointerButton::Secondary,
        mods: ModifierKeys::NONE,
    });
}

/// `TOILE-UI-048`, `TOILE-UI-135`, `TOILE-UI-136`: a right-click on a
/// selected element keeps the whole selection. It sends no board command
/// and leaves the camera where it was.
#[test]
fn a_right_click_inside_the_selection_keeps_it() {
    let mut rig = Rig::with_stickies(&[("a", A), ("b", B)]);
    rig.view.selection = vec![eid("a"), eid("b")];
    let cam = rig.view.cam;
    right_click(&mut rig, 50.0, 50.0);
    assert_eq!(rig.view.selection, [eid("a"), eid("b")]);
    assert!(rig.sent().is_empty(), "a right-click writes nothing");
    assert_eq!(rig.view.cam, cam, "a right-click moves no camera");
}

/// `TOILE-UI-127`, `TOILE-UI-135`, `TOILE-UI-136`: a right-click on an
/// element outside the selection collapses the selection to it. It writes
/// nothing and moves no camera.
#[test]
fn a_right_click_outside_the_selection_collapses_it() {
    let mut rig = Rig::with_stickies(&[("a", A), ("b", B)]);
    rig.view.selection = vec![eid("a")];
    let cam = rig.view.cam;
    right_click(&mut rig, 400.0, 50.0);
    assert_eq!(rig.view.selection, [eid("b")]);
    assert!(rig.sent().is_empty(), "a right-click writes nothing");
    assert_eq!(rig.view.cam, cam, "a right-click moves no camera");
}

/// `TOILE-UI-128`: a right-click in the gap between two selected elements
/// hits nothing, so it clears the selection although the point lies inside
/// the selection box.
#[test]
fn a_right_click_on_nothing_clears_the_selection() {
    let mut rig = Rig::with_stickies(&[("a", A), ("b", B)]);
    rig.view.selection = vec![eid("a"), eid("b")];
    right_click(&mut rig, 250.0, 60.0);
    assert!(rig.view.selection.is_empty());
    assert!(rig.sent().is_empty(), "a right-click writes nothing");
}

/// The point the last menu key opened the context menu at, read once.
fn menu_opened_at() -> Option<(f64, f64)> {
    super::MENU_AT
        .with(|m| m.take())
        .map(|at| (f64::from(at.x.get()), f64::from(at.y.get())))
}

/// `TOILE-UI-422`, `TOILE-UI-423`, `CHROME-357`: the context-menu key and
/// `Shift+F10` open the menu beside the selection's box. It lies past the
/// right edge by the gap of the mockup, at the top. The
/// selection, the queue and the camera stay as they were. A plain `F10`
/// and a key under `Ctrl` stay the browser's.
#[test]
fn the_menu_keys_open_the_menu_beside_the_selection() {
    let mut rig = Rig::with_stickies(&[("a", A), ("b", B)]);
    rig.view.selection = vec![eid("a"), eid("b")];
    let cam = rig.view.cam;
    let (right, top) = rig.screen(A.x1.max(B.x1), A.y0.min(B.y0));
    let corner = (right + 10.0, top);
    menu_opened_at();

    assert!(rig.key(Key::ContextMenu, ModifierKeys::NONE));
    assert_eq!(menu_opened_at(), Some(corner), "the context-menu key");
    assert!(rig.key(Key::ContextMenu, ModifierKeys::SHIFT));
    assert_eq!(menu_opened_at(), Some(corner), "Shift and the menu key");
    assert!(rig.key(Key::F(FunctionKey::F10), ModifierKeys::SHIFT));
    assert_eq!(menu_opened_at(), Some(corner), "Shift+F10");

    assert!(!rig.key(Key::F(FunctionKey::F10), ModifierKeys::NONE));
    assert!(!rig.key(Key::ContextMenu, ModifierKeys::PRIMARY));
    assert_eq!(menu_opened_at(), None, "a plain F10 is the browser's");

    assert_eq!(rig.view.selection, [eid("a"), eid("b")]);
    assert!(rig.sent().is_empty(), "opening the menu writes nothing");
    assert_eq!(rig.view.cam, cam, "opening the menu moves no camera");
}

/// `TOILE-UI-423`: with nothing selected, the key opens the empty-board
/// menu at the centre of the canvas.
#[test]
fn with_nothing_selected_the_menu_key_opens_at_the_centre() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    let size = rig.view.cam.size;
    menu_opened_at();
    assert!(rig.key(Key::ContextMenu, ModifierKeys::NONE));
    assert_eq!(
        menu_opened_at(),
        Some((size.width / 2.0, size.height / 2.0))
    );
}

/// `TOILE-UI-423`: a selection whose box ends past the canvas holds the
/// menu inside it, at the canvas edge the box crosses.
#[test]
fn a_selection_past_the_canvas_holds_the_menu_inside_it() {
    let far = Rect::new(-9000.0, 9000.0, -8800.0, 9120.0);
    let mut rig = Rig::with_stickies(&[("a", far)]);
    rig.view.selection = vec![eid("a")];
    let size = rig.view.cam.size;
    menu_opened_at();
    assert!(rig.key(Key::F(FunctionKey::F10), ModifierKeys::SHIFT));
    assert_eq!(menu_opened_at(), Some((0.0, size.height)));
}

/// The key event the keymap binds to `id`, as the host would deliver it.
fn chord_of(id: StaticKey<Commands>) -> InputEvent {
    let binding = crate::ui::commands::chord(id).expect("the id announces a chord");
    InputEvent::Key {
        key: binding.key,
        mods: binding.mods,
    }
}

/// A board of two notes and one group, with `selection` selected and its
/// data answered, the way a menu or a chord finds it.
fn chord_board(selection: &[&str]) -> Rig {
    let group = DisplayElement {
        kind: ElementKind::Group,
        geom: crate::message::DisplayGeom::Group,
        ..sticky("g", AWAY)
    };
    let elements = vec![sticky("a", A), sticky("b", B), group];
    let mut rig = Rig::new();
    rig.show(elements.iter().cloned().map(DisplayNode::Element).collect());
    rig.sent();
    rig.view.selection = selection.iter().copied().map(eid).collect();
    rig.answer(ToileEvent::SelectionData {
        elements: elements
            .into_iter()
            .filter(|e| selection.contains(&e.id.as_str()))
            .collect(),
        framed: Vec::new(),
        missing: Vec::new(),
        own: Default::default(),
        texts: Vec::new(),
    });
    rig.sent();
    rig
}

/// `TOILE-UI-052`: the shortcut a menu shows beside an entry does what the
/// entry does. Each announced board chord is pressed on one board, and its
/// entry is picked on a twin. Both send the same commands and leave the
/// same selection.
#[test]
fn a_shown_shortcut_does_what_its_entry_does() {
    use crate::ui::{menu, menu_bar};
    let cases: [(StaticKey<Commands>, &[&str]); 7] = [
        (menu::DUPLICATE, &["a", "b"]),
        (menu::DELETE, &["a", "b"]),
        (menu::GROUP, &["a", "b"]),
        (menu::UNGROUP, &["g"]),
        (menu::SELECT_ALL, &["a"]),
        (menu_bar::UNDO, &["a"]),
        (menu_bar::REDO, &["a"]),
    ];
    for (id, selection) in cases {
        let mut by_key = chord_board(selection);
        by_key.input(chord_of(id));
        by_key.frame();
        let mut by_menu = chord_board(selection);
        by_menu.view.apply_menu_command(id);
        by_menu.frame();
        assert_eq!(
            format!("{:?}", by_key.sent()),
            format!("{:?}", by_menu.sent()),
            "{id:?} sends another command"
        );
        assert_eq!(
            by_key.view.selection, by_menu.view.selection,
            "{id:?} leaves another selection"
        );
    }
}

/// `TOILE-UI-157`: zoom in, zoom out and zoom to 100 % each move the camera
/// and queue a fresh cull for the new view.
#[test]
fn a_zoom_entry_moves_the_camera_and_queues_a_cull() {
    use crate::ui::menu_bar::{ZOOM_IN, ZOOM_OUT, ZOOM_RESET};
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.view.cam.zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(2.0);
    for id in [ZOOM_IN, ZOOM_OUT, ZOOM_RESET] {
        let before = rig.view.cam.zoom;
        rig.view.apply_menu_command(id);
        assert_ne!(rig.view.cam.zoom, before, "{id:?} moves no camera");
        rig.view.update();
        assert!(
            rig.sent()
                .iter()
                .any(|c| matches!(c, ToileCommand::SetViewport(_))),
            "{id:?} queues no cull"
        );
    }
    assert_eq!(rig.view.cam.zoom.get(), 1.0, "reset lands on 100 %");
}

/// `TOILE-UI-158`: a fit asks the Logic thread for the extent first. The
/// camera stays put until the answer comes back.
#[test]
fn a_fit_asks_for_the_extent_before_it_moves() {
    use crate::ui::menu_bar::{ZOOM_FIT, ZOOM_TO_SELECTION};
    for id in [ZOOM_FIT, ZOOM_TO_SELECTION] {
        let mut rig = Rig::with_stickies(&[("a", A)]);
        rig.view.selection = vec![eid("a")];
        let cam = rig.view.cam;
        rig.view.apply_menu_command(id);
        assert!(matches!(
            rig.sent().as_slice(),
            [ToileCommand::RequestSelectionStats {
                kind: StatsRequestKind::Fit,
                ..
            }]
        ));
        assert_eq!(rig.view.cam, cam, "{id:?} moved before the answer");
        rig.answer(fit_reply(Some(Rect::new(5000.0, 5000.0, 5400.0, 5300.0))));
        assert_ne!(rig.view.cam, cam, "{id:?} ignored its answer");
    }
}

/// `TOILE-UI-159`: a pointer-mode entry stays in the view. It sends nothing
/// and leaves the camera where it was.
#[test]
fn a_pointer_mode_entry_stays_in_the_view() {
    use crate::ui::menu_bar::{POINTER_AUTO, POINTER_MOUSE, POINTER_TRACKPAD};
    let mut rig = Rig::with_stickies(&[("a", A)]);
    let cam = rig.view.cam;
    for (id, mode) in [
        (POINTER_MOUSE, PointerMode::Mouse),
        (POINTER_TRACKPAD, PointerMode::Trackpad),
        (POINTER_AUTO, PointerMode::Auto),
    ] {
        rig.view.apply_menu_command(id);
        assert!(rig.view.pointer_mode == mode, "{id:?} set another mode");
        // The look the palette marks from (`TOILE-UI-588`).
        assert_eq!(rig.view.board_look().pointer, mode);
        rig.view.update();
        assert!(rig.sent().is_empty(), "{id:?} reached a thread");
        assert_eq!(rig.view.cam, cam, "{id:?} moved the camera");
    }
}

/// `TOILE-UI-041`, `TOILE-UI-255`: with `Space` held, a drag pans in every
/// tool, and the tool's own gesture never starts.
#[test]
fn a_space_drag_pans_in_any_tool_and_starts_no_gesture() {
    for tool in [
        Tool::Select,
        Tool::Draw,
        Tool::Shape(crate::message::DrawnShape::Rectangle),
        Tool::Connector(ArrowPick::LastUsed),
    ] {
        let mut rig = Rig::with_stickies(&[("a", A)]);
        rig.view.set_tool(tool);
        let cam = rig.view.cam;
        assert!(rig.key(Key::Space, ModifierKeys::NONE));
        drag(&mut rig, (50.0, 50.0), (150.0, 90.0));
        assert_ne!(rig.view.cam, cam, "{tool:?}: the drag did not pan");
        assert!(rig.view.selection.is_empty(), "{tool:?}: the drag selected");
        assert!(
            !rig.sent().iter().any(|c| !matches!(
                c,
                ToileCommand::SetViewport(_) | ToileCommand::RequestSelectionData { .. }
            )),
            "{tool:?}: the drag wrote to the board"
        );
    }
}

/// `TOILE-UI-038`, `TOILE-UI-259`: a text element placed with the tool
/// returns the board to Select and opens its editor once its id comes back.
#[test]
fn a_placed_text_opens_its_editor_and_the_tool_returns_to_select() {
    let mut rig = Rig::new();
    rig.sent();
    rig.view.set_tool(Tool::Text);
    rig.click(600.0, 400.0);
    let token = rig.sent().iter().find_map(|c| match c {
        ToileCommand::CreateElement {
            kind: ElementKind::Text,
            correlate,
            ..
        } => Some(*correlate),
        _ => None,
    });
    assert_eq!(rig.view.machine.tool(), Tool::Select, "one text a click");
    let token = token.expect("the click places a text");
    rig.answer(ToileEvent::ElementCreated {
        id: eid("t"),
        correlate: token,
    });
    let text = DisplayElement {
        kind: ElementKind::Text,
        ..sticky("t", A)
    };
    rig.show(vec![DisplayNode::Element(text)]);
    assert_eq!(editing(&rig), Some(eid("t")));
}

/// `TOILE-UI-170`: the bar hides while a move is in flight and comes back
/// once the element lands.
#[test]
fn the_bar_hides_during_a_move() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.answer(ToileEvent::SelectionData {
        elements: vec![sticky("a", A)],
        framed: Vec::new(),
        missing: Vec::new(),
        own: Default::default(),
        texts: Vec::new(),
    });
    assert!(
        rig.view
            .float_bar_at(ambre_core::Point::default())
            .is_some(),
        "the bar shows"
    );
    let (from, to) = (rig.screen(50.0, 50.0), rig.screen(90.0, 70.0));
    rig.press(from);
    rig.input(InputEvent::PointerMove {
        at: pointer(to.0, to.1),
    });
    assert!(
        rig.view
            .float_bar_at(ambre_core::Point::default())
            .is_none(),
        "the bar follows the drag"
    );
    rig.release(to);
    assert!(
        rig.view
            .float_bar_at(ambre_core::Point::default())
            .is_some(),
        "the bar is back"
    );
}

/// `TOILE-UI-603`: the panel and the bar wait for the data of each selected
/// element, and no longer. One a peer deleted leaves the selection.
#[test]
fn the_panel_and_the_bar_wait_for_each_selected_element() {
    use super::super::state::SelectionHeld;
    let mut rig = Rig::with_stickies(&[("a", A), ("b", B)]);
    let data = |ids: &[(&str, Rect)], missing: Vec<Id<Element>>| ToileEvent::SelectionData {
        elements: ids.iter().map(|&(id, at)| sticky(id, at)).collect(),
        framed: Vec::new(),
        missing,
        own: Default::default(),
        texts: Vec::new(),
    };
    assert_eq!(
        rig.view.selection_held(),
        SelectionHeld::Whole,
        "nothing is selected"
    );
    rig.view.selection = vec![eid("a")];
    assert_eq!(rig.view.selection_held(), SelectionHeld::Part);
    rig.answer(data(&[("a", A)], Vec::new()));
    assert_eq!(rig.view.selection_held(), SelectionHeld::Whole);
    rig.view.selection = vec![eid("a"), eid("b")];
    assert_eq!(
        rig.view.selection_held(),
        SelectionHeld::Part,
        "the data holds one of the two"
    );
    rig.answer(data(&[("a", A), ("b", B)], Vec::new()));
    assert_eq!(rig.view.selection_held(), SelectionHeld::Whole);
    rig.answer(data(&[("a", A)], vec![eid("b")]));
    assert_eq!(
        rig.view.selection_held(),
        SelectionHeld::Whole,
        "the lost one is waited for no more"
    );
}

/// `TOILE-UI-597`: the bar goes once the canvas shows no part of the
/// selection, and comes back with it.
#[test]
fn the_bar_leaves_with_its_selection() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.answer(ToileEvent::SelectionData {
        elements: vec![sticky("a", A)],
        framed: Vec::new(),
        missing: Vec::new(),
        own: Default::default(),
        texts: Vec::new(),
    });
    let shows = |rig: &Rig| {
        let bar = rig.view.float_bar_at(ambre_core::Point::default());
        bar.is_some()
    };
    assert!(shows(&rig));
    let home = rig.view.cam.center;
    rig.view.cam.center.x += 5000.0;
    assert!(!shows(&rig));
    rig.view.cam.center = home;
    assert!(shows(&rig));
}

/// `TOILE-UI-176`, `TOILE-UI-182`: a panel restyle sends the one field it
/// changed to every selected id, the locked one included. It names no field
/// the members hold mixed, and the selection stays.
#[test]
fn a_panel_restyle_names_every_member_and_keeps_the_selection() {
    let mut rig = Rig::new();
    let a = sticky("a", A);
    let b = DisplayElement {
        locked: crate::message::LockState::Locked,
        style: ElementStyle {
            stroke_w: Px::<StoredBoard>::new(4.0),
            ..ElementStyle::default()
        },
        ..sticky("b", B)
    };
    rig.show(vec![
        DisplayNode::Element(a.clone()),
        DisplayNode::Element(b.clone()),
    ]);
    rig.view.selection = vec![eid("a"), eid("b")];
    rig.answer(ToileEvent::SelectionData {
        elements: vec![a, b],
        framed: Vec::new(),
        missing: Vec::new(),
        own: Default::default(),
        texts: Vec::new(),
    });
    rig.sent();
    let model = crate::ui::style::style_scope_for(&rig.view.selection, &rig.view.selection_data)
        .expect("a resolved selection has a model");
    assert!(model.mixed.stroke_w.is_mixed(), "the stroke width is mixed");
    let edits = vec![LookEdit::Fill(Some(Rgba::from_bits(0x1122_33ff)))];
    write_look(&mut rig, edits[0]);
    match rig.sent().as_slice() {
        [ToileCommand::RestyleElements { ids, edits: sent }] => {
            assert_eq!(ids, &[eid("a"), eid("b")], "the locked member is named");
            assert_eq!(sent, &edits, "the changed field alone");
        }
        other => panic!("one restyle expected, got {other:?}"),
    }
    assert_eq!(rig.view.selection, [eid("a"), eid("b")]);
}

// -- Comments, reactions and presence (`toile-comments`, `toile-reactions`,
// `toile-presence`) -----------------------------------------------------------

/// A peer whose sample puts their cursor at the world point (x, y) and
/// selects `selection`.
fn peer_at(user_id: Id<User>, x: f64, y: f64, selection: &[&str]) -> PresenceUpdate {
    PresenceUpdate {
        user_id,
        presence: PresencePayload {
            cursor: Some(kurbo::Point::new(x, y)),
            selection: selection.iter().map(|id| eid(id)).collect(),
            ..Default::default()
        },
    }
}

/// A board showing sticky `a` with a reaction under it, an open thread
/// pinned beside it, and one peer whose cursor sits on it.
fn a_shared_board(peer: Id<User>) -> Rig {
    let mut rig = Rig::new();
    let mut reactions = std::collections::BTreeMap::new();
    reactions.insert(
        eid("a"),
        crate::message::ReactionCounts {
            emoji: vec![(
                ambre_bus::Emoji::from("+1"),
                ambre_core::Count::<crate::message::Reactions>::new(2),
            )],
            vote_total: crate::message::VoteTotal::ZERO,
            vote_count: ambre_core::Count::<crate::message::Votes>::ZERO,
            own_vote: Default::default(),
        },
    );
    rig.answer(ToileEvent::ViewportData(DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: Px::<Board>::new(20.0),
        ground: crate::message::BoardGround::Theme,
        slides: Default::default(),
        pins: vec![crate::message::CommentPin {
            thread: Id::<Thread>::from_text("t".to_owned()),
            at: kurbo::Point::new(50.0, 50.0),
            messages: Len::<crate::message::ThreadMessage>::new(1),
            resolved: ambre_core::ThreadState::Open,
        }],
        reactions,
        viewport: Viewport::default(),
        nodes: vec![DisplayNode::Element(sticky("a", A))],
    }));
    rig.answer(ToileEvent::PeerPresence(vec![peer_at(
        peer,
        50.0,
        50.0,
        &["a"],
    )]));
    rig.sent();
    rig
}

/// Paint the content pass and the overlay pass, each into its own surface.
fn paint_passes(
    rig: &mut Rig,
) -> (
    ambre_draw::testing::RecordingSurface,
    ambre_draw::testing::RecordingSurface,
) {
    let mut font_cx = FontContext::new();
    let mut cache = TextCache::new();
    let mut content = ambre_draw::testing::RecordingSurface::new();
    rig.view
        .paint_content(&mut content, &mut font_cx, &mut cache, None);
    let mut overlay = ambre_draw::testing::RecordingSurface::new();
    rig.view.paint_overlay(
        &mut overlay,
        &mut font_cx,
        &mut cache,
        &FrameStats::default(),
    );
    (content, overlay)
}

/// The colour an op paints in, when it has one.
fn op_color(op: &ambre_draw::testing::DrawOp) -> Option<ambre_draw::Color> {
    use ambre_draw::testing::DrawOp;
    match op {
        DrawOp::FillRect { color, .. }
        | DrawOp::StrokeRect { color, .. }
        | DrawOp::StrokeLine { color, .. } => Some(*color),
        DrawOp::Glyphs { color, .. }
        | DrawOp::FillPath { color }
        | DrawOp::StrokePath { color, .. } => *color,
        _ => None,
    }
}

/// The indices of the ops of `surface` filled in `color`, in paint order.
fn fills_in(
    surface: &ambre_draw::testing::RecordingSurface,
    color: ambre_draw::Color,
) -> Vec<usize> {
    use ambre_draw::testing::DrawOp;
    surface
        .ops()
        .iter()
        .enumerate()
        .filter(|(_, op)| matches!(op, DrawOp::FillPath { color: Some(c) } if *c == color))
        .map(|(i, _)| i)
        .collect()
}

/// `TOILE-UI-219`, `TOILE-UI-299` and `TOILE-UI-306`: the board paints in
/// its own pass, under the overlay pass. In the overlay, the peers paint
/// first, the badge row next, and the pins last.
#[test]
fn the_overlays_stack_peers_then_badges_then_pins() {
    let peer = Id::<User>::mint();
    let mut rig = a_shared_board(peer);
    let (content, overlay) = paint_passes(&mut rig);
    let palette = rig.view.theme.palette();
    let ink = ambre_draw::peer_color(&peer);

    assert!(
        !content.ops().iter().any(|op| op_color(op) == Some(ink)),
        "no peer paints in the board pass"
    );
    let peers: Vec<usize> = (0..overlay.ops().len())
        .filter(|i| op_color(&overlay.ops()[*i]) == Some(ink))
        .collect();
    let badges = fills_in(&overlay, palette.header_bg);
    let pins = fills_in(&overlay, palette.selection);
    assert!(!peers.is_empty() && !badges.is_empty() && !pins.is_empty());
    assert!(
        peers.iter().max() < badges.iter().min(),
        "the badges paint above the peers"
    );
    assert!(
        badges.iter().max() < pins.iter().min(),
        "the pins paint above the badges"
    );
}

/// `TOILE-UI-299`: a presentation still paints the badge row above the
/// board, while it leaves the peers off the slide.
#[test]
fn a_presentation_keeps_the_badges() {
    let peer = Id::<User>::mint();
    let mut rig = a_shared_board(peer);
    rig.answer(ToileEvent::PresentModeChanged(PresentMode::Presenting));
    let (_, overlay) = paint_passes(&mut rig);
    let palette = rig.view.theme.palette();
    assert!(
        !fills_in(&overlay, palette.header_bg).is_empty(),
        "the badges paint in a presentation"
    );
    let ink = ambre_draw::peer_color(&peer);
    assert!(!overlay.ops().iter().any(|op| op_color(op) == Some(ink)));
}

/// `TOILE-180`: a sample arriving from a peer moves neither the camera nor
/// the selection of this viewer, even when it selects something else.
#[test]
fn an_arriving_sample_keeps_the_camera_and_the_selection() {
    let mut rig = Rig::with_stickies(&[("a", A), ("b", B)]);
    rig.view.selection = vec![eid("a")];
    let camera = rig.view.cam;
    rig.answer(ToileEvent::PeerPresence(vec![peer_at(
        Id::<User>::mint(),
        900.0,
        900.0,
        &["b"],
    )]));
    rig.frame();
    assert_eq!(rig.view.selection, [eid("a")]);
    assert_eq!(rig.view.cam, camera, "the camera did not move");
    assert!(
        !rig.sent()
            .iter()
            .any(|c| matches!(c, ToileCommand::SetViewport(_))),
        "no camera change reaches the board"
    );
}

/// `TOILE-UI-220`: opening another board drops every peer of the first. The
/// overlay paints none of them over the new board.
#[test]
fn opening_another_board_drops_its_peers() {
    let peer = Id::<User>::mint();
    let mut rig = a_shared_board(peer);
    rig.view.set_document(Id::<Document>::mint());
    rig.show(vec![DisplayNode::Element(sticky("a", A))]);
    let (_, overlay) = paint_passes(&mut rig);
    let ink = ambre_draw::peer_color(&peer);
    assert!(
        !overlay.ops().iter().any(|op| op_color(op) == Some(ink)),
        "no peer of the first board paints on the second"
    );
}

/// `TOILE-UI-073`: one gesture's sample carries the cursor, the selection
/// and the stroke in flight, together.
#[test]
fn a_gesture_sample_carries_the_cursor_the_selection_and_the_stroke() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.view.selection = vec![eid("a")];
    rig.view.set_tool(Tool::Draw);
    rig.press(rig.screen(500.0, 500.0));
    let (x, y) = rig.screen(530.0, 500.0);
    rig.input(InputEvent::PointerMove { at: pointer(x, y) });
    rig.frame();
    let samples: Vec<PresencePayload> = rig
        .sent()
        .into_iter()
        .filter_map(|c| match c {
            ToileCommand::Presence { payload, .. } => Some(payload),
            _ => None,
        })
        .collect();
    let [sample] = samples.as_slice() else {
        panic!("one sample a frame, got {samples:?}");
    };
    let cursor = sample.cursor.expect("the cursor");
    assert!((cursor.x - 530.0).abs() < 1e-6 && (cursor.y - 500.0).abs() < 1e-6);
    assert_eq!(sample.selection, [eid("a")]);
    assert!(
        sample.live_stroke.as_ref().is_some_and(|s| s.len() >= 2),
        "the stroke in flight: {:?}",
        sample.live_stroke
    );
}

/// `TOILE-UI-309`: a thread on a point brings the camera to that point at
/// once. A thread on an element asks the board for its box, and the camera
/// moves to its centre when the answer lands.
#[test]
fn a_thread_brings_the_camera_to_its_anchor() {
    let mut rig = Rig::new();
    rig.sent();
    rig.view
        .focus_thread(&CommentAnchor::Point(kurbo::Point::new(700.0, -300.0)));
    assert_eq!(rig.view.cam.center, kurbo::Point::new(700.0, -300.0));

    rig.view.focus_thread(&CommentAnchor::Element(eid("far")));
    let asked = rig.sent().iter().any(|c| {
        matches!(
            c,
            ToileCommand::RequestSelectionStats { ids, kind: StatsRequestKind::Recentre }
                if ids == &[eid("far")]
        )
    });
    assert!(asked, "the view asks for the anchor's box");
    rig.answer(ToileEvent::SelectionStats(crate::message::SelectionStats {
        count: ambre_core::Count::<crate::message::Elements>::new(1),
        bounds: Some(Rect::new(4000.0, 4000.0, 4100.0, 4200.0)),
        kind: StatsRequestKind::Recentre,
    }));
    assert_eq!(rig.view.cam.center, kurbo::Point::new(4050.0, 4100.0));
}

/// `TOILE-UI-310`: a changed thread is read again while the panel is open:
/// the list always, and the thread itself when the panel shows it. A closed
/// panel reads nothing.
#[test]
fn a_changed_thread_is_read_again_while_the_panel_shows_it() {
    let reads = |rig: &mut Rig| -> Vec<Option<Id<Thread>>> {
        rig.frame();
        rig.sent()
            .into_iter()
            .filter_map(|c| match c {
                ToileCommand::ReadComments { thread } => Some(thread),
                _ => None,
            })
            .collect()
    };
    let mut rig = Rig::new();
    rig.sent();
    let t = Id::<Thread>::from_text("t".to_owned());

    rig.view
        .reread_comments_shown(PanelState::Open, Some(&t), &t);
    assert_eq!(reads(&mut rig), [Some(t.clone()), None]);
    let other = Id::<Thread>::from_text("other".to_owned());
    rig.view
        .reread_comments_shown(PanelState::Open, Some(&other), &t);
    assert_eq!(reads(&mut rig), [None], "the list alone");
    for _ in 0..500 {
        rig.view.reread_comments_shown(PanelState::Open, None, &t);
    }
    assert_eq!(reads(&mut rig), [None], "a large catch-up reads it once");
    rig.view.reread_comments_shown(PanelState::Closed, None, &t);
    assert!(reads(&mut rig).is_empty(), "a closed panel reads nothing");
}

/// `TOILE-FEAT-098`: a deck that moved is read again while the panel is open,
/// and a closed panel reads nothing.
#[test]
fn a_changed_deck_is_read_again_while_the_panel_is_open() {
    let mut rig = Rig::new();
    rig.sent();
    rig.view.reread_deck_shown(PanelState::Open);
    assert!(matches!(rig.sent().as_slice(), [ToileCommand::ReadDeck]));
    rig.view.reread_deck_shown(PanelState::Closed);
    assert!(rig.sent().is_empty(), "a closed panel reads nothing");
}

/// `TOILE-FEAT-098`: a board that changed has its frames read again for the
/// deck panel, whatever is selected. The frames section asks
/// with nothing selected alone.
#[test]
fn a_changed_board_reads_the_frames_a_surface_lists() {
    use PanelState::{Closed, Open};
    let mut rig = Rig::new();
    rig.sent();
    let mut reads = |selection: Vec<Id<Element>>, deck, context| {
        rig.view.selection = selection;
        rig.view.reread_frames_shown(deck, context);
        rig.sent().len()
    };
    assert_eq!(reads(vec![eid("a")], Open, Open), 1, "the deck panel shows");
    assert_eq!(reads(vec![eid("a")], Closed, Open), 0, "no frame is listed");
    assert_eq!(reads(Vec::new(), Closed, Open), 1, "the section shows");
    assert_eq!(reads(Vec::new(), Closed, Closed), 0, "both are closed");
}

/// `TOILE-UI-083`: a presentation takes no edit. A delete key, an undo chord,
/// a selecting click and an opening double click each send nothing.
#[test]
fn a_presentation_takes_no_edit() {
    let mut rig = Rig::with_stickies(&[("a", A), ("b", B)]);
    rig.click(50.0, 50.0);
    assert_eq!(rig.view.selection, [eid("a")]);
    rig.answer(ToileEvent::PresentModeChanged(PresentMode::Presenting));
    assert!(rig.view.selection.is_empty(), "the selection is dropped");

    rig.click(350.0, 50.0);
    assert!(rig.view.selection.is_empty(), "a click selects nothing");
    rig.view.selection = vec![eid("a")];
    rig.key(Key::Delete, ModifierKeys::NONE);
    rig.key(Key::Char(KeyChar::Z), ModifierKeys::PRIMARY);
    rig.key(Key::Char(KeyChar::D), ModifierKeys::PRIMARY);
    rig.double_click(50.0, 50.0);
    assert!(rig.view.editor.is_none(), "no editor opens");
    assert!(rig.sent().is_empty(), "a presentation sent an edit");
    assert_eq!(rig.view.selection, [eid("a")], "the delete was refused");

    rig.answer(ToileEvent::PresentModeChanged(PresentMode::Editing));
    rig.key(Key::Delete, ModifierKeys::NONE);
    assert!(matches!(
        rig.sent().as_slice(),
        [ToileCommand::DeleteElements { .. }]
    ));
}

/// `TOILE-UI-083`: an editor open as a presentation begins closes and keeps
/// what was typed in it.
#[test]
fn a_presentation_closes_the_open_editor() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    rig.type_text("!");
    rig.answer(ToileEvent::PresentModeChanged(PresentMode::Presenting));
    rig.type_text("?");
    rig.paint();
    assert!(rig.view.editor.is_none(), "the editor closed");
    assert!(matches!(
        rig.sent().as_slice(),
        [ToileCommand::SetText { text, .. }] if text.text() == "hi!"
    ));
}

impl Rig {
    /// The board commands on the queue, without flushing the outbox.
    fn drain(&mut self) -> Vec<ToileCommand> {
        self.to_logic
            .try_iter()
            .filter_map(|msg| match msg {
                LogicCommand::App { command: cmd, .. } => Some(cmd),
                _ => None,
            })
            .collect()
    }
}

/// `BUS-024`: a viewport request the full queue dropped stays in its slot,
/// and the next frame offers it again.
#[test]
fn a_dropped_viewport_request_is_offered_again() {
    let mut rig =
        Rig::with_queue(ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<1>());
    assert!(
        rig.view.send_edit(ToileCommand::RequestBoardIds),
        "the queue is full"
    );
    rig.view.update();
    let first = rig.drain();
    assert!(
        !first
            .iter()
            .any(|c| matches!(c, ToileCommand::SetViewport(_))),
        "the full queue took the viewport: {first:?}"
    );
    assert!(rig.view.pending_viewport.is_some());
    rig.view.update();
    let again = rig.drain();
    assert!(
        matches!(again.as_slice(), [ToileCommand::SetViewport(_)]),
        "sent {again:?}"
    );
    assert!(rig.view.pending_viewport.is_none());
}

/// `BUS-024`: a media request the full queue dropped is not marked in
/// flight, and the next frame offers it again.
#[test]
fn a_dropped_media_request_is_offered_again() {
    let mut rig =
        Rig::with_queue(ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<2>());
    assert!(
        rig.view.send_edit(ToileCommand::RequestBoardIds),
        "the queue is full"
    );
    rig.view.update();
    let mut picture = sticky("p", Rect::new(0.0, 0.0, 100.0, 100.0));
    picture.kind = ElementKind::Image;
    let hash = "f".repeat(64);
    picture.geom = crate::message::DisplayGeom::Image(
        ambre_core::Validated::<ambre_core::ContentHash>::parse(&hash).ok(),
    );
    rig.show(vec![DisplayNode::Element(picture)]);
    let asks = |sent: &[ToileCommand]| {
        sent.iter()
            .filter(|c| matches!(c, ToileCommand::RequestMedia { hashes, .. } if hashes.len() == 1 && hashes[0].as_str() == hash))
            .count()
    };
    assert_eq!(asks(&rig.drain()), 0, "the full queue took the request");
    assert!(rig.view.media_requested.is_empty());
    rig.view.update();
    assert_eq!(asks(&rig.drain()), 1);
    assert!(rig.view.media_requested.iter().any(|h| h.as_str() == hash));
    rig.view.update();
    assert_eq!(asks(&rig.drain()), 0, "a request in flight is asked once");
}

/// `BUS-022`: the board takes no input while its outbox holds an edit, and
/// takes it again once the queue drains.
#[test]
fn a_busy_board_takes_no_input() {
    let mut rig =
        Rig::with_queue(ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<1>());
    rig.show(vec![DisplayNode::Element(sticky(
        "a",
        Rect::new(0.0, 0.0, 100.0, 100.0),
    ))]);
    assert!(rig.view.send_edit(ToileCommand::RequestBoardIds));
    assert!(rig.view.is_busy());
    let at = rig.screen(50.0, 50.0);
    assert!(
        rig.input(InputEvent::PointerDown {
            at: pointer(at.0, at.1),
            button: PointerButton::Primary,
            mods: ModifierKeys::NONE
        }),
        "the refusal consumes the event"
    );
    rig.release(at);
    assert!(rig.view.selection.is_empty(), "the busy board selected");
    rig.drain();
    rig.view.outbox.flush();
    rig.drain();
    assert!(!rig.view.is_busy());
    rig.click(50.0, 50.0);
    assert_eq!(rig.view.selection, [eid("a")]);
}

/// `UI-THREAD-001`: a canvas point reaches the element drawn there through the
/// shared hit-test, at any zoom. An empty point hits nothing.
#[test]
fn a_canvas_point_reaches_its_element_through_the_shared_hit_test() {
    use ambre_draw::HitTest;
    let mut rig = Rig::with_stickies(&[("a", A)]);
    for zoom in [0.5, 1.0, 2.0] {
        rig.view.cam.zoom =
            ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(zoom);
        let (x, y) = rig.screen(50.0, 50.0);
        assert_eq!(
            rig.view.hit_test(ambre_core::Point::new(
                ambre_core::Px::<ambre_core::View>::new(x as f32),
                ambre_core::Px::<ambre_core::View>::new(y as f32)
            )),
            Some(eid("a")),
            "zoom {zoom}"
        );
        let (x, y) = rig.screen(900.0, 600.0);
        assert_eq!(
            rig.view.hit_test(ambre_core::Point::new(
                ambre_core::Px::<ambre_core::View>::new(x as f32),
                ambre_core::Px::<ambre_core::View>::new(y as f32)
            )),
            None,
            "zoom {zoom}"
        );
    }
}

/// `KINETIC-015`: a line-mode wheel moves the board by the pixels one line is
/// worth, in both modes, as Trame, Prose and Murmure read it.
#[test]
fn a_line_wheel_pans_and_zooms_as_its_pixels_do() {
    for (mode, name) in [(PointerMode::Trackpad, "pan"), (PointerMode::Mouse, "zoom")] {
        let mut by_line = Rig::new();
        by_line.view.pointer_mode = mode;
        wheel(&mut by_line, (0.0, 1.0), 1, ModifierKeys::NONE);
        let mut by_px = Rig::new();
        by_px.view.pointer_mode = mode;
        let line = f64::from(ambre_canvas::WHEEL_LINE.get());
        wheel(&mut by_px, (0.0, line), 0, ModifierKeys::NONE);
        assert_eq!(by_line.view.cam.zoom, by_px.view.cam.zoom, "{name}");
        assert_eq!(by_line.screen(0.0, 0.0), by_px.screen(0.0, 0.0), "{name}");
    }
}

/// `ZOOM-004`, `ZOOM-005`: the zoom chords step the camera along the one
/// ladder and return it to one. `ZOOM-001`, `ZOOM-008`: the only message a
/// zoom sends is the cull of the new view. No edit and no presence sample
/// leaves the view.
#[test]
fn a_zoom_chord_steps_the_camera_and_sends_only_a_cull() {
    let ctrl = ModifierKeys::PRIMARY;
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.view.update();
    rig.view.outbox.flush();
    let _ = rig.to_logic.try_iter().count();
    let center = rig.view.cam.center;
    assert!(rig.key(Key::Char(KeyChar::new('=')), ctrl));
    assert_eq!(rig.view.cam.zoom.get(), 1.1);
    assert!(rig.key(Key::Char(KeyChar::new('-')), ctrl));
    assert!(rig.key(Key::Char(KeyChar::new('-')), ctrl));
    assert_eq!(rig.view.cam.zoom.get(), 0.9);
    assert!(rig.key(Key::Char(KeyChar::new('0')), ctrl));
    assert_eq!(rig.view.cam.zoom.get(), 1.0);
    assert!(
        (rig.view.cam.center - center).hypot() < 1e-9,
        "the center moved"
    );
    rig.view.update();
    rig.view.outbox.flush();
    let sent: Vec<_> = rig.to_logic.try_iter().collect();
    assert!(!sent.is_empty(), "a zoom culls the new view");
    assert!(
        sent.iter().all(|msg| matches!(
            msg,
            LogicCommand::App {
                command: ToileCommand::SetViewport(_),
                ..
            }
        )),
        "a zoom sent {sent:?}"
    );
}

// -- Home regions (`ambre-spec-shell.md` section 2) ---------------------------

/// A board view wired to a real Logic state. What the view sends runs against
/// the state, and what the state answers goes back to the view.
struct Wired {
    rig: Rig,
    state: crate::logic::ToileState,
}

impl Wired {
    /// A board of three rectangles, the first `selected` of them selected,
    /// settled. The zoom leaves the third one past the edge.
    fn selecting(selected: usize) -> Self {
        Self::selecting_kind(selected, ElementKind::Shape(ShapeKind::Rect))
    }

    /// The same board, its three elements of `kind`.
    fn selecting_kind(selected: usize, kind: ElementKind) -> Self {
        use crate::logic::{InitContent, ToileState};
        let mut state = ToileState::new();
        state.set_user_id(Id::<User>::mint());
        let mut ids = Vec::new();
        for (x, y) in [(0.0, 0.0), (200.0, 50.0), (450.0, 20.0)] {
            let out = state.handle_command(ToileCommand::CreateElement {
                kind,
                at: kurbo::Point::new(x, y),
                size: kurbo::Size::new(100.0, 80.0),
                content: InitContent::None,
                fill: None,
                correlate: None,
            });
            ids.extend(out.display.into_iter().filter_map(|e| match e {
                ToileEvent::ElementCreated { id, .. } => Some(id),
                _ => None,
            }));
        }
        assert_eq!(ids.len(), 3, "the three rectangles are created");
        ids.truncate(selected);
        let mut wired = Self {
            rig: Rig::new(),
            state,
        };
        // A zoom off 100 %, so a write that reset it would show.
        wired.rig.view.cam.zoom =
            ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(1.5);
        wired.pump();
        wired.rig.view.selection = ids;
        wired.rig.frame();
        wired.pump();
        // A copy writes nothing and arms the paste entry.
        wired.rig.view.apply_menu_command(crate::ui::menu::COPY);
        assert!(!wired.pump(), "a copy wrote");
        wired
    }

    /// Run what the view sent, draw the answer, and run what that asked.
    fn settle(&mut self) {
        self.pump();
        self.rig.frame();
        self.pump();
    }

    /// The elements the board shows.
    fn elements(&self) -> Vec<DisplayElement> {
        self.rig
            .view
            .display
            .nodes
            .iter()
            .filter_map(|node| match node {
                DisplayNode::Element(element) => Some(element.clone()),
                DisplayNode::Connector(_) => None,
            })
            .collect()
    }

    /// Run what the view sent until it sends nothing more. True when a
    /// command the state ran emitted a CRDT delta.
    fn pump(&mut self) -> bool {
        let mut wrote = false;
        for _ in 0..8 {
            self.rig.view.update();
            let sent = self.rig.sent();
            if sent.is_empty() {
                break;
            }
            for cmd in sent {
                let out = self.state.handle_command(cmd);
                wrote |= out.update.is_some();
                for ev in out.display {
                    self.rig.answer(ev);
                }
            }
        }
        wrote
    }
}

/// `CHROME-213`: a restyle of the context panel writes to a real Logic
/// state. Sent from a zoom of 150 %, it keeps the selection and the zoom.
#[test]
fn a_panel_restyle_keeps_the_selection_and_the_zoom() {
    let mut wired = Wired::selecting(3);
    let zoom = wired.rig.view.cam.zoom;
    let selection = wired.rig.view.selection.clone();
    let fill = LookEdit::Fill(Some(Rgba::from_bits(0x1122_33ff)));
    write_look(&mut wired.rig, fill);
    assert!(wired.pump(), "the restyle wrote nothing");
    assert_eq!(wired.rig.view.cam.zoom, zoom, "the restyle moved the zoom");
    assert_eq!(
        wired.rig.view.selection, selection,
        "the restyle moved the selection"
    );
}

/// `TOILE-UI-426`, `TOILE-UI-428`: with the snap of this user on, an arrow
/// moves the selection to the next grid line. `Shift` moves it ten lines,
/// and `Ctrl` the fine step of one unit. A user who hides the grid nudges
/// free: one unit, or ten with `Shift`.
#[test]
fn a_nudge_with_the_snap_on_reaches_the_next_grid_line() {
    let mut wired = Wired::selecting(1);
    wired.rig.view.apply_menu_command(crate::ui::menu_bar::SNAP);
    assert!(!wired.pump(), "the snap of a user writes nothing");
    let corner = |w: &mut Wired| {
        w.rig.view.queue_viewport();
        w.pump();
        crate::ui::tool::selection_bounds(&w.rig.view.selection, &w.rig.view.display)
            .map(|b| b.origin())
    };
    let start = corner(&mut wired).expect("the selection is on the board");
    let step = wired.rig.view.snap_step().expect("the user snaps").get();
    let on_line = |x: f64| ((x / step) - (x / step).round()).abs() < 1e-9;
    assert!(wired.rig.key(Key::ArrowRight, ModifierKeys::NONE));
    let snapped = corner(&mut wired).expect("the selection is on the board");
    assert!(on_line(snapped.x) && snapped.x > start.x && snapped.x - start.x <= step);
    assert_eq!(snapped.y, start.y);
    assert!(wired.rig.key(Key::ArrowRight, ModifierKeys::PRIMARY));
    let fine = corner(&mut wired).expect("the selection is on the board");
    assert_eq!(fine.x, snapped.x + 1.0);
    assert_eq!(fine.y, snapped.y);
    assert!(wired.rig.key(Key::ArrowRight, ModifierKeys::SHIFT));
    let large = corner(&mut wired).expect("the selection is on the board");
    assert!(
        (large.x - (snapped.x + 10.0 * step)).abs() < 1e-9,
        "{large:?}"
    );
    assert!(on_line(large.x));
    wired.rig.view.apply_menu_command(crate::ui::menu_bar::GRID);
    assert!(!wired.pump(), "the grid of a user writes nothing");
    assert_eq!(
        wired.rig.view.snap_step(),
        None,
        "a hidden grid holds back the snap"
    );
    assert!(wired.rig.key(Key::ArrowRight, ModifierKeys::NONE));
    let free = corner(&mut wired).expect("the selection is on the board");
    assert_eq!(free.x, large.x + 1.0);
    assert!(wired.rig.key(Key::ArrowRight, ModifierKeys::SHIFT));
    let free_large = corner(&mut wired).expect("the selection is on the board");
    assert_eq!(free_large.x, free.x + 10.0);
}

/// `TOILE-UI-463`: a write of the board section reaches the view with no
/// re-cull. The panel sets the ground, and the next frame carries it.
/// Before the fix the write answered no frame, so the view kept the old
/// value until a pan or a zoom.
#[test]
fn a_board_write_reaches_the_view_without_a_recull() {
    use crate::message::BoardEdit;
    let mut wired = Wired::selecting(1);
    wired.pump();
    let tint = crate::message::BoardGround::Tint(ambre_core::Rgba::from_bits(0xFFFF_FFFF));
    assert!(
        wired
            .rig
            .view
            .send_edit(ToileCommand::EditBoard(BoardEdit::Ground(tint)))
    );
    assert!(wired.pump(), "the ground is a write of the board");
    assert_eq!(wired.rig.view.board_look().ground, tint);
}

/// `TOILE-UI-434`, `CHROME-502`: the snap starts off. The Snap toggle of
/// the status bar turns it on for this user alone and writes nothing to the
/// board. A second press turns it off.
#[test]
fn the_snap_toggle_turns_the_snap_on_for_this_user_alone() {
    use ambre_client_core::SnapToGrid;
    let mut wired = Wired::selecting(1);
    wired.pump();
    assert_eq!(wired.rig.view.board_look().snap, SnapToGrid::Off);
    assert_eq!(wired.rig.view.snap_step(), None, "the snap starts off");
    wired.rig.view.apply_menu_command(crate::ui::menu_bar::SNAP);
    assert!(!wired.pump(), "the snap of a user writes nothing");
    assert_eq!(wired.rig.view.board_look().snap, SnapToGrid::On);
    assert!(wired.rig.view.snap_step().is_some(), "this user snaps");
    wired.rig.view.apply_menu_command(crate::ui::menu_bar::SNAP);
    assert!(!wired.pump(), "the snap of a user writes nothing");
    assert_eq!(wired.rig.view.board_look().snap, SnapToGrid::Off);
    assert_eq!(wired.rig.view.snap_step(), None);
}

/// `TOILE-UI-434`, `SETTINGS-069`: the snap the account keeps reaches the
/// view through the look of the board. The view adopts it, and the look it
/// publishes next carries no snap still to adopt.
#[test]
fn the_view_adopts_the_snap_the_account_keeps() {
    use ambre_client_core::SnapToGrid;
    let mut wired = Wired::selecting(1);
    wired.pump();
    let mut look = wired.rig.view.board_look();
    look.kept = Some(SnapToGrid::On);
    wired.rig.view.adopt_board(look);
    assert!(!wired.pump(), "the snap of a user writes nothing");
    assert_eq!(wired.rig.view.board_look().snap, SnapToGrid::On);
    assert_eq!(wired.rig.view.board_look().kept, None);
    assert!(wired.rig.view.snap_step().is_some(), "this user snaps");
}

/// The document with each empty map and empty list left out. A command may
/// leave behind an empty container it touched, and its undo cannot remove the
/// container. An empty container reads as an absent one.
fn settled(value: loro::LoroValue) -> loro::LoroValue {
    use loro::LoroValue;
    match value {
        LoroValue::Map(map) => LoroValue::Map(
            map.iter()
                .map(|(k, v)| (k.clone(), settled(v.clone())))
                .filter(|(_, v)| !matches!(v, LoroValue::Map(m) if m.is_empty()))
                .filter(|(_, v)| !matches!(v, LoroValue::List(l) if l.is_empty()))
                .collect::<loro::LoroMapValue>(),
        ),
        LoroValue::List(list) => {
            LoroValue::List(list.iter().cloned().map(settled).collect::<Vec<_>>().into())
        }
        other => other,
    }
}

/// `CHROME-149`, `CHROME-172`, `CHROME-173`, `CHROME-174`: every command of
/// the table runs through the one sink every region hands an id to. The run
/// goes against a real Logic state, on a selection of one and of three. A
/// command whose home is the status bar emits no delta. A command that writes
/// leaves the zoom where it was, and one undo brings the whole document back.
/// Undo and redo are the history itself, so the undo check skips them. A
/// reaction is no undo item, so one undo leaves it (`TOILE-FEAT-023`).
#[test]
fn each_command_keeps_the_rules_of_its_home() {
    use crate::ui::commands::COMMANDS;
    use crate::ui::menu_bar::{REDO, UNDO};
    use ambre_commands::Home;
    let mut writers = Vec::new();
    for (selected, command) in [1, 3]
        .into_iter()
        .flat_map(|n| COMMANDS.iter().map(move |c| (n, c)))
    {
        let mut wired = Wired::selecting(selected);
        let before = settled(wired.state.deep_value());
        let zoom = wired.rig.view.cam.zoom;
        // The shell reads the clipboard for a paste, and hands it over.
        if command.id == crate::ui::menu::PASTE {
            let copied = wired.rig.view.poll_clipboard().expect("the copy");
            wired.rig.view.paste_clipboard(copied, PasteSource::Own);
        } else {
            wired.rig.view.apply_menu_command(command.id);
        }
        let wrote = wired.pump();
        if command.home == Home::StatusBar {
            assert!(
                !wrote,
                "{:?} is homed in the status bar and wrote",
                command.id
            );
        }
        if wrote {
            writers.push(command.id);
            assert_eq!(
                wired.rig.view.cam.zoom, zoom,
                "{:?} wrote and moved the zoom",
                command.id
            );
            if command.id == UNDO || command.id == REDO {
                continue;
            }
            // A reaction leaves no undo item, as a comment leaves none
            // (`TOILE-FEAT-023`). The undo takes back an earlier item, and
            // the reactions stand.
            if crate::ui::menu::REACTION_EMOJI
                .iter()
                .any(|(id, _)| *id == command.id)
            {
                let reactions = |value: loro::LoroValue| match value {
                    loro::LoroValue::Map(map) => map.get("reactions").cloned(),
                    _ => None,
                };
                let reacted = reactions(wired.state.deep_value());
                wired.rig.view.apply_menu_command(UNDO);
                wired.pump();
                assert_eq!(
                    reactions(wired.state.deep_value()),
                    reacted,
                    "an undo took back {:?}",
                    command.id
                );
                continue;
            }
            wired.rig.view.apply_menu_command(UNDO);
            wired.pump();
            assert_eq!(
                settled(wired.state.deep_value()),
                before,
                "one undo does not take {:?} back whole",
                command.id
            );
        }
    }
    // The handler routes these through a dialog, a file or the palette, so
    // the view runs none of them above. None is homed in the status bar.
    for id in [
        crate::ui::commands::PALETTE,
        crate::ui::find::FIND,
        crate::ui::menu_bar::IMPORT_FILE,
        crate::ui::menu_bar::EMBED_WEB,
        crate::ui::menu_bar::EMBED_DOC,
        crate::ui::menu_bar::INSERT_PICTURE,
        crate::ui::menu_bar::LINK_SET,
        crate::ui::menu_bar::SAVE_SEALED_FILE,
    ] {
        let command = COMMANDS.iter().find(|c| c.id == id).expect("a declared id");
        assert_ne!(command.home, Home::StatusBar, "{id:?}");
    }
    // The loop is not vacuous: the writers of the selection ran and wrote.
    for id in [
        crate::ui::menu::DELETE,
        crate::ui::menu::DUPLICATE,
        crate::ui::menu::PASTE,
        crate::ui::menu::CUT,
        crate::ui::menu::GROUP,
        crate::ui::menu::ALIGN_LEFT,
        crate::ui::menu::ALIGN_TOP,
        crate::ui::menu::DISTRIBUTE_H,
        crate::ui::menu::BRING_FRONT,
        crate::ui::menu::LOCK,
        crate::ui::menu::REACT_HEART,
    ] {
        assert!(writers.contains(&id), "{id:?} wrote nothing: {writers:?}");
    }
}

/// `CHROME-173`, `CHROME-174`: the embed entries write once their dialog
/// resolves, through the one placement write. That write leaves the zoom
/// where it was, and one undo takes it back whole.
#[test]
fn a_placed_embed_keeps_the_zoom_and_is_one_undo_item() {
    use crate::message::WebAddress;
    use crate::ui::embed::{EmbedTarget, PlacedEmbed, placement};
    let url =
        ambre_core::Validated::<WebAddress>::parse("https://example.com").expect("a safe address");
    for target in [
        EmbedTarget::Web(url),
        EmbedTarget::Document {
            document_id: Id::<Document>::mint(),
            doc_type: ambre_bus::DocType::Trame,
        },
    ] {
        let mut wired = Wired::selecting(1);
        let before = settled(wired.state.deep_value());
        let zoom = wired.rig.view.cam.zoom;
        let write = placement(PlacedEmbed { target, at: None }, &wired.rig.view.cam);
        assert!(wired.rig.view.send_edit(write));
        assert!(wired.pump(), "the placement wrote nothing");
        assert_eq!(
            wired.rig.view.cam.zoom, zoom,
            "the placement moved the zoom"
        );
        wired.rig.view.apply_menu_command(crate::ui::menu_bar::UNDO);
        wired.pump();
        assert_eq!(settled(wired.state.deep_value()), before);
    }
}

/// `CHROME-174`: an import writes once its file is read, through a path of
/// its own. The view takes every event of the import and keeps its zoom.
/// One undo takes an import back whole: that is
/// `logic::state::import::tests::import_is_one_undo_group`.
#[test]
fn an_import_keeps_the_zoom() {
    use crate::logic::command::{InitContent, ToileCommand};
    use crate::logic::document::values::{ElementKind, ShapeKind};
    use crate::logic::interop::ImportBatch;
    let mut wired = Wired::selecting(1);
    let zoom = wired.rig.view.cam.zoom;
    let rect = |x: f64| ToileCommand::CreateElement {
        kind: ElementKind::Shape(ShapeKind::Rect),
        at: kurbo::Point::new(x, 900.0),
        size: kurbo::Size::new(10.0, 10.0),
        content: InitContent::None,
        fill: None,
        correlate: None,
    };
    let batch = ImportBatch {
        commands: (0..4).map(|i| rect(f64::from(i) * 20.0)).collect(),
        styles: vec![None; 4],
        ..ImportBatch::new(ambre_bus::interop::FileFormat::Svg)
    };
    let (_, outcome) = wired.state.apply_import(batch);
    assert!(outcome.update.is_some(), "the import wrote nothing");
    for event in outcome.display {
        wired.rig.answer(event);
    }
    wired.pump();
    assert_eq!(wired.rig.view.cam.zoom, zoom, "the import moved the zoom");
}

/// `CHROME-173`, `CHROME-174`: the link entry writes once its dialog
/// resolves. The write leaves the zoom where it was, and one undo takes it
/// back whole.
#[test]
fn a_set_link_keeps_the_zoom_and_is_one_undo_item() {
    use crate::logic::command::ToileCommand;
    use crate::logic::document::values::LinkTarget;
    let mut wired = Wired::selecting(1);
    let before = settled(wired.state.deep_value());
    let zoom = wired.rig.view.cam.zoom;
    let id = wired.rig.view.selection[0].clone();
    let link = Some(LinkTarget::Url("https://example.org/".into()));
    assert!(wired.rig.view.send_edit(ToileCommand::SetLink { id, link }));
    assert!(wired.pump(), "the link wrote nothing");
    assert_eq!(wired.rig.view.cam.zoom, zoom, "the link moved the zoom");
    wired.rig.view.apply_menu_command(crate::ui::menu_bar::UNDO);
    wired.pump();
    assert_eq!(settled(wired.state.deep_value()), before);
}

/// `CHROME-345`: the chords of the arrange rows run their rows on the
/// selection. Enter opens the text of a lone note and keeps its body.
/// `CHROME-582`: the bare brackets move the selection one step.
#[test]
fn the_chords_of_the_panel_run_their_rows() {
    use crate::message::{LockState, NodeId, ZTarget};
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.sent();
    assert!(rig.key(Key::Char(KeyChar::new(']')), ModifierKeys::PRIMARY_SHIFT));
    assert!(rig.key(Key::Char(KeyChar::new('[')), ModifierKeys::PRIMARY_SHIFT));
    assert!(rig.key(Key::Char(KeyChar::L), ModifierKeys::PRIMARY_SHIFT));
    let a = || vec![NodeId::Element(eid("a"))];
    assert!(
        matches!(
            rig.sent().as_slice(),
            [
                ToileCommand::ReorderAll { nodes: front, to: ZTarget::Front },
                ToileCommand::ReorderAll { nodes: back, to: ZTarget::Back },
                ToileCommand::LockElements { ids, lock: LockState::Locked },
            ] if *front == a() && *back == a() && ids == &[eid("a")]
        ),
        "front, back, then the lock"
    );
    // `CHROME-582`: the bare brackets move one step.
    assert!(rig.key(Key::Char(KeyChar::new(']')), ModifierKeys::PRIMARY));
    assert!(rig.key(Key::Char(KeyChar::new('[')), ModifierKeys::PRIMARY));
    assert!(
        matches!(
            rig.sent().as_slice(),
            [
                ToileCommand::ReorderAll { nodes: up, to: ZTarget::Forward },
                ToileCommand::ReorderAll { nodes: down, to: ZTarget::Backward },
            ] if *up == a() && *down == a()
        ),
        "forward, then backward"
    );
    assert!(rig.view.editor.is_none());
    assert!(rig.key(Key::Enter, ModifierKeys::NONE));
    assert!(rig.view.editor.is_some(), "Enter opens the text");
    assert!(rig.sent().is_empty(), "and writes nothing");
}

/// `TOILE-UI-431`: a board asks for the bounds of its whole content as it
/// opens, and fits them. An empty board answers no bounds and keeps 75 %.
#[test]
fn a_board_opens_fitted_to_its_content_and_an_empty_one_at_75_percent() {
    let mut rig = Rig::opened();
    let sent = rig.sent();
    assert!(
        matches!(
            sent.as_slice(),
            [ToileCommand::RequestSelectionStats { ids, kind: StatsRequestKind::Fit }] if ids.is_empty()
        ),
        "the whole board is asked for: {sent:?}"
    );
    let content = Rect::new(1000.0, 2000.0, 1400.0, 2300.0);
    rig.answer(fit_reply(Some(content)));
    let screen = rig.view.cam.world_to_screen().transform_rect_bbox(content);
    let canvas = Rect::new(0.0, 0.0, 1200.0, 800.0);
    assert!(
        canvas.contains(screen.origin())
            && canvas.contains(kurbo::Point::new(screen.x1, screen.y1)),
        "the content lies on the canvas: {screen:?}"
    );
    assert!(
        rig.view.cam.zoom.get() > 0.75,
        "the fit zoomed in on the content"
    );

    let mut empty = Rig::opened();
    let _ = empty.sent();
    empty.answer(fit_reply(None));
    assert!(
        (empty.view.cam.zoom.get() - 0.75).abs() < 1e-12,
        "an empty board stays at 75 %"
    );
}

/// `TOILE-UI-445`: the first cull request leaves before the shell sends the
/// open, and the Logic thread drops it. The open makes the view ask again, so
/// the board is culled against the camera the user sees.
#[test]
fn the_open_of_the_board_sends_the_camera_again() {
    let mut rig = Rig::new();
    rig.view.update();
    let first = rig.sent();
    assert_eq!(
        viewport_requests(first).len(),
        1,
        "the first frame asks for its window"
    );
    rig.view.update();
    assert!(
        viewport_requests(rig.sent()).is_empty(),
        "a quiet frame asks nothing"
    );
    rig.view.document_opened();
    rig.view.update();
    let again = viewport_requests(rig.sent());
    assert_eq!(again.len(), 1, "the open asks for the window again");
    assert_eq!(again[0], rig.view.cam.to_bus_viewport());
}

/// `TOILE-UI-449`: the body under edit of a note shrinks as it is typed. It
/// takes the size the committed body takes for the same text, so leaving
/// the editor does not change the size.
#[test]
fn a_note_under_edit_shrinks_its_body_as_it_is_typed() {
    let mut rig = Rig::new();
    let mut note = sticky("a", A);
    note.style = crate::message::ElementStyle::for_kind(ElementKind::Sticky);
    rig.show(vec![DisplayNode::Element(note)]);
    rig.sent();
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    rig.paint();
    let size = |rig: &Rig| rig.view.editor.as_ref().map(|e| e.style().base_size);
    let opened = size(&rig).expect("the editor is open");
    let typed = " customers find the offer mostly by word of mouth, and they come back \
                 when a friend asks them twice about it at the end of the week";
    rig.type_text(typed);
    rig.paint();
    let shrunk = size(&rig).expect("the editor is still open");
    assert!(shrunk < opened, "the body shrank: {opened:?} to {shrunk:?}");
    let mut font_cx = FontContext::new();
    let mut tc = TextCache::new();
    let committed = crate::ui::walk::fitted_body_size(
        crate::ui::walk::BoardWalk {
            font_cx: &mut font_cx,
            text_cache: &mut tc,
        },
        &format!("hi{typed}").into(),
        crate::ui::walk::TextHost::Sticky,
        &crate::message::ElementStyle::for_kind(ElementKind::Sticky),
        A,
    );
    assert_eq!(shrunk, committed, "the size the board draws");
}

/// A rig on a show of `count` slides, standing on slide `index`.
fn showing(index: u32, count: usize) -> Rig {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.answer(ToileEvent::PresentModeChanged(PresentMode::Presenting));
    rig.answer(ToileEvent::SlideChanged(Box::new(
        crate::message::SlideChange {
            position: crate::message::SlidePosition::new(
                ambre_core::index::Pos::new(index),
                Len::of(count),
            ),
            ..Default::default()
        },
    )));
    let _ = rig.sent();
    rig
}

/// `TOILE-UI-475`, `TOILE-UI-476`, `TOILE-UI-477`, `TOILE-UI-480`: the keys
/// of the show leave as the slide commands they name, and none as an edit.
#[test]
fn the_keys_of_the_show_move_the_slide() {
    use ambre_core::index::Pos;
    let mut rig = showing(1, 5);
    rig.key(Key::ArrowRight, ModifierKeys::NONE);
    rig.key(Key::Backspace, ModifierKeys::NONE);
    rig.key(Key::Home, ModifierKeys::NONE);
    rig.key(Key::End, ModifierKeys::NONE);
    assert!(matches!(
        rig.sent().as_slice(),
        [
            ToileCommand::NextSlide,
            ToileCommand::PrevSlide,
            ToileCommand::GotoSlide(first),
            ToileCommand::GotoSlide(last),
        ] if *first == Pos::new(0) && *last == Pos::new(4)
    ));
    rig.key(Key::Char(KeyChar::new('3')), ModifierKeys::NONE);
    assert!(rig.sent().is_empty(), "a digit waits for Enter");
    rig.key(Key::Enter, ModifierKeys::NONE);
    rig.key(Key::Escape, ModifierKeys::NONE);
    assert!(matches!(
        rig.sent().as_slice(),
        [ToileCommand::GotoSlide(third), ToileCommand::ExitPresent] if *third == Pos::new(2)
    ));
}

/// `TOILE-UI-479`: a blank screen eats the key that lifts it, so the slide
/// stays where it was.
#[test]
fn the_key_that_lifts_a_blank_moves_nothing() {
    let mut rig = showing(2, 5);
    rig.key(Key::Char(KeyChar::B), ModifierKeys::NONE);
    rig.key(Key::ArrowRight, ModifierKeys::NONE);
    assert!(rig.sent().is_empty());
    assert_eq!(rig.view.show.blank(), None);
}

/// A chord is the keymap's: the show leaves `Ctrl+K` and its like alone.
#[test]
fn the_show_leaves_a_chord_to_the_keymap() {
    let mut rig = showing(0, 3);
    assert!(!rig.key(Key::Char(KeyChar::K), ModifierKeys::PRIMARY));
    assert!(rig.sent().is_empty());
}

/// `TOILE-UI-481`: the wheel, with or without the primary key, and a finger
/// dragged across the show move no camera.
#[test]
fn the_show_moves_no_camera_on_the_wheel_or_a_drag() {
    let mut rig = showing(0, 3);
    let (centre, zoom) = (rig.view.cam.center, rig.view.cam.zoom);
    wheel(&mut rig, (0.0, 240.0), 0, ModifierKeys::NONE);
    wheel(&mut rig, (0.0, -240.0), 0, ModifierKeys::PRIMARY);
    let at = rig.screen(900.0, 600.0);
    let _ = rig
        .view
        .touch_down(pointer(at.0, at.1), Instant::<PageLoad>::new(0.0));
    let _ = rig
        .view
        .touch_move(pointer(at.0, at.1 - 150.0), Instant::<PageLoad>::new(16.0));
    let _ = rig
        .view
        .touch_up(pointer(at.0, at.1 - 150.0), Instant::<PageLoad>::new(32.0));
    assert_eq!((rig.view.cam.center, rig.view.cam.zoom), (centre, zoom));
    assert!(rig.sent().is_empty(), "a vertical drag is no swipe");
}

/// `TOILE-UI-483`: a swipe to the left moves on, a swipe to the right back.
#[test]
fn a_swipe_on_the_show_steps_one_slide() {
    let mut rig = showing(1, 3);
    let at = rig.screen(400.0, 300.0);
    let _ = rig
        .view
        .touch_down(pointer(at.0, at.1), Instant::<PageLoad>::new(0.0));
    let _ = rig
        .view
        .touch_up(pointer(at.0 - 120.0, at.1), Instant::<PageLoad>::new(90.0));
    let _ = rig
        .view
        .touch_down(pointer(at.0, at.1), Instant::<PageLoad>::new(200.0));
    let _ = rig.view.touch_up(
        pointer(at.0 + 120.0, at.1 + 10.0),
        Instant::<PageLoad>::new(290.0),
    );
    assert!(matches!(
        rig.sent().as_slice(),
        [ToileCommand::NextSlide, ToileCommand::PrevSlide]
    ));
}

/// `TOILE-FEAT-118`: a refused show tells the user why.
#[test]
fn a_refused_show_tells_the_user_a_frame_is_missing() {
    let mut rig = Rig::new();
    rig.answer(ToileEvent::Error(crate::ToileError::NoFrameToPresent));
    assert!(!rig.view.present.is_presenting());
    assert_eq!(rig.notices.take().len(), 1, "the user is told once");
}

/// `TOILE-353`: a paste that kept a picture small tells the user, with the
/// step that mends it.
#[test]
fn a_picture_that_kept_its_thumbnail_is_told() {
    let mut rig = Rig::new();
    for (error, words) in [
        (crate::ToileError::PictureNotCopied, "Copy it again"),
        (
            crate::ToileError::PictureTooLarge,
            "Insert it from its file",
        ),
        (crate::ToileError::PictureNotStored, "Paste it again"),
    ] {
        rig.answer(ToileEvent::Error(error));
        let notices = format!("{:?}", rig.notices.take());
        assert!(notices.contains(words), "{notices}");
    }
}

/// `TOILE-UI-470`: on the show the content pass paints the letterbox, then
/// the slide clipped to the frame on screen, fitted edge to edge.
#[test]
fn the_show_paints_the_slide_clipped_to_its_frame() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.answer(ToileEvent::PresentModeChanged(PresentMode::Presenting));
    rig.answer(ToileEvent::SlideChanged(Box::new(
        crate::message::SlideChange {
            position: crate::message::SlidePosition::new(ambre_core::index::Pos::ZERO, Len::of(1)),
            to_rect: Some(Rect::new(0.0, 0.0, 400.0, 300.0)),
            transition: std::time::Duration::ZERO,
            ..Default::default()
        },
    )));
    rig.frame();
    let surface = rig.paint();
    assert!(matches!(
        surface.ops().first(),
        Some(ambre_draw::testing::DrawOp::FillRect { color, .. }) if *color == crate::ui::stage::LETTERBOX
    ));
    let clip = surface
        .clip_rects()
        .first()
        .copied()
        .expect("the slide is clipped");
    let screen = rig.view.cam.size;
    let fills_one_side =
        (clip.width() - screen.width).abs() < 1e-6 || (clip.height() - screen.height).abs() < 1e-6;
    assert!(
        fills_one_side,
        "the frame meets two edges of the screen: {clip:?}"
    );
}

/// The token of the creation the view sent since the last call.
fn created_token(rig: &mut Rig) -> Option<ambre_bus::Token<crate::message::ElementCreation>> {
    rig.sent().iter().find_map(|c| match c {
        ToileCommand::CreateElement { correlate, .. }
        | ToileCommand::DrawShape { correlate, .. } => *correlate,
        _ => None,
    })
}

/// `TOILE-UI-464`: a shape drawn with the tool stays on screen from its
/// release until the frame that holds it lands. The release used to clear
/// the draft at once, and the board showed nothing for the Logic round trip.
#[test]
fn a_drawn_shape_stays_on_screen_until_its_frame_lands() {
    let mut rig = Rig::new();
    rig.sent();
    rig.view
        .set_tool(Tool::Shape(crate::message::DrawnShape::Rectangle));
    let from = rig.screen(100.0, 100.0);
    let to = rig.screen(220.0, 180.0);
    rig.press(from);
    rig.input(InputEvent::PointerMove {
        at: pointer(to.0, to.1),
    });
    let drawing = rig.paint();
    rig.release(to);
    let released = rig.paint();
    assert_eq!(
        released.ops(),
        drawing.ops(),
        "the release still shows the drawn shape"
    );
    let token = created_token(&mut rig).expect("the drag creates a shape");
    rig.answer(ToileEvent::ElementCreated {
        id: eid("s"),
        correlate: Some(token),
    });
    assert_eq!(rig.paint().ops(), drawing.ops(), "named, not yet framed");
    let landed = DisplayNode::Element(shape("s", Rect::new(100.0, 100.0, 220.0, 180.0)));
    rig.show(vec![landed.clone()]);
    let mut alone = Rig::new();
    alone.show(vec![landed]);
    alone.view.selection = vec![eid("s")];
    assert_eq!(
        rig.paint().ops(),
        alone.paint().ops(),
        "the landed shape replaces its draft"
    );
}

/// `TOILE-UI-465`: a press that comes before the frame of a creation waits
/// for it, so it selects the shape the user just drew. The belt flake of
/// `a_tool_key_arms_the_press_that_follows_it` was this press, read
/// against a board that did not hold the shape yet.
#[test]
fn a_press_after_a_creation_waits_for_its_frame() {
    let mut rig = Rig::new();
    rig.sent();
    rig.view
        .set_tool(Tool::Shape(crate::message::DrawnShape::Rectangle));
    drag(&mut rig, (100.0, 100.0), (220.0, 180.0));
    let token = created_token(&mut rig).expect("the drag creates a shape");
    rig.view.set_tool(Tool::Select);
    rig.click(160.0, 140.0);
    assert!(rig.view.selection.is_empty(), "nothing to select yet");
    rig.answer(ToileEvent::ElementCreated {
        id: eid("s"),
        correlate: Some(token),
    });
    rig.show(vec![DisplayNode::Element(shape(
        "s",
        Rect::new(100.0, 100.0, 220.0, 180.0),
    ))]);
    assert_eq!(rig.view.selection, vec![eid("s")]);
}

/// `TOILE-UI-528`: what is typed between the press that places a note and
/// the opening of its editor lands in that note, in order. No letter of it
/// arms a tool. A character key is left to the browser: consumed, it would
/// never become text.
#[test]
fn letters_typed_before_the_editor_opens_land_in_the_new_note() {
    let mut rig = Rig::new();
    rig.sent();
    rig.view
        .set_tool(Tool::Sticky(ambre_core::Rgba::from_bits(0xFFEE_AAFF)));
    rig.click(160.0, 140.0);
    assert!(rig.view.pipe_typing(), "a bare key is text already");
    let token = created_token(&mut rig).expect("the press places a note");
    let typed = |rig: &mut Rig, key: Key, text: &str| {
        let consumed = rig.view.handle_input(&InputEvent::Key {
            key,
            mods: ModifierKeys::NONE,
        });
        assert_eq!(consumed, Consumed::No, "the browser hands its text");
        rig.type_text(text);
    };
    typed(&mut rig, Key::Char(KeyChar::R), "r");
    rig.answer(ToileEvent::ElementCreated {
        id: eid("t"),
        correlate: Some(token),
    });
    typed(&mut rig, Key::Char(KeyChar::A), "a");
    rig.key(Key::Backspace, ModifierKeys::NONE);
    typed(&mut rig, Key::Space, " ");
    typed(&mut rig, Key::Char(KeyChar::V), "v");
    rig.show(vec![DisplayNode::Element(sticky(
        "t",
        Rect::new(100.0, 100.0, 300.0, 300.0),
    ))]);
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.paint();
    let written = rig.sent().into_iter().find_map(|cmd| match cmd {
        ToileCommand::SetText { text, .. } => Some(text.text().to_owned()),
        _ => None,
    });
    assert_eq!(written.as_deref(), Some("hir v"));
    assert_eq!(
        rig.view.machine.tool(),
        Tool::Select,
        "no letter armed a tool"
    );
}

/// `TOILE-UI-528`: a Logic thread slower than the wait of the board still
/// gets the letters into the note. The board takes a press meanwhile.
#[test]
fn a_late_answer_loses_no_letter_of_a_new_note() {
    let mut rig = Rig::new();
    rig.sent();
    rig.view
        .set_tool(Tool::Sticky(ambre_core::Rgba::from_bits(0xFFEE_AAFF)));
    rig.click(160.0, 140.0);
    let token = created_token(&mut rig).expect("the press places a note");
    for ms in [1_000.0, 1_001.0 + super::super::landing::LANDING_WAIT.get()] {
        rig.view
            .plan_repaint(Instant::<PageLoad>::new(ms), ambre_canvas::HudTick::Idle);
    }
    let letter = InputEvent::Key {
        key: Key::Char(KeyChar::R),
        mods: ModifierKeys::NONE,
    };
    assert_eq!(rig.view.handle_input(&letter), Consumed::No);
    rig.type_text("r");
    rig.answer(ToileEvent::ElementCreated {
        id: eid("t"),
        correlate: Some(token),
    });
    rig.show(vec![DisplayNode::Element(sticky(
        "t",
        Rect::new(100.0, 100.0, 300.0, 300.0),
    ))]);
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.paint();
    assert!(rig.sent().iter().any(|cmd| matches!(
        cmd,
        ToileCommand::SetText { text, .. } if text.text() == "hir"
    )));
}

/// `TOILE-UI-533`: a second `Escape` in the frame of the first deselects the
/// note, as it does a frame later. The click that follows selects it, and
/// opens no editor over the text just written.
#[test]
fn a_key_behind_the_escape_of_an_editor_reaches_the_board() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.key(Key::Enter, ModifierKeys::NONE);
    rig.type_text("!");
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.paint();
    rig.frame();
    assert!(rig.view.selection.is_empty(), "the second one deselects");
    rig.click(50.0, 50.0);
    assert!(rig.view.editor.is_none(), "one click selects");
    assert_eq!(rig.view.selection, vec![eid("a")]);
    assert!(rig.sent().iter().any(|cmd| matches!(
        cmd,
        ToileCommand::SetText { text, .. } if text.text() == "hi!"
    )));
}

/// `TOILE-UI-533`: the same two `Escape` typed before the note shows still
/// close its editor and deselect it. A letter behind them stays out of the note.
#[test]
fn a_key_behind_an_escape_typed_early_reaches_the_board() {
    let mut rig = Rig::new();
    rig.sent();
    rig.view
        .set_tool(Tool::Sticky(ambre_core::Rgba::from_bits(0xFFEE_AAFF)));
    rig.click(160.0, 140.0);
    let token = created_token(&mut rig).expect("the press places a note");
    rig.key(Key::Char(KeyChar::A), ModifierKeys::NONE);
    rig.type_text("a");
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.key(Key::Char(KeyChar::R), ModifierKeys::NONE);
    rig.type_text("r");
    rig.answer(ToileEvent::ElementCreated {
        id: eid("t"),
        correlate: Some(token),
    });
    rig.show(vec![DisplayNode::Element(sticky(
        "t",
        Rect::new(100.0, 100.0, 300.0, 300.0),
    ))]);
    rig.paint();
    rig.frame();
    let written = rig.sent().into_iter().find_map(|cmd| match cmd {
        ToileCommand::SetText { text, .. } => Some(text.text().to_owned()),
        _ => None,
    });
    assert_eq!(written.as_deref(), Some("hia"));
    assert!(rig.view.editor.is_none(), "the first closes the editor");
    assert!(rig.view.selection.is_empty(), "the second deselects");
}

/// `TOILE-UI-528`: `Enter` and a double-click open the editor of a note that
/// exists, and the next key is text at once, before any frame.
#[test]
fn the_key_behind_an_opened_editor_is_text_at_once() {
    let open: [fn(&mut Rig); 2] = [
        |rig| {
            rig.click(50.0, 50.0);
            rig.key(Key::Enter, ModifierKeys::NONE);
        },
        |rig| rig.double_click(50.0, 50.0),
    ];
    for open in open {
        let mut rig = Rig::with_stickies(&[("a", A)]);
        open(&mut rig);
        assert!(rig.view.editor.is_some());
        assert!(rig.view.pipe_typing(), "the keymap leaves the key alone");
        // The first press leaves the note selected, and the second lets it go.
        rig.key(Key::Escape, ModifierKeys::NONE);
        rig.paint();
        rig.key(Key::Escape, ModifierKeys::NONE);
        rig.frame();
        assert!(!rig.view.pipe_typing());
    }
}

/// `TOILE-UI-528`: an `Enter` that waits behind a creation opens the editor
/// on its replay, and the letters right behind it wait with it.
#[test]
fn letters_behind_a_deferred_enter_land_in_the_editor_it_opens() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.view
        .set_tool(Tool::Shape(crate::message::DrawnShape::Rectangle));
    drag(&mut rig, (400.0, 300.0), (500.0, 380.0));
    let token = created_token(&mut rig).expect("the drag creates a shape");
    rig.view.set_tool(Tool::Select);
    rig.click(50.0, 50.0);
    rig.key(Key::Enter, ModifierKeys::NONE);
    assert!(rig.view.pipe_typing());
    let letter = InputEvent::Key {
        key: Key::Char(KeyChar::R),
        mods: ModifierKeys::NONE,
    };
    assert_eq!(rig.view.handle_input(&letter), Consumed::No);
    rig.type_text("r");
    rig.answer(ToileEvent::ElementCreated {
        id: eid("s"),
        correlate: Some(token),
    });
    rig.show(vec![
        DisplayNode::Element(sticky("a", A)),
        DisplayNode::Element(shape("s", Rect::new(400.0, 300.0, 500.0, 380.0))),
    ]);
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.paint();
    assert!(rig.sent().iter().any(|cmd| matches!(
        cmd,
        ToileCommand::SetText { id, text, .. } if *id == eid("a") && text.text() == "hir"
    )));
}

/// `TOILE-UI-528`: a refused placement ends the wait. The next letter is a
/// tool key again, and the letters held for it reach no other text.
#[test]
fn a_refused_note_gives_its_keys_back() {
    let mut rig = Rig::new();
    rig.view
        .set_tool(Tool::Sticky(ambre_core::Rgba::from_bits(0xFFEE_AAFF)));
    rig.click(160.0, 140.0);
    rig.input(InputEvent::Text {
        text: "lost".to_owned(),
    });
    rig.answer(ToileEvent::Error(crate::message::ToileError::UnusableSize));
    rig.frame();
    assert!(!rig.view.pipe_typing(), "a bare key arms a tool again");
    rig.view
        .set_tool(Tool::Sticky(ambre_core::Rgba::from_bits(0xFFEE_AAFF)));
    rig.click(160.0, 140.0);
    assert!(rig.view.edit_typed.is_empty());
}

/// `TOILE-UI-465`: a creation the Logic thread refuses, or leaves
/// unanswered past the wait, gives the deferred input back to the board.
#[test]
fn an_unanswered_creation_gives_the_input_back() {
    let mut refused = Rig::with_stickies(&[("a", A)]);
    refused
        .view
        .set_tool(Tool::Shape(crate::message::DrawnShape::Rectangle));
    drag(&mut refused, (400.0, 300.0), (500.0, 380.0));
    refused.view.set_tool(Tool::Select);
    refused.click(50.0, 50.0);
    assert!(refused.view.selection.is_empty());
    refused.answer(ToileEvent::Error(crate::message::ToileError::UnusableSize));
    assert_eq!(refused.view.selection, vec![eid("a")], "a refusal");

    let mut silent = Rig::with_stickies(&[("a", A)]);
    silent
        .view
        .set_tool(Tool::Shape(crate::message::DrawnShape::Rectangle));
    drag(&mut silent, (400.0, 300.0), (500.0, 380.0));
    silent.view.set_tool(Tool::Select);
    silent.click(50.0, 50.0);
    let plan = |rig: &mut Rig, ms: f64| {
        rig.view
            .plan_repaint(Instant::<PageLoad>::new(ms), ambre_canvas::HudTick::Idle);
    };
    plan(&mut silent, 1_000.0);
    plan(
        &mut silent,
        1_000.0 + super::super::landing::LANDING_WAIT.get(),
    );
    assert!(silent.view.selection.is_empty(), "within the wait");
    plan(
        &mut silent,
        1_001.0 + super::super::landing::LANDING_WAIT.get(),
    );
    assert_eq!(silent.view.selection, vec![eid("a")], "past the wait");
}

/// A show of three slides side by side, standing on the first.
fn showing_a_deck() -> Rig {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.answer(ToileEvent::PresentModeChanged(PresentMode::Presenting));
    rig.answer(ToileEvent::SlideChanged(Box::new(
        crate::message::SlideChange {
            position: crate::message::SlidePosition::new(ambre_core::index::Pos::ZERO, Len::of(3)),
            to_rect: Some(Rect::new(0.0, 0.0, 400.0, 300.0)),
            deck: vec![
                Some(Rect::new(0.0, 0.0, 400.0, 300.0)),
                Some(Rect::new(500.0, 0.0, 900.0, 300.0)),
                Some(Rect::new(1000.0, 0.0, 1400.0, 300.0)),
            ],
            ..Default::default()
        },
    )));
    rig.frame();
    let _ = rig.sent();
    rig
}

/// `TOILE-UI-478`: `G` opens the grid, which asks for every slide and paints
/// one cell each. A press on a cell goes to that slide and closes the grid.
#[test]
fn the_grid_opens_on_g_and_a_press_picks_a_slide() {
    use ambre_core::index::Pos;
    let mut rig = showing_a_deck();
    rig.key(Key::Char(KeyChar::G), ModifierKeys::NONE);
    assert!(rig.view.show.grid().is_some());
    rig.view.update();
    let all = rig.sent();
    let asked = all.into_iter().find_map(|c| match c {
        ToileCommand::SetViewport(v) => Some(v),
        _ => None,
    });
    let asked = asked.expect("the grid asks for the whole deck");
    let cover = ViewportTransform {
        center: asked.center,
        zoom: asked.zoom,
        size: asked.size,
    };
    assert!(cover.visible_world().contains(Point::new(1399.0, 299.0)));

    let surface = rig.paint();
    let cells = crate::ui::stage::grid_cells(rig.view.cam.size, Len::of(3), Pos::ZERO);
    assert_eq!(cells.len(), 3);
    let rings = surface.count(|o| matches!(o, ambre_draw::testing::DrawOp::StrokeRect { .. }));
    assert!(rings.get() >= 1, "the cursor's ring");

    let at = cells[2].center();
    rig.input(InputEvent::PointerDown {
        at: pointer(at.x, at.y),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    });
    let sent = rig.sent();
    assert!(
        sent.iter()
            .any(|c| matches!(c, ToileCommand::GotoSlide(s) if s.get() == 2)),
        "the picked slide"
    );
    assert!(rig.view.show.grid().is_none(), "the pick closes the grid");
}

/// `TOILE-UI-482`: `L` turns the laser on, and the presence sample carries
/// the board point under the pointer; `L` again turns it off.
#[test]
fn the_laser_follows_the_pointer_and_rides_the_presence_sample() {
    let mut rig = showing_a_deck();
    rig.key(Key::Char(KeyChar::L), ModifierKeys::NONE);
    rig.input(InputEvent::PointerMove {
        at: pointer(120.0, 80.0),
    });
    rig.frame();
    let want = rig.view.cam.screen_to_world() * Point::new(120.0, 80.0);
    let lasers: Vec<_> = rig
        .sent()
        .into_iter()
        .filter_map(|c| match c {
            ToileCommand::Presence { payload, .. } => Some(payload.laser),
            _ => None,
        })
        .collect();
    assert_eq!(lasers.last().copied().flatten(), Some(want));
    let surface = rig.paint();
    assert!(
        surface
            .count(|o| matches!(o, ambre_draw::testing::DrawOp::FillPath { .. }))
            .get()
            >= 2,
        "the dot and its glow"
    );

    rig.key(Key::Char(KeyChar::L), ModifierKeys::NONE);
    assert_eq!(rig.view.show_laser(), None);
}

/// `TOILE-UI-485`: on the show a follower sees the presenter's laser.
#[test]
fn a_follower_sees_the_presenters_laser_over_the_slide() {
    let mut rig = showing_a_deck();
    let alice = Id::<User>::mint();
    for x in [10.0, 20.0, 30.0] {
        rig.answer(ToileEvent::PeerPresence(vec![PresenceUpdate {
            user_id: alice,
            presence: PresencePayload {
                cursor: Some(kurbo::Point::new(x, 50.0)),
                laser: Some(kurbo::Point::new(x, 50.0)),
                ..Default::default()
            },
        }]));
    }
    rig.frame();
    let surface = rig.paint();
    use ambre_draw::testing::DrawOp;
    assert!(
        surface
            .count(|o| matches!(o, DrawOp::StrokeLine { .. }))
            .get()
            >= 2,
        "the trail"
    );
    assert!(
        surface
            .count(|o| matches!(o, DrawOp::FillPath { .. }))
            .get()
            >= 2,
        "the dot"
    );
}

/// `TOILE-UI-468`: the start from the selected frame names the selection to
/// the Logic thread, and starts on the first slide with nothing selected.
#[test]
fn the_start_from_the_selected_frame_names_the_selection() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.view
        .apply_menu_command(crate::ui::menu_bar::PRESENT_FROM);
    assert!(
        rig.sent()
            .iter()
            .any(|c| matches!(c, ToileCommand::EnterPresent))
    );
    rig.view.selection = vec![eid("a")];
    rig.view
        .apply_menu_command(crate::ui::menu_bar::PRESENT_FROM);
    assert!(rig.sent().iter().any(|c| matches!(
        c,
        ToileCommand::EnterPresentAt(id) if *id == eid("a")
    )));
}

/// `TOILE-UI-474`: under reduced motion a slide change lands at once. The
/// same change glides under full motion.
#[test]
fn reduced_motion_cuts_to_the_next_slide() {
    use crate::ui::show::Motion;
    for (motion, glides) in [(Motion::Full, true), (Motion::Reduced, false)] {
        let mut rig = showing(0, 2);
        rig.view.motion = motion;
        rig.key(Key::ArrowRight, ModifierKeys::NONE);
        assert!(matches!(rig.sent()[..], [ToileCommand::NextSlide]));
        rig.answer(ToileEvent::SlideChanged(Box::new(
            crate::message::SlideChange {
                position: crate::message::SlidePosition::new(
                    ambre_core::index::Pos::new(1),
                    Len::of(2),
                ),
                to_rect: Some(kurbo::Rect::new(500.0, 0.0, 660.0, 90.0)),
                transition: std::time::Duration::from_millis(600),
                ..Default::default()
            },
        )));
        rig.frame();
        assert_eq!(rig.view.transition.is_some(), glides, "{motion:?}");
    }
}

/// `TOILE-UI-487`: `S` during the show asks for the presenter view, and the
/// start with the presenter view asks for it and starts the show.
#[test]
fn the_presenter_view_answers_s_and_its_start() {
    let mut rig = showing(0, 2);
    rig.key(Key::Char(KeyChar::S), ModifierKeys::NONE);
    assert!(rig.view.presenter_view_asked.is_open());
    assert!(rig.sent().is_empty(), "the window is the chrome's");

    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.view
        .apply_menu_command(crate::ui::menu_bar::PRESENT_VIEW);
    assert!(rig.view.presenter_view_asked.is_open());
    assert!(matches!(
        rig.sent().as_slice(),
        [ToileCommand::EnterPresent]
    ));
}

// -- The pictures of the slides (`TOILE-UI-495`) ------------------------------

fn deck_row(id: &str) -> crate::message::DeckFrame {
    crate::message::DeckFrame {
        id: Id::<ambre_core::id::Frame>::from_text(id.to_owned()),
        name: String::new(),
        items: ambre_core::Count::<crate::message::Elements>::new(0),
    }
}

fn fid(id: &str) -> Id<ambre_core::id::Frame> {
    Id::<ambre_core::id::Frame>::from_text(id.to_owned())
}

/// The pictures each command of `sent` asks for, with their size.
fn pictures_asked(
    sent: Vec<ToileCommand>,
) -> Vec<(
    Vec<Id<ambre_core::id::Frame>>,
    crate::message::SlidePictureSize,
)> {
    sent.into_iter()
        .filter_map(|c| match c {
            ToileCommand::PictureSlides { frames, size, .. } => Some((frames, size)),
            _ => None,
        })
        .collect()
}

/// `TOILE-UI-342`: the slides are drawn once the board has been quiet for
/// the wait, once, and again after the next change of the board.
#[test]
fn the_slides_are_pictured_once_the_board_settles() {
    use crate::message::SlidePictureSize::Thumb;
    use crate::ui::deck::PICTURE_QUIET;
    let mut rig = Rig::new();
    let at = |rig: &mut Rig, ms: f64| {
        rig.view
            .plan_repaint(Instant::<PageLoad>::new(ms), ambre_canvas::HudTick::Idle);
    };
    let _ = rig.sent();
    rig.answer(ToileEvent::DeckData(Box::new(crate::message::DeckView {
        show: vec![deck_row("a"), deck_row("b")],
        ..Default::default()
    })));
    at(&mut rig, PICTURE_QUIET.get() - 1.0);
    assert!(pictures_asked(rig.sent()).is_empty(), "within the wait");
    at(&mut rig, PICTURE_QUIET.get());
    assert_eq!(
        pictures_asked(rig.sent()),
        vec![(vec![fid("a"), fid("b")], Thumb)]
    );
    at(&mut rig, 5_000.0);
    assert!(pictures_asked(rig.sent()).is_empty(), "drawn once");
    rig.answer(ToileEvent::BoardChanged);
    at(&mut rig, 5_000.0 + PICTURE_QUIET.get());
    assert_eq!(pictures_asked(rig.sent()).len(), 1, "a change draws again");
}

/// `TOILE-UI-495`: during the show, the presenter view's current and next
/// slides are drawn large at each slide change.
#[test]
fn the_show_pictures_its_current_and_next_slide() {
    use crate::message::SlidePictureSize::Stage;
    let mut rig = showing_a_deck();
    rig.answer(ToileEvent::DeckData(Box::new(crate::message::DeckView {
        show: vec![deck_row("a"), deck_row("b"), deck_row("c")],
        ..Default::default()
    })));
    assert_eq!(
        pictures_asked(rig.sent()),
        vec![(vec![fid("a"), fid("b")], Stage)]
    );
    rig.answer(ToileEvent::SlideChanged(Box::new(
        crate::message::SlideChange {
            position: crate::message::SlidePosition::new(
                ambre_core::index::Pos::new(2),
                Len::of(3),
            ),
            ..Default::default()
        },
    )));
    assert_eq!(pictures_asked(rig.sent()), vec![(vec![fid("c")], Stage)]);
}

/// `TOILE-UI-495`: a switch of the theme draws every slide again in that
/// theme at once, with no wait for the board to settle.
#[test]
fn a_switch_of_the_theme_pictures_the_slides_in_it() {
    use crate::message::PageTheme;
    let mut rig = Rig::new();
    rig.answer(ToileEvent::DeckData(Box::new(crate::message::DeckView {
        show: vec![deck_row("a")],
        ..Default::default()
    })));
    let _ = rig.sent();
    let (other, page) = match rig.view.theme {
        ambre_canvas::Theme::Dark => (ambre_canvas::Theme::Light, PageTheme::Light),
        ambre_canvas::Theme::Light => (ambre_canvas::Theme::Dark, PageTheme::Dark),
    };
    rig.view.theme_ctl.set(other);
    rig.view.update();
    let asked: Vec<_> = rig
        .sent()
        .into_iter()
        .filter_map(|c| match c {
            ToileCommand::PictureSlides { frames, theme, .. } => Some((frames, theme)),
            _ => None,
        })
        .collect();
    assert_eq!(asked, vec![(vec![fid("a")], page)]);
}

/// Every write of the board against a full refresh of the view.
#[path = "driver_refresh_tests.rs"]
mod refresh;

/// The formatting of a text under edit.
#[path = "driver_text_tests.rs"]
mod text;

/// Each act of a user beside the control that takes it back.
#[path = "driver_opposites_tests.rs"]
mod opposites;

/// The controls of a text over a group and a frame.
#[path = "driver_group_text_tests.rs"]
mod group_text;

/// A frame that lays out its content.
#[path = "driver_layout_tests.rs"]
mod layout;

/// The frame tool and the New slide entry.
#[path = "driver_slides_tests.rs"]
mod slides;

/// The shape tool.
#[path = "driver_shapes_tests.rs"]
mod shapes;

/// The paste on the bare board.
#[path = "driver_paste_tests.rs"]
mod paste;

/// What the board shows after each key.
#[path = "driver_keys_tests.rs"]
mod keys;

/// A locked element under the pointer.
#[path = "driver_locked_tests.rs"]
mod locked;

/// A press that trembles.
#[path = "driver_tremble_tests.rs"]
mod tremble;

/// The stored box of the element `id`, before its rotation.
fn stored_box(st: &crate::logic::ToileState, id: &Id<Element>) -> kurbo::Rect {
    let nodes = st.debug_viewport().nodes;
    let found = nodes.into_iter().find_map(|n| match n {
        DisplayNode::Element(e) if e.id == *id => Some(e.bounds),
        _ => None,
    });
    found.expect("the element is painted")
}

/// `CHROME-688`, `CHROME-248`: two fields of the place written before Logic
/// answers the first both land, whatever the pair. Each is one undo step, and
/// a size keeps the top-left corner.
#[test]
fn two_place_fields_written_before_an_answer_both_land() {
    let v = Px::<ambre_core::Board>::new;
    for kind in [ElementKind::Shape(ShapeKind::Rect), ElementKind::Frame] {
        for (one, two, first, both) in [
            (
                PlaceField::Width(v(170.0)),
                PlaceField::Height(v(130.0)),
                (0.0, 0.0, 170.0, 80.0),
                (0.0, 0.0, 170.0, 130.0),
            ),
            (
                PlaceField::X(v(7.0)),
                PlaceField::Y(v(-9.0)),
                (7.0, 0.0, 107.0, 80.0),
                (7.0, -9.0, 107.0, 71.0),
            ),
            (
                PlaceField::Y(v(5.0)),
                PlaceField::Width(v(30.0)),
                (0.0, 5.0, 100.0, 85.0),
                (0.0, 5.0, 30.0, 85.0),
            ),
        ] {
            let mut w = Wired::selecting_kind(1, kind);
            let shown = w.rig.view.panel_model().and_then(|m| m.placement);
            let id = shown.expect("a lone shape shows its place").id;
            let before = stored_box(&w.state, &id);
            w.rig
                .view
                .apply_panel_edit(PanelEdit::Place(id.clone(), one));
            w.rig
                .view
                .apply_panel_edit(PanelEdit::Place(id.clone(), two));
            assert!(w.pump(), "{one:?} and {two:?} wrote nothing");
            let rect = |(x0, y0, x1, y1)| kurbo::Rect::new(x0, y0, x1, y1);
            assert_eq!(stored_box(&w.state, &id), rect(both), "{one:?}, {two:?}");
            w.state.handle_command(ToileCommand::Undo);
            assert_eq!(stored_box(&w.state, &id), rect(first), "one step");
            w.state.handle_command(ToileCommand::Undo);
            assert_eq!(stored_box(&w.state, &id), before, "the second step");
        }
    }
}

/// `CHROME-688`: a field written over a stale panel leaves what a peer wrote
/// to another field. So do the place, the look and the text.
#[test]
fn a_panel_write_keeps_the_field_a_peer_just_wrote() {
    use crate::message::TextEdit;
    let mut w = Wired::selecting(1);
    let id = w.rig.view.selection[0].clone();
    let ids = vec![id.clone()];
    let mut peer = crate::logic::ToileState::new();
    peer.apply_remote_snapshot(&w.state.export_snapshot());
    for cmd in [
        ToileCommand::PlaceElement {
            id: id.clone(),
            field: PlaceField::Width(Px::new(170.0)),
        },
        ToileCommand::RestyleElements {
            ids: ids.clone(),
            edits: vec![LookEdit::StrokeWidth(Px::new(5.0))],
        },
        ToileCommand::FormatText {
            ids,
            edit: TextEdit::Slant(ambre_core::Slant::Italic),
        },
    ] {
        assert!(peer.handle_command(cmd).update.is_some());
    }
    // The answer to this delta never reaches the view: its panel is stale.
    w.state.apply_remote_snapshot(&peer.export_snapshot());
    let shown = w.rig.view.panel_model().expect("the panel shows the shape");
    let placed = shown.placement.as_ref().expect("placed");
    assert_eq!(placed.frame.width(), 100.0);
    assert_eq!(shown.base.stroke_w, Px::new(1.0));
    for edit in [
        PanelEdit::Place(id.clone(), PlaceField::Height(Px::new(130.0))),
        shown.look(LookEdit::Fill(None)),
        shown.text_look(TextEdit::Weight(ambre_core::Weight::Bold)),
    ] {
        w.rig.view.apply_panel_edit(edit);
    }
    assert!(w.pump());
    assert_eq!(
        stored_box(&w.state, &id).size(),
        kurbo::Size::new(170.0, 130.0)
    );
    let style = w.state.style_of(&id);
    assert_eq!((style.fill, style.stroke_w), (None, Px::new(5.0)));
    assert_eq!(style.font.italic, ambre_core::Slant::Italic);
    assert!(style.font.weight.is_bold());
}

/// `TOILE-163`: two users each write from their own panel at the same moment,
/// one the fill and one the border. The two boards end with both.
#[test]
fn two_panels_written_at_once_keep_both_fields() {
    let mut w = Wired::selecting(1);
    let id = w.rig.view.selection[0].clone();
    let mut peer = crate::logic::ToileState::new();
    peer.apply_remote_snapshot(&w.state.export_snapshot());
    let shown = w.rig.view.panel_model().expect("the panel shows the shape");
    let crate::ui::style::Styled::Elements(ids) = shown.on.clone() else {
        panic!("the panel speaks of the shape");
    };
    let red = Some(Rgba::from_bits(0xFF00_00FF));
    let wide = Px::new(8.0);
    // The panel of the peer shows the same shape, and sends the same command.
    let theirs = peer
        .handle_command(ToileCommand::RestyleElements {
            ids,
            edits: vec![LookEdit::StrokeWidth(wide)],
        })
        .update
        .expect("a delta");
    w.rig.view.apply_panel_edit(shown.look(LookEdit::Fill(red)));
    assert!(w.pump());
    let ours = w.state.export_snapshot();
    w.state.apply_remote(&theirs);
    peer.apply_remote_snapshot(&ours);
    for state in [&w.state, &peer] {
        let style = state.style_of(&id);
        assert_eq!((style.fill, style.stroke_w), (red, wide));
    }
}

/// `CHROME-688`, `TOILE-UI-179`, `TOILE-UI-181`: look edits sent before any
/// answer compose, on elements and on arrows. The corners of a shape are
/// written too, and the selection stays.
#[test]
fn two_look_edits_written_before_an_answer_compose() {
    let ink = Some(Rgba::from_bits(0x4455_66ff));
    let edits = [
        LookEdit::Fill(None),
        LookEdit::Stroke(ink),
        LookEdit::StrokeWidth(Px::new(4.0)),
        LookEdit::Opacity(ambre_core::Bounded::clamped(0.5)),
        LookEdit::Corner(Px::new(3.0)),
    ];
    let mut w = Wired::selecting(2);
    let ids = w.rig.view.selection.clone();
    let mut want: Vec<_> = ids.iter().map(|id| w.state.style_of(id)).collect();
    want.iter_mut()
        .for_each(|s| edits.iter().for_each(|e| e.apply_to(s)));
    for edit in edits {
        write_look(&mut w.rig, edit);
    }
    assert!(w.pump());
    let got: Vec<_> = ids.iter().map(|id| w.state.style_of(id)).collect();
    assert_eq!(got, want);
    assert_eq!(w.rig.view.selection, ids);

    let drawn = w.state.handle_command(ToileCommand::CreateConnector {
        from: ids[0].clone(),
        from_anch: crate::message::Anchor::Right,
        to: ids[1].clone(),
        to_anch: crate::message::Anchor::Left,
        path_type: crate::message::PathType::Straight,
        arrows: crate::message::EndCaps {
            start: crate::message::Cap::Plain,
            end: crate::message::Cap::Arrow,
        },
    });
    for ev in drawn.display {
        w.rig.answer(ev);
    }
    let arrow = w.state.connector_ids().pop().expect("an arrow");
    w.rig.view.selection.clear();
    w.rig.view.arrows = vec![arrow];
    for edit in [LookEdit::Stroke(ink), LookEdit::StrokeWidth(Px::new(4.0))] {
        write_look(&mut w.rig, edit);
    }
    assert!(w.pump());
    let nodes = w.state.debug_viewport().nodes;
    let style = nodes.into_iter().find_map(|n| match n {
        DisplayNode::Connector(c) => Some(c.style),
        DisplayNode::Element(_) => None,
    });
    let style = style.expect("the arrow is painted");
    assert_eq!((style.stroke, style.stroke_w), (ink, Px::new(4.0)));
}

/// `TOILE-UI-173`: two elements differ in their fill and in their stroke
/// width. An edit of the width makes it one value, and each keeps its fill.
#[test]
fn an_edit_of_a_mixed_field_leaves_the_other_mixed_fields() {
    let mut w = Wired::selecting(2);
    let ids = w.rig.view.selection.clone();
    let fill = Some(Rgba::from_bits(0x1122_33ff));
    w.state.handle_command(ToileCommand::RestyleElements {
        ids: vec![ids[1].clone()],
        edits: vec![LookEdit::Fill(fill), LookEdit::StrokeWidth(Px::new(9.0))],
    });
    let first = w.state.style_of(&ids[0]).fill;
    write_look(&mut w.rig, LookEdit::StrokeWidth(Px::new(2.0)));
    assert!(w.pump());
    let got = [&ids[0], &ids[1]].map(|id| w.state.style_of(id));
    assert_eq!(got[0].stroke_w, Px::new(2.0));
    assert_eq!(got[1].stroke_w, Px::new(2.0));
    assert_eq!((got[0].fill, got[1].fill), (first, fill));
}

/// Write one field of the look from the panel, as it shows the selection now.
fn write_look(rig: &mut Rig, edit: LookEdit) {
    let shown = rig.view.panel_model().expect("the panel shows a look");
    rig.view.apply_panel_edit(shown.look(edit));
}

/// `TOILE-UI-540`: a colour and a bold made on one shape land on it, though
/// another is selected before they leave. The other shape stays as it was.
/// With nothing selected they land too.
#[test]
fn a_held_write_goes_to_the_shape_it_was_made_on() {
    use crate::message::TextEdit;
    let fill = Some(Rgba::from_bits(0x1122_33ff));
    let bold = TextEdit::Weight(ambre_core::Weight::Bold);
    for next in [1, 2] {
        let mut w = Wired::selecting(2);
        let ids = w.rig.view.selection.clone();
        w.rig.view.selection.truncate(1);
        let shown = w.rig.view.panel_model().expect("one shape");
        let held = [
            shown.look(LookEdit::Fill(fill)),
            shown.text_look(bold.clone()),
        ];
        w.rig.view.selection = ids.iter().skip(next).cloned().collect();
        let other = w.state.style_of(&ids[1]);
        for edit in held {
            w.rig.view.apply_panel_edit(edit);
        }
        assert!(w.pump());
        let style = w.state.style_of(&ids[0]);
        assert_eq!((style.fill, style.font.weight.is_bold()), (fill, true));
        assert_eq!(w.state.style_of(&ids[1]), other, "{next}");
    }
}

/// The arrows, from the press to the board.
#[path = "driver_arrows_tests.rs"]
mod arrows;
/// An embed under the pointer and the keyboard.
#[path = "driver_embeds_tests.rs"]
mod embeds;

/// The pencil and the pen.
#[path = "driver_draw_tests.rs"]
mod draw;

/// The gestures, the wheel and the pans.
#[path = "driver_gestures_tests.rs"]
mod gestures;

/// The charts.
#[path = "driver_charts_tests.rs"]
mod charts;
