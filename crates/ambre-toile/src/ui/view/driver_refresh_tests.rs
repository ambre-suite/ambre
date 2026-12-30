//! The property of `TOILE-UI-500`: after any write of the board, the view
//! shows what it shows after a full refresh.
//!
//! Two members share one board, each with a view wired to a real Logic state.
//! One runs a command, an undo and a redo. The other receives each delta. After
//! each of the four, both views are compared with themselves after a full
//! refresh. A view that differs kept a value the answer did not carry.
//!
//! **What is compared.** The paint operations, the culled frame, and what the
//! panels, the menu, the floating bar and the status bar read.
//!
//! **What is left out, by name.**
//! * The marks of the find: a user steps the search again to refresh them, and
//!   the view keeps no query to ask with (`toile-find`).
//! * The pictures of the slides: the converter thread draws them once the
//!   board settles (`TOILE-UI-495`), and no converter runs here.
//! * A show in progress: its slide is playback state, which a refresh of the
//!   board does not resend.

use super::*;
use crate::logic::ToileState;
use crate::logic::command::ToileOutcome;
use crate::message::LookEdit;
use crate::message::{
    AlignOp, BoardEdit, BoardGround, BoolOp, Cap, Direction, End, EndCaps, InitContent, LayoutEdit,
    LockState, NodeId, PathType, RankStep, ReactionKind, StrokePoint, TextDelta, ToileImportFormat,
    VoteWeight, ZTarget,
};
use crate::ui::status::SelStats;
use ambre_core::id::Frame;
use ambre_core::index::Pos;
use ambre_core::{Authored, DeltaBytes, Payload};
use kurbo::{Point, Size, Vec2};
use std::cell::RefCell;
use std::rc::Rc;

/// What the shell mirrors off the answers, as `chrome::relay` does.
#[derive(Default)]
struct Bars {
    band: Option<SelStats>,
    history: String,
}

/// One member: a view, its Logic state, and the bars around the canvas.
struct Member {
    rig: Rig,
    state: ToileState,
    bars: Bars,
    /// The host keeps one text cache for the life of the view, so a stale
    /// entry shows here as it does on screen.
    cache: TextCache,
    fonts: Rc<RefCell<FontContext>>,
    screen: Screen,
}

/// The two layers of the canvas, as the last paint of each left them. The host
/// paints a layer again only when the plan of the frame says so. A change the
/// view never marked dirty therefore stays off the screen.
#[derive(Default)]
struct Screen {
    board: String,
    overlay: String,
}

/// The ids of the shared board a command names.
#[derive(Clone)]
struct Ids {
    /// Who wrote the board.
    user: Id<User>,
    left: Id<Element>,
    right: Id<Element>,
    note: Id<Element>,
    /// The frame that holds `inside`.
    frame: Id<Element>,
    /// The frame that lays out `held` and the shape after it.
    other_frame: Id<Element>,
    held: Id<Element>,
    inside: Id<Element>,
    group: Id<Element>,
    arrow: Id<Connector>,
    thread: Id<Thread>,
    chart: Id<Element>,
}

/// What a surface shows, by the name a failure prints.
type Shown = Vec<(&'static str, String)>;

/// What the member has selected when the write lands. Each choice fills other
/// panels.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Focus {
    Nothing,
    Shape,
    Frame,
    Arrow,
}

fn create(kind: ElementKind, at: (f64, f64), size: (f64, f64)) -> ToileCommand {
    ToileCommand::CreateElement {
        kind,
        at: Point::new(at.0, at.1),
        size: Size::new(size.0, size.1),
        content: InitContent::None,
        fill: None,
        correlate: None,
    }
}

fn born(out: &ToileOutcome) -> Id<Element> {
    out.display
        .iter()
        .find_map(|e| match e {
            ToileEvent::ElementCreated { id, .. } => Some(id.clone()),
            _ => None,
        })
        .expect("the command creates an element")
}

const TS: ambre_core::Instant<Authored> = ambre_core::Instant::<Authored>::new(0);

fn caps() -> EndCaps {
    EndCaps {
        start: Cap::Plain,
        end: Cap::Arrow,
    }
}

fn vote() -> ReactionKind {
    ReactionKind::Vote(VoteWeight::new(1))
}

/// A board with one of each thing a command can name.
fn board() -> (ToileState, Ids) {
    let mut st = ToileState::new();
    let user = Id::<User>::mint();
    st.set_user_id(user);
    let rect = ElementKind::Shape(ShapeKind::Rect);
    let mut add = |cmd: ToileCommand| born(&st.handle_command(cmd));
    let left = add(create(rect, (-300.0, -200.0), (100.0, 80.0)));
    let right = add(create(rect, (-240.0, -150.0), (100.0, 80.0)));
    let note = add(create(ElementKind::Sticky, (-60.0, -200.0), (120.0, 90.0)));
    let frame = add(create(ElementKind::Frame, (100.0, -200.0), (200.0, 150.0)));
    let other_frame = add(create(ElementKind::Frame, (100.0, 50.0), (200.0, 150.0)));
    let inside = add(create(rect, (120.0, -180.0), (50.0, 40.0)));
    let held = add(create(rect, (120.0, 70.0), (40.0, 40.0)));
    add(create(rect, (180.0, 70.0), (40.0, 40.0)));
    let one = add(create(rect, (-300.0, 50.0), (60.0, 60.0)));
    let two = add(create(rect, (-200.0, 50.0), (60.0, 60.0)));
    let group = add(ToileCommand::GroupElements {
        ids: vec![one, two],
    });
    let chart = add(ToileCommand::CreateElement {
        kind: ElementKind::Chart,
        at: Point::new(-300.0, 150.0),
        size: Size::new(240.0, 160.0),
        content: InitContent::Chart(Box::new(votes())),
        fill: None,
        correlate: None,
    });
    for cmd in [
        ToileCommand::EditLayout {
            frame: other_frame.clone(),
            edit: LayoutEdit::Direction(Some(Direction::Horizontal)),
        },
        ToileCommand::SetText {
            id: note.clone(),
            base: String::new().into(),
            text: "first\nsecond".into(),
        },
        ToileCommand::EditNotes {
            frame: Id::<Frame>::from_text(frame.as_str().to_owned()),
            base: String::new(),
            delta: insert("speak"),
        },
        ToileCommand::ToggleReaction {
            targets: vec![note.clone()],
            kind: vote(),
        },
        // Last, so that the case of the undo takes back something on screen.
        ToileCommand::CreateConnector {
            from: left.clone(),
            from_anch: Anchor::Right,
            to: note.clone(),
            to_anch: Anchor::Left,
            path_type: PathType::Straight,
            arrows: caps(),
        },
    ] {
        assert!(st.handle_command(cmd).update.is_some(), "the board is set");
    }
    let arrow = st
        .layer_order()
        .iter()
        .find_map(|n| match n {
            NodeId::Connector(id) => Some(id.clone()),
            NodeId::Element(_) => None,
        })
        .expect("the arrow is on the board");
    let out = st.handle_command(ToileCommand::CreateComment {
        anchor: CommentAnchor::Element(left.clone()),
        body: "why".to_owned(),
        ts: TS,
    });
    let thread = out
        .display
        .iter()
        .find_map(|e| match e {
            ToileEvent::CommentsUpdated(id) => Some(id.clone()),
            _ => None,
        })
        .expect("the thread is open");
    let ids = Ids {
        user,
        left,
        right,
        note,
        frame,
        other_frame,
        held,
        inside,
        group,
        arrow,
        thread,
        chart,
    };
    (st, ids)
}

/// The values of a chart with one series.
fn votes() -> crate::message::ChartContent {
    use ambre_chart::FileCell;
    let word = |word: &str| FileCell::Text(ambre_core::Validated::new(word.to_owned()));
    let number = |value: f64| FileCell::Number(ambre_core::Bounded::new(value).expect("finite"));
    crate::message::ChartContent {
        cells: vec![
            vec![FileCell::Empty, word("Votes")],
            vec![word("Dark"), number(14.0)],
            vec![word("Forms"), number(9.0)],
        ],
        ..Default::default()
    }
}

fn insert(text: &str) -> TextDelta {
    TextDelta {
        at: Pos::ZERO,
        delete: Len::ZERO,
        insert: text.to_owned(),
    }
}

/// The deck row a frame has.
fn slide(id: &Id<Element>) -> Id<Frame> {
    Id::<Frame>::from_text(id.as_str().to_owned())
}

impl Member {
    /// A member with every panel open, settled on `state`.
    fn opening(
        state: ToileState,
        ids: &Ids,
        focus: Focus,
        fonts: &Rc<RefCell<FontContext>>,
    ) -> Self {
        let mut member = Self {
            fonts: Rc::clone(fonts),
            screen: Screen::default(),
            rig: Rig::new(),
            state,
            bars: Bars::default(),
            cache: TextCache::new(),
        };
        member.rig.view.host.comments = PanelState::Open;
        member.rig.view.host.deck = PanelState::Open;
        member.rig.view.host.frames = PanelState::Open;
        match focus {
            Focus::Nothing => {}
            Focus::Shape => member.rig.view.selection = vec![ids.left.clone()],
            Focus::Frame => member.rig.view.selection = vec![ids.frame.clone()],
            Focus::Arrow => member.rig.view.arrows = vec![ids.arrow.clone()],
        }
        member.rig.view.open_thread(ids.thread.clone());
        member.refresh();
        member
    }

    /// Hand one outcome to the view and the bars. Answers its delta.
    fn absorb(&mut self, out: ToileOutcome) -> Option<Payload<DeltaBytes>> {
        for ev in out.display {
            self.hear(ev);
        }
        out.update
    }

    fn hear(&mut self, ev: ToileEvent) {
        match &ev {
            ToileEvent::SelectionStats(s) if s.kind == StatsRequestKind::Band => {
                self.bars.band = Some(SelStats::from_reply(s.count, s.bounds));
            }
            ToileEvent::SelectionStats(s) if s.kind == StatsRequestKind::BoardCount => {
                self.bars.band = Some(SelStats::board(s.count));
            }
            ToileEvent::UndoState { undo, redo } => {
                self.bars.history = format!("undo {undo:?}, redo {redo:?}");
            }
            _ => {}
        }
        self.rig.answer(ev);
    }

    /// Run one frame as the host does: drain, plan, then paint the layers the
    /// plan names.
    fn frame(&mut self) {
        let view = &mut self.rig.view;
        view.update();
        let plan = view.plan_repaint(Instant::<PageLoad>::new(0.0), ambre_canvas::HudTick::Idle);
        let fonts = &mut *self.fonts.borrow_mut();
        if !matches!(plan.content, ambre_canvas::ContentRepaint::Reuse) {
            let mut ops = ambre_draw::testing::RecordingSurface::keeping_paths();
            view.paint_content(&mut ops, fonts, &mut self.cache, None);
            self.screen.board = format!("{:?} {:?}", ops.ops(), ops.filled_paths());
        }
        if plan.overlay == ambre_canvas::LayerRepaint::Redraw {
            let mut ops = ambre_draw::testing::RecordingSurface::keeping_paths();
            view.paint_overlay(&mut ops, fonts, &mut self.cache, &FrameStats::default());
            self.screen.overlay = format!("{:?} {:?}", ops.ops(), ops.filled_paths());
        }
    }

    /// Run the frames of the host until the view asks for nothing more. The
    /// deltas come back in order, for the other member. No re-cull is asked
    /// for here: a view that needs one shows the defect.
    fn settle(&mut self) -> Vec<Payload<DeltaBytes>> {
        let mut deltas = Vec::new();
        for _ in 0..12 {
            self.frame();
            let sent = self.rig.sent();
            if sent.is_empty() && !self.state.has_pending_work() {
                return deltas;
            }
            for cmd in sent {
                let named = format!("{cmd:?}");
                let writes = cmd.is_mutating();
                let kind = kind_of(&cmd);
                assert_eq!(
                    writes,
                    matches!(kind, Kind::Writes(_)),
                    "{named} is classed as the role gate reads it"
                );
                let out = self.state.handle_converted(cmd);
                assert!(
                    writes || out.update.is_none(),
                    "{named} is classed as a read, and it wrote"
                );
                deltas.extend(self.absorb(out));
            }
            while self.state.has_pending_work() {
                let out = self.state.resume();
                deltas.extend(self.absorb(out));
            }
        }
        panic!("the view never settles");
    }

    /// Ask for everything again. The board comes whole, as a view that lost an
    /// event takes it (`BUS-042`). Each panel sends its request again.
    fn refresh(&mut self) {
        for ev in self.state.whole_state() {
            self.hear(ev);
        }
        let view = &mut self.rig.view;
        view.queue_viewport();
        view.last_stats_sel.clear();
        view.watched_notes = None;
        view.board_count_stale = view.selection.is_empty();
        let open = view.host.thread.as_ref().map(|t| t.id.clone());
        view.send_edit(ToileCommand::ReadDeck);
        view.send_edit(ToileCommand::ReadComments { thread: None });
        view.send_edit(ToileCommand::ReadComments { thread: open });
        self.cache = TextCache::new();
        assert!(self.settle().is_empty(), "a refresh writes nothing");
        self.rig.view.needs_full = true;
        self.rig.view.overlay_dirty = true;
        self.frame();
    }

    /// Every surface, in plain text. `Debug` hides what a user typed, so the
    /// texts are written beside it.
    fn shown(&self) -> Shown {
        let view = &self.rig.view;
        let texts: Vec<String> = view
            .display
            .nodes
            .iter()
            .map(|node| match node {
                DisplayNode::Element(e) => plain(e),
                DisplayNode::Connector(c) => c.label.clone(),
            })
            .collect();
        let d = &view.display;
        let deck = &view.host.deck_view;
        let rows: Vec<_> = [&deck.slides, &deck.off_deck, &deck.show]
            .map(|rows| {
                rows.iter()
                    .map(|r| (&r.id, &r.name, r.items))
                    .collect::<Vec<_>>()
            })
            .into();
        let bodies: Vec<_> = view
            .host
            .thread
            .iter()
            .flat_map(|t| t.messages.iter().map(|m| &m.body))
            .collect();
        let previews: Vec<_> = view.host.threads.iter().map(|t| &t.preview).collect();
        vec![
            ("canvas", self.screen.board.clone()),
            ("canvas overlay", self.screen.overlay.clone()),
            ("canvas texts", format!("{texts:?}")),
            (
                "frame of the board",
                format!(
                    "{:?} {:?} {:?} {:?}",
                    d.nodes, d.reactions, d.pins, d.slides
                ),
            ),
            (
                "board section",
                format!("{:?} step {:?}", view.board_look(), view.snap_step()),
            ),
            (
                "selection",
                format!(
                    "{:?} {:?} {:?}",
                    view.selection, view.arrows, view.selection_framed
                ),
            ),
            (
                "selection data",
                format!(
                    "{:?} {:?}",
                    view.selection_data,
                    view.selection_data.iter().map(plain).collect::<Vec<_>>()
                ),
            ),
            ("style panel", format!("{:?}", view.panel_model())),
            (
                "menu",
                format!(
                    "{:?}",
                    crate::ui::menu::ctx_scope_for(
                        &view.selection,
                        view.group_scope.as_ref(),
                        &view.selection_data,
                        &view.selection_framed,
                        d,
                    )
                ),
            ),
            (
                "floating bar",
                format!("{:?}", view.float_bar_at(ambre_core::Point::default())),
            ),
            ("status bar", format!("{:?}", self.bars.band)),
            ("undo and redo", self.bars.history.clone()),
            ("deck panel", format!("{rows:?}")),
            (
                "comment list",
                format!("{:?} {previews:?}", view.host.threads),
            ),
            (
                "comment thread",
                format!("{:?} {bodies:?}", view.host.thread),
            ),
            ("speaker notes", format!("{:?}", view.host.notes)),
        ]
    }

    /// Compare the view with itself after a full refresh, and answer what the
    /// refreshed one shows. `stale` collects what differs.
    fn check(&mut self, at: &str, stale: &mut Vec<String>) -> Shown {
        let answered = self.shown();
        self.refresh();
        let refreshed = self.shown();
        for ((name, was), (_, now)) in answered.iter().zip(&refreshed) {
            if was != now {
                stale.push(format!(
                    "{at}: {name} is stale\n    {}",
                    first_change(was, now)
                ));
            }
        }
        refreshed
    }

    /// Send a command as a surface of the view does.
    fn send(&mut self, cmd: ToileCommand) -> Vec<Payload<DeltaBytes>> {
        // The notes area holds what the user types, and sends the splice.
        if let ToileCommand::EditNotes { delta, .. } = &cmd
            && let Some((_, notes)) = self.rig.view.host.notes.as_mut()
        {
            notes.insert_str(0, &delta.insert);
        }
        assert!(self.rig.view.send_edit(cmd), "the queue takes the command");
        self.settle()
    }
}

/// The text of one element, a frame's title included.
fn plain(e: &DisplayElement) -> String {
    match &e.geom {
        crate::message::DisplayGeom::Frame(title) => title.clone(),
        geom => geom
            .body()
            .map_or_else(String::new, |body| body.text().to_owned()),
    }
}

/// Where two texts part, with a little of each.
fn first_change(was: &str, now: &str) -> String {
    let at = was
        .chars()
        .zip(now.chars())
        .take_while(|(a, b)| a == b)
        .count();
    let cut = |s: &str| {
        s.chars()
            .skip(at.saturating_sub(60))
            .take(160)
            .collect::<String>()
    };
    format!("shows    {}\n    refresh  {}", cut(was), cut(now))
}

/// Whether a command writes the board, and which case covers it.
enum Kind {
    Writes(Write),
    /// The command writes nothing, so no answer can leave the view behind.
    Reads,
}

/// Declares the write commands, each with the case that covers it. A name
/// cannot exist without its case, nor a case without its place in `ALL`.
macro_rules! writes {
    ($ids:ident; $($name:ident => $case:expr,)+) => {
        #[derive(Clone, Copy, Debug, PartialEq)]
        enum Write { $($name,)+ }
        impl Write {
            const ALL: &'static [Self] = &[$(Self::$name,)+];
            /// The command as a surface sends it, over the shared board.
            fn case($ids: &Ids, write: Self) -> ToileCommand {
                match write { $(Self::$name => $case,)+ }
            }
        }
    };
}

writes! { ids;
    CreateElement => create(ElementKind::Frame, (-100.0, 80.0), (90.0, 70.0)),
    MoveElements => ToileCommand::MoveElements {
        ids: vec![ids.left.clone(), ids.frame.clone()],
        delta: Vec2::new(15.0, 260.0),
    },
    AlignElements => ToileCommand::AlignElements {
        ids: vec![ids.left.clone(), ids.right.clone()],
        op: AlignOp::Top,
    },
    ResizeElement => ToileCommand::ResizeElement {
        id: ids.left.clone(),
        new: Rect::new(-320.0, -210.0, -190.0, -100.0),
    },
    PlaceElement => ToileCommand::PlaceElement {
        id: ids.left.clone(),
        field: crate::message::PlaceField::Width(ambre_core::Px::new(150.0)),
    },
    RotateElement => ToileCommand::RotateElement {
        id: ids.left.clone(),
        radians: ambre_core::Radians::new(0.5),
    },
    RestyleElements => ToileCommand::RestyleElements {
        ids: vec![ids.left.clone()],
        edits: LookEdit::all_of(&ElementStyle {
            fill: Some(Rgba::from_bits(0x1122_33ff)),
            ..ElementStyle::default()
        }),
},
    FormatText => ToileCommand::FormatText {
        ids: vec![ids.left.clone()],
        edit: crate::message::TextEdit::Weight(ambre_core::Weight::Bold),
    },
    SwitchText => ToileCommand::SwitchText {
        ids: vec![ids.left.clone()],
        edit: crate::message::TextEdit::Slant(ambre_core::Slant::Italic),
    },
    DeleteElements => ToileCommand::DeleteElements {
        ids: vec![ids.left.clone(), ids.frame.clone()],
    },
    CutElements => ToileCommand::CutElements {
        ids: vec![ids.left.clone(), ids.frame.clone()],
    },
    SetText => ToileCommand::SetText {
        id: ids.note.clone(),
        base: "first\nsecond".into(),
        text: "other".into(),
    },
    LockElements => ToileCommand::LockElements {
        ids: vec![ids.left.clone()],
        lock: LockState::Locked,
    },
    ReorderAll => ToileCommand::ReorderAll {
        nodes: vec![NodeId::Element(ids.left.clone()), NodeId::Element(ids.note.clone())],
        to: ZTarget::Front,
    },
    GroupElements => ToileCommand::GroupElements {
        ids: vec![ids.left.clone(), ids.right.clone()],
    },
    UngroupElements => ToileCommand::UngroupElements {
        groups: vec![ids.group.clone()],
    },
    SetFrameChildren => ToileCommand::SetFrameChildren {
        frame: ids.frame.clone(),
        add: vec![ids.left.clone()],
        remove: Vec::new(),
    },
    RemoveFromFrames => ToileCommand::RemoveFromFrames {
        ids: vec![ids.inside.clone()],
    },
    RenameFrame => ToileCommand::RenameFrame {
        frame: ids.frame.clone(),
        name: "Opening".to_owned(),
    },
    SetDocumentLocale => ToileCommand::SetDocumentLocale {
        locale: ambre_client_core::DocumentLocale::from_register(Some("fr-FR")),
    },
    SeedNewDocument => ToileCommand::SeedNewDocument,
    EditBoard => ToileCommand::EditBoard(BoardEdit::Ground(BoardGround::Tint(
        Rgba::from_bits(0xFFEE_DDFF),
    ))),
    AddSlide => ToileCommand::AddSlide {
        near: Some(ids.frame.clone()),
        at: Point::ZERO,
        format: crate::message::SlideFormat::Current,
    },
    DrawShape => ToileCommand::DrawShape {
        shape: crate::message::DrawnShape::Rounded,
        area: crate::message::DrawnArea::upright(Rect::new(-100.0, 80.0, -10.0, 150.0)),
        correlate: None,
    },
    DrawFrame => ToileCommand::DrawFrame {
        area: crate::message::FrameArea::Drawn(Rect::new(-900.0, -900.0, -500.0, -600.0)),
        correlate: None,
    },
    SetSlideOrder => ToileCommand::SetSlideOrder {
        order: vec![slide(&ids.other_frame), slide(&ids.frame)],
    },
    EditNotes => ToileCommand::EditNotes {
        frame: slide(&ids.frame),
        base: "speak".to_owned(),
        delta: insert("now "),
    },
    EditLayout => ToileCommand::EditLayout {
        frame: ids.frame.clone(),
        edit: LayoutEdit::Direction(Some(Direction::Vertical)),
    },
    EditChart => ToileCommand::EditChart {
        id: ids.chart.clone(),
        write: crate::message::ChartWrite::Set(vec![ambre_chart::ChartSetting::Kind(
            ambre_chart::ChartKind::Pie,
        )]),
    },
    StepInLayout => ToileCommand::StepInLayout {
        id: ids.held.clone(),
        step: RankStep::Forth,
    },
    ToggleReaction => ToileCommand::ToggleReaction {
        targets: vec![ids.left.clone(), ids.right.clone()],
        kind: vote(),
    },
    CreateComment => ToileCommand::CreateComment {
        anchor: CommentAnchor::Point(Point::new(0.0, 40.0)),
        body: "here".to_owned(),
        ts: TS,
    },
    ReplyComment => ToileCommand::ReplyComment {
        thread: ids.thread.clone(),
        body: "because".to_owned(),
        ts: TS,
    },
    EditComment => ToileCommand::EditComment {
        thread: ids.thread.clone(),
        message: Pos::ZERO,
        delta: insert("but "),
        ts: TS,
    },
    ResolveThread => ToileCommand::ResolveThread {
        thread: ids.thread.clone(),
        state: ambre_core::ThreadState::Resolved,
    },
    BooleanOp => ToileCommand::BooleanOp {
        op: BoolOp::Union,
        ids: vec![ids.left.clone(), ids.right.clone()],
        correlate: None,
    },
    Undo => ToileCommand::Undo,
    Redo => ToileCommand::Redo,
    CreateConnector => ToileCommand::CreateConnector {
        from: ids.right.clone(),
        from_anch: Anchor::Right,
        to: ids.frame.clone(),
        to_anch: Anchor::Left,
        path_type: PathType::Elbow,
        arrows: caps(),
    },
    RetargetConnector => ToileCommand::RetargetConnector {
        id: ids.arrow.clone(),
        endpoint: End::To,
        to: ids.right.clone(),
        anch: Anchor::Top,
    },
    DeleteNodes => ToileCommand::DeleteNodes {
        nodes: vec![NodeId::Connector(ids.arrow.clone())],
    },
    SetLink => ToileCommand::SetLink {
        id: ids.left.clone(),
        link: Some(LinkTarget::Frame(ids.frame.clone())),
    },
    RestyleConnectors => ToileCommand::RestyleConnectors {
        ids: vec![ids.arrow.clone()],
        edits: LookEdit::all_of(&ElementStyle {
            stroke: Some(Rgba::from_bits(0x1122_33ff)),
            ..ElementStyle::default()
        }),
},
    EditWires => ToileCommand::EditWires {
        ids: vec![ids.arrow.clone()],
        edit: crate::message::WireEdit::Route(crate::message::PathType::Elbow),
    },
    SetConnectorLabel => ToileCommand::SetConnectorLabel {
        id: ids.arrow.clone(),
        base: String::new(),
        text: "yes".to_owned(),
    },
    CommitStroke => ToileCommand::CommitStroke {
        points: [(0.0, 0.0), (20.0, 30.0), (50.0, 10.0)]
            .map(|(x, y)| StrokePoint::full_pressure(
                Px::<StoredBoard>::new(x),
                Px::<StoredBoard>::new(y),
            ))
            .to_vec(),
        style: ElementStyle::default(),
    },
    PasteForeign => ToileCommand::PasteForeign {
        content: crate::message::ForeignPaste::Letters("pasted\ntext".into()),
        at: Point::new(-100.0, 100.0),
        correlate: None,
    },
    SplitNote => ToileCommand::SplitNote { id: ids.note.clone() },
    PasteElements => ToileCommand::PasteElements {
        payload: board_copy(),
        at: Point::new(-100.0, 100.0),
    },
    DuplicateElements => ToileCommand::DuplicateElements {
        ids: vec![ids.left.clone(), ids.frame.clone()],
        delta: Vec2::new(20.0, 20.0),
    },
    Import => ToileCommand::import(
        ToileImportFormat::Svg,
        Payload::new(
            br##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="30" height="30" fill="#ff0000"/></svg>"##
                .to_vec(),
        ),
        Point::new(-50.0, 100.0),
    ),
}

/// What a copy of one frame puts in the clipboard.
fn board_copy() -> ToileClipboardPayload {
    let (mut st, ids) = board();
    st.handle_command(ToileCommand::CopyElements {
        ids: vec![ids.other_frame],
        ticket: None,
    })
    .display
    .into_iter()
    .find_map(|e| match e {
        ToileEvent::Clipboard(_, payload) => Some(payload),
        _ => None,
    })
    .expect("a copy answers its payload")
}

/// The class of a command. No wildcard: a new variant does not build until it
/// names its case, or stands among the commands that write nothing.
fn kind_of(cmd: &ToileCommand) -> Kind {
    use ToileCommand as C;
    Kind::Writes(match cmd {
        C::CreateElement { .. } => Write::CreateElement,
        C::MoveElements { .. } => Write::MoveElements,
        C::AlignElements { .. } => Write::AlignElements,
        C::ResizeElement { .. } => Write::ResizeElement,
        C::PlaceElement { .. } => Write::PlaceElement,
        C::RotateElement { .. } => Write::RotateElement,
        C::RestyleElements { .. } => Write::RestyleElements,
        C::FormatText { .. } => Write::FormatText,
        C::SwitchText { .. } => Write::SwitchText,
        C::DeleteElements { .. } => Write::DeleteElements,
        C::CutElements { .. } => Write::CutElements,
        C::SetText { .. } => Write::SetText,
        C::LockElements { .. } => Write::LockElements,
        C::ReorderAll { .. } => Write::ReorderAll,
        C::GroupElements { .. } => Write::GroupElements,
        C::UngroupElements { .. } => Write::UngroupElements,
        C::SetFrameChildren { .. } => Write::SetFrameChildren,
        C::RemoveFromFrames { .. } => Write::RemoveFromFrames,
        C::RenameFrame { .. } => Write::RenameFrame,
        // The seed of a new document writes the same register.
        C::SetDocumentLocale { .. } | C::SeedDocumentLocale { .. } => Write::SetDocumentLocale,
        C::SeedNewDocument => Write::SeedNewDocument,
        // Each setting of the board needs its own look, so a new one stops
        // the build here too.
        C::EditBoard(BoardEdit::Ground(_)) => Write::EditBoard,
        C::AddSlide { .. } => Write::AddSlide,
        C::DrawFrame { .. } => Write::DrawFrame,
        C::DrawShape { .. } => Write::DrawShape,
        C::SetSlideOrder { .. } => Write::SetSlideOrder,
        C::EditNotes { .. } => Write::EditNotes,
        C::EditLayout { .. } => Write::EditLayout,
        C::EditChart { .. } => Write::EditChart,
        C::StepInLayout { .. } => Write::StepInLayout,
        C::ToggleReaction { .. } => Write::ToggleReaction,
        C::CreateComment { .. } => Write::CreateComment,
        C::ReplyComment { .. } => Write::ReplyComment,
        C::EditComment { .. } => Write::EditComment,
        C::ResolveThread { .. } => Write::ResolveThread,
        C::BooleanOp { .. } => Write::BooleanOp,
        C::Undo => Write::Undo,
        C::Redo => Write::Redo,
        C::CreateConnector { .. } => Write::CreateConnector,
        C::RetargetConnector { .. } => Write::RetargetConnector,
        C::DeleteNodes { .. } => Write::DeleteNodes,
        C::SetLink { .. } => Write::SetLink,
        C::RestyleConnectors { .. } => Write::RestyleConnectors,
        C::EditWires { .. } => Write::EditWires,
        C::SetConnectorLabel { .. } => Write::SetConnectorLabel,
        C::CommitStroke { .. } => Write::CommitStroke,
        C::PasteForeign { .. } => Write::PasteForeign,
        C::SplitNote { .. } => Write::SplitNote,
        C::PasteElements { .. } => Write::PasteElements,
        C::DuplicateElements { .. } => Write::DuplicateElements,
        // Every format lands through one apply path, so the drawing stands
        // for the others.
        C::Interop(ambre_bus::interop::InteropRequest::Import(_)) => Write::Import,
        C::Interop(ambre_bus::interop::InteropRequest::Export(_))
        | C::NextSlide
        | C::PrevSlide
        | C::GotoSlide(_)
        | C::EnterPresent
        | C::EnterPresentAt(_)
        | C::ExitPresent
        | C::SetPresentBroadcast(_)
        | C::SetLiveStart(_)
        | C::FollowPresenter(_)
        | C::ReadComments { .. }
        | C::ReadDeck
        | C::WatchNotes(_)
        | C::PictureSlides { .. }
        | C::RequestMedia { .. }
        | C::CopyElements { .. }
        | C::Find { .. }
        | C::RequestSelectionStats { .. }
        | C::RequestSelectionData { .. }
        | C::RequestBoardIds
        | C::SetViewport(_)
        | C::ReadPastedText { .. }
        | C::Presence { .. } => return Kind::Reads,
    })
}

/// A write no surface of the view shows, with the reason.
fn unseen(write: Write, focus: Focus) -> Option<&'static str> {
    match write {
        Write::SetDocumentLocale => Some("no surface of the board reads the locale"),
        // The panel shows the notes of a lone selected frame.
        Write::EditNotes if focus != Focus::Frame => Some("no notes are on screen"),
        // The board just opened: the case has nothing to redo.
        Write::Redo => Some("the redo of each other case covers it"),
        _ => None,
    }
}

/// Run `write` under `focus` in both members, and collect what is stale.
fn run(write: Write, focus: Focus, fonts: &Rc<RefCell<FontContext>>, stale: &mut Vec<String>) {
    let (state, ids) = board();
    let mut far_state = ToileState::new();
    far_state.set_user_id(Id::<User>::mint());
    far_state
        .import_snapshot(&state.export_snapshot())
        .expect("the other member opens the board");
    // The Logic thread admits the signer of each delta it accepts, and a
    // comment shows under a known author alone (`AUTHOR-039`).
    far_state.admit_signer(
        ambre_core::PeerId::new(state.crdt().peer_id()),
        Some(ids.user),
        ambre_core::FixedBytes::<ambre_core::SessionNonce>::from_array([0; 16]),
    );
    let mut near = Member::opening(state, &ids, focus, fonts);
    let mut far = Member::opening(far_state, &ids, focus, fonts);
    let mut before = near.shown();
    let far_before = far.shown();
    let steps = [
        ("the command", Write::case(&ids, write)),
        ("its undo", ToileCommand::Undo),
        ("its redo", ToileCommand::Redo),
    ];
    for (n, (step, cmd)) in steps.into_iter().enumerate() {
        assert!(
            n > 0 || matches!(kind_of(&cmd), Kind::Writes(w) if w == write),
            "{write:?} runs its own command"
        );
        let deltas = near.send(cmd);
        let at = format!("{write:?}, {focus:?} selected, {step}");
        let after = near.check(&at, stale);
        if n == 0 && unseen(write, focus).is_none() {
            if deltas.is_empty() {
                stale.push(format!("{at}: the case writes nothing"));
            } else if after == before {
                stale.push(format!("{at}: the case changes nothing on screen"));
            }
        }
        before = after;
        for delta in &deltas {
            for ev in far.state.apply_remote(delta) {
                far.hear(ev);
            }
            assert!(far.settle().is_empty(), "a peer's delta is not sent back");
        }
        let at = format!("{at}, seen by a peer");
        let far_after = far.check(&at, stale);
        if n == 0 && unseen(write, focus).is_none() && far_after == far_before {
            stale.push(format!("{at}: the case changes nothing on screen"));
        }
    }
}

/// Run every write under `focus`, and fail with each surface that is stale.
fn holds(focus: Focus) {
    let fonts = Rc::new(RefCell::new(FontContext::new()));
    let mut stale = Vec::new();
    for &write in Write::ALL {
        run(write, focus, &fonts, &mut stale);
    }
    assert!(
        stale.is_empty(),
        "{} surfaces are stale:\n{}",
        stale.len(),
        stale.join("\n")
    );
}

/// `TOILE-UI-500`: after any write, its undo, its redo and a peer's update,
/// the view shows what it shows after a full refresh. The panels of the whole
/// board show.
#[test]
fn every_write_shows_with_nothing_selected() {
    holds(Focus::Nothing);
}

/// `TOILE-UI-500`, with the panels of a shape.
#[test]
fn every_write_shows_with_a_shape_selected() {
    holds(Focus::Shape);
}

/// `TOILE-UI-500`, with the panels of a frame, its notes included.
#[test]
fn every_write_shows_with_a_frame_selected() {
    holds(Focus::Frame);
}

/// `TOILE-UI-500`, with the panels of an arrow.
#[test]
fn every_write_shows_with_an_arrow_selected() {
    holds(Focus::Arrow);
}
