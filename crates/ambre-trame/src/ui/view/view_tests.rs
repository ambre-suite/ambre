//! The grid view driven the way the host drives it. Input events go in and the
//! commands for the Logic thread come out. There is no DOM and no GPU. The text
//! pipe is detached, a frame paints into a recording surface, and the view
//! reads a clock the test moves.

use crate::logic::gestures;
use ambre_canvas::{
    AnchorPublisher, BusyPublisher, FilterOpenPublisher, PerfPublisher, PointerButton, TextInput,
    ThemeControl,
};
use ambre_commands::{FunctionKey, Key, KeyChar, ModifierKeys};
use ambre_core::Flags;
use ambre_core::index::{Delta, Len, Pos};
use ambre_draw::Clock;
use std::cell::Cell;
use std::rc::Rc;

use super::*;
use crate::logic::test_support::{at, rect, span};
use ambre_bus::conduit::Receiver;
use ambre_core::{Instant, PageLoad};
use ambre_draw::testing::RecordingSurface;

/// A pointer at logical `(x, y)`, as the canvas hands it over.
fn pointer(x: f64, y: f64) -> ambre_core::Point<ambre_core::Px<ambre_core::View>> {
    ambre_core::Point::new(
        ambre_core::Px::<ambre_core::View>::new(x as f32),
        ambre_core::Px::<ambre_core::View>::new(y as f32),
    )
}

const COL_0: Pos<Col> = Pos::<Col>::new(0);
const COL_1: Pos<Col> = Pos::<Col>::new(1);
const COL_2: Pos<Col> = Pos::<Col>::new(2);
const ROW_0: Pos<Row> = Pos::<Row>::new(0);
const ROW_1: Pos<Row> = Pos::<Row>::new(1);
const ROW_4: Pos<Row> = Pos::<Row>::new(4);
const ROW_5: Pos<Row> = Pos::<Row>::new(5);

/// A clock the test sets, shared with the view it was handed to.
#[derive(Clone, Default)]
struct TestClock(Rc<Cell<f64>>);

impl TestClock {
    fn set(&self, ms: f64) {
        self.0.set(ms);
    }
}

impl Clock for TestClock {
    fn now(&self) -> Instant<PageLoad> {
        Instant::<PageLoad>::new(self.0.get())
    }
}

/// One grid view, the far end of its outbound channel, and its clock.
struct Rig {
    view: TrameView,
    to_logic: Receiver<LogicCommand<TrameCommand>>,
    /// The Logic thread's end of the view's inbound channel.
    from_logic: ambre_bus::conduit::Sender<UiEvent<TrameEvent>>,
    clock: TestClock,
    /// The switch the chrome toggles, shared with the view.
    theme: ThemeControl,
    /// The intent the arrow of a list cell raises, shared with the view.
    list_open: ambre_canvas::ListOpenPublisher,
    /// The fonts and the shaped text, kept from frame to frame as the host does.
    font_cx: FontContext,
    cache: TextCache,
}

impl Rig {
    fn new() -> Self {
        Self::with_queue(ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<256>())
    }

    /// A view whose queue to the Logic thread holds `capacity` commands.
    fn with_queue(capacity: ambre_core::Bounded<ambre_bus::conduit::ChannelSlots>) -> Self {
        let (tx, to_logic) = ambre_bus::conduit::local(capacity);
        let (from_logic, rx) = ambre_bus::conduit::local(ambre_core::Bounded::<
            ambre_bus::conduit::ChannelSlots,
        >::of::<256>());
        let clock = TestClock::default();
        let theme = ThemeControl::default();
        let list_open = ambre_canvas::ListOpenPublisher::new();
        let view = TrameView::new(
            Id::<Document>::mint(),
            ambre_core::Size::new(
                ambre_core::Px::<ambre_core::Surface>::new(1200.0),
                ambre_core::Px::<ambre_core::Surface>::new(800.0),
            ),
            TrameWiring {
                to_logic: ambre_bus::Port::direct(tx),
                from_logic: ambre_bus::Feed::direct(rx),
                text_input: TextInput::detached(),
                embedding: ambre_canvas::Embedding::Standalone,
                anchor: AnchorPublisher::new(),
                perf_pub: PerfPublisher::new(),
                busy_pub: BusyPublisher::new(),
                filter_open: FilterOpenPublisher::new(),
                list_open: list_open.clone(),
                theme_ctl: theme.clone(),
                clock: Box::new(clock.clone()),
            },
        );
        Self {
            view,
            to_logic,
            from_logic,
            clock,
            theme,
            list_open,
            font_cx: FontContext::new(),
            cache: TextCache::new(),
        }
    }

    fn key(&mut self, key: Key) -> bool {
        self.view
            .handle_input(&InputEvent::Key {
                key,
                mods: ModifierKeys::NONE,
            })
            .is_yes()
    }

    fn type_text(&mut self, text: &str) -> bool {
        self.view
            .handle_input(&InputEvent::Text {
                text: text.to_owned(),
            })
            .is_yes()
    }

    /// Run one frame as the host does: drain, plan, then paint into a
    /// recording surface, where a deferred commit lands.
    fn frame(&mut self) {
        self.view.update();
        self.view
            .plan_repaint(self.clock.now(), ambre_canvas::HudTick::Idle);
        let mut surface = RecordingSurface::new();
        self.view
            .paint_content(&mut surface, &mut self.font_cx, &mut self.cache, None);
        self.view.paint_overlay(
            &mut surface,
            &mut self.font_cx,
            &mut self.cache,
            &FrameStats::default(),
        );
    }

    /// Answer as the Logic thread does, and run the frame that reads it.
    fn answer(&mut self, event: TrameEvent) {
        self.land(event);
        self.frame();
    }

    /// Leave an answer in the view's channel, and run no frame.
    fn land(&mut self, event: TrameEvent) {
        let sent = self.from_logic.try_send(UiEvent::Viewport {
            document_id: Id::<Document>::mint(),
            event,
        });
        assert!(sent.is_ok(), "the view's inbound channel is open");
    }

    /// The grid commands the view sent since the last call, in order.
    fn sent(&mut self) -> Vec<TrameCommand> {
        self.view.flush_outbox();
        self.to_logic
            .try_iter()
            .filter_map(|msg| match msg {
                LogicCommand::App { command, .. } => Some(command),
                _ => None,
            })
            .collect()
    }
}

/// A text typed on the grid opens an editor on the active cell. Enter commits
/// it at the next paint. That is the whole path from a key to the Logic
/// thread, with no browser under it.
#[test]
fn a_typed_value_reaches_the_logic_thread_through_the_view() {
    let mut rig = Rig::new();
    rig.frame();
    rig.sent();
    assert!(rig.type_text("42"));
    assert!(rig.key(Key::Enter));
    rig.frame();
    let sent = rig.sent();
    // The session opens on A1, commits its text, closes its undo group, and
    // the cursor steps down to A2.
    assert!(
        matches!(
            sent.as_slice(),
            [
                TrameCommand::BeginCellEdit { session: s0, row: ROW_0, col: COL_0, seen: None },
                TrameCommand::CommitCellEdit { session: s1, text },
                TrameCommand::CommitEdit,
                TrameCommand::SetActiveCell { row: ROW_1, col: COL_0, .. },
            ] if s0 == s1 && text == "42"
        ),
        "sent {sent:?}"
    );
    assert!(rig.view.editor.is_none());
}

/// `CHROME-255`: the function of the creation bar opens the editor of the
/// active cell on the sign of a formula. What the user types follows it.
#[test]
fn the_function_of_the_creation_bar_opens_a_formula_on_the_active_cell() {
    let mut rig = Rig::new();
    rig.frame();
    rig.sent();
    rig.view
        .run_view_command(crate::ui::commands::INSERT_FUNCTION);
    assert!(rig.view.is_editing());
    assert!(rig.type_text("1+1"));
    assert!(rig.key(Key::Enter));
    rig.frame();
    let sent = rig.sent();
    assert!(
        sent.iter()
            .any(|c| matches!(c, TrameCommand::CommitCellEdit { text, .. } if text == "=1+1")),
        "sent {sent:?}"
    );
}

/// `TRAME-UI-254`: the function put on an open text that lacks the sign goes in
/// front of it. The caret stays on its letter, so what is typed next lands
/// there. A selection stays on its letters too.
#[test]
fn the_function_goes_in_front_of_the_open_text() {
    for painted in [true, false] {
        let mut rig = Rig::new();
        rig.frame();
        rig.type_text("abc");
        rig.key(Key::F(FunctionKey::F2));
        rig.key(Key::ArrowLeft);
        if painted {
            rig.frame();
        }
        rig.view
            .run_view_command(crate::ui::commands::INSERT_FUNCTION);
        rig.type_text("9");
        rig.key(Key::Enter);
        rig.frame();
        assert_eq!(committed(&rig.sent()), Some("=ab9c"), "painted {painted}");
    }

    let mut rig = Rig::new();
    rig.frame();
    rig.type_text("abc");
    rig.key(Key::F(FunctionKey::F2));
    rig.chord(Key::ArrowLeft, ModifierKeys::SHIFT);
    rig.view
        .run_view_command(crate::ui::commands::INSERT_FUNCTION);
    rig.type_text("9");
    rig.key(Key::Enter);
    rig.frame();
    assert_eq!(committed(&rig.sent()), Some("=ab9"));
}

/// `TRAME-UI-254`: a function over a text that already opens on the sign
/// changes neither the text nor the caret.
#[test]
fn the_function_leaves_an_open_formula_alone() {
    let mut rig = Rig::new();
    rig.frame();
    rig.type_text("=1+");
    rig.key(Key::F(FunctionKey::F2));
    rig.key(Key::ArrowLeft);
    rig.view
        .run_view_command(crate::ui::commands::INSERT_FUNCTION);
    rig.type_text("9");
    rig.key(Key::Enter);
    rig.frame();
    assert_eq!(committed(&rig.sent()), Some("=19+"));
}

/// `TRAME-UI-254`: a text typed on the grid starts in Enter mode, where an
/// arrow commits. The function makes it a formula, so the arrow moves the
/// caret.
#[test]
fn the_function_turns_a_typed_text_to_edit_mode() {
    let mut rig = Rig::new();
    rig.frame();
    rig.type_text("5");
    rig.view
        .run_view_command(crate::ui::commands::INSERT_FUNCTION);
    rig.key(Key::ArrowLeft);
    rig.frame();
    let buffer = rig.view.editor.as_ref().map(|e| e.text());
    assert_eq!(buffer.as_deref(), Some("=5"), "the arrow committed");
    assert_eq!(committed(&rig.sent()), None);
}

/// `TRAME-UI-254`: a composition under way keeps its preview after the sign.
#[test]
fn the_function_keeps_a_composition_under_way() {
    let mut rig = Rig::new();
    rig.frame();
    rig.type_text("a");
    let _ = rig.view.handle_input(&InputEvent::CompositionUpdate {
        text: "ka".to_owned(),
    });
    rig.view
        .run_view_command(crate::ui::commands::INSERT_FUNCTION);
    let _ = rig.view.handle_input(&InputEvent::CompositionEnd {
        text: "か".to_owned(),
    });
    rig.key(Key::Enter);
    rig.frame();
    assert_eq!(committed(&rig.sent()), Some("=aか"));
}

/// `TRAME-UI-254`: with the focus in the formula bar, the bar owns the text.
/// The function follows the same rule there, and the bar keeps the focus. A
/// text typed in the bar in the same frame counts as open.
#[test]
fn the_function_follows_the_same_rule_in_the_bar() {
    for (typed, wanted) in [("abc", "=abc"), ("=1+", "=1+")] {
        for seen in [true, false] {
            let mut rig = Rig::new();
            rig.frame();
            rig.view.formula.focused = BarFocus::Focused;
            rig.view.formula.text = typed.to_owned();
            if seen {
                rig.frame();
            }
            let focus = rig.view.text_input.focus_requests();
            rig.view
                .run_view_command(crate::ui::commands::INSERT_FUNCTION);
            rig.frame();
            assert_eq!(rig.view.formula.text, wanted, "seen {seen}");
            let buffer = rig.view.editor.as_ref().map(|e| e.text());
            assert_eq!(buffer.as_deref(), Some(wanted), "seen {seen}");
            assert_eq!(rig.view.text_input.focus_requests(), focus);
        }
    }
}

/// `TRAME-UI-183`: a text typed after `Tab`, before the frame that commits,
/// opens the next cell's session. It never joins the buffer the `Tab` commits.
/// A fast typist, or a driven browser, types `21`, `Tab`, `=A1*2` in one frame.
#[test]
fn a_text_typed_before_the_commit_frame_reaches_the_next_cell() {
    let mut rig = Rig::new();
    rig.frame();
    rig.sent();
    rig.type_text("21");
    rig.key(Key::Tab);
    rig.type_text("=A1*2");
    rig.key(Key::Enter);
    rig.frame();
    rig.frame();
    let commits: Vec<(i64, i64, String)> = {
        let sent = rig.sent();
        let mut opened = crate::logic::hash::HashMap::default();
        sent.iter()
            .filter_map(|c| match c {
                TrameCommand::BeginCellEdit {
                    session, row, col, ..
                } => {
                    opened.insert(*session, (row.get() as i64, col.get() as i64));
                    None
                }
                TrameCommand::CommitCellEdit { session, text } => {
                    let (r, c) = opened[session];
                    Some((r, c, text.as_str().to_owned()))
                }
                _ => None,
            })
            .collect()
    };
    assert_eq!(
        commits,
        vec![(0, 0, "21".to_owned()), (0, 1, "=A1*2".to_owned())]
    );
    assert_eq!(rig.active(), (1, 0), "under the column the Tab left");
}

/// `TRAME-UI-183`: a chord of the grid pressed after `Tab` or `Enter`, before
/// the frame that commits, acts on the grid once the commit landed.
#[test]
fn a_grid_chord_pressed_before_the_commit_frame_follows_the_commit() {
    let primary = ModifierKeys::PRIMARY;
    for commit in [Key::Tab, Key::Enter] {
        // Where the commit lands. A jump to an edge is asked from there, and
        // the answer of the Logic thread moves the cursor (`TRAME-UI-397`).
        let landed = if commit == Key::Tab { (2, 3) } else { (3, 2) };
        for (chord, wanted) in [
            (Key::Home, (0, 0)),
            (Key::ArrowUp, landed),
            (Key::ArrowLeft, landed),
        ] {
            let mut rig = Rig::new();
            rig.view.select_cell(CellPos::new(Pos::new(2), Pos::new(2)));
            rig.frame();
            rig.sent();
            rig.type_text("21");
            rig.key(commit);
            assert!(rig.chord(chord, primary), "{chord:?} is the grid's");
            rig.frame();
            let sent = rig.sent();
            assert_eq!(committed(&sent), Some("21"));
            assert_eq!(rig.active(), wanted, "{commit:?} then {chord:?}");
            let asked = sent.iter().find_map(|command| match command {
                TrameCommand::RequestContentEnd { from, .. } => {
                    Some((from.row.get(), from.col.get()))
                }
                _ => None,
            });
            let jumps = chord != Key::Home;
            assert_eq!(asked, jumps.then_some(landed), "{commit:?} then {chord:?}");
        }
        // The fill is no longer the answer to a session that ends.
        let mut rig = Rig::new();
        rig.frame();
        rig.type_text("21");
        rig.key(commit);
        rig.chord(Key::Enter, primary);
        rig.frame();
        assert_ne!(rig.active(), (0, 0), "the commit still moves");
        // A chord of the chrome keymap passes at once.
        let mut rig = Rig::new();
        rig.frame();
        rig.type_text("21");
        rig.key(commit);
        assert!(!rig.chord(Key::Char(KeyChar::Z), primary));
    }
}

/// `TRAME-UI-276`: a row above the edited cell grows, and the input pipe
/// follows its cell.
#[test]
fn the_input_pipe_follows_its_cell_when_a_row_above_grows() {
    let mut rig = Rig::new();
    rig.view.select_cell(CellPos::new(Pos::new(2), Pos::new(1)));
    rig.frame();
    rig.type_text("a");
    rig.frame();
    let before = rig.view.text_input.caret();
    let tall = ambre_core::Px::<ambre_core::Doc>::new(ROW_HEIGHT.get() + 60.0);
    rig.answer(TrameEvent::ViewportData {
        version: ambre_core::Seq::ZERO,
        row_start: Pos::<Row>::new(0),
        col_start: Pos::<Col>::new(0),
        col_widths: vec![],
        row_heights: vec![tall],
        frozen: crate::message::FrozenView::default(),
        filtered: None,
        cells: vec![],
    });
    rig.frame();
    let after = rig.view.text_input.caret();
    assert_eq!(after.x, before.x);
    // The caret stands on the metrics of the machine's font, so the difference
    // of two positions rounds.
    let moved = after.y.get() - before.y.get();
    assert!((moved - 60.0).abs() < 0.01, "the pipe moved by {moved}");
    assert!(rig.view.editor.is_some(), "the session stays open");
}

/// The caret blinks on the clock the view was handed, not on the browser's.
#[test]
fn the_caret_blinks_on_the_clock_the_view_is_handed() {
    let mut rig = Rig::new();
    rig.clock.set(1_000.0);
    rig.type_text("a");
    assert!(rig.view.caret_on);
    rig.clock.set(1_000.0 + BLINK_PERIOD.get() - 1.0);
    rig.frame();
    assert!(rig.view.caret_on, "half a period has not passed");
    rig.clock.set(1_000.0 + BLINK_PERIOD.get());
    rig.frame();
    assert!(!rig.view.caret_on, "half a period passed");
}

/// A blob carrying a grid payload whose `src_row` names where it came from,
/// with `text` as its `text/plain` mirror.
fn clip(src_row: u32, text: &str) -> ambre_bus::ClipboardBlob {
    let payload = crate::message::ClipboardPayload {
        src_row: Pos::<Row>::new(src_row),
        rows: Len::<Row>::new(1),
        cols: Len::<Col>::new(1),
        ..Default::default()
    };
    ambre_bus::ClipboardBlob {
        text: text.to_owned(),
        html: None,
        ambre: postcard::to_allocvec(&payload)
            .ok()
            .map(ambre_core::Payload::<ambre_core::ClipboardBytes>::new),
        form: ambre_core::PasteForm::Rich,
    }
}

/// The payload one `PasteRange` carried, or `None` for any other traffic.
fn pasted(sent: &[TrameCommand]) -> Option<&crate::message::ClipboardPayload> {
    match sent {
        [TrameCommand::PasteRange { payload, .. }] => Some(payload),
        _ => None,
    }
}

/// Covers `CHROME-062`: a printable key is left to the text path, on the grid
/// and in an open editor alike.
#[test]
fn a_printable_key_is_not_consumed() {
    let mut rig = Rig::new();
    for key in [
        Key::Char(KeyChar::A),
        Key::Char(KeyChar::Z),
        Key::Char(KeyChar::new('é')),
        Key::Space,
        Key::Char(KeyChar::new('1')),
        Key::Char(KeyChar::new('=')),
    ] {
        assert!(!rig.key(key), "{key:?} was consumed on the grid");
    }
    rig.type_text("x");
    for key in [
        Key::Char(KeyChar::A),
        Key::Char(KeyChar::Z),
        Key::Char(KeyChar::new('é')),
        Key::Space,
        Key::Char(KeyChar::new('1')),
        Key::Char(KeyChar::new('=')),
    ] {
        assert!(!rig.key(key), "{key:?} was consumed in the editor");
    }
}

/// Covers `UI-THREAD-045`: with the Logic thread gone, the copy is refused, so
/// no cut is armed and no later paste clears the range.
#[test]
fn a_cut_whose_copy_went_nowhere_arms_nothing() {
    let Rig {
        mut view, to_logic, ..
    } = Rig::new();
    drop(to_logic);
    view.state.select_rect(CellRect::spanning(
        CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)),
        CellPos::new(Pos::<Row>::new(1), Pos::<Col>::new(1)),
    ));
    assert_eq!(
        view.clipboard_write(ClipboardWrite::Cut),
        ambre_bus::CopyOutcome::Nothing
    );
    assert!(view.cut_pending.is_none(), "no cut is armed");
    assert_eq!(view.state.clipboard_anchor, None, "no range is marked");
}

/// Keep `blob` as the answer to a copy of this grid.
fn keep(rig: &mut Rig, blob: ambre_bus::ClipboardBlob) {
    let ticket = rig.view.copies.ticket();
    rig.view.copies.asked(ticket);
    rig.view.copies.answered(ticket, blob);
}

/// Covers `UI-THREAD-022` and `UI-THREAD-046`: the kept copy answers on our
/// token, the clipboard's bytes on another, and its text when it has no bytes.
#[test]
fn a_paste_takes_the_highest_rung_it_can_serve() {
    let mut rig = Rig::new();
    keep(&mut rig, clip(7, "kept"));
    rig.sent();
    rig.view.paste_clipboard(clip(3, "read"), PasteSource::Own);
    assert_eq!(
        pasted(&rig.sent()).map(|p| p.src_row),
        Some(Pos::<Row>::new(7)),
        "own copy"
    );
    rig.view
        .paste_clipboard(clip(3, "read"), PasteSource::Foreign);
    assert_eq!(
        pasted(&rig.sent()).map(|p| p.src_row),
        Some(Pos::<Row>::new(3)),
        "another copy"
    );
    let foreign = ambre_bus::ClipboardBlob {
        ambre: None,
        ..clip(3, "plain")
    };
    rig.view.paste_clipboard(foreign, PasteSource::Foreign);
    let sent = rig.sent();
    let cells = pasted(&sent).map(|p| p.cells.iter().map(|c| c.raw.as_str()).collect::<Vec<_>>());
    assert_eq!(cells, Some(vec!["plain"]), "no bytes: the text, as cells");
}

/// Covers `TRAME-UI-174`: a plain paste lands the text mirror as literal
/// cells. The kept copy and the typed payload both stay unread, even on this
/// tab's own token.
#[test]
fn a_plain_paste_lands_the_text_alone() {
    let mut rig = Rig::new();
    keep(&mut rig, clip(7, "kept"));
    rig.sent();
    let plain = ambre_bus::ClipboardBlob {
        form: ambre_core::PasteForm::Plain,
        ..clip(3, "=A1\tb")
    };
    rig.view.paste_clipboard(plain, PasteSource::Own);
    let sent = rig.sent();
    let payload = pasted(&sent).expect("one range pasted");
    let at = rig.view.state.active_cell();
    assert_eq!(
        (payload.src_row, payload.src_col),
        (at.row, at.col),
        "a literal: no source to shift from"
    );
    let cells: Vec<_> = payload.cells.iter().map(|c| c.raw.as_str()).collect();
    assert_eq!(cells, ["=A1", "b"], "the mirror, split on the tab");
}

/// `TRAME-UI-390`: a special paste sends the copied cells
/// with the part it brings, and selects the block they land on. A pending cut
/// keeps its cells.
#[test]
fn a_special_paste_sends_the_part_it_brings() {
    use ambre_core::CellsPart;
    let mut rig = Rig::new();
    let mut blob = clip(3, "2");
    for part in [CellsPart::Values, CellsPart::Formats, CellsPart::Turned] {
        blob.form = ambre_core::PasteForm::Cells(part);
        rig.view.cut_pending = Some(ambre_bus::CopyTicket::FIRST);
        rig.view.paste_clipboard(blob.clone(), PasteSource::Own);
        let sent = rig.sent();
        let [TrameCommand::PastePart { part: sent, .. }] = sent.as_slice() else {
            panic!("sent {sent:?}");
        };
        assert_eq!(*sent, part);
        assert!(rig.view.cut_pending.is_some(), "the cut still waits");
    }
}

/// `TRAME-UI-396`: a text of another application turns too, and its block is
/// selected turned. It has no format to paste.
#[test]
fn a_foreign_text_turns_and_brings_no_format() {
    use ambre_core::CellsPart;
    let mut rig = Rig::new();
    let mut paste = |part| {
        let blob = ambre_bus::ClipboardBlob {
            text: "a\tb\tc".to_owned(),
            form: ambre_core::PasteForm::Cells(part),
            ..Default::default()
        };
        rig.view.paste_clipboard(blob, PasteSource::Foreign);
        let shown = rig.view.state.selection.selected().every_cell();
        let sent = rig.sent();
        match sent.as_slice() {
            [TrameCommand::PastePart { payload, .. }] => (payload.cells.len(), shown),
            other => panic!("sent {other:?}"),
        }
    };
    let (cells, shown) = paste(CellsPart::Formats);
    assert_eq!(cells, 0, "a text has no format");
    assert!(shown.is_single_cell(), "nothing lands");
    let (cells, shown) = paste(CellsPart::Turned);
    assert_eq!(cells, 3);
    assert_eq!((shown.row_count().get(), shown.col_count().get()), (3, 1));
}

/// Covers `UI-THREAD-046`: an open editor is the highest rung, so the text
/// goes in at the caret and no range is pasted.
#[test]
fn a_paste_into_an_open_editor_inserts_the_text() {
    let mut rig = Rig::new();
    rig.frame();
    rig.type_text("4");
    rig.view.paste_clipboard(clip(3, "2"), PasteSource::Foreign);
    assert!(rig.key(Key::Enter));
    rig.frame();
    let sent = rig.sent();
    assert!(
        sent.iter()
            .any(|c| matches!(c, TrameCommand::CommitCellEdit { text, .. } if text == "42")),
        "sent {sent:?}"
    );
    assert!(
        !sent
            .iter()
            .any(|c| matches!(c, TrameCommand::PasteRange { .. }))
    );
}

/// Covers `TRAME-UI-186`: the copy reply hands the host an HTML table beside
/// the mirror. The ownership token then has HTML to ride in on every browser.
#[test]
fn a_copy_hands_the_host_an_html_table() {
    let mut rig = Rig::new();
    let payload = crate::message::ClipboardPayload {
        rows: Len::<Row>::new(1),
        cols: Len::<Col>::new(2),
        cells: vec![
            crate::message::ClipboardCell {
                raw: "=A1+1".to_owned(),
                ..Default::default()
            },
            crate::message::ClipboardCell {
                dc: Len::<Col>::new(1),
                raw: "a<b".to_owned(),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let ticket = rig.view.copies.ticket();
    rig.view.copies.asked(ticket);
    rig.answer(TrameEvent::Clipboard(ticket, payload));
    let blob = rig
        .view
        .poll_clipboard()
        .expect("the copy reply yields a blob");
    assert_eq!(blob.text, "=A1+1\ta<b");
    assert_eq!(
        blob.html.as_deref(),
        Some("<table><tr><td>=A1+1</td><td>a&lt;b</td></tr></table>")
    );
    assert_eq!(rig.view.copies.kept(), Some(&blob), "the kept copy matches");
}

/// Covers `UI-THREAD-087`: the grid sends each copy with a ticket of its own,
/// and keeps the answer to the last one alone.
#[test]
fn the_grid_keeps_the_answer_to_its_last_copy_alone() {
    let mut rig = Rig::new();
    rig.view.state.select_rect(CellRect::spanning(
        CellPos::new(Pos::<Row>::ZERO, Pos::<Col>::ZERO),
        CellPos::new(Pos::<Row>::ZERO, Pos::<Col>::new(1)),
    ));
    let mut ask = || {
        let _ = rig.view.clipboard_write(ClipboardWrite::Copy);
        rig.sent()
            .iter()
            .find_map(|c| match c {
                TrameCommand::CopyRange(ticket) => Some(*ticket),
                _ => None,
            })
            .expect("a copy left")
    };
    let (first, second) = (ask(), ask());
    let of = |row| crate::message::ClipboardPayload {
        src_row: Pos::<Row>::new(row),
        ..Default::default()
    };
    rig.answer(TrameEvent::Clipboard(first, of(1)));
    assert_eq!(rig.view.poll_clipboard(), None, "the second is under way");
    rig.answer(TrameEvent::Clipboard(second, of(2)));
    assert!(rig.view.poll_clipboard().is_some());
}

/// Covers `UI-THREAD-047`: a paste leaves no blob for the host to write.
#[test]
fn a_paste_writes_nothing_back() {
    let mut rig = Rig::new();
    rig.view
        .paste_clipboard(clip(3, "read"), PasteSource::Foreign);
    assert_eq!(rig.view.poll_clipboard(), None);
}

/// Covers `CHROME-007`: in an open editor the pipe sits on the caret inside
/// the cell and follows it as the text grows. A closed editor holds none.
#[test]
fn the_pipe_follows_the_caret_inside_the_cell() {
    let mut rig = Rig::new();
    rig.frame();
    assert_eq!(rig.view.caret_drawn, None, "no editor, no caret");
    rig.type_text("x");
    rig.frame();
    let first = rig.view.caret_drawn.expect("the editor drew a caret");
    let cell = rig
        .view
        .state
        .cell_pixel_rect(CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)))
        .expect("A1 is in view");
    assert!(
        first.x0 > cell.x0 && first.x0 < cell.x1,
        "inside the cell: {first:?}"
    );
    assert!(
        first.y0 >= cell.y0 && first.y1 <= cell.y1,
        "inside the cell: {first:?}"
    );
    rig.type_text("yyyy");
    rig.frame();
    let later = rig.view.caret_drawn.expect("the editor drew a caret");
    assert!(later.x0 > first.x0, "the caret moved right: {later:?}");
    assert!(rig.key(Key::Escape));
    rig.frame();
    assert_eq!(rig.view.caret_drawn, None, "the editor closed");
}

/// Covers `CANVAS-015`: a theme switch repaints the whole grid on the next
/// frame, in the new palette.
///
/// An idle frame reuses the content layer. Once the chrome flips the theme,
/// the next plan rebuilds it and the grid fills in the new palette.
#[test]
fn a_theme_switch_repaints_the_content_in_the_new_palette() {
    let mut rig = Rig::new();
    rig.frame();
    rig.frame();
    rig.view.update();
    let idle = rig
        .view
        .plan_repaint(rig.clock.now(), ambre_canvas::HudTick::Idle);
    assert!(
        matches!(idle.content, ContentRepaint::Reuse),
        "an idle frame reuses"
    );

    let next = rig.theme.toggle();
    rig.view.update();
    let plan = rig
        .view
        .plan_repaint(rig.clock.now(), ambre_canvas::HudTick::Idle);
    assert!(
        matches!(plan.content, ContentRepaint::Full),
        "{:?}",
        plan.content
    );
    let mut surface = RecordingSurface::new();
    let mut font_cx = FontContext::new();
    let mut cache = TextCache::new();
    rig.view
        .paint_content(&mut surface, &mut font_cx, &mut cache, None);
    let fills = surface.fill_colors();
    // No viewport has landed, so the full repaint lays the pending fill.
    assert!(fills.contains(&next.palette().content_pending), "{fills:?}");
    assert!(
        !fills.contains(&next.toggled().palette().content_pending),
        "{fills:?}"
    );
}

/// Whether the cell is inside the grid's visible window.
fn in_view(rig: &Rig, at: CellPos) -> bool {
    let state = &rig.view.state;
    at.row >= state.top_row
        && state.visible_offset(at.row) < Delta::<Row>::from_len(state.viewport_rows)
        && at.col >= state.left_col
        && at.col < state.left_col + state.viewport_cols
}

/// `FIND-004`: the match the Logic thread elects is brought into view, even
/// far outside the window, and the active cell lands on it.
#[test]
fn the_current_match_is_brought_into_view() {
    let mut rig = Rig::new();
    rig.frame();
    rig.sent();
    let far = at(900, 60);
    assert!(!in_view(&rig, far), "the match starts off screen");

    rig.answer(TrameEvent::FindResult {
        matches: vec![at(0, 0), far],
        active: Some(Pos::<ambre_bus::app::find::Match>::new(1)),
    });
    assert!(in_view(&rig, far), "the elected match is in view");
    assert_eq!(rig.view.state.active_cell(), far);
    let sent = rig.sent();
    assert!(
        sent.iter().any(
            |c| matches!(c, TrameCommand::ScrollViewport { row_start, row_end, .. }
                if (*row_start..=*row_end).contains(&far.row))
        ),
        "the window asks for the rows it now shows: {sent:?}"
    );
}

/// `FIND-005`: the empty answer an empty query or a closed panel gets clears
/// the highlight, and leaves the cursor where it was.
#[test]
fn an_empty_answer_clears_the_highlight() {
    let mut rig = Rig::new();
    rig.frame();
    rig.answer(TrameEvent::FindResult {
        matches: vec![
            CellPos::new(Pos::<Row>::new(2), Pos::<Col>::new(1)),
            CellPos::new(Pos::<Row>::new(4), Pos::<Col>::new(1)),
        ],
        active: Some(Pos::<ambre_bus::app::find::Match>::new(0)),
    });
    assert_eq!(rig.view.state.find_matches, vec![at(2, 1), at(4, 1)]);
    let cursor = (rig.view.state.active_row(), rig.view.state.active_col());

    rig.answer(TrameEvent::FindResult {
        matches: Vec::new(),
        active: None,
    });
    assert!(rig.view.state.find_matches.is_empty());
    assert_eq!(
        (rig.view.state.active_row(), rig.view.state.active_col()),
        cursor
    );
}

/// `CANVAS-039`: a press reaches the cell editor in its own frame. The cell
/// sits far from the screen origin, so a press at its left edge is a small
/// local x. Read as a screen point, it would land past the end of the text.
#[test]
fn a_press_reaches_the_editor_in_its_own_frame() {
    let mut rig = Rig::new();
    rig.frame();
    for _ in 0..3 {
        rig.key(Key::ArrowRight);
        rig.key(Key::ArrowDown);
    }
    rig.type_text("hi");
    rig.frame();
    let cell = rig
        .view
        .state
        .cell_pixel_rect(CellPos::new(Pos::<Row>::new(3), Pos::<Col>::new(3)))
        .expect("D4 is in view");
    let point = (cell.x0 + 1.0, cell.center().y);
    let _ = rig.view.handle_input(&InputEvent::PointerDown {
        at: pointer(point.0, point.1),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    });
    let _ = rig.view.handle_input(&InputEvent::PointerUp {
        at: pointer(point.0, point.1),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    });
    rig.type_text("X");
    rig.frame();
    let editor = rig.view.editor.as_ref().expect("still open");
    assert_eq!(editor.at, at(3, 3));
    assert_eq!(editor.text(), "Xhi");
}

impl Rig {
    /// Press `key` with the given modifiers.
    fn chord(&mut self, key: Key, mods: Flags<ModifierKeys>) -> bool {
        self.view
            .handle_input(&InputEvent::Key { key, mods })
            .is_yes()
    }

    /// Store `raw` in the grid's cache, shown as `shown`, as a viewport answer
    /// would leave it.
    fn store(&mut self, (row, col): (u32, u32), raw: &str, shown: &str) {
        self.view.state.set_cell_text(
            CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col)),
            raw.to_owned(),
        );
        if let Some(cell) = self
            .view
            .state
            .cell_cache
            .get_mut(&CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col)))
        {
            cell.text = shown.to_owned();
        }
    }

    /// Cut the Logic thread off, so every later send is refused.
    fn lose_logic(&mut self) {
        let (_tx, rx) = ambre_bus::conduit::local(ambre_core::Bounded::<
            ambre_bus::conduit::ChannelSlots,
        >::of::<1>());
        drop(std::mem::replace(&mut self.to_logic, rx));
    }

    fn active(&self) -> (u32, u32) {
        (
            (self.view.state.active_row()).get(),
            (self.view.state.active_col()).get(),
        )
    }
}

/// True when `sent` carries a command that writes a cell.
fn writes(sent: &[TrameCommand]) -> bool {
    sent.iter().any(|c| {
        matches!(
            c,
            TrameCommand::CommitCellEdit { .. }
                | TrameCommand::FillCellEdit { .. }
                | TrameCommand::SetCellsBatch { .. }
                | TrameCommand::PasteRange { .. }
        )
    })
}

/// The text of the one `CommitCellEdit` in `sent`.
fn committed(sent: &[TrameCommand]) -> Option<&str> {
    sent.iter().find_map(|c| match c {
        TrameCommand::CommitCellEdit { text, .. } => Some(text.as_str()),
        _ => None,
    })
}

/// `TRAME-UI-064`: a cut writes nothing before its paste, and the paste is one
/// command. The Logic thread empties the source, so the view sends no clear.
/// A second paste carries the same cut: only the Logic thread knows whether
/// the block left.
#[test]
fn a_cut_and_its_paste_send_one_write() {
    let mut rig = Rig::new();
    rig.frame();
    rig.view.state.select_rect(rect(0, 0, 1, 1));
    assert_eq!(
        rig.view.clipboard_write(ClipboardWrite::Cut),
        ambre_bus::CopyOutcome::Deferred
    );
    let copied = rig.sent();
    assert!(
        !writes(&copied)
            && copied
                .iter()
                .any(|c| matches!(c, TrameCommand::CutRange(_))),
        "the cut sent {copied:?}"
    );
    rig.view.state.select_rect(rect(5, 0, 5, 0));
    for paste in ["first", "second"] {
        rig.view.paste_clipboard(clip(0, "x"), PasteSource::Own);
        let sent = rig.sent();
        assert!(
            matches!(
                sent.as_slice(),
                [TrameCommand::PasteCut { ticket, target, .. }]
                    if *ticket == ambre_bus::CopyTicket::FIRST && target.row == ROW_5
            ),
            "the {paste} paste sent {sent:?}"
        );
        assert_eq!(rig.view.state.clipboard_anchor, None, "the marquee left");
    }
}

/// `TRAME-386`: a paste is a move while the clipboard holds the cut of this
/// grid. It is a copy after another copy, after Escape, as text alone, or from
/// another source.
#[test]
fn a_paste_moves_the_cut_of_this_grid_alone() {
    let mut rig = Rig::new();
    rig.frame();
    let mut pasted = |between: &dyn Fn(&mut Rig), plain: bool, from: PasteSource| {
        rig.view.state.select_rect(rect(0, 0, 1, 1));
        let _ = rig.view.clipboard_write(ClipboardWrite::Cut);
        between(&mut rig);
        rig.sent();
        let mut blob = clip(0, "x");
        if plain {
            blob.form = ambre_core::PasteForm::Plain;
        }
        rig.view.paste_clipboard(blob, from);
        rig.sent()
    };
    let moved = pasted(&|_| {}, false, PasteSource::Own);
    assert!(
        matches!(moved.as_slice(), [TrameCommand::PasteCut { .. }]),
        "sent {moved:?}"
    );
    let copies = [
        pasted(&|_| {}, false, PasteSource::Foreign),
        pasted(&|_| {}, true, PasteSource::Own),
        pasted(
            &|rig| {
                rig.key(Key::Escape);
            },
            false,
            PasteSource::Own,
        ),
        pasted(
            &|rig| {
                let _ = rig.view.clipboard_write(ClipboardWrite::Copy);
            },
            false,
            PasteSource::Own,
        ),
    ];
    for sent in copies {
        assert!(
            matches!(sent.as_slice(), [TrameCommand::PasteRange { .. }]),
            "sent {sent:?}"
        );
    }
}

/// `TRAME-UI-277`: a cut pasted on another sheet clears no cell there.
#[test]
fn a_cut_pasted_on_another_sheet_clears_nothing_there() {
    let mut rig = Rig::new();
    rig.frame();
    rig.view.state.select_rect(rect(0, 0, 1, 1));
    let _ = rig.view.clipboard_write(ClipboardWrite::Cut);
    rig.sent();
    rig.view.state.active_sheet =
        ambre_core::id::Id::<ambre_core::id::Sheet>::from_text("s9".to_owned());
    rig.view.paste_clipboard(clip(0, "x"), PasteSource::Own);
    let sent = rig.sent();
    assert!(
        matches!(sent.as_slice(), [TrameCommand::PasteCut { .. }]),
        "sent {sent:?}"
    );
}

/// `TRAME-UI-055`: the bar and the cell show one buffer. Without the focus the
/// bar follows the cell, and with it the cell follows the bar.
#[test]
fn the_bar_and_the_cell_show_one_buffer() {
    let mut rig = Rig::new();
    rig.frame();
    rig.type_text("ab");
    // The paint flush applies the typing, and the next frame's sync reads it.
    rig.frame();
    rig.frame();
    assert_eq!(rig.view.formula.text, "ab");
    rig.view.formula.focused = BarFocus::Focused;
    rig.view.formula.text = "abc".to_owned();
    rig.frame();
    assert_eq!(
        rig.view.editor.as_ref().map(|e| e.text()).as_deref(),
        Some("abc")
    );
}

/// `TRAME-UI-091`: the name box names the selection, and the bar shows the
/// content of its anchor. A plain move names one cell. An extension names the
/// range, and the active cell stays on the anchor (`TRAME-UI-030`).
#[test]
fn the_name_box_names_the_range_and_the_bar_shows_the_anchor() {
    let mut rig = Rig::new();
    rig.store((1, 1), "=7*6", "42");
    rig.store((3, 2), "last", "last");
    rig.frame();
    assert_eq!(rig.view.formula.reference, "A1");
    rig.key(Key::ArrowRight);
    rig.key(Key::ArrowDown);
    rig.frame();
    assert_eq!(rig.view.formula.reference, "B2");
    assert_eq!(rig.view.formula.text, "=7*6");
    rig.chord(Key::ArrowDown, ModifierKeys::SHIFT);
    rig.chord(Key::ArrowDown, ModifierKeys::SHIFT);
    rig.chord(Key::ArrowRight, ModifierKeys::SHIFT);
    rig.frame();
    assert_eq!(rig.view.formula.reference, "B2:C4");
    assert_eq!(rig.active(), (1, 1), "the active cell stays on the anchor");
    assert_eq!(
        rig.view.formula.text, "=7*6",
        "the bar shows the anchor, not the far corner"
    );
}

/// `TRAME-UI-210`: the active cell is the anchor of a range, so a press on
/// it collapses the range onto that cell.
#[test]
fn a_press_on_the_anchor_collapses_the_range() {
    let mut rig = Rig::new();
    rig.frame();
    let range = rig.select_range((1, 1), (3, 3));
    assert_eq!(range.active(), CellPos::new(Pos::new(1), Pos::new(1)));
    let (x, y) = rig.cell_mid(1, 1);
    rig.click(x, y);
    assert_eq!(
        rig.view.state.selection,
        crate::ui::grid::Selection::single(CellPos::new(Pos::new(1), Pos::new(1)))
    );
    rig.frame();
    assert_eq!(rig.view.formula.reference, "B2");
}

/// The header of the context panel names the whole selection, such as
/// `B2:D5`, and a lone cell by its own reference.
#[test]
fn the_panel_header_names_the_selection() {
    let mut rig = Rig::new();
    rig.frame();
    assert_eq!(rig.view.selection_ref().reference.as_str(), "A1");
    assert_eq!(rig.view.selection_ref().title(), "Cell A1");
    let (b2, d5) = (
        CellPos::new(Pos::new(1), Pos::new(1)),
        CellPos::new(Pos::new(4), Pos::new(3)),
    );
    let mut range = crate::ui::grid::Selection::single(b2);
    range.extend_to(d5);
    rig.view.state.selection = range;
    rig.frame();
    assert_eq!(rig.view.selection_ref().reference.as_str(), "B2:D5");
    assert_eq!(
        rig.view.selection_ref().subtitle("Sheet1"),
        "B2:D5 \u{b7} 12 cells"
    );
}

/// `TRAME-UI-271`: the number the insert entries name is the number of lines
/// the Logic thread adds for the selection the view reports.
#[test]
fn the_number_an_insert_names_is_the_number_it_adds() {
    use crate::ui::grid::{AxisPos, Selection};
    let mut range = Selection::single(CellPos::new(Pos::new(3), Pos::new(2)));
    range.extend_to(CellPos::new(Pos::new(1), Pos::new(1)));
    let mut disjoint = range.clone();
    disjoint.add_disjoint(CellPos::new(Pos::new(1), Pos::new(0)));
    let rows = Selection::axis(AxisPos::Row(Pos::new(1)), AxisPos::Row(Pos::new(3)));
    let all = Selection::axis(AxisPos::Col(Pos::ZERO), AxisPos::Col(crate::LAST_COL));
    for (selection, (n_rows, n_cols)) in [
        (range, (3, 2)),
        (disjoint, (1, 1)),
        (rows, (3, 1)),
        (all, (1, 1)),
    ] {
        let mut rig = Rig::new();
        rig.view.state.selection = selection.clone();
        let named = rig.view.selection_ref();
        assert_eq!(
            (named.insert_rows.get(), named.insert_cols.get()),
            (n_rows, n_cols)
        );
        for (command, n) in [
            (TrameCommand::InsertRowAbove, n_rows),
            (TrameCommand::InsertColRight, n_cols),
        ] {
            let mut logic = crate::logic::TrameState::new();
            logic.enter_text(Pos::new(5), Pos::new(5), "last".to_owned());
            logic.handle_command(selection.report());
            logic.handle_command(command);
            let used = logic
                .handle_command(TrameCommand::RequestUsedRange)
                .display
                .into_iter()
                .find_map(|event| match event {
                    crate::TrameEvent::UsedRange { range } => range,
                    _ => None,
                })
                .expect("the sheet holds a cell");
            let last = used.bottom_right;
            assert_eq!(last.row.get() + last.col.get(), 10 + n);
        }
    }
}

/// `CHROME-246`: the range bar shows over two cells or more, centred on the
/// top edge. A lone cell and a drag hide it.
#[test]
fn the_range_bar_shows_over_a_range_alone() {
    let mut rig = Rig::new();
    rig.frame();
    assert_eq!(
        rig.view.range_bar_anchor(),
        None,
        "a lone cell shows no bar"
    );
    let (b2, d5) = (
        CellPos::new(Pos::new(1), Pos::new(1)),
        CellPos::new(Pos::new(4), Pos::new(3)),
    );
    let mut range = crate::ui::grid::Selection::single(b2);
    range.extend_to(d5);
    rig.view.state.selection = range;
    rig.frame();
    let at = rig
        .view
        .range_bar_anchor()
        .expect("a range shows the bar")
        .at;
    let (left, right) = (
        rig.view.state.cell_pixel_rect(b2).expect("B2 in view"),
        rig.view
            .state
            .cell_pixel_rect(CellPos::new(Pos::new(1), Pos::new(3)))
            .expect("D2 in view"),
    );
    assert!((f64::from(at.x.get()) - f64::midpoint(left.x0, right.x1)).abs() < 0.5);
    assert!(
        (f64::from(at.y.get()) - left.y0).abs() < 0.5,
        "on the top edge"
    );
    rig.view.selecting_drag = true;
    assert_eq!(rig.view.range_bar_anchor(), None, "a drag hides the bar");
}

/// `TRAME-UI-292`, `TRAME-UI-293`: a block merged, left, then pressed is one
/// cell to the selection. The range bar shows over the whole block, and the
/// menu learns it is merged. A plain cell shows neither.
#[test]
fn a_merged_block_pressed_alone_shows_the_range_bar() {
    use crate::message::Merge;
    let mut wired = Wired::filled();
    let zoom = ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(1.0);
    let _ = wired.rig.view.set_zoom(zoom);
    wired.pump();
    wired.rig.select_range((4, 1), (5, 2));
    wired.pump();
    assert!(wired.send(TrameCommand::MergeSelection));
    for (row, bar, merged) in [
        (7, false, Merge::Single),
        (4, true, Merge::Merged),
        (7, false, Merge::Single),
    ] {
        let (x, y) = wired.rig.cell_mid(row, 1);
        wired.rig.click(x, y);
        wired.pump();
        let at = wired.rig.view.range_bar_anchor();
        assert_eq!(at.is_some(), bar, "row {row}");
        assert_eq!(wired.rig.view.active_merge(), merged, "row {row}");
        if let Some(at) = at {
            let of = |col| {
                let cell = CellPos::new(Pos::new(4), Pos::new(col));
                wired.rig.view.state.cell_pixel_rect(cell).expect("in view")
            };
            let middle = f64::midpoint(of(1).x0, of(2).x1);
            assert!((f64::from(at.at.x.get()) - middle).abs() < 0.5);
        }
    }
}

/// `CHROME-457`, `CHROME-458`: a key on the grid is a command while no editor
/// is open, so `Alt+S` sorts. It is typed text from the first letter of an
/// edit to its end.
#[test]
fn a_key_is_typed_text_while_an_editor_is_open_alone() {
    use ambre_canvas::Typing;
    let mut rig = Rig::new();
    rig.frame();
    assert_eq!(rig.view.text_input.typing(), Typing::Commands);
    rig.type_text("x");
    assert_eq!(rig.view.text_input.typing(), Typing::Text, "with no frame");
    rig.frame();
    assert_eq!(rig.view.text_input.typing(), Typing::Text);
    rig.key(Key::Escape);
    rig.frame();
    assert_eq!(rig.view.text_input.typing(), Typing::Commands);
}

/// `TRAME-UI-155` and `TRAME-UI-092`: the focus alone opens nothing. A text
/// typed in the bar opens a session, and the focus stays in the bar.
#[test]
fn only_a_text_typed_in_the_bar_opens_a_session() {
    let mut rig = Rig::new();
    rig.store((0, 0), "5", "5");
    rig.frame();
    rig.sent();
    rig.view.formula.focused = BarFocus::Focused;
    rig.frame();
    assert!(
        rig.view.editor.is_none(),
        "the focus alone opened a session"
    );
    assert!(rig.sent().is_empty());
    let focus = rig.view.text_input.focus_requests();
    rig.view.formula.text = "57".to_owned();
    rig.frame();
    assert_eq!(
        rig.view.editor.as_ref().map(|e| e.text()).as_deref(),
        Some("57")
    );
    assert!(matches!(
        rig.sent().as_slice(),
        [TrameCommand::BeginCellEdit {
            row: ROW_0,
            col: COL_0,
            ..
        }]
    ));
    assert_eq!(
        rig.view.text_input.focus_requests(),
        focus,
        "the pipe took the focus"
    );
}

/// `TRAME-UI-169`: a commit from the bar writes the bar's text when the focus
/// left the bar before the frame that reads it. The buffer of the cell is
/// still behind there.
#[test]
fn a_commit_whose_bar_lost_the_focus_writes_the_text_of_the_bar() {
    let mut rig = Rig::new();
    rig.frame();
    rig.view.formula.focused = BarFocus::Focused;
    rig.view.formula.text = "=A".to_owned();
    rig.frame();
    rig.sent();
    rig.view.formula.text = "=A1+B$1".to_owned();
    rig.view.formula.action = Some(FormulaAction::Commit(CommitDirection::Down));
    rig.view.formula.focused = BarFocus::Blurred;
    rig.frame();
    let sent = rig.sent();
    assert_eq!(committed(&sent), Some("=A1+B$1"), "sent {sent:?}");
}

/// `CHROME-102`: a press on a cell gives the keyboard focus to the pipe.
#[test]
fn a_press_on_a_cell_focuses_the_pipe() {
    let mut rig = Rig::new();
    rig.frame();
    let before = rig.view.text_input.focus_requests();
    rig.click(120.0, 60.0);
    assert!(rig.view.text_input.focus_requests() > before);
}

/// `TRAME-UI-169`: a commit from the bar writes the bar's text, not the buffer
/// the grid held, and the selection then moves down.
#[test]
fn a_commit_from_the_bar_writes_the_bar() {
    let mut rig = Rig::new();
    rig.frame();
    rig.type_text("ab");
    rig.frame();
    rig.sent();
    rig.view.formula.focused = BarFocus::Focused;
    rig.view.formula.text = "xyz".to_owned();
    rig.view.formula.action = Some(FormulaAction::Commit(CommitDirection::Down));
    rig.frame();
    let sent = rig.sent();
    assert_eq!(committed(&sent), Some("xyz"), "sent {sent:?}");
    assert_eq!(rig.active(), (1, 0));
    assert!(rig.view.editor.is_none());
}

/// `TRAME-UI-156`: a session opened on a formula starts from the formula, not
/// from its result.
#[test]
fn a_session_on_a_formula_starts_from_the_formula() {
    let mut rig = Rig::new();
    rig.store((0, 0), "=1+2", "3");
    rig.frame();
    rig.key(Key::F(FunctionKey::F2));
    assert_eq!(
        rig.view.editor.as_ref().map(|e| e.text()).as_deref(),
        Some("=1+2")
    );
    assert_eq!(rig.view.formula.text, "=1+2");
}

/// `TRAME-UI-157`: Alt+Enter puts a newline in the cell, and a bare Enter
/// commits.
#[test]
fn alt_enter_is_the_newline() {
    let mut rig = Rig::new();
    rig.frame();
    rig.type_text("a");
    rig.chord(Key::Enter, ModifierKeys::ALT);
    rig.type_text("b");
    rig.frame();
    assert!(rig.view.editor.is_some(), "Alt+Enter committed");
    assert!(rig.key(Key::Enter));
    rig.frame();
    assert_eq!(committed(&rig.sent()), Some("a\nb"));
}

/// `TRAME-UI-158`, `TRAME-UI-159` and `TRAME-UI-056`: an open session writes
/// nothing before its commit. In Edit mode a buffer key leaves the grid
/// selection put, and a composition in progress reaches only the preview.
#[test]
fn an_open_session_writes_nothing_and_holds_the_grid() {
    let mut rig = Rig::new();
    rig.frame();
    rig.type_text("abc");
    rig.key(Key::F(FunctionKey::F2));
    let _ = rig.view.handle_input(&InputEvent::CompositionUpdate {
        text: "ka".to_owned(),
    });
    rig.frame();
    for key in [
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::Home,
        Key::End,
        Key::Backspace,
        Key::Delete,
    ] {
        rig.key(key);
    }
    rig.chord(Key::ArrowLeft, ModifierKeys::SHIFT);
    rig.chord(Key::Char(KeyChar::A), ModifierKeys::PRIMARY);
    rig.frame();
    let sent = rig.sent();
    assert!(!writes(&sent), "the open session wrote: {sent:?}");
    assert!(
        !sent
            .iter()
            .any(|c| matches!(c, TrameCommand::SetActiveCell { .. })),
        "a buffer key moved the grid: {sent:?}"
    );
    assert_eq!(rig.active(), (0, 0));
    assert_eq!(
        rig.view.state.selection.selected().every_cell(),
        rect(0, 0, 0, 0)
    );
    let _ = rig.view.handle_input(&InputEvent::CompositionEnd {
        text: "か".to_owned(),
    });
    rig.frame();
    assert!(!writes(&rig.sent()), "the composition end wrote");
}

/// `TRAME-UI-214`: after a typed entry an arrow commits and moves, as in
/// Excel's Enter mode. `F2` turns the session to Edit mode, where an arrow
/// moves the caret. A session opened on `F2` or on a typed formula starts in
/// Edit mode.
#[test]
fn an_arrow_commits_after_a_typed_entry_and_moves_the_caret_after_f2() {
    let mut rig = Rig::new();
    rig.frame();
    rig.type_text("7");
    assert!(rig.key(Key::ArrowRight));
    rig.frame();
    assert_eq!(committed(&rig.sent()), Some("7"));
    assert_eq!(rig.active(), (0, 1));
    assert!(rig.view.editor.is_none());

    rig.type_text("ab");
    rig.key(Key::F(FunctionKey::F2));
    rig.key(Key::ArrowLeft);
    rig.key(Key::ArrowDown);
    rig.frame();
    assert!(committed(&rig.sent()).is_none(), "Edit mode committed");
    assert_eq!(rig.active(), (0, 1));
    assert!(rig.view.editor.is_some());
    rig.key(Key::F(FunctionKey::F2));
    rig.key(Key::ArrowDown);
    rig.frame();
    assert_eq!(committed(&rig.sent()), Some("ab"));
    assert_eq!(rig.active(), (1, 1));

    rig.key(Key::F(FunctionKey::F2));
    rig.key(Key::ArrowUp);
    rig.frame();
    assert!(
        rig.view.editor.is_some(),
        "a session opened on F2 committed"
    );
    rig.key(Key::Escape);

    rig.type_text("=1+");
    rig.key(Key::ArrowRight);
    rig.frame();
    assert!(rig.view.editor.is_some(), "a typed formula committed");
    assert_eq!(rig.active(), (1, 1));
}

/// `TRAME-UI-255`: F4 turns the reference at the caret through its four
/// forms, and the commit writes the form it shows. It opens no session, and
/// a text that is no formula keeps its letters.
#[test]
fn f4_turns_the_reference_at_the_caret_of_the_editor() {
    const F4: Key = Key::F(FunctionKey::F4);
    let mut rig = Rig::new();
    rig.frame();
    rig.key(F4);
    rig.frame();
    assert!(rig.view.editor.is_none(), "F4 opened a session");
    rig.type_text("=A1+b2");
    for turned in ["=A1+$B$2", "=A1+B$2", "=A1+$B2", "=A1+B2", "=A1+$B$2"] {
        assert!(rig.key(F4));
        rig.frame();
        let open = rig.view.editor.as_ref().map(|ed| ed.text());
        assert_eq!(open.as_deref(), Some(turned));
    }
    // Two presses before one frame turn it twice.
    rig.key(F4);
    rig.key(F4);
    rig.type_text("*2");
    rig.key(Key::Enter);
    rig.frame();
    assert_eq!(committed(&rig.sent()), Some("=A1+$B2*2"));

    rig.type_text("A1");
    rig.key(F4);
    rig.key(Key::Enter);
    rig.frame();
    assert_eq!(committed(&rig.sent()), Some("A1"));
}

/// `TRAME-UI-051`: a commit by key reads the buffer at the paint flush. At
/// key time it sends nothing, and the commit carries every queued insertion.
#[test]
fn a_grid_commit_reads_the_buffer_after_the_flush() {
    let mut rig = Rig::new();
    rig.frame();
    rig.type_text("4");
    rig.type_text("2");
    rig.key(Key::Enter);
    let before = rig.sent();
    assert_eq!(
        committed(&before),
        None,
        "committed at key time: {before:?}"
    );
    rig.frame();
    assert_eq!(committed(&rig.sent()), Some("42"));
}

/// `TRAME-UI-161` and `TRAME-UI-171`: Enter commits and moves down, Tab
/// commits and moves right.
#[test]
fn enter_moves_down_and_tab_moves_right() {
    let mut rig = Rig::new();
    rig.frame();
    rig.type_text("1");
    rig.key(Key::Enter);
    rig.frame();
    assert_eq!(committed(&rig.sent()), Some("1"));
    assert_eq!(rig.active(), (1, 0));
    rig.type_text("2");
    rig.key(Key::Tab);
    rig.frame();
    assert_eq!(committed(&rig.sent()), Some("2"));
    assert_eq!(rig.active(), (1, 1));
}

/// `TRAME-UI-384`: `Enter` after a run of `Tab` goes under the column where the
/// run began, typed or not, and the next row does the same.
#[test]
fn enter_after_a_run_of_tab_goes_to_the_next_row() {
    let mut rig = Rig::new();
    rig.frame();
    rig.key(Key::ArrowRight);
    for (row, texts) in [["Rent", "900", "x"], ["Food", "300", "y"]]
        .iter()
        .enumerate()
    {
        for (nth, text) in texts.iter().enumerate() {
            assert_eq!(rig.active(), (row as u32, 1 + nth as u32));
            rig.type_text(text);
            rig.key(if nth == 2 { Key::Enter } else { Key::Tab });
            rig.frame();
        }
    }
    assert_eq!(rig.active(), (2, 1));
    // The run was typed through. Now with no text: Tab, Tab, Enter.
    rig.key(Key::Tab);
    rig.key(Key::Tab);
    rig.chord(Key::Tab, ModifierKeys::SHIFT);
    rig.key(Key::Enter);
    assert_eq!(rig.active(), (3, 1));
}

/// `TRAME-UI-384`: any other move ends the run, back on the same cell too.
#[test]
fn another_move_ends_a_run_of_tab() {
    let mut rig = Rig::new();
    rig.frame();
    rig.key(Key::Tab);
    rig.key(Key::Tab);
    rig.key(Key::ArrowDown);
    rig.key(Key::ArrowUp);
    assert_eq!(rig.active(), (0, 2));
    rig.key(Key::Enter);
    assert_eq!(rig.active(), (1, 2));
    rig.key(Key::Tab);
    rig.chord(Key::Enter, ModifierKeys::SHIFT);
    assert_eq!(rig.active(), (0, 3), "Shift+Enter goes up alone");
    rig.key(Key::Enter);
    assert_eq!(rig.active(), (1, 3));
}

/// `TRAME-UI-163`: a commit the Logic thread never receives leaves the cell
/// reading its stored value.
#[test]
fn a_refused_commit_leaves_the_stored_value() {
    let mut rig = Rig::new();
    rig.store((0, 0), "old", "old");
    rig.frame();
    rig.type_text("new");
    rig.frame();
    rig.lose_logic();
    rig.key(Key::Enter);
    rig.frame();
    assert_eq!(
        rig.view
            .cell_seed(CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0))),
        "old"
    );
}

/// `TRAME-UI-165` and `TRAME-UI-015`: Escape closes the session with no write.
/// The cell and the bar read the stored value, and only the release goes out.
#[test]
fn escape_closes_the_session_with_no_write() {
    let mut rig = Rig::new();
    rig.store((0, 0), "old", "old");
    rig.frame();
    rig.type_text("new");
    rig.frame();
    rig.sent();
    assert!(rig.key(Key::Escape));
    rig.frame();
    let sent = rig.sent();
    assert!(
        matches!(sent.as_slice(), [TrameCommand::EndCellEdit { .. }]),
        "sent {sent:?}"
    );
    assert!(rig.view.editor.is_none());
    assert_eq!(
        rig.view
            .cell_seed(CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0))),
        "old"
    );
    assert_eq!(rig.view.formula.text, "old");
}

/// `TRAME-UI-167` and `TRAME-UI-168`: Ctrl+Enter writes the
/// formula as typed into each selected cell and no other. The selection and
/// the active cell stay put.
#[test]
fn a_filled_formula_reaches_each_selected_cell_as_typed() {
    let mut rig = Rig::new();
    rig.frame();
    rig.view.state.select_rect(CellRect::spanning(
        CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)),
        CellPos::new(Pos::<Row>::new(1), Pos::<Col>::new(1)),
    ));
    rig.sent();
    rig.type_text("=A1+1");
    rig.chord(Key::Enter, ModifierKeys::PRIMARY);
    rig.frame();
    let sent = rig.sent();
    let Some((cells, text)) = sent.iter().find_map(|c| match c {
        TrameCommand::FillCellEdit { cells, text, .. } => Some((cells, text)),
        _ => None,
    }) else {
        panic!("no batch in {sent:?}");
    };
    let crate::message::Filled::These(mut placed) = cells.clone() else {
        panic!("the view knows these cells");
    };
    placed.sort_unstable();
    assert_eq!(placed, vec![at(0, 0), at(0, 1), at(1, 0), at(1, 1)]);
    assert_eq!(text, "=A1+1");
    assert_eq!(rig.active(), (0, 0));
    assert_eq!(
        rig.view.state.selection.selected().every_cell(),
        rect(0, 0, 1, 1)
    );
}

impl Rig {
    /// Press and release the primary button at `(x, y)`.
    fn click(&mut self, x: f64, y: f64) {
        let _ = self.view.handle_input(&InputEvent::PointerDown {
            at: pointer(x, y),
            button: PointerButton::Primary,
            mods: ModifierKeys::NONE,
        });
        let _ = self.view.handle_input(&InputEvent::PointerUp {
            at: pointer(x, y),
            button: PointerButton::Primary,
            mods: ModifierKeys::NONE,
        });
    }

    /// The right edge of column `c` on screen.
    fn col_edge(&self, c: u32) -> f64 {
        self.view.state.col_x(Pos::<Col>::new(c)).get()
            + self.view.state.col_width_of(Pos::<Col>::new(c)).get()
    }
}

/// The "+" on a column boundary inserts at that boundary: the column lands
/// at the index right of it (`TRAME-UI-048`). The same pixels arm a resize in
/// their lower half, so the insert must carry no size (`TRAME-UI-123`).
#[test]
fn the_inline_insert_lands_on_its_boundary_and_sizes_nothing() {
    let mut rig = Rig::new();
    rig.frame();
    rig.sent();
    let widths = rig.view.state.col_widths.clone();
    let heights = rig.view.state.row_heights.clone();
    // The boundary between B and C, in the upper half of the strip.
    let x = rig.col_edge(1);
    assert_eq!(
        rig.view.state.header_hit(pointer(x, 2.0)),
        Some(crate::ui::grid::HeaderHit::ColInsert(Pos::<Col>::new(2)))
    );
    rig.click(x, 2.0);
    rig.frame();
    let sent = rig.sent();
    assert!(
        matches!(
            sent.as_slice(),
            [
                TrameCommand::SetActiveCell { col: COL_2, .. },
                TrameCommand::InsertColLeft,
                ..
            ]
        ),
        "sent {sent:?}"
    );
    // The row strip: the boundary under row 3, in the left half.
    let y = rig.view.state.row_y(Pos::<Row>::new(3)).get()
        + rig.view.state.row_height_of(Pos::<Row>::new(3)).get();
    assert_eq!(
        rig.view.state.header_hit(pointer(2.0, y)),
        Some(crate::ui::grid::HeaderHit::RowInsert(Pos::<Row>::new(4)))
    );
    rig.click(2.0, y);
    rig.frame();
    let sent_rows = rig.sent();
    assert!(
        matches!(
            sent_rows.as_slice(),
            [
                TrameCommand::SetActiveCell { row: ROW_4, .. },
                TrameCommand::InsertRowAbove,
                ..
            ]
        ),
        "sent {sent_rows:?}"
    );
    for cmd in sent.iter().chain(&sent_rows) {
        assert!(
            !matches!(
                cmd,
                TrameCommand::ResizeCol { .. } | TrameCommand::ResizeRow { .. }
            ),
            "an insert sent {cmd:?}"
        );
    }
    assert_eq!(rig.view.state.col_widths, widths);
    assert_eq!(rig.view.state.row_heights, heights);
}

/// A drag far past the largest size holds the guide at that size, and sends
/// that size, at every zoom (`TRAME-UI-181`). The guide then never jumps when
/// the Logic thread answers.
#[test]
fn a_drag_past_the_largest_size_holds_the_guide_there() {
    use crate::ui::grid::{HeaderHit, MAX_COL_WIDTH, MAX_ROW_HEIGHT, ResizePreview};
    for zoom in [1.0, 2.0] {
        let mut rig = Rig::new();
        assert!(
            rig.view
                .set_zoom(ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(zoom))
                || zoom == 1.0
        );
        rig.frame();
        rig.sent();
        let row_1 = Pos::<Row>::new(1);
        let col_y = rig.view.state.header_h().get() * 0.8;
        let row_x = rig.view.state.header_w().get() * 0.5;
        let row_edge =
            rig.view.state.row_y(row_1).get() + rig.view.state.row_height_of(row_1).get();
        let drags = [
            (pointer(rig.col_edge(1), col_y), HeaderHit::ColBorder(COL_1)),
            (pointer(row_x, row_edge), HeaderHit::RowBorder(row_1)),
        ];
        for (start, hit) in drags {
            assert_eq!(rig.view.state.header_hit(start), Some(hit));
            let _ = rig.view.handle_input(&InputEvent::PointerDown {
                at: start,
                button: PointerButton::Primary,
                mods: ModifierKeys::NONE,
            });
            let far = 10_000.0 * zoom as f32;
            let to = ambre_core::Point::new(
                start.x + ambre_core::Px::<ambre_core::View>::new(far),
                start.y + ambre_core::Px::<ambre_core::View>::new(far),
            );
            let _ = rig.view.handle_input(&InputEvent::PointerMove { at: to });
            let held = match hit {
                HeaderHit::ColBorder(c) => ResizePreview::Col(
                    rig.view.state.col_x(c) + rig.view.state.scaled(MAX_COL_WIDTH),
                ),
                _ => ResizePreview::Row(
                    rig.view.state.row_y(row_1) + rig.view.state.scaled(MAX_ROW_HEIGHT),
                ),
            };
            assert_eq!(rig.view.state.resize_preview, Some(held), "zoom {zoom}");
            let _ = rig.view.handle_input(&InputEvent::PointerUp {
                at: to,
                button: PointerButton::Primary,
                mods: ModifierKeys::NONE,
            });
        }
        let sent: Vec<ambre_core::Px<ambre_core::Doc>> = rig
            .sent()
            .iter()
            .filter_map(|cmd| match cmd {
                TrameCommand::ResizeCol { width, .. } => Some(*width),
                TrameCommand::ResizeRow { height, .. } => Some(*height),
                _ => None,
            })
            .collect();
        assert_eq!(sent, [MAX_COL_WIDTH, MAX_ROW_HEIGHT], "zoom {zoom}");
    }
}

/// A boundary dragged at any zoom stores the width in unzoomed pixels: the
/// same on-screen gesture scaled by the zoom stores the same size
/// (`TRAME-UI-040`). The grid takes the width before any answer
/// (`TRAME-UI-041`).
#[test]
fn a_resize_stores_an_unzoomed_width_and_reflows_at_once() {
    for zoom in [1.0, 2.0] {
        let mut rig = Rig::new();
        assert!(
            rig.view
                .set_zoom(ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(zoom))
                || zoom == 1.0
        );
        rig.frame();
        rig.sent();
        let edge = rig.col_edge(1);
        let y = rig.view.state.header_h().get() * 0.8;
        assert_eq!(
            rig.view.state.header_hit(pointer(edge, y)),
            Some(crate::ui::grid::HeaderHit::ColBorder(Pos::<Col>::new(1)))
        );
        let c_before = rig.view.state.col_x(Pos::<Col>::new(2)).get();
        let _ = rig.view.handle_input(&InputEvent::PointerDown {
            at: pointer(edge, y),
            button: PointerButton::Primary,
            mods: ModifierKeys::NONE,
        });
        // 200 base pixels, drawn at this zoom.
        let target = rig.view.state.col_x(Pos::<Col>::new(1)).get() + 200.0 * zoom;
        let _ = rig.view.handle_input(&InputEvent::PointerMove {
            at: pointer(target, y),
        });
        let _ = rig.view.handle_input(&InputEvent::PointerUp {
            at: pointer(target, y),
            button: PointerButton::Primary,
            mods: ModifierKeys::NONE,
        });
        let sent = rig.sent();
        let widths: Vec<ambre_core::Px<ambre_core::Doc>> = sent
            .iter()
            .filter_map(|cmd| match cmd {
                TrameCommand::ResizeCol {
                    col: COL_1, width, ..
                } => Some(*width),
                _ => None,
            })
            .collect();
        assert_eq!(
            widths,
            [ambre_core::Px::<ambre_core::Doc>::new(200.0)],
            "zoom {zoom}: sent {sent:?}"
        );
        // No answer came back, and the grid already reflowed.
        assert_eq!(
            rig.view.state.col_widths.get(&COL_1),
            Some(&ambre_core::Px::<ambre_core::Doc>::new(200.0))
        );
        assert_eq!(
            rig.view.state.col_x(Pos::<Col>::new(2)).get(),
            rig.view.state.col_x(Pos::<Col>::new(1)).get() + 200.0 * zoom
        );
        assert_ne!(rig.view.state.col_x(Pos::<Col>::new(2)).get(), c_before);
    }
}

/// A double-click on a boundary asks for the whole column and sizes nothing
/// until it has it (`TRAME-UI-128`). The answer is measured, and the width
/// sent is the content's (`TRAME-UI-042`).
#[test]
fn a_double_click_fits_the_column_to_its_whole_content() {
    let mut rig = Rig::new();
    rig.frame();
    rig.sent();
    let edge = rig.col_edge(0);
    let y = rig.view.state.header_h().get() * 0.8;
    assert!(
        rig.view
            .handle_input(&InputEvent::DoubleClick {
                at: pointer(edge, y)
            })
            .is_yes()
    );
    rig.frame();
    let asked = rig.sent();
    assert!(
        matches!(
            asked.as_slice(),
            [TrameCommand::RequestColumnContent { col: COL_0 }]
        ),
        "sent {asked:?}"
    );
    let cells = vec![
        crate::DisplayCell {
            text: "short".to_owned(),
            ..Default::default()
        },
        crate::DisplayCell {
            text: "a value far wider than the default column".to_owned(),
            ..Default::default()
        },
    ];
    let expected =
        super::interact::fit_column_width(&cells, &mut FontContext::new(), &mut TextCache::new());
    rig.answer(TrameEvent::ColumnContent {
        col: Pos::<Col>::new(0),
        cells,
    });
    let sent = rig.sent();
    assert!(
        matches!(
            sent.as_slice(),
            [TrameCommand::ResizeCol { col: COL_0, width, .. }] if *width == expected
        ),
        "sent {sent:?}"
    );
    assert!(expected > crate::ui::grid::COL_WIDTH);
}

/// `TRAME-UI-263`: a double-click on a row boundary gives the row back to its
/// text. The view sends no height of its own.
#[test]
fn a_double_click_gives_the_row_back_to_its_text() {
    let mut rig = Rig::new();
    rig.frame();
    rig.sent();
    let row = Pos::<Row>::new(3);
    let y = rig.view.state.row_y(row).get() + rig.view.state.row_height_of(row).get();
    let x = rig.view.state.header_w().get() * 0.8;
    let _ = rig
        .view
        .handle_input(&InputEvent::DoubleClick { at: pointer(x, y) });
    rig.frame();
    let sent = rig.sent();
    assert!(
        matches!(sent.as_slice(), [TrameCommand::FitRow { row: at, .. }] if *at == row),
        "sent {sent:?}"
    );
}

/// A drag from a merged source previews whole blocks: a 2-row merge grows two
/// rows at a time, whatever row the pointer stops on (`TRAME-UI-116`).
#[test]
fn a_merged_fill_previews_whole_blocks() {
    let mut rig = Rig::new();
    rig.frame();
    let merged = |row, span| crate::DisplayCell {
        row,
        col: Pos::<Col>::new(0),
        is_merged: crate::message::Merge::Merged,
        merge_span: span,
        ..Default::default()
    };
    // A1:A2 is one merge of one column and two rows.
    rig.answer(TrameEvent::ViewportData {
        version: ambre_core::Seq::ZERO,
        row_start: Pos::<Row>::new(0),
        col_start: Pos::<Col>::new(0),
        col_widths: vec![],
        row_heights: vec![],
        frozen: crate::message::FrozenView::default(),
        filtered: None,
        cells: vec![
            merged(Pos::<Row>::new(0), Some(span(2, 1))),
            merged(Pos::<Row>::new(1), None),
        ],
    });
    rig.sent();
    let handle = rig
        .view
        .state
        .fill_handle_rect()
        .expect("a handle")
        .center();
    let _ = rig.view.handle_input(&InputEvent::PointerDown {
        at: pointer(handle.x, handle.y),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    });
    let mid = |rig: &Rig, row: u32| {
        let centre = rig
            .view
            .state
            .cell_pixel_rect(CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(0)))
            .expect("in view")
            .center();
        (centre.x, centre.y)
    };
    // Row 2 is one row past the source, row 4 is three: each snaps up to the
    // block that holds it.
    for (row, last) in [(2, 3), (3, 3), (4, 5)] {
        let (x, y) = mid(&rig, row);
        let _ = rig
            .view
            .handle_input(&InputEvent::PointerMove { at: pointer(x, y) });
        assert_eq!(
            rig.view.state.fill_preview,
            Some(rect(0, 0, last, 0)),
            "pointer on row {row}"
        );
    }
}

impl Rig {
    /// One wheel sample, as the host forwards it.
    fn wheel(&mut self, dy: f64, delta_mode: u32, mods: Flags<ModifierKeys>) -> bool {
        self.view
            .handle_input(&InputEvent::Wheel {
                delta: ambre_canvas::WheelDelta::new(
                    ambre_core::Vector::new(
                        ambre_canvas::WheelAmount::new(0.0),
                        ambre_canvas::WheelAmount::new(dy),
                    ),
                    ambre_canvas::WheelDeltaMode::from_dom(delta_mode),
                ),
                mods,
            })
            .is_yes()
    }

    fn top(&self) -> u32 {
        self.view.state.top_row.get()
    }
}

/// `TRAME-UI-147`, `KINETIC-015`: a line delta and a page delta land once and in full. A
/// pixel delta keeps its sub-row remainder for the next sample.
#[test]
fn a_wheel_delta_lands_once_and_keeps_its_remainder() {
    let mut rig = Rig::new();
    rig.frame();
    assert!(rig.wheel(3.0, 1, ModifierKeys::NONE));
    assert_eq!(rig.top(), 3, "three lines are three rows");
    let row = f64::from(ROW_HEIGHT.get());
    let page = (rig.view.state.canvas_height.get() / row) as u32;
    assert!(rig.wheel(1.0, 2, ModifierKeys::NONE));
    assert_eq!(rig.top(), 3 + page, "a page is a screen of rows");
    // A page of pixels leaves the part of a row it did not fill; a fresh
    // grid starts the pixel case from an empty remainder.
    let mut rig = Rig::new();
    rig.frame();
    let at = rig.top();
    assert!(rig.wheel(row * 1.5, 0, ModifierKeys::NONE));
    assert_eq!(rig.top(), at + 1, "a row and a half moves one row");
    assert!(rig.wheel(row * 0.5, 0, ModifierKeys::NONE));
    assert_eq!(rig.top(), at + 2, "the half row was kept");
}

/// `TRAME-UI-026`: a notch moves the grid once, and the frames after it move
/// nothing.
#[test]
fn a_wheel_notch_starts_no_coast() {
    let mut rig = Rig::new();
    rig.frame();
    rig.clock.set(1_000.0);
    assert!(rig.wheel(3.0, 1, ModifierKeys::NONE));
    let landed = rig.top();
    for step in 1..=30 {
        rig.clock.set(1_000.0 + f64::from(step) * 16.0);
        rig.frame();
    }
    assert_eq!(rig.top(), landed, "the grid stays where the notch put it");
}

/// `TRAME-UI-146`, `ZOOM-003`, `ZOOM-004`: the wheel held with `Ctrl` zooms
/// the grid about the pointer. The cell under the pointer stays under it,
/// the selection stays, and the factor stays inside the grid's range.
#[test]
fn a_ctrl_wheel_zooms_about_the_cell_under_the_pointer() {
    let mut rig = Rig::new();
    rig.frame();
    assert!(rig.wheel(20.0, 1, ModifierKeys::NONE));
    rig.frame();
    rig.sent();
    let selection = rig.view.state.selection.clone();
    let at = {
        let rect = rig
            .view
            .state
            .cell_pixel_rect(CellPos::new(Pos::<Row>::new(30), Pos::<Col>::new(4)))
            .expect("in view");
        pointer(rect.center().x, rect.center().y)
    };
    let _ = rig.view.handle_input(&InputEvent::PointerMove { at });
    let under = rig.view.state.cell_at(at);
    for dy in [-3.0, -3.0, 5.0, -40.0, 60.0] {
        let zoom = rig.view.zoom();
        assert!(
            rig.wheel(dy, 1, ModifierKeys::PRIMARY),
            "the grid keeps the gesture"
        );
        let now = rig.view.zoom();
        assert!(
            if dy < 0.0 { now >= zoom } else { now <= zoom },
            "{dy}: {zoom:?} -> {now:?}"
        );
        // The grid cannot scroll left of its first column, so a zoom out at
        // the left edge keeps the row alone.
        let now_under = rig.view.state.cell_at(at).expect("on the cells");
        let under = under.expect("on the cells");
        assert_eq!(
            now_under.row, under.row,
            "{dy}: the row stays under the pointer"
        );
        assert!(
            now_under.col == under.col || rig.view.state.left_col.get() == 0,
            "{dy}: the column stays under the pointer unless the grid is at its first"
        );
        let range = crate::ui::grid::TrameUiState::ZOOM_RANGE;
        assert!(now >= range.floor() && now <= range.ceiling());
    }
    assert_eq!(rig.view.state.selection, selection, "the selection stays");
}

/// `TRAME-UI-175`: a selection drag held below the cells scrolls the grid
/// frame by frame, and the range follows to the last row on screen.
#[test]
fn a_selection_held_below_the_cells_scrolls_and_follows() {
    let mut rig = Rig::new();
    rig.frame();
    let centre = rig
        .view
        .state
        .cell_pixel_rect(CellPos::new(Pos::<Row>::new(1), Pos::<Col>::new(1)))
        .expect("B2 is in view")
        .center();
    let (px, py) = (centre.x, centre.y);
    let _ = rig.view.handle_input(&InputEvent::PointerDown {
        at: pointer(px, py),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    });
    let below = rig.view.state.canvas_height.get() + 40.0;
    let _ = rig.view.handle_input(&InputEvent::PointerMove {
        at: pointer(px, below),
    });
    for step in 0..=20 {
        rig.clock.set(f64::from(step) * 16.0);
        rig.frame();
    }
    assert!(rig.top() > 0, "the grid scrolled towards the pointer");
    let CellPos { row, col: _ } = rig
        .view
        .state
        .drag_cell_at(pointer(px, below))
        .expect("an edge cell");
    assert_eq!(
        rig.view.state.selection.anchor,
        CellPos::new(Pos::<Row>::new(1), Pos::<Col>::new(1))
    );
    assert_eq!(
        rig.view.state.selection.corner,
        CellPos::new(row, COL_1),
        "the range reaches the edge cell"
    );
}

impl Rig {
    /// Press and release the secondary button at `(x, y)`.
    fn right_click(&mut self, x: f64, y: f64) {
        let _ = self.view.handle_input(&InputEvent::PointerDown {
            at: pointer(x, y),
            button: PointerButton::Secondary,
            mods: ModifierKeys::NONE,
        });
        let _ = self.view.handle_input(&InputEvent::PointerUp {
            at: pointer(x, y),
            button: PointerButton::Secondary,
            mods: ModifierKeys::NONE,
        });
    }

    /// Press and release the primary button at `(x, y)` with Shift held.
    fn shift_click(&mut self, x: f64, y: f64) {
        let _ = self.view.handle_input(&InputEvent::PointerDown {
            at: pointer(x, y),
            button: PointerButton::Primary,
            mods: ModifierKeys::SHIFT,
        });
        let _ = self.view.handle_input(&InputEvent::PointerUp {
            at: pointer(x, y),
            button: PointerButton::Primary,
            mods: ModifierKeys::NONE,
        });
    }

    /// The centre of cell `(row, col)` on screen.
    fn cell_mid(&self, row: u32, col: u32) -> (f64, f64) {
        let s = &self.view.state;
        (
            s.col_x(Pos::<Col>::new(col)).get() + s.col_width_of(Pos::<Col>::new(col)).get() / 2.0,
            s.row_y(Pos::<Row>::new(row)).get() + s.row_height_of(Pos::<Row>::new(row)).get() / 2.0,
        )
    }

    /// The centre of column `col`'s header body.
    fn col_header_mid(&self, col: u32) -> (f64, f64) {
        (
            self.cell_mid(0, col).0,
            self.view.state.header_h().get() / 2.0,
        )
    }

    /// The centre of row `row`'s header body.
    fn row_header_mid(&self, row: u32) -> (f64, f64) {
        (
            self.view.state.header_w().get() / 2.0,
            self.cell_mid(row, 0).1,
        )
    }

    /// The centre of the corner above the row headers.
    fn corner_mid(&self) -> (f64, f64) {
        (
            self.view.state.header_w().get() / 2.0,
            self.view.state.header_h().get() / 2.0,
        )
    }

    /// Select the range from cell `a` to cell `b` with a click and a
    /// Shift-click, and return the selection it made.
    fn select_range(&mut self, a: (u32, u32), b: (u32, u32)) -> Selection {
        let (x, y) = self.cell_mid(a.0, a.1);
        self.click(x, y);
        let (x, y) = self.cell_mid(b.0, b.1);
        self.shift_click(x, y);
        assert!(self.view.state.selection.is_multi());
        self.view.state.selection.clone()
    }
}

/// The menu opens scoped to what the pointer targeted (`TRAME-UI-117`): a
/// cell, a column, a row or the corner. A header boundary scopes it to its
/// axis.
#[test]
fn a_right_click_scopes_the_menu_to_its_target() {
    use crate::ui::grid::CtxScope;
    let mut rig = Rig::new();
    rig.frame();
    let targets = [
        (rig.cell_mid(3, 2), CtxScope::Cell),
        (rig.col_header_mid(2), CtxScope::Column),
        (rig.row_header_mid(3), CtxScope::Row),
        (rig.corner_mid(), CtxScope::Corner),
        (
            (rig.col_edge(1), rig.view.state.header_h().get() / 2.0),
            CtxScope::Column,
        ),
    ];
    for ((x, y), scope) in targets {
        rig.right_click(x, y);
        assert_eq!(rig.view.menu_scope, scope, "at ({x}, {y})");
    }
}

/// A right-click outside the selection moves it onto its target first, as a
/// left click would (`TRAME-UI-118`). A cell collapses to that cell, a header
/// body selects its axis, and the corner selects the sheet.
#[test]
fn a_right_click_outside_the_selection_reselects() {
    let mut rig = Rig::new();
    rig.frame();
    let range = rig.select_range((0, 0), (1, 1));

    let (x, y) = rig.cell_mid(4, 3);
    rig.right_click(x, y);
    assert_eq!(
        rig.view.state.selection,
        Selection::single(CellPos::new(Pos::<Row>::new(4), Pos::<Col>::new(3)))
    );

    rig.view.state.selection = range.clone();
    let (x, y) = rig.col_header_mid(3);
    rig.right_click(x, y);
    assert_eq!(
        rig.view.state.selection,
        Selection::axis(
            AxisPos::Col(Pos::<Col>::new(3)),
            AxisPos::Col(Pos::<Col>::new(3))
        )
    );

    rig.view.state.selection = range.clone();
    let (x, y) = rig.row_header_mid(4);
    rig.right_click(x, y);
    assert_eq!(
        rig.view.state.selection,
        Selection::axis(AxisPos::Row(Pos::<Row>::new(4)), AxisPos::Row(ROW_4))
    );

    rig.view.state.selection = range;
    let (x, y) = rig.corner_mid();
    rig.right_click(x, y);
    assert_eq!(
        rig.view.state.selection,
        Selection::axis(AxisPos::Col(COL_0), AxisPos::Col(crate::LAST_COL)),
        "every column, so the whole sheet"
    );
}

/// A right-click inside the selection keeps it whole (`TRAME-UI-088`), so the
/// menu acts on the range.
#[test]
fn a_right_click_inside_the_selection_keeps_it() {
    let mut rig = Rig::new();
    rig.frame();
    let range = rig.select_range((0, 0), (2, 2));
    for (row, col) in [(1, 1), (2, 0), (0, 0)] {
        let (x, y) = rig.cell_mid(row, col);
        rig.right_click(x, y);
        assert_eq!(rig.view.state.selection, range, "at ({row}, {col})");
    }
}

/// Choosing a menu entry leaves the selection it opened on (`TRAME-UI-119`).
/// Each entry reaches the Logic thread with no selection of its own, and no
/// answer it brings back moves the view's.
#[test]
fn a_menu_entry_leaves_the_selection_alone() {
    use crate::ui::commands as registry;
    let mut rig = Rig::new();
    rig.frame();
    let mut logic = crate::TrameState::new();
    for row in 0..4 {
        for col in 0..3 {
            logic.enter_text(
                Pos::<Row>::new(row),
                Pos::<Col>::new(col),
                format!("{}", 10 - row - col),
            );
        }
    }
    rig.sent();
    let range = rig.select_range((1, 0), (2, 1));
    for cmd in rig.sent() {
        logic.handle_command(cmd);
    }
    for id in [
        registry::SORT_RANGE_ASC,
        registry::MERGE,
        registry::UNMERGE,
        registry::INSERT_ROW_ABOVE,
        registry::INSERT_COL_LEFT,
        registry::DELETE_ROWS,
        registry::UNDO,
    ] {
        let Some(cmd) = registry::command_to_app(id) else {
            panic!("{id:?} reaches the Logic thread");
        };
        let out = logic.handle_command(cmd);
        for event in out.display {
            rig.answer(event);
        }
        assert_eq!(rig.view.state.selection, range, "after {id:?}");
    }
}

/// A lone cell asks for no aggregate, and a range asks for one
/// (`TRAME-UI-108`). With no request in flight the band is cleared.
#[test]
fn a_lone_cell_asks_for_no_aggregate() {
    let asks = |sent: &[TrameCommand]| {
        sent.iter()
            .filter(|c| matches!(c, TrameCommand::RequestSelectionStats))
            .count()
    };
    let mut rig = Rig::new();
    rig.frame();
    rig.sent();
    let (x, y) = rig.cell_mid(2, 2);
    rig.click(x, y);
    assert_eq!(asks(&rig.sent()), 0);
    let (x, y) = rig.cell_mid(4, 3);
    rig.shift_click(x, y);
    assert_eq!(asks(&rig.sent()), 1);
    let (x, y) = rig.cell_mid(0, 0);
    rig.click(x, y);
    assert_eq!(asks(&rig.sent()), 0);
}

/// A refresh the full queue refused fills the band on a later frame, with no
/// new selection change (`TRAME-UI-185`, `BUS-024`). The request leaves once,
/// and the Logic thread's answer to it is the aggregate the band shows.
#[test]
fn a_refused_stats_request_fills_the_band_on_a_later_frame() {
    let asks = |sent: &[TrameCommand]| {
        sent.iter()
            .filter(|c| matches!(c, TrameCommand::RequestSelectionStats))
            .count()
    };
    let mut rig =
        Rig::with_queue(ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<1>());
    let mut logic = crate::TrameState::new();
    for row in 0..3 {
        logic.enter_text(
            Pos::<Row>::new(row),
            Pos::<Col>::new(0),
            format!("{}", 10 * (row + 1)),
        );
    }
    // The opening frame sends two commands, one frame each.
    for _ in 0..2 {
        rig.frame();
        rig.sent();
    }
    let (x, y) = rig.cell_mid(0, 0);
    rig.click(x, y);
    for cmd in rig.sent() {
        logic.handle_command(cmd);
    }
    // The selection command takes the one slot, and the request finds the
    // queue full.
    let (x, y) = rig.cell_mid(2, 0);
    rig.shift_click(x, y);
    let first = rig.sent();
    assert_eq!(asks(&first), 0, "the full queue took the request");
    for cmd in first {
        logic.handle_command(cmd);
    }
    rig.frame();
    let later = rig.sent();
    assert_eq!(asks(&later), 1, "the refused request was not offered again");
    let mut band = None;
    for cmd in later {
        for event in logic.handle_command(cmd).display {
            if let TrameEvent::SelectionStats { count, numbers } = &event {
                band = Some((count.get(), numbers.map(|n| n.count().get())));
            }
            rig.answer(event);
        }
    }
    assert_eq!(
        band,
        Some((3, Some(3))),
        "the band shows the held selection"
    );
    rig.frame();
    assert_eq!(asks(&rig.sent()), 0, "the request was offered twice");
}

/// Counts the ERROR events while it is the default subscriber.
struct ErrorCount(std::sync::Arc<std::sync::atomic::AtomicUsize>);

impl tracing::Subscriber for ErrorCount {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        if *event.metadata().level() == tracing::Level::ERROR {
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

/// The ERROR events `act` emits.
fn errors_in(act: impl FnOnce()) -> usize {
    let count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    tracing::subscriber::with_default(ErrorCount(count.clone()), act);
    count.load(std::sync::atomic::Ordering::Relaxed)
}

impl Rig {
    /// Drag the boundary right of column 1 to `width` pixels.
    fn drag_col_1_to(&mut self, width: f64) {
        let edge = self.col_edge(1);
        let y = self.view.state.header_h().get() * 0.8;
        let _ = self.view.handle_input(&InputEvent::PointerDown {
            at: pointer(edge, y),
            button: PointerButton::Primary,
            mods: ModifierKeys::NONE,
        });
        let target = self.view.state.col_x(Pos::<Col>::new(1)).get() + width;
        let _ = self.view.handle_input(&InputEvent::PointerMove {
            at: pointer(target, y),
        });
        let _ = self.view.handle_input(&InputEvent::PointerUp {
            at: pointer(target, y),
            button: PointerButton::Primary,
            mods: ModifierKeys::NONE,
        });
    }
}

/// `TRAME-UI-127` and `BUS-018`: a resize the Logic thread never receives
/// leaves the column at its width.
#[test]
fn a_refused_resize_leaves_the_width() {
    let mut rig = Rig::new();
    rig.frame();
    let before = rig.view.state.col_x(Pos::<Col>::new(2)).get();
    rig.lose_logic();
    rig.drag_col_1_to(200.0);
    assert_eq!(rig.view.state.col_widths.get(&COL_1), None);
    assert_eq!(rig.view.state.col_x(Pos::<Col>::new(2)).get(), before);
}

/// `TRAME-UI-125` and `BUS-018`: a cut whose paste never left keeps its
/// source, and stays pending for the next paste.
#[test]
fn a_refused_paste_leaves_the_cut_source() {
    let mut rig = Rig::new();
    rig.store((0, 0), "a", "a");
    rig.frame();
    rig.view.state.select_rect(CellRect::spanning(
        CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)),
        CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)),
    ));
    rig.view.clipboard_write(ClipboardWrite::Cut);
    rig.sent();
    rig.view.state.select_rect(CellRect::spanning(
        CellPos::new(Pos::<Row>::new(5), Pos::<Col>::new(0)),
        CellPos::new(Pos::<Row>::new(5), Pos::<Col>::new(0)),
    ));
    rig.lose_logic();
    let logged = errors_in(|| rig.view.paste_clipboard(clip(0, "a"), PasteSource::Own));
    assert!(logged > 0, "the refused paste left no trace");
    assert!(rig.view.cut_pending.is_some(), "the cut waits for a paste");
    assert_eq!(
        rig.view
            .cell_seed(CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0))),
        "a"
    );
    assert_eq!(rig.view.state.clipboard_anchor, Some(rect(0, 0, 0, 0)));
    assert_eq!(rig.view.state.active_row(), Pos::<Row>::new(5));
}

/// `TRAME-UI-133`: a fill the Logic thread never receives leaves the
/// selection on its source.
#[test]
fn a_refused_fill_leaves_the_selection() {
    let mut rig = Rig::new();
    rig.frame();
    rig.sent();
    let handle = rig
        .view
        .state
        .fill_handle_rect()
        .expect("a handle")
        .center();
    let _ = rig.view.handle_input(&InputEvent::PointerDown {
        at: pointer(handle.x, handle.y),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    });
    let (x, y) = rig.cell_mid(3, 0);
    let _ = rig
        .view
        .handle_input(&InputEvent::PointerMove { at: pointer(x, y) });
    assert_eq!(rig.view.state.fill_preview, Some(rect(0, 0, 3, 0)));
    rig.lose_logic();
    let _ = rig.view.handle_input(&InputEvent::PointerUp {
        at: pointer(x, y),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    });
    assert_eq!(
        rig.view.state.selection.selected_cells(),
        Some(vec![at(0, 0)])
    );
}

/// `TRAME-UI-260`: the modifier held at the release asks the Logic thread for
/// the other choice, whatever the source holds.
#[test]
fn the_modifier_at_the_release_inverts_the_fill() {
    for (mods, asked) in [
        (ModifierKeys::NONE, FillMode::Auto),
        (ModifierKeys::PRIMARY, FillMode::Inverted),
    ] {
        let mut rig = Rig::new();
        rig.frame();
        rig.sent();
        let handle = rig
            .view
            .state
            .fill_handle_rect()
            .expect("a handle")
            .center();
        let _ = rig.view.handle_input(&InputEvent::PointerDown {
            at: pointer(handle.x, handle.y),
            button: PointerButton::Primary,
            mods: ModifierKeys::NONE,
        });
        let (x, y) = rig.cell_mid(3, 0);
        let _ = rig
            .view
            .handle_input(&InputEvent::PointerMove { at: pointer(x, y) });
        let _ = rig.view.handle_input(&InputEvent::PointerUp {
            at: pointer(x, y),
            button: PointerButton::Primary,
            mods,
        });
        let mode = rig.sent().into_iter().find_map(|cmd| match cmd {
            TrameCommand::FillRange { mode, .. } => Some(mode),
            _ => None,
        });
        assert_eq!(mode, Some(asked));
    }
}

/// `BUS-018`: a clear the Logic thread never receives leaves the cell
/// reading its value.
#[test]
fn a_refused_clear_leaves_the_cell() {
    let mut rig = Rig::new();
    rig.store((0, 0), "a", "a");
    rig.frame();
    rig.lose_logic();
    assert!(rig.key(Key::Delete));
    assert_eq!(
        rig.view
            .cell_seed(CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0))),
        "a"
    );
}

/// `BUS-051`: a value typed just before the user lost the right to write is
/// drawn already. The gate takes the command, and the cell, empty or not,
/// reads again as the document holds it.
#[test]
fn a_write_the_gate_took_leaves_the_cell_as_it_was() {
    let mut rig = Rig::new();
    let mut logic = crate::TrameState::new();
    logic.enter_text(Pos::<Row>::new(0), Pos::<Col>::new(0), "kept".to_owned());
    rig.frame();
    let at = |row| CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(0));
    for command in rig.sent() {
        for event in logic.handle_command(command).display {
            rig.answer(event);
        }
    }
    assert_eq!(rig.view.cell_seed(at(0)), "kept");
    for _ in 0..2 {
        rig.type_text("x");
        rig.frame();
        rig.key(Key::Enter);
        rig.frame();
    }
    assert_eq!(rig.view.cell_seed(at(0)), "x", "the view draws ahead");
    assert_eq!(rig.view.cell_seed(at(1)), "x", "the view draws ahead");
    // The gate drops what writes, and serves what the view asks after.
    rig.sent();
    for event in logic.whole_state() {
        rig.answer(event);
    }
    rig.frame();
    for command in rig.sent() {
        assert!(!command.is_mutating(), "the repair writes");
        for event in logic.handle_command(command).display {
            rig.answer(event);
        }
    }
    assert_eq!(rig.view.cell_seed(at(0)), "kept");
    assert_eq!(rig.view.cell_seed(at(1)), "");
}

/// `BUS-050`: a reader types on a cell and presses Enter. No editor opens,
/// the cell keeps its value, and nothing leaves. Delete leaves it too, and
/// the arrows still move.
#[test]
fn a_reader_types_nothing_into_a_cell() {
    let mut rig = Rig::new();
    let (tx, rx) = ambre_bus::conduit::local(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<64>(),
    );
    let lane = ambre_bus::Lane::new(tx);
    lane.set_role(rig.view.document_id, ambre_core::Role::Viewer);
    rig.view.outbox = ambre_bus::Outbox::new(lane.port());
    rig.to_logic = rx;
    rig.store((0, 0), "a", "a");
    rig.frame();
    rig.type_text("x");
    rig.frame();
    assert!(rig.view.editor.is_none(), "an editor opened");
    rig.key(Key::Delete);
    rig.key(Key::Enter);
    rig.frame();
    let first = CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0));
    assert_eq!(rig.view.cell_seed(first), "a");
    assert!(lane.take_read_only_attempt());
    rig.key(Key::ArrowDown);
    assert_ne!(rig.active(), (0, 0), "a reader still moves");
}

/// `TRAME-UI-142`: every lossless send the outbox refuses is logged. The
/// resize, the paste, the clear and the commit each leave an error.
#[test]
fn a_refused_send_is_never_silent() {
    type Act = fn(&mut Rig);
    let acts: [(&str, Act); 4] = [
        ("resize", |rig| rig.drag_col_1_to(200.0)),
        ("paste", |rig| {
            rig.view.paste_clipboard(clip(0, "a"), PasteSource::Foreign)
        }),
        ("clear", |rig| {
            rig.key(Key::Delete);
        }),
        ("commit", |rig| {
            rig.key(Key::Enter);
            rig.frame();
        }),
    ];
    for (name, act) in acts {
        let mut rig = Rig::new();
        rig.frame();
        if name == "commit" {
            rig.type_text("x");
            rig.frame();
        }
        rig.lose_logic();
        assert!(errors_in(|| act(&mut rig)) > 0, "{name} left no trace");
    }
}

/// `BUS-022`: the grid takes no input while its outbox holds a command, and
/// takes it again once the queue drains.
#[test]
fn a_busy_grid_takes_no_input() {
    let mut rig =
        Rig::with_queue(ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<1>());
    rig.frame();
    rig.to_logic.try_iter().for_each(drop);
    for _ in 0..2 {
        let cmd = rig.view.set_active_cmd();
        assert!(rig.view.send_command_lossless(cmd).is_ok());
    }
    assert!(rig.view.is_busy());
    assert!(rig.type_text("x"), "the refusal consumes the event");
    assert!(rig.view.editor.is_none(), "the busy grid opened an editor");
    rig.to_logic.try_iter().for_each(drop);
    rig.view.flush_outbox();
    assert!(!rig.view.is_busy());
    rig.type_text("x");
    assert!(
        rig.view.editor.is_some(),
        "the drained grid takes input again"
    );
}

/// `BUS-024`: a viewport request the full queue dropped is offered again on
/// the next frame, once.
#[test]
fn a_dropped_scroll_request_is_offered_again() {
    let scrolls = |rig: &mut Rig| {
        rig.to_logic
            .try_iter()
            .filter(|msg| {
                matches!(
                    msg,
                    LogicCommand::App {
                        command: TrameCommand::ScrollViewport { .. },
                        ..
                    }
                )
            })
            .count()
    };
    let mut rig =
        Rig::with_queue(ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<1>());
    rig.frame();
    rig.to_logic.try_iter().for_each(drop);
    let cmd = rig.view.set_active_cmd();
    assert!(rig.view.send_command_lossless(cmd).is_ok());
    assert!(rig.wheel(5.0, 1, ModifierKeys::NONE));
    rig.frame();
    assert_eq!(scrolls(&mut rig), 0, "the full queue took the request");
    rig.frame();
    assert_eq!(
        scrolls(&mut rig),
        1,
        "the dropped request was not offered again"
    );
    rig.frame();
    assert_eq!(scrolls(&mut rig), 0, "the request was offered twice");
}

/// The bounds of one viewport request, as `(row_start, row_end, col_start,
/// col_end)`.
fn bounds(cmd: &TrameCommand) -> Option<(u32, u32, u32, u32)> {
    match cmd {
        TrameCommand::ScrollViewport {
            row_start,
            row_end,
            col_start,
            col_end,
            ..
        } => Some((
            row_start.get(),
            row_end.get(),
            col_start.get(),
            col_end.get(),
        )),
        _ => None,
    }
}

/// `TRAME-UI-184`: a change the Logic thread names cell by cell re-fetches
/// those cells alone, where a whole-state change re-fetches the window.
#[test]
fn a_ranged_change_refetches_its_cells_and_a_reset_the_window() {
    let mut rig = Rig::new();
    rig.frame();
    let first = rig.sent();
    let window = first.iter().find_map(bounds).expect("the opening fetch");
    let served = first
        .iter()
        .find_map(|c| match c {
            TrameCommand::ScrollViewport { version, .. } => Some(*version),
            _ => None,
        })
        .expect("a version");
    rig.answer(TrameEvent::CellsChanged {
        version: served,
        range: CellRect::spanning(
            CellPos::new(ROW_1, Pos::<Col>::new(2)),
            CellPos::new(ROW_4, Pos::<Col>::new(3)),
        ),
    });
    let ranged: Vec<_> = rig.sent().iter().filter_map(bounds).collect();
    assert_eq!(ranged, vec![(1, 4, 2, 3)], "the named cells alone");
    rig.answer(TrameEvent::DataReset);
    let whole: Vec<_> = rig.sent().iter().filter_map(bounds).collect();
    assert_eq!(whole, vec![window], "the whole window");
}

/// `CHROME-673`: the grid shows its document once the window it asked for
/// came, and a wholesale change puts it back to waiting. An import right
/// before the document is ready thus keeps the loading screen up.
#[test]
fn the_grid_shows_its_document_once_its_window_came() {
    let mut rig = Rig::new();
    rig.frame();
    let window = |rig: &mut Rig| {
        rig.answer(TrameEvent::ViewportData {
            version: ambre_core::Seq::ZERO,
            row_start: Pos::<Row>::new(0),
            col_start: Pos::<Col>::new(0),
            col_widths: vec![],
            row_heights: vec![],
            frozen: crate::message::FrozenView::default(),
            filtered: None,
            cells: vec![],
        });
    };
    assert!(!rig.view.shows_content(), "nothing came yet");
    window(&mut rig);
    assert!(rig.view.shows_content());
    rig.answer(TrameEvent::DataReset);
    assert!(
        !rig.view.shows_content(),
        "the window shows what it replaced"
    );
    window(&mut rig);
    assert!(rig.view.shows_content());
    rig.view.set_document(Id::<Document>::mint());
    assert!(!rig.view.shows_content(), "another document");
}

/// A first fetch that left before the open of its document reached no live
/// document, and the Logic thread dropped it. Once the shell sends the open,
/// the view asks for its whole window again, once.
#[test]
fn an_open_sent_after_the_first_fetch_fetches_the_window_again() {
    let mut rig = Rig::new();
    rig.frame();
    let window = rig
        .sent()
        .iter()
        .find_map(bounds)
        .expect("the opening fetch");
    rig.frame();
    assert!(rig.sent().iter().all(|c| bounds(c).is_none()));
    rig.view.document_opened();
    rig.frame();
    let again: Vec<_> = rig.sent().iter().filter_map(bounds).collect();
    assert_eq!(again, vec![window], "the whole window, after the open");
    rig.frame();
    assert!(
        rig.sent().iter().all(|c| bounds(c).is_none()),
        "asked twice"
    );
}

/// The content and the overlay the view paints now, recorded.
fn painted(rig: &mut Rig) -> RecordingSurface {
    let mut surface = RecordingSurface::new();
    let mut font_cx = FontContext::new();
    let mut cache = TextCache::new();
    rig.view
        .paint_content(&mut surface, &mut font_cx, &mut cache, None);
    rig.view.paint_overlay(
        &mut surface,
        &mut font_cx,
        &mut cache,
        &FrameStats::default(),
    );
    surface
}

/// `PDF-003`: the finished file reaches the download stub once, by name and
/// bytes. The view sends no command, keeps its selection and paints the same
/// operations.
#[test]
fn a_finished_pdf_is_handed_to_the_browser_and_nothing_else() {
    let mut rig = Rig::new();
    rig.frame();
    assert!(rig.key(Key::ArrowDown));
    rig.frame();
    let _ = rig.sent();
    let selection = rig.view.state.selection.selected().every_cell();
    let active = rig.active();
    let before = painted(&mut rig);
    super::DOWNLOADS.with(|d| d.borrow_mut().clear());

    rig.answer(TrameEvent::Interop(
        ambre_bus::interop::InteropAnswer::ExportReady {
            file: ambre_bus::interop::ExportedFile {
                filename: ambre_client_core::ExportFilename::named(
                    "Sheet1",
                    ambre_client_core::ExportExtension::Pdf,
                ),
                media_type: ambre_core::MediaType::from("application/pdf"),
                data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(
                    b"%PDF-1.7".to_vec(),
                ),
            },
            report: crate::message::TrameReport::new(
                ambre_bus::interop::Direction::Export,
                ambre_bus::interop::FileFormat::Pdf,
            ),
        },
    ));

    let handed = super::DOWNLOADS.with(|d| d.borrow().clone());
    assert_eq!(handed, [("Sheet1.pdf".to_owned(), b"%PDF-1.7".to_vec())]);
    assert!(rig.sent().is_empty(), "the handoff sent a command");
    assert_eq!(rig.view.state.selection.selected().every_cell(), selection);
    assert_eq!(rig.active(), active);
    assert_eq!(painted(&mut rig).ops(), before.ops(), "the grid changed");
}

impl Rig {
    /// The point the last menu key opened the context menu at, read once.
    fn menu_opened_at(&mut self) -> Option<(f64, f64)> {
        self.view
            .menu_key_at
            .take()
            .map(|at| (f64::from(at.x.get()), f64::from(at.y.get())))
    }

    /// Where a key opens the menu beside a range (`CHROME-357`). The range
    /// starts on row `row` and ends on column `col`. The point lies past the
    /// right edge by the gap of the mockup, at the top.
    fn range_side(&self, row: u32, col: u32) -> (f64, f64) {
        let s = &self.view.state;
        let c = Pos::<Col>::new(col);
        (
            s.col_x(c).get() + s.col_width_of(c).get() + 10.0,
            s.row_y(Pos::<Row>::new(row)).get(),
        )
    }
}

/// `TRAME-UI-188`, `TRAME-UI-189`, `CHROME-357`: the context-menu key,
/// alone or with Shift, and `Shift+F10` open the cell menu beside the
/// selected range. It lies past its right edge by the gap of the mockup.
/// The selection stays, and nothing reaches the Logic thread.
/// A plain `F10`, a key under `Ctrl` and a key in an open editor stay the
/// browser's.
#[test]
fn the_menu_keys_open_the_menu_beside_the_selection() {
    use crate::ui::grid::CtxScope;
    let mut rig = Rig::new();
    rig.frame();
    let range = rig.select_range((2, 1), (4, 3));
    let _ = rig.sent();
    let corner = rig.range_side(2, 3);
    rig.view.set_ctx_scope(CtxScope::Corner);

    assert!(rig.chord(Key::ContextMenu, ModifierKeys::NONE));
    assert_eq!(rig.menu_opened_at(), Some(corner), "the context-menu key");
    assert_eq!(rig.view.menu_scope, CtxScope::Cell);
    assert!(rig.chord(Key::ContextMenu, ModifierKeys::SHIFT));
    assert_eq!(rig.menu_opened_at(), Some(corner), "Shift and the menu key");
    assert!(rig.chord(Key::F(FunctionKey::F10), ModifierKeys::SHIFT));
    assert_eq!(rig.menu_opened_at(), Some(corner), "Shift+F10");

    assert!(!rig.chord(Key::F(FunctionKey::F10), ModifierKeys::NONE));
    assert!(!rig.chord(Key::ContextMenu, ModifierKeys::PRIMARY));
    assert_eq!(rig.menu_opened_at(), None, "a plain F10 is the browser's");

    assert_eq!(rig.view.state.selection, range);
    assert!(rig.sent().is_empty(), "opening the menu writes nothing");

    // An open editor keeps the keys, and the browser opens its text menu.
    assert!(rig.key(Key::F(FunctionKey::F2)));
    assert!(rig.view.is_editing());
    assert!(!rig.chord(Key::F(FunctionKey::F10), ModifierKeys::SHIFT));
    assert_eq!(rig.menu_opened_at(), None, "the editor's key");
}

/// `TRAME-UI-188`: a key names no target, so the shape of the selection
/// picks the scope. A band of columns takes the column menu, a band of rows
/// the row menu.
#[test]
fn the_menu_key_scopes_the_menu_to_the_selection_shape() {
    use crate::ui::grid::CtxScope;
    let mut rig = Rig::new();
    rig.frame();
    let (x, y) = rig.col_header_mid(2);
    rig.click(x, y);
    assert!(rig.chord(Key::ContextMenu, ModifierKeys::NONE));
    assert_eq!(rig.view.menu_scope, CtxScope::Column);
    let (x, y) = rig.row_header_mid(5);
    rig.click(x, y);
    assert!(rig.chord(Key::ContextMenu, ModifierKeys::NONE));
    assert_eq!(rig.view.menu_scope, CtxScope::Row);
    let (x, y) = rig.cell_mid(1, 1);
    rig.click(x, y);
    assert!(rig.chord(Key::ContextMenu, ModifierKeys::NONE));
    assert_eq!(rig.view.menu_scope, CtxScope::Cell);
}

/// `TRAME-UI-189`: an active cell out of the grid area holds the menu inside
/// it. The menu sits at the edge the cell lies past, never over a header.
#[test]
fn an_active_cell_past_the_grid_holds_the_menu_inside_it() {
    let mut rig = Rig::new();
    rig.frame();
    let s = &rig.view.state;
    let (header_w, header_h) = (s.header_w().get(), s.header_h().get());
    let (right, bottom) = (s.canvas_width.get(), s.grid_bottom().get());

    rig.view.state.selection = Selection::single(at(500, 200));
    assert!(rig.chord(Key::ContextMenu, ModifierKeys::NONE));
    assert_eq!(
        rig.menu_opened_at(),
        Some((right, bottom)),
        "below and right"
    );

    rig.view.state.selection = Selection::single(at(0, 0));
    rig.view.state.top_row = Pos::<Row>::new(100);
    rig.view.state.left_col = Pos::<Col>::new(20);
    assert!(rig.chord(Key::F(FunctionKey::F10), ModifierKeys::SHIFT));
    assert_eq!(
        rig.menu_opened_at(),
        Some((header_w, header_h)),
        "above and left"
    );
}

/// `ZOOM-004`, `ZOOM-005`: the zoom chords step the grid along the one ladder
/// and return it to one. The grid and an open editor behave alike. `ZOOM-001`,
/// `ZOOM-008`: the only message a zoom sends is the cull of the new view. No
/// edit and no presence sample leaves the view.
#[test]
fn a_zoom_chord_steps_the_grid_and_sends_only_a_cull() {
    let ctrl = ModifierKeys::PRIMARY;
    let mut rig = Rig::new();
    rig.frame();
    rig.type_text("x");
    rig.frame();
    rig.view.flush_outbox();
    let _ = rig.to_logic.try_iter().count();
    assert!(rig.chord(Key::Char(KeyChar::new('=')), ctrl));
    assert_eq!(rig.view.zoom().get(), 1.1);
    assert!(rig.chord(Key::Char(KeyChar::new('-')), ctrl));
    assert!(rig.chord(Key::Char(KeyChar::new('-')), ctrl));
    assert_eq!(rig.view.zoom().get(), 0.9);
    assert!(rig.chord(Key::Char(KeyChar::new('0')), ctrl));
    assert_eq!(rig.view.zoom().get(), 1.0);
    assert!(rig.view.editor.is_some(), "a zoom closed the editor");
    rig.frame();
    rig.view.flush_outbox();
    let sent: Vec<_> = rig.to_logic.try_iter().collect();
    assert!(!sent.is_empty(), "a zoom culls the new view");
    assert!(
        sent.iter().all(|msg| matches!(
            msg,
            LogicCommand::App {
                command: TrameCommand::ScrollViewport { .. },
                ..
            }
        )),
        "a zoom sent {sent:?}"
    );
}

// -- Home regions (`ambre-spec-shell.md` section 2) ---------------------------

/// The workbook with each empty map and empty list left out. A command may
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

/// A grid view wired to a real Logic state. What the view sends runs against
/// the state, and what the state answers goes back to the view.
struct Wired {
    rig: Rig,
    state: crate::TrameState,
}

impl Wired {
    /// A sheet whose block A1:C3 holds values, with B2:C3 selected, settled.
    /// A value at J20 grows the sheet first. The lines a write forces into
    /// being stay out of the undo history by design. That is
    /// `CommitOrigin::Materialize`. A command run inside the grown sheet
    /// forces none.
    fn filled() -> Self {
        let mut state = crate::TrameState::new();
        let mut cells: Vec<_> = (0..3u32)
            .flat_map(|r| (0..3u32).map(move |c| (r, c)))
            .map(|(r, c)| {
                (
                    CellPos::new(Pos::<Row>::new(r), Pos::<Col>::new(c)),
                    format!("{}", 9 - r * 3 - c),
                )
            })
            .collect();
        cells.push((
            CellPos::new(Pos::<Row>::new(19), Pos::<Col>::new(9)),
            "end".to_owned(),
        ));
        state.handle_command(TrameCommand::SetCellsBatch { cells });
        state.handle_command(TrameCommand::CommitEdit);
        state.handle_command(TrameCommand::SetActiveCell {
            row: Pos::<Row>::new(2),
            col: COL_2,
            corner_row: ROW_1,
            corner_col: COL_1,
            extra: vec![],
            kind: crate::SelectionKind::Cells,
        });
        let mut wired = Self {
            rig: Rig::new(),
            state,
        };
        wired.rig.frame();
        wired.pump();
        wired.rig.view.state.select_rect(CellRect::spanning(
            CellPos::new(ROW_1, COL_1),
            CellPos::new(Pos::<Row>::new(2), COL_2),
        ));
        // A zoom off 100 %, so a write that reset it would show.
        let _ = wired
            .rig
            .view
            .set_zoom(ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(1.5));
        wired.rig.frame();
        wired.pump();
        wired
    }

    /// Run one command the shell sends straight to the Logic thread, then
    /// what the view sends back. True when a command emitted a CRDT delta.
    fn send(&mut self, cmd: impl Into<gestures::Gesture>) -> bool {
        let out = self.state.act(cmd);
        let wrote = out.update.is_some();
        for ev in out.display {
            self.rig.answer(ev);
        }
        self.pump() || wrote
    }

    /// Run what the view sent until it sends nothing more. True when a
    /// command the state ran emitted a CRDT delta.
    fn pump(&mut self) -> bool {
        let mut wrote = false;
        for _ in 0..8 {
            self.rig.frame();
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

/// What the shell does with `id` when no dialog, file or clipboard stands
/// between: the arms of `chrome::handler::TrameHandler::on_command` that a
/// host test can run. `None` for an id whose run waits on one of those.
fn route(wired: &mut Wired, id: ambre_core::StaticKey<ambre_core::Commands>) -> Option<bool> {
    use crate::message::StylePatch;
    use crate::ui::commands::{
        BOLD, GROUPING, INSERT_FUNCTION, ITALIC, OPEN_LINK, ZOOM_TO_SELECTION,
    };
    let of_view = [ZOOM_TO_SELECTION, INSERT_FUNCTION, OPEN_LINK].contains(&id);
    let jumps = crate::ui::block_jumps::of_command(id).is_some();
    if of_view || jumps || crate::ui::chart_commands::CHART_COMMANDS.contains(&id) {
        wired.rig.view.run_view_command(id);
        return Some(wired.pump());
    }
    let style = |patch: StylePatch| TrameCommand::SetCellStyle { patch };
    let cmd = if id == BOLD {
        style(StylePatch {
            bold: Some(ambre_core::Weight::Bold),
            ..StylePatch::default()
        })
    } else if id == ITALIC {
        style(StylePatch {
            italic: Some(ambre_core::Slant::Italic),
            ..StylePatch::default()
        })
    } else if id == GROUPING {
        // The handler sends the opposite of the grouping shown, and a cell
        // that shows none groups (`TRAME-331`).
        style(StylePatch {
            grouping: Some(crate::message::Grouping::Grouped),
            ..StylePatch::default()
        })
    } else {
        crate::ui::commands::command_to_app(id)?
    };
    Some(wired.send(cmd))
}

/// `CHROME-149`, `CHROME-172`, `CHROME-173`, `CHROME-174`: every command of
/// the table runs the way the shell runs it, against a real Logic state. A
/// command whose home is the status bar emits no delta. A command that writes
/// leaves the zoom where it was, and one undo brings the whole workbook back.
/// Undo and redo are the history itself, so the undo check skips them. The
/// ids whose run waits on a dialog, a file or the clipboard are named, so a
/// new command joins one list or the other.
#[test]
fn each_command_keeps_the_rules_of_its_home() {
    use crate::ui::commands::*;
    use ambre_commands::Home;
    let elsewhere = [
        PALETTE,
        SAVE_SEALED_FILE,
        FIND,
        REPLACE,
        // It focuses the field of the comments section (`TRAME-UI-225`).
        COMMENT,
        SORT_RANGE_MULTI,
        FILTER_COLUMN,
        ADD_SHEET,
        COPY,
        CUT,
        PASTE,
        PASTE_PLAIN,
        PASTE_VALUES,
        PASTE_FORMULAS,
        PASTE_FORMATS,
        PASTE_TURNED,
        IMPORT,
        IMPORT_CSV,
        IMPORT_XLSX,
        IMPORT_ODS,
        // Each opens a section of the panel, or asks for a name, or reads
        // the active sheet the handler holds (`TRAME-UI-234`).
        DATA_VALIDATION,
        COND_FORMAT,
        PROTECT,
        NAME_CELLS,
        REMOVE_DUPLICATES,
        SPLIT_TEXT,
        INSERT_PIVOT,
        FILTER_VIEW_SAVE,
        FILTER_VIEW_LEAVE,
        // It asks for a file, and the picture is written once it is stored
        // (`TRAME-UI-403`). The others act on a selected picture, and
        // `pictures_tests.rs` runs each of them (`TRAME-UI-411`).
        INSERT_PICTURE,
        PICTURE_FRONT,
        PICTURE_BACK,
        DUPLICATE_PICTURE,
        DELETE_PICTURE,
    ];
    let mut writers = Vec::new();
    for command in crate::ui::commands::COMMANDS {
        let mut wired = Wired::filled();
        let before = settled(wired.state.deep_value());
        let zoom = wired.rig.view.zoom();
        let Some(wrote) = route(&mut wired, command.id) else {
            assert!(
                elsewhere.contains(&command.id),
                "{:?} has no route and no named home",
                command.id
            );
            assert_ne!(command.home, Home::StatusBar, "{:?}", command.id);
            continue;
        };
        if command.home == Home::StatusBar {
            assert!(
                !wrote,
                "{:?} is homed in the status bar and wrote",
                command.id
            );
        }
        if command.id == ZOOM_TO_SELECTION {
            assert_ne!(wired.rig.view.zoom(), zoom, "the zoom route did not run");
        }
        if !wrote {
            continue;
        }
        writers.push(command.id);
        assert_eq!(
            wired.rig.view.zoom(),
            zoom,
            "{:?} wrote and moved the zoom",
            command.id
        );
        if command.id == UNDO || command.id == REDO {
            continue;
        }
        wired.send(TrameCommand::Undo);
        assert_eq!(
            settled(wired.state.deep_value()),
            before,
            "one undo does not take {:?} back whole",
            command.id
        );
    }
    for id in [
        BOLD,
        INSERT_ROW_ABOVE,
        DELETE_COLS,
        SORT_RANGE_ASC,
        FREEZE_ROWS,
        PAPER_A3,
    ] {
        assert!(writers.contains(&id), "{id:?} wrote nothing: {writers:?}");
    }
}

/// `CHROME-213`: each style patch a control of the context panel sends
/// writes. Sent from a zoom of 150 %, it keeps the selection and the zoom.
#[test]
fn a_panel_style_patch_keeps_the_selection_and_the_zoom() {
    use crate::message::{CellHAlign, StylePatch};
    let patches = [
        StylePatch {
            bg: Some(Some(ambre_core::Rgb::from_bits(0x00ff_0000))),
            ..StylePatch::default()
        },
        StylePatch {
            h_align: Some(CellHAlign::Centre),
            ..StylePatch::default()
        },
        StylePatch {
            bold: Some(ambre_core::Weight::Bold),
            ..StylePatch::default()
        },
    ];
    for patch in patches {
        let mut wired = Wired::filled();
        let zoom = wired.rig.view.zoom();
        let selection = wired.rig.view.state.selection.clone();
        let wrote = wired.send(TrameCommand::SetCellStyle {
            patch: patch.clone(),
        });
        assert!(wrote, "{patch:?} wrote nothing");
        assert_eq!(wired.rig.view.zoom(), zoom, "{patch:?} moved the zoom");
        assert_eq!(
            wired.rig.view.state.selection, selection,
            "{patch:?} moved the selection"
        );
    }
}

/// `CHROME-173`, `CHROME-174`: the clipboard entries write through a paste.
/// A paste, and a paste behind a cut, each leave the zoom where it was and
/// go back whole on one undo.
#[test]
fn a_paste_keeps_the_zoom_and_is_one_undo_item() {
    for write in [ClipboardWrite::Copy, ClipboardWrite::Cut] {
        let mut wired = Wired::filled();
        let before = settled(wired.state.deep_value());
        let zoom = wired.rig.view.zoom();
        let _ = wired.rig.view.clipboard_write(write);
        assert!(!wired.pump(), "{write:?} wrote before any paste");
        wired.rig.view.state.select_rect(CellRect::spanning(
            CellPos::new(ROW_5, COL_0),
            CellPos::new(ROW_5, COL_0),
        ));
        let text = ambre_bus::ClipboardBlob {
            text: "x".to_owned(),
            html: None,
            ambre: None,
            form: ambre_core::PasteForm::Rich,
        };
        wired.rig.view.paste_clipboard(text, PasteSource::Foreign);
        assert!(wired.pump(), "the paste behind {write:?} wrote nothing");
        assert_eq!(wired.rig.view.zoom(), zoom);
        wired.send(TrameCommand::Undo);
        assert_eq!(
            settled(wired.state.deep_value()),
            before,
            "one undo does not take the paste behind {write:?} back whole"
        );
    }
}

/// `CHROME-173`, `CHROME-174`: the entries that wait on a dialog or a file
/// write once it resolves, through the command the dialog sends. These are
/// the multi-key sort, the column filter and a replace of every match. Each
/// leaves the zoom where it was, and one undo takes it back whole. An import is one undo item
/// too (`logic::tests::group12::an_import_is_one_undo_item`). Its lines stay out
/// of the history by design, so it is not compared value for value here.
#[test]
fn a_resolved_dialog_keeps_the_zoom_and_is_one_undo_item() {
    use crate::message::{FilterKind, FilterOp, HeaderRow, SortOrder};
    let writes = [
        gestures::sort(
            CellRect::spanning(
                CellPos::new(ROW_0, COL_0),
                CellPos::new(Pos::<Row>::new(2), COL_2),
            ),
            Len::<Col>::new(0),
            SortOrder::Ascending,
            HeaderRow::Absent,
        ),
        gestures::filter(
            COL_0,
            FilterKind::Condition {
                op: FilterOp::Gt,
                value: "4".to_owned(),
            },
        ),
        TrameCommand::ReplaceAll {
            query: ambre_bus::app::find::FindText::new("9".to_owned()).map(|text| {
                ambre_bus::app::find::FindQuery::new(text, crate::FindOptions::default())
            }),
            replacement: "nine".to_owned(),
        }
        .into(),
    ];
    for write in writes {
        let name = format!("{write:?}");
        let mut wired = Wired::filled();
        let before = settled(wired.state.deep_value());
        let zoom = wired.rig.view.zoom();
        assert!(wired.send(write), "{name} wrote nothing");
        assert_eq!(wired.rig.view.zoom(), zoom, "{name} moved the zoom");
        wired.send(TrameCommand::Undo);
        assert_eq!(
            settled(wired.state.deep_value()),
            before,
            "one undo does not take {name} back whole"
        );
    }
}

/// `CHROME-174`: a CSV import, served with the converter linked in place as
/// the Logic thread serves it, writes and leaves the zoom where it was.
#[test]
fn an_import_keeps_the_zoom() {
    let mut wired = Wired::filled();
    let zoom = wired.rig.view.zoom();
    let converter = ambre_convert::Converter::load(
        ambre_core::ConverterFamily::Tables,
        &ambre_core::Payload::new(Vec::new()),
    )
    .expect("the host links the engine");
    let out = wired.state.convert_in_place(
        TrameCommand::import_csv(crate::message::CsvImport {
            data: b"1,2\n3,4\n".to_vec().into(),
            delimiter: None,
            header: crate::message::HeaderRow::Absent,
            target_sheet_id: None,
            start_row: Pos::<ambre_bus::Row>::ZERO,
            start_col: Pos::<ambre_bus::Col>::ZERO,
        }),
        &converter,
    );
    assert!(out.update.is_some(), "the import wrote nothing");
    for ev in out.display {
        wired.rig.answer(ev);
    }
    wired.pump();
    assert_eq!(wired.rig.view.zoom(), zoom, "the import moved the zoom");
}

impl Rig {
    /// Press and release the primary button at `(x, y)` with the primary
    /// modifier held: `Ctrl`, or `Cmd` on a Mac.
    fn primary_click(&mut self, x: f64, y: f64) {
        let _ = self.view.handle_input(&InputEvent::PointerDown {
            at: pointer(x, y),
            button: PointerButton::Primary,
            mods: ModifierKeys::PRIMARY,
        });
        let _ = self.view.handle_input(&InputEvent::PointerUp {
            at: pointer(x, y),
            button: PointerButton::Primary,
            mods: ModifierKeys::PRIMARY,
        });
    }

    /// The addresses the view handed the shell since the last call.
    fn followed(&self) -> Vec<ambre_core::LinkUrl> {
        super::link::FOLLOWED.with(|followed| std::mem::take(&mut *followed.borrow_mut()))
    }
}

/// `TRAME-UI-217`, `TRAME-UI-220`: a press with the modifier on a cell that
/// shows a web address hands that address to the shell. The selection stays
/// as it was, and nothing reaches the Logic thread.
#[test]
fn a_press_with_the_modifier_on_a_link_hands_its_address_over_and_moves_nothing() {
    let mut rig = Rig::new();
    rig.frame();
    let _ = rig.sent();
    let _ = rig.followed();
    rig.store((2, 1), "https://ambre.dev/a", " https://ambre.dev/a ");
    let before = rig.view.state.selection.clone();
    let (x, y) = rig.cell_mid(2, 1);
    rig.primary_click(x, y);
    assert_eq!(
        rig.followed(),
        vec![ambre_core::LinkUrl::from("https://ambre.dev/a")]
    );
    assert_eq!(rig.view.state.selection, before);
    rig.frame();
    assert!(!writes(&rig.sent()));
}

/// `TRAME-UI-219`: a cell that shows no web address follows nothing, so the
/// modifier adds it as a second rectangle, as it adds any cell.
#[test]
fn a_press_with_the_modifier_on_a_cell_that_is_no_link_adds_it() {
    let mut rig = Rig::new();
    rig.frame();
    let _ = rig.followed();
    for (col, shown) in [
        (1, "javascript:alert(1)"),
        (2, "ambre.dev"),
        (3, "https://a b"),
    ] {
        rig.store((2, col), shown, shown);
        let (x, y) = rig.cell_mid(2, col);
        rig.primary_click(x, y);
        assert!(
            rig.view
                .state
                .selection
                .contains(CellPos::new(Pos::new(2), Pos::new(col))),
            "{shown}"
        );
    }
    assert!(rig.view.state.selection.is_multi());
    assert!(rig.followed().is_empty());
}

/// `TRAME-UI-218`: the pointer shows the link cursor over a link cell, a
/// covered cell of a merged link included. Any other cell shows the default
/// cursor.
#[test]
fn the_pointer_shows_the_link_cursor_over_a_link_alone() {
    let mut rig = Rig::new();
    rig.frame();
    rig.store((1, 1), "https://ambre.dev", "https://ambre.dev");
    rig.store((1, 3), "plain", "plain");
    let hover = |rig: &mut Rig, (row, col): (u32, u32)| {
        let (x, y) = rig.cell_mid(row, col);
        let _ = rig
            .view
            .handle_input(&InputEvent::PointerMove { at: pointer(x, y) });
        rig.view.hover_cursor
    };
    assert_eq!(hover(&mut rig, (1, 1)), GridCursor::Pointer);
    assert_eq!(hover(&mut rig, (1, 3)), GridCursor::Unset);
    if let Some(master) = rig
        .view
        .state
        .cell_cache
        .get_mut(&CellPos::new(Pos::new(1), Pos::new(1)))
    {
        master.merge_span = Some(span(1, 2));
    }
    rig.store((1, 2), "", "");
    assert_eq!(hover(&mut rig, (1, 2)), GridCursor::Pointer);
}

/// `TRAME-UI-217`, `TRAME-UI-228`: a cell that stores a link follows it,
/// whatever its text shows. The menu entry follows the link of the active
/// cell, as the press with the modifier does, and the menu offers what the
/// link allows.
#[test]
fn a_stored_link_follows_from_the_press_and_from_the_menu() {
    use crate::ui::grid::MenuLink;
    let mut rig = Rig::new();
    rig.frame();
    let _ = rig.followed();
    let stored = ambre_core::LinkUrl::from("https://ambre.dev/report");
    rig.store((2, 1), "Q3 report", "Q3 report");
    if let Some(cell) = rig
        .view
        .state
        .cell_cache
        .get_mut(&CellPos::new(Pos::new(2), Pos::new(1)))
    {
        cell.link = Some(stored.clone());
    }
    let (x, y) = rig.cell_mid(2, 1);
    rig.primary_click(x, y);
    assert_eq!(rig.followed(), vec![stored.clone()]);
    rig.view.select_cell(CellPos::new(Pos::new(2), Pos::new(1)));
    assert_eq!(rig.view.menu_link(), MenuLink::Stored);
    rig.view.run_view_command(crate::ui::commands::OPEN_LINK);
    assert_eq!(rig.followed(), vec![stored]);
    // A cell whose text alone is a web address opens and removes nothing.
    rig.store((3, 1), "https://ambre.dev", "https://ambre.dev");
    rig.view.select_cell(CellPos::new(Pos::new(3), Pos::new(1)));
    assert_eq!(rig.view.menu_link(), MenuLink::Shown);
    // A stored address the host opens not is only removed.
    rig.store((4, 1), "mail", "mail");
    if let Some(cell) = rig
        .view
        .state
        .cell_cache
        .get_mut(&CellPos::new(Pos::new(4), Pos::new(1)))
    {
        cell.link = Some(ambre_core::LinkUrl::from("mailto:a@b.c"));
    }
    rig.view.select_cell(CellPos::new(Pos::new(4), Pos::new(1)));
    assert_eq!(rig.view.menu_link(), MenuLink::Unopenable);
    rig.view.run_view_command(crate::ui::commands::OPEN_LINK);
    assert!(rig.followed().is_empty());
    rig.view.select_cell(CellPos::new(Pos::new(5), Pos::new(1)));
    assert_eq!(rig.view.menu_link(), MenuLink::None);
}

/// The `StyleApplied` answer for a plain active cell, with or without a list.
fn style_with_list(list: crate::message::ListArrow) -> TrameEvent {
    TrameEvent::StyleApplied {
        style: crate::message::CellStyle::default(),
        bold: ambre_core::Weight::Regular,
        italic: ambre_core::Slant::Upright,
        merged: crate::message::Merge::Single,
        numeric: crate::message::CellValueKind::Text,
        link: None,
        list,
    }
}

/// `TRAME-UI-246`, `TRAME-UI-247`, `TRAME-UI-250`: a list rule over the active cell draws an
/// arrow at its right edge. A press of the arrow, or Alt+Down, raises the
/// dropdown at the bottom-left corner of the cell and keeps the selection.
/// Without a list, Alt+Down moves down as a plain Down does.
#[test]
fn the_arrow_of_a_list_cell_opens_its_values() {
    let mut rig = Rig::new();
    rig.frame();
    rig.view.select_cell(at(2, 1));
    assert!(
        rig.view.state.list_button_rect().is_none(),
        "no rule, no arrow"
    );
    assert!(rig.chord(Key::ArrowDown, ModifierKeys::ALT));
    assert_eq!(rig.active(), (3, 1), "Alt+Down moves without a list");
    assert!(rig.list_open.take().is_none());

    rig.view.select_cell(at(2, 1));
    rig.answer(style_with_list(crate::message::ListArrow::Shown));
    let cell = rig
        .view
        .state
        .cell_pixel_rect(at(2, 1))
        .expect("B3 is in view");
    let arrow = rig.view.state.list_button_rect().expect("the arrow shows");
    assert!(
        arrow.x1 <= cell.x1 && arrow.x0 > cell.center().x,
        "at the right edge"
    );
    assert!(arrow.y0 >= cell.y0 && arrow.y1 <= cell.y1);
    let corner = view_point(ambre_draw::Point::new(cell.x0, cell.y1));

    let _ = rig.sent();
    assert!(rig.chord(Key::ArrowDown, ModifierKeys::ALT));
    assert_eq!(rig.active(), (2, 1), "the selection stays");
    assert_eq!(rig.list_open.take(), Some(corner));
    assert!(!writes(&rig.sent()), "opening writes nothing");

    let (x, y) = (arrow.center().x, arrow.center().y);
    let _ = rig.view.handle_input(&InputEvent::PointerDown {
        at: pointer(x, y),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    });
    assert_eq!(rig.active(), (2, 1));
    assert_eq!(rig.list_open.take(), Some(corner));

    rig.answer(style_with_list(crate::message::ListArrow::Hidden));
    assert!(
        rig.view.state.list_button_rect().is_none(),
        "the arrow goes"
    );
}

/// What each key and each press of the grid does.
#[cfg(test)]
#[path = "entry_tests.rs"]
mod entries;

/// Every write of the workbook against a full refresh of the view.
#[cfg(test)]
#[path = "view_refresh_tests.rs"]
mod refresh;

/// The lines a peer moves while a command or an answer is on its way.
#[cfg(test)]
#[path = "moved_lines_tests.rs"]
mod moved_lines;

/// Each act of a user beside the control that takes it back.
#[cfg(test)]
#[path = "opposites_tests.rs"]
mod opposites;

/// An editor that opens on a text the cell no longer holds.
#[cfg(test)]
#[path = "stale_seed_tests.rs"]
mod stale_seed;

/// The cell and the text of each `CommitCellEdit` in `sent`, in order.
fn landed(sent: &[TrameCommand]) -> Vec<((u32, u32), &str)> {
    let mut opened = crate::logic::hash::HashMap::default();
    sent.iter()
        .filter_map(|c| match c {
            TrameCommand::BeginCellEdit {
                session, row, col, ..
            } => {
                opened.insert(*session, (row.get(), col.get()));
                None
            }
            TrameCommand::CommitCellEdit { session, text } => {
                opened.get(session).map(|at| (*at, text.as_str()))
            }
            _ => None,
        })
        .collect()
}

/// Whether a frame ran between the typing in the bar and what follows.
#[derive(Debug, Clone, Copy)]
enum Session {
    /// None ran: the grid knows nothing of the text yet.
    Unopened,
    /// One ran on a part of the text: the editor is open, and behind the bar.
    Behind,
}

/// A grid whose bar holds `=A1`, typed over the empty cell `A1`.
fn typed_in_the_bar(session: Session) -> Rig {
    let mut rig = Rig::new();
    rig.frame();
    rig.sent();
    rig.view.formula.focused = BarFocus::Focused;
    if matches!(session, Session::Behind) {
        rig.view.formula.text = "=A".to_owned();
        rig.frame();
    }
    rig.view.formula.text = "=A1".to_owned();
    rig
}

/// `TRAME-UI-278`: the frame that reads the bar is held back, and an input of
/// the grid comes first. The commit still writes the cell the bar was on, and
/// the input acts on the cell the commit moved to.
#[test]
fn an_input_before_the_frame_follows_the_commit_of_the_bar() {
    type Press = fn(&mut Rig);
    let inputs: [(&str, Press, (u32, u32)); 5] = [
        (
            "Down",
            |r| {
                let _ = r.key(Key::ArrowDown);
            },
            (1, 0),
        ),
        (
            "Ctrl+Home",
            |r| {
                let _ = r.chord(Key::Home, ModifierKeys::PRIMARY);
            },
            (0, 0),
        ),
        (
            "Escape",
            |r| {
                let _ = r.key(Key::Escape);
            },
            (0, 0),
        ),
        (
            "a text",
            |r| {
                let _ = r.type_text("z");
            },
            (0, 0),
        ),
        ("a press", |r| r.click(220.0, 160.0), (5, 1)),
    ];
    for session in [Session::Unopened, Session::Behind] {
        for (dir, step) in [
            (CommitDirection::Down, (1, 0)),
            (CommitDirection::Right, (0, 1)),
        ] {
            for (name, press, moved) in inputs {
                let mut rig = typed_in_the_bar(session);
                rig.view.formula.action = Some(FormulaAction::Commit(dir));
                rig.view.formula.focused = BarFocus::Blurred;
                press(&mut rig);
                rig.frame();
                rig.frame();
                let sent = rig.sent();
                let case = format!("{name} after {dir:?}, {session:?}");
                assert_eq!(landed(&sent), [((0, 0), "=A1")], "{case}");
                let wanted = match name {
                    "Ctrl+Home" | "a press" => moved,
                    _ => (step.0 + moved.0, step.1 + moved.1),
                };
                assert_eq!(rig.active(), wanted, "{case}");
            }
        }
    }
}

/// `TRAME-UI-278`: `Escape` in the bar cancels the edit whatever the grid
/// hears before the frame.
#[test]
fn an_input_before_the_frame_follows_the_cancel_of_the_bar() {
    for session in [Session::Unopened, Session::Behind] {
        let mut rig = typed_in_the_bar(session);
        rig.view.formula.action = Some(FormulaAction::Cancel);
        rig.view.formula.focused = BarFocus::Blurred;
        rig.key(Key::ArrowDown);
        rig.frame();
        rig.frame();
        let sent = rig.sent();
        assert!(!writes(&sent), "{session:?} sent {sent:?}");
        assert_eq!(rig.active(), (1, 0), "{session:?}");
    }
}

/// `TRAME-UI-278`: a press on another cell commits the text of the bar to the
/// cell it was typed for. The bar may lose the focus first.
#[test]
fn a_press_before_the_frame_commits_the_text_of_the_bar() {
    for session in [Session::Unopened, Session::Behind] {
        for focused in [BarFocus::Focused, BarFocus::Blurred] {
            let mut rig = typed_in_the_bar(session);
            rig.view.formula.focused = focused;
            rig.click(220.0, 160.0);
            rig.view.formula.focused = BarFocus::Blurred;
            rig.frame();
            rig.frame();
            let sent = rig.sent();
            assert_eq!(landed(&sent), [((0, 0), "=A1")], "{session:?}, {focused:?}");
            assert_eq!(rig.active(), (5, 1), "{session:?}, {focused:?}");
        }
    }
}

/// `TRAME-UI-278`: the bar loses the focus with no input of the grid, before
/// the frame that reads its text. The text stays, in an open session.
#[test]
fn a_text_of_the_bar_outlives_its_focus() {
    let mut rig = typed_in_the_bar(Session::Unopened);
    rig.view.formula.focused = BarFocus::Blurred;
    rig.frame();
    rig.frame();
    assert_eq!(rig.view.formula.text, "=A1");
    assert_eq!(
        rig.view.editor.as_ref().map(|e| e.text()).as_deref(),
        Some("=A1")
    );
}

/// `TRAME-UI-278`: the page shows another document before the frame. The
/// commit goes to the document the bar was on.
#[test]
fn a_commit_of_the_bar_stays_in_its_document() {
    for session in [Session::Unopened, Session::Behind] {
        let mut rig = typed_in_the_bar(session);
        let before = rig.view.document_id;
        rig.view.formula.action = Some(FormulaAction::Commit(CommitDirection::Down));
        rig.view.set_document(Id::<Document>::mint());
        rig.view.formula.focused = BarFocus::Blurred;
        rig.frame();
        rig.view.flush_outbox();
        let homes: Vec<Id<Document>> = rig
            .to_logic
            .try_iter()
            .filter_map(|msg| match msg {
                LogicCommand::App {
                    document_id,
                    command: TrameCommand::CommitCellEdit { .. },
                } => Some(document_id),
                _ => None,
            })
            .collect();
        assert_eq!(homes, [before], "{session:?}");
        assert!(rig.view.editor.is_none(), "{session:?}");
    }
}

/// `TRAME-UI-046`: the pointer moved over a header tints it, on each strip.
/// The header of the active column, the corner left behind and the cells take
/// no tint.
#[test]
fn a_header_under_the_pointer_takes_its_tint() {
    let mut rig = Rig::new();
    rig.frame();
    let hover = rig.theme.get().palette().header_hover;
    let column = rig.view.state.col_x(Pos::<Col>::new(2)).get() + 30.0;
    let row = rig.view.state.row_y(Pos::<Row>::new(3)).get() + 13.0;
    let active = rig.view.state.col_x(Pos::<Col>::new(0)).get() + 30.0;
    for (at, tints, what) in [
        ((column, 13.0), 1, "a column"),
        ((10.0, row), 1, "a row"),
        ((active, 13.0), 0, "the active column"),
        ((column, row), 0, "a cell"),
    ] {
        let _ = rig.view.handle_input(&InputEvent::PointerMove {
            at: pointer(at.0, at.1),
        });
        let drawn = painted(&mut rig)
            .count(|op| matches!(op, ambre_draw::testing::DrawOp::FillRect { color, .. } if *color == hover))
            .get();
        assert_eq!(drawn, tints, "{what}");
    }
}

/// What a chart hides of the cells, and where a new one stands.
#[cfg(test)]
#[path = "covering_tests.rs"]
mod covering;

/// What each press and each key does to a chart over the cells.
#[cfg(test)]
#[path = "floating_tests.rs"]
mod floating;

/// What the panel of a chart asks for, and what the sheet makes of it.
#[cfg(test)]
#[path = "chart_panel_tests.rs"]
mod chart_panel;

/// The cells an open formula reads, picked on the grid.
#[cfg(test)]
#[path = "picking_tests.rs"]
mod picking;

/// The functions offered to a name being typed.
#[cfg(test)]
#[path = "offering_tests.rs"]
mod offering;
