//! What each press and each key does to a chart over the cells, from the event
//! the host sends to the document.

use super::*;
use crate::message::{FloatingView, FloatingWrite};
use crate::ui::commands as cmd;
use crate::ui::floating::Grip;
use ambre_core::{Commands, StaticKey};
use ambre_draw::testing::DrawOp;

/// Where an object stands on the sheet: x, y, width, height.
type Stand = (f64, f64, f64, f64);

impl Wired {
    /// The sheet of [`Self::filled`] with a chart of B2:C3, made as the
    /// creation bar makes it.
    fn charted() -> Self {
        let mut wired = Self::filled();
        wired.run(cmd::INSERT_CHART);
        wired
    }

    /// Run a command of the chrome, as the view reads it at its next frame.
    fn run(&mut self, id: StaticKey<Commands>) {
        self.rig.view.run_view_command(id);
        self.pump();
    }

    fn charts(&self) -> Vec<FloatingView> {
        self.rig.view.state.floating.all().cloned().collect()
    }

    fn selected(&self) -> Option<FloatingView> {
        self.rig.view.state.floating.selected().cloned()
    }

    /// Where the selected chart stands on the sheet.
    fn stand(&self) -> Stand {
        let view = self.selected().expect("a chart is selected");
        let rect = self.rig.view.state.floating_rect(&view);
        (rect.x0, rect.y0, rect.width(), rect.height())
    }

    /// The point of the canvas on `grip` of the selected chart.
    fn on(&self, grip: Grip) -> (f64, f64) {
        let state = &self.rig.view.state;
        let view = self.selected().expect("a chart is selected");
        let at = Pane::SCROLLED.camera(state) * grip.on(state.floating_rect(&view));
        (at.x, at.y)
    }

    /// Press on `grip` of the selected chart, drag by `(dx, dy)` of the
    /// canvas and let go.
    fn drag(&mut self, grip: Grip, (dx, dy): (f64, f64), mods: Flags<ModifierKeys>) {
        let (x, y) = self.on(grip);
        let button = PointerButton::Primary;
        let to = pointer(x + dx, y + dy);
        for ev in [
            InputEvent::PointerDown {
                at: pointer(x, y),
                button,
                mods,
            },
            InputEvent::PointerMove { at: to },
            InputEvent::PointerUp {
                at: to,
                button,
                mods,
            },
        ] {
            assert!(self.rig.view.handle_input(&ev).is_yes());
        }
    }

    fn press(&mut self, key: Key, mods: Flags<ModifierKeys>) {
        assert!(self.rig.chord(key, mods), "{key:?} is the chart's");
        self.pump();
    }
}

use crate::ui::renderer::Pane;

/// Whether two boxes are the same, to the rounding of a document length.
fn same(a: Stand, b: Stand) -> bool {
    [a.0 - b.0, a.1 - b.1, a.2 - b.2, a.3 - b.3]
        .iter()
        .all(|gap| gap.abs() < 0.01)
}

/// What a canvas distance is on a sheet at 150 %.
const ZOOMED: f64 = 1.5;

/// `TRAME-UI-334`: the command of the creation bar makes a chart at once,
/// beside the cells it reads and inside the view, and selects it.
#[test]
fn insert_a_chart_makes_one_of_the_selection() {
    let mut wired = Wired::filled();
    let whole = ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(1.0);
    assert!(wired.rig.view.set_zoom(whole));
    wired.run(cmd::INSERT_CHART);
    let chart = wired.selected().expect("the new chart is selected");
    let crate::message::FloatingBody::Chart(body) = &chart.body else {
        panic!("a chart");
    };
    let source = body.source.as_ref().expect("a source");
    assert_eq!(source.source.range, rect(1, 1, 2, 2));
    let state = &wired.rig.view.state;
    let shown = Pane::SCROLLED.region(state);
    let at = state.floating_rect(&chart);
    assert_eq!(shown.union(at), shown, "the chart stands inside the view");
    let cells = state.range_pixel_rect(rect(1, 1, 2, 2)).expect("in view");
    let at = Pane::SCROLLED.camera(state).transform_rect_bbox(at);
    assert!(at.x0 > cells.x1, "beside the cells it reads");
}

/// `TRAME-UI-334`: a lone cell charts the block of cells around it. A blank
/// cell beside the block, where Tab or Enter leaves the user, charts the block
/// alone.
#[test]
fn a_lone_cell_charts_its_block() {
    for (row, col) in [(1, 1), (2, 3), (3, 1)] {
        let mut wired = Wired::filled();
        let (x, y) = wired.rig.cell_mid(row, col);
        wired.rig.click(x, y);
        wired.pump();
        wired.run(cmd::INSERT_CHART);
        let crate::message::FloatingBody::Chart(body) = wired.selected().expect("a chart").body
        else {
            panic!("a chart");
        };
        let source = body.source.expect("a source");
        assert_eq!(source.source.range, rect(0, 0, 2, 2), "from {row}, {col}");
    }
}

/// `TRAME-UI-335`: a press selects the chart under it, and a press on a cell
/// leaves it. The selection of the cells waits behind.
#[test]
fn a_press_selects_the_chart_and_a_press_on_a_cell_leaves_it() {
    let mut wired = Wired::charted();
    let (x, y) = wired.on(Grip::BODY);
    assert!(wired.rig.key(Key::Escape));
    assert!(wired.selected().is_none(), "Escape leaves the chart");
    let cells = wired.rig.view.state.selection.selected().every_cell();
    wired.rig.click(x, y);
    assert!(wired.selected().is_some());
    assert_eq!(
        wired.rig.view.state.selection.selected().every_cell(),
        cells
    );
    assert_eq!(wired.charts().len(), 1, "a click writes nothing");
    let (x, y) = wired.rig.cell_mid(0, 0);
    wired.rig.click(x, y);
    assert!(wired.selected().is_none());
    assert_eq!(wired.rig.view.state.active_cell(), CellPos::ORIGIN);
}

/// `TRAME-UI-335`: while a chart is selected, no key writes in a cell.
#[test]
fn a_key_over_a_chart_reaches_no_cell() {
    let mut wired = Wired::charted();
    let cells = |wired: &Wired| {
        wired
            .rig
            .view
            .state
            .cell_cache
            .get(&at(1, 1))
            .map(|c| c.text.clone())
    };
    let before = cells(&wired);
    assert!(wired.rig.type_text("7"));
    assert!(wired.rig.key(Key::Enter));
    assert!(wired.rig.key(Key::F(FunctionKey::F2)));
    let cut = wired.rig.view.clipboard_write(ClipboardWrite::Cut);
    assert!(matches!(cut, ambre_bus::CopyOutcome::Nothing));
    assert!(!wired.pump(), "nothing is written");
    assert!(!wired.rig.view.is_editing());
    assert_eq!(cells(&wired), before);
}

/// `TRAME-UI-335`: the secondary button selects the chart and opens the menu
/// of the chart, whose entries act on it.
#[test]
fn the_menu_of_a_chart_acts_on_it() {
    let mut wired = Wired::charted();
    let (x, y) = wired.on(Grip::BODY);
    wired.rig.key(Key::Escape);
    wired.rig.right_click(x, y);
    assert_eq!(wired.rig.view.menu_scope, crate::ui::grid::CtxScope::Chart);
    let first = wired.selected().expect("selected").id;
    let menu = cmd::context_layout(
        crate::ui::grid::CtxScope::Chart,
        cmd::SheetFilter::Unfiltered,
        crate::ui::grid::MenuLink::None,
        crate::message::Merge::Single,
    );
    let ids: Vec<_> = cmd::CHART_MENU
        .iter()
        .map(|&id| cmd::MenuRow::Command(id))
        .collect();
    assert_eq!(menu, ids);
    wired.run(cmd::DUPLICATE_CHART);
    let copy = wired.selected().expect("the copy is selected").id;
    assert_ne!(copy, first);
    let order = |wired: &Wired| -> Vec<_> { wired.charts().into_iter().map(|c| c.id).collect() };
    assert_eq!(order(&wired), [first.clone(), copy.clone()]);
    wired.run(cmd::CHART_BACK);
    assert_eq!(order(&wired), [copy.clone(), first.clone()]);
    wired.run(cmd::CHART_FRONT);
    assert_eq!(order(&wired), [first.clone(), copy]);
    wired.run(cmd::DELETE_CHART);
    assert_eq!(order(&wired), [first]);
}

/// `TRAME-UI-323`: a drag moves the chart as one step of the history, and a
/// drag back returns it.
#[test]
fn a_drag_moves_a_chart_and_a_drag_back_returns_it() {
    let mut wired = Wired::charted();
    let start = wired.stand();
    wired.drag(Grip::BODY, (-90.0, 60.0), ModifierKeys::NONE);
    let moved = (
        start.0 - 90.0 / ZOOMED,
        start.1 + 60.0 / ZOOMED,
        start.2,
        start.3,
    );
    assert!(same(wired.stand(), moved), "it stays before the answer");
    wired.pump();
    assert!(
        same(wired.stand(), moved),
        "and after it: {:?}",
        wired.stand()
    );
    wired.drag(Grip::BODY, (90.0, -60.0), ModifierKeys::NONE);
    wired.pump();
    assert!(same(wired.stand(), start));
    wired.send(TrameCommand::Undo);
    assert!(same(wired.stand(), moved), "one drag is one step");
}

/// `TRAME-UI-324`: a handle resizes the chart, and Shift at the release
/// keeps its shape.
#[test]
fn a_handle_resizes_a_chart_and_back() {
    let mut wired = Wired::charted();
    let start = wired.stand();
    let foot = Grip::HANDLES[4];
    wired.drag(foot, (-150.0, -30.0), ModifierKeys::NONE);
    wired.pump();
    let small = (start.0, start.1, start.2 - 100.0, start.3 - 20.0);
    assert!(same(wired.stand(), small), "{:?}", wired.stand());
    wired.drag(foot, (150.0, 30.0), ModifierKeys::NONE);
    wired.pump();
    assert!(same(wired.stand(), start));
    wired.drag(foot, (-150.0, -3.0), ModifierKeys::SHIFT);
    wired.pump();
    let (.., width, height) = wired.stand();
    assert!((width / height - start.2 / start.3).abs() < 1e-3);
}

/// `TRAME-UI-323`: Escape during a drag leaves the chart where it stood.
#[test]
fn escape_drops_a_drag() {
    let mut wired = Wired::charted();
    let start = wired.stand();
    let (x, y) = wired.on(Grip::BODY);
    let _ = wired.rig.view.handle_input(&InputEvent::PointerDown {
        at: pointer(x, y),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    });
    let to = pointer(x + 50.0, y);
    let _ = wired
        .rig
        .view
        .handle_input(&InputEvent::PointerMove { at: to });
    assert!(!same(wired.stand(), start));
    assert!(wired.rig.key(Key::Escape));
    assert!(same(wired.stand(), start));
    assert!(!wired.pump());
}

/// `TRAME-UI-325`: the arrows nudge the chart, Tab goes through the charts,
/// and Delete takes the selected one away.
#[test]
fn the_keys_of_a_chart() {
    let mut wired = Wired::charted();
    let start = wired.stand();
    wired.press(Key::ArrowDown, ModifierKeys::NONE);
    wired.press(Key::ArrowRight, ModifierKeys::SHIFT);
    let moved = (start.0 + 10.0, start.1 + 1.0, start.2, start.3);
    assert!(same(wired.stand(), moved), "{:?}", wired.stand());
    wired.press(Key::ArrowUp, ModifierKeys::NONE);
    wired.press(Key::ArrowLeft, ModifierKeys::SHIFT);
    assert!(same(wired.stand(), start));

    let first = wired.selected().expect("a chart").id;
    wired.run(cmd::DUPLICATE_CHART);
    let second = wired.selected().expect("its copy").id;
    for (mods, expected) in [
        (ModifierKeys::NONE, &first),
        (ModifierKeys::NONE, &second),
        (ModifierKeys::SHIFT, &first),
        (ModifierKeys::SHIFT, &second),
    ] {
        wired.press(Key::Tab, mods);
        assert_eq!(&wired.selected().expect("a chart").id, expected);
    }
    wired.press(Key::Delete, ModifierKeys::NONE);
    assert!(wired.selected().is_none());
    assert_eq!(wired.charts().len(), 1);
    wired.send(TrameCommand::Undo);
    assert_eq!(wired.charts().len(), 2);
}

/// `TRAME-UI-325`: a command of the palette selects a chart with no pointer.
#[test]
fn the_palette_selects_the_next_chart() {
    let mut wired = Wired::charted();
    wired.rig.key(Key::Escape);
    wired.run(cmd::NEXT_CHART);
    assert!(wired.selected().is_some());
}

/// `TRAME-UI-359`: a chart a key or the palette selects comes into view.
#[test]
fn a_chart_selected_out_of_view_comes_into_it() {
    let mut wired = Wired::charted();
    let shows = |wired: &Wired| {
        let state = &wired.rig.view.state;
        let view = wired.selected().expect("a chart is selected");
        let whole = Pane::SCROLLED.region(state);
        whole.union(state.floating_rect(&view)) == whole
    };
    assert!(shows(&wired));
    for tabbed in [false, true] {
        wired.rig.key(Key::Escape);
        let far = CellRect::cell(CellPos::new(Pos::new(400), Pos::new(40)));
        wired.rig.view.state.scroll_to_rect(far);
        if tabbed {
            // The one chart is the next of itself, so the key alone scrolls.
            wired.run(cmd::NEXT_CHART);
            wired.rig.view.state.scroll_to_rect(far);
            assert!(!shows(&wired));
            wired.press(Key::Tab, ModifierKeys::NONE);
        } else {
            wired.run(cmd::NEXT_CHART);
        }
        assert!(shows(&wired), "tabbed: {tabbed}");
    }
}

/// `TRAME-UI-322`: a finger moves the chart a tap selected, and scrolls the
/// sheet anywhere else.
#[test]
fn a_finger_moves_the_selected_chart() {
    let mut wired = Wired::charted();
    let start = wired.stand();
    let (x, y) = wired.on(Grip::BODY);
    let now = |ms: f64| Instant::<PageLoad>::new(ms);
    let swipe = |wired: &mut Wired| {
        let view = &mut wired.rig.view;
        view.touch_down(pointer(x, y), now(0.0));
        view.touch_move(pointer(x, y - 60.0), now(40.0));
        view.touch_move(pointer(x, y - 90.0), now(80.0));
        view.touch_up(now(400.0));
        wired.pump();
    };
    swipe(&mut wired);
    let moved = (
        start.0,
        (start.1 - 90.0 / ZOOMED).max(0.0),
        start.2,
        start.3,
    );
    assert!(same(wired.stand(), moved), "{:?}", wired.stand());
    assert_eq!(wired.rig.view.state.top_row, Pos::<Row>::ZERO);

    wired.rig.key(Key::Escape);
    let place = wired.charts()[0].place;
    swipe(&mut wired);
    assert_eq!(wired.charts()[0].place, place, "a scroll moves no chart");
    assert!(wired.rig.view.state.top_row > Pos::<Row>::ZERO);
}

/// `TRAME-UI-326`: a write the Logic thread refuses puts the chart back.
#[test]
fn a_refused_move_puts_the_chart_back() {
    let mut wired = Wired::charted();
    let start = wired.stand();
    wired.drag(Grip::BODY, (0.0, 60.0), ModifierKeys::NONE);
    assert!(!same(wired.stand(), start));
    let sent = wired.rig.sent();
    assert!(matches!(
        sent.as_slice(),
        [TrameCommand::Floating {
            write: FloatingWrite::Place { .. },
            ..
        }]
    ));
    wired.rig.answer(TrameEvent::Error {
        refusal: crate::message::TrameRefusal::FontSizeOutOfRange,
    });
    assert!(same(wired.stand(), start));
}

/// `TRAME-UI-021`, `TRAME-UI-140`: a chart draws inside its own box and
/// inside the grid, under two clips.
/// `TRAME-UI-327`: its selection tints the cells it reads, and the cells show
/// no selection of their own.
#[test]
fn a_chart_draws_in_its_box_and_tints_its_cells() {
    let mut wired = Wired::charted();
    let paint = |wired: &mut Wired| {
        let rig = &mut wired.rig;
        let mut content = RecordingSurface::new();
        rig.view
            .paint_content(&mut content, &mut rig.font_cx, &mut rig.cache, None);
        let mut overlay = RecordingSurface::new();
        rig.view.paint_overlay(
            &mut overlay,
            &mut rig.font_cx,
            &mut rig.cache,
            &FrameStats::default(),
        );
        assert!(content.clips_balanced() && content.transforms_balanced());
        assert!(overlay.clips_balanced() && overlay.transforms_balanced());
        (content, overlay)
    };
    let (content, overlay) = paint(&mut wired);
    let (_, _, width, height) = wired.stand();
    let own = Rect::new(0.0, 0.0, width, height);
    assert!(content.clip_rects().contains(&own));
    let range = wired.rig.view.state.range_pixel_rect(rect(1, 1, 2, 2));
    let fills = |surface: &RecordingSurface| {
        surface
            .ops()
            .iter()
            .any(|op| matches!(op, DrawOp::FillRect { rect, .. } if Some(*rect) == range))
    };
    let outlined = |surface: &RecordingSurface| {
        surface
            .ops()
            .iter()
            .any(|op| matches!(op, DrawOp::StrokeRect { rect, .. } if Some(*rect) == range))
    };
    assert!(fills(&overlay) && !outlined(&overlay));
    wired.rig.key(Key::Escape);
    let (_, overlay) = paint(&mut wired);
    assert!(outlined(&overlay), "the cells show their selection again");
}

/// `CHART-027`: a reader hears the kind, the size and the two ends of a
/// chart. `CHART-028`: the words of the user take the place of that text.
#[test]
fn a_chart_is_spoken_and_the_user_may_say_it_better() {
    let mut wired = Wired::charted();
    let chart = wired.selected().expect("a chart");
    assert_eq!(
        crate::ui::floating::spoken(&chart),
        "Chart, Scatter. Series: 1. Points: 2. Highest: C: 4. Lowest: C: 1."
    );
    let sheet_id = wired.rig.view.state.active_sheet.clone();
    wired.send(TrameCommand::Floating {
        sheet_id,
        write: FloatingWrite::Describe {
            id: chart.id,
            text: "The sales fall.".to_owned(),
        },
    });
    let chart = wired.selected().expect("a chart");
    assert_eq!(crate::ui::floating::spoken(&chart), "The sales fall.");
}
