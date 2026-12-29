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
    pub(super) fn run(&mut self, id: StaticKey<Commands>) {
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
    assert!(!wired.pump(), "nothing is written");
    assert!(!wired.rig.view.is_editing());
    wired.clip(ClipboardWrite::Cut);
    assert!(wired.charts().is_empty(), "the cut takes the chart");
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
    let row = |&id| cmd::MenuRow::Command(id);
    let mut ids: Vec<_> = [cmd::CUT, cmd::COPY, cmd::PASTE].iter().map(row).collect();
    ids.push(cmd::MenuRow::Separator);
    ids.extend(crate::ui::chart_commands::CHART_MENU.iter().map(row));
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

/// `CHART-048`, `UI-THREAD-095`: Copy as a picture asks the host at once, and
/// takes the place of the cells cut before. Save as a picture asks nothing of
/// the clipboard.
#[test]
fn copy_as_a_picture_opens_the_clipboard_at_once() {
    use crate::message::TrameExport;
    use ambre_bus::PictureStep;
    use ambre_bus::PictureTarget;
    use ambre_bus::interop::InteropRequest;
    let mut wired = Wired::charted();
    let chart = wired.selected().expect("selected").id;
    assert!(wired.rig.key(Key::Escape));
    let cut = wired.rig.view.clipboard_write(ClipboardWrite::Cut);
    assert_eq!(cut, ambre_bus::CopyOutcome::Deferred);
    assert!(wired.rig.view.cut_pending.is_some());
    let late = wired.rig.sent();
    wired.rig.view.select_floating(Some(chart.clone()));

    wired.rig.view.run_view_command(cmd::COPY_CHART_PICTURE);
    let steps = wired.rig.view.take_picture_steps();
    let [PictureStep::Asked(ticket)] = steps.as_slice() else {
        panic!("one step: {steps:?}");
    };
    let sent = wired.rig.sent();
    let asked = sent.iter().find_map(|command| match command {
        TrameCommand::Interop(InteropRequest::Export(TrameExport::Picture(picture))) => {
            Some((picture.chart.clone(), picture.to))
        }
        _ => None,
    });
    assert_eq!(asked, Some((chart, PictureTarget::Clipboard(*ticket))));
    assert!(wired.rig.view.cut_pending.is_none(), "the cut is let go");
    assert_eq!(wired.rig.view.state.clipboard_anchor, None);

    // The answer to the cut comes late, and would cover the picture.
    for command in late {
        wired.send(command);
    }
    assert!(wired.rig.view.poll_clipboard().is_none());

    let png = ambre_core::Payload::<ambre_client_core::FileBytes>::new(vec![1, 2, 3]);
    wired.rig.answer(TrameEvent::Picture(*ticket, Some(png)));
    wired.rig.frame();
    let steps = wired.rig.view.take_picture_steps();
    assert!(
        matches!(steps.as_slice(), [PictureStep::Answered(at, Some(_))] if at == ticket),
        "{steps:?}"
    );

    wired.run(cmd::SAVE_CHART_PICTURE);
    assert!(wired.rig.view.take_picture_steps().is_empty());
}

/// `TRAME-UI-375`: the menu keys open the menu of the selected chart beside
/// it, and leave it selected.
#[test]
fn the_menu_keys_open_the_menu_of_the_chart() {
    let mut wired = Wired::charted();
    let chart = wired.selected().expect("selected").id;
    let (right, top) = wired.on(Grip::HANDLES[2]);
    let _ = wired.rig.menu_opened_at();
    for (key, mods) in [
        (Key::ContextMenu, ModifierKeys::NONE),
        (
            Key::F(ambre_commands::FunctionKey::F10),
            ModifierKeys::SHIFT,
        ),
    ] {
        assert!(wired.rig.chord(key, mods));
        let at = wired.rig.menu_opened_at().expect("a menu");
        let size = &wired.rig.view.state;
        assert!(
            at.0 >= right.min(size.canvas_width.get()),
            "{at:?}, {right}"
        );
        assert!(
            (at.1 - top.max(size.header_h().get())).abs() < 0.01,
            "{at:?}, {top}"
        );
        assert_eq!(wired.rig.view.menu_scope, crate::ui::grid::CtxScope::Chart);
        assert_eq!(wired.selected().map(|view| view.id), Some(chart.clone()));
    }
}

/// `TRAME-UI-376`: the bar of a chart stands above it, and below it where the
/// grid leaves no room above. A drag hides it.
#[test]
fn the_bar_of_a_chart_follows_it() {
    use crate::ui::panel::BarOver;
    let mut wired = Wired::charted();
    let whole = ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(1.0);
    assert!(wired.rig.view.set_zoom(whole));
    let edge = |wired: &Wired, grip: usize| {
        let (x, y) = wired.on(Grip::HANDLES[grip]);
        let bar = wired.rig.view.range_bar_anchor().expect("a bar");
        assert!((f64::from(bar.at.x.get()) - x).abs() < 0.01, "{bar:?}, {x}");
        assert!((f64::from(bar.at.y.get()) - y).abs() < 0.01, "{bar:?}, {y}");
        let canvas = wired.rig.view.state.canvas_width.get();
        assert!((f64::from(bar.right.get()) - canvas).abs() < 0.01);
        bar.over
    };
    wired.drag(Grip::BODY, (0.0, 200.0), ModifierKeys::NONE);
    wired.pump();
    assert_eq!(edge(&wired, 1), BarOver::ChartTop);
    wired.drag(Grip::BODY, (0.0, -2000.0), ModifierKeys::NONE);
    wired.pump();
    assert_eq!(edge(&wired, 5), BarOver::ChartFoot);

    let (x, y) = wired.on(Grip::BODY);
    let down = InputEvent::PointerDown {
        at: pointer(x, y),
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    };
    let to = pointer(x + 30.0, y);
    for ev in [down, InputEvent::PointerMove { at: to }] {
        assert!(wired.rig.view.handle_input(&ev).is_yes());
    }
    assert_eq!(wired.rig.view.range_bar_anchor(), None, "a drag");
}

/// `TRAME-UI-374`: the menu switches the rows and the columns of the chart, and
/// a second time switches them back.
#[test]
fn the_menu_switches_rows_and_columns_and_back() {
    let mut wired = Wired::charted();
    let source = |wired: &Wired| {
        let crate::message::FloatingBody::Chart(chart) = wired.selected().expect("a chart").body
        else {
            panic!("a chart");
        };
        chart.source.expect("its cells").source
    };
    let before = source(&wired);
    wired.run(cmd::SWITCH_CHART);
    let after = source(&wired);
    assert_ne!(after.series_in, before.series_in);
    assert_eq!(after.range, before.range);
    wired.run(cmd::SWITCH_CHART);
    assert_eq!(source(&wired), before);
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

/// `CANVAS-119`, `CANVAS-058`: an answer that lands behind a modal, such as
/// the palette, turns on the command that waited for it. Nothing else moves:
/// the caret of an open editor blinks again after the close alone.
#[test]
fn an_answer_behind_a_modal_turns_a_command_on() {
    let mut wired = Wired::charted();
    wired.run(cmd::DELETE_CHART);
    let off = |wired: &Wired| wired.rig.view.place().why_off(cmd::NEXT_CHART).is_some();
    assert!(off(&wired), "the sheet holds no chart");
    assert!(wired.rig.type_text("a"), "an editor opens");
    wired.rig.frame();
    let caret = wired.rig.view.caret_on;

    let control = ambre_canvas::RafControl::new();
    control.hold();
    let undone = wired.state.act(TrameCommand::Undo);
    for ev in undone.display {
        wired.rig.land(ev);
    }
    let later = wired.rig.clock.now().get() + BLINK_PERIOD.get();
    wired.rig.clock.set(later);
    let tick = |wired: &mut Wired| {
        let view = std::cell::RefCell::new(&mut wired.rig.view);
        ambre_canvas::drive_frame(
            &control,
            || {},
            || view.borrow_mut().hear(),
            || view.borrow_mut().update(),
        );
    };
    assert!(off(&wired), "nothing read the answer yet");
    tick(&mut wired);
    assert!(!off(&wired), "the chart is back");
    assert_eq!(wired.rig.view.caret_on, caret, "the caret stays still");
    control.release();
    tick(&mut wired);
    assert_ne!(wired.rig.view.caret_on, caret);
}

impl Wired {
    /// Rest the pointer on the first mark a scan of the selected chart meets,
    /// and answer where.
    fn rest_on_a_mark(&mut self) -> (f64, f64) {
        self.painted();
        let rect = self.stand();
        let (left, top) = self.on(Grip::BODY);
        let (left, top) = (left - rect.2 * ZOOMED / 2.0, top - rect.3 * ZOOMED / 2.0);
        for down in 1..40 {
            for along in 1..40 {
                let share = |step: i32| f64::from(step) / 40.0;
                let at = (
                    left + rect.2 * ZOOMED * share(along),
                    top + rect.3 * ZOOMED * share(down),
                );
                self.hover(at);
                if self.said().is_some() {
                    return at;
                }
            }
        }
        panic!("no mark under the pointer");
    }

    /// What a frame draws over the cells.
    fn painted(&mut self) -> Vec<DrawOp> {
        let rig = &mut self.rig;
        let mut surface = RecordingSurface::new();
        rig.view
            .paint_content(&mut surface, &mut rig.font_cx, &mut rig.cache, None);
        let mut overlay = RecordingSurface::new();
        let stats = FrameStats::default();
        rig.view
            .paint_overlay(&mut overlay, &mut rig.font_cx, &mut rig.cache, &stats);
        assert!(overlay.clips_balanced() && overlay.transforms_balanced());
        overlay.ops().to_vec()
    }

    fn hover(&mut self, (x, y): (f64, f64)) {
        let _ = self
            .rig
            .view
            .handle_input(&InputEvent::PointerMove { at: pointer(x, y) });
    }

    /// What the bubble says.
    fn said(&self) -> Option<&str> {
        let pointed = self.rig.view.state.floating.pointed()?;
        Some(&pointed.text)
    }
}

/// `TRAME-UI-379`: the pointer over a mark opens the bubble of its value, and
/// each thing that leaves the mark closes it.
#[test]
fn the_pointer_over_a_mark_says_its_value() {
    let mut wired = Wired::charted();
    let at = wired.rest_on_a_mark();
    let said = wired.said().expect("a bubble").to_owned();
    assert!(said.contains(": "), "{said}");
    assert!(wired.rig.view.edit_dirty, "the overlay is drawn again");
    let drawn = wired.painted();
    use ambre_chart::ChartInks;
    let papers = [ChartInks::LIGHT.text, ChartInks::DARK.text];
    let bubble = |ops: &[DrawOp]| {
        ops.iter().any(
            |op| matches!(op, DrawOp::FillPath { color: Some(color) } if papers.contains(color)),
        )
    };
    assert!(bubble(&drawn), "the bubble is drawn");

    let leave = [
        InputEvent::PointerLeave,
        InputEvent::PointerMove {
            at: pointer(5.0, 5.0),
        },
        InputEvent::Wheel {
            delta: ambre_canvas::WheelDelta::pixels(ambre_core::Vector::new(
                ambre_canvas::WheelAmount::new(0.0),
                ambre_canvas::WheelAmount::new(1.0),
            )),
            mods: ModifierKeys::NONE,
        },
        InputEvent::Key {
            key: Key::Escape,
            mods: ModifierKeys::NONE,
        },
        InputEvent::PointerDown {
            at: pointer(at.0, at.1),
            button: PointerButton::Primary,
            mods: ModifierKeys::NONE,
        },
    ];
    for (step, ev) in leave.into_iter().enumerate() {
        wired.hover(at);
        assert!(wired.said().is_some());
        let _ = wired.rig.view.handle_input(&ev);
        assert_eq!(wired.said(), None, "after event {step}");
    }
    assert!(!bubble(&wired.painted()));
}

impl Wired {
    /// Cut or copy as the key and the menu do, and let the answer come.
    fn clip(&mut self, write: ClipboardWrite) -> ambre_bus::ClipboardBlob {
        let asked = self.rig.view.clipboard_write(write);
        assert_eq!(asked, ambre_bus::CopyOutcome::Deferred);
        self.pump();
        let blob = self.rig.view.poll_clipboard();
        blob.expect("the copy reaches the clipboard")
    }

    fn paste(&mut self, blob: &ambre_bus::ClipboardBlob, from: PasteSource) {
        self.rig.view.paste_clipboard(blob.clone(), from);
        self.pump();
    }
}

/// `TRAME-UI-380`, `TRAME-UI-381`: a chart copied comes back beside the one selected, and a
/// chart cut comes back with its corner on the active cell. The clipboard
/// holds the cells it reads.
#[test]
fn a_chart_is_cut_copied_and_pasted() {
    let mut wired = Wired::charted();
    let first = wired.selected().expect("selected");
    let blob = wired.clip(ClipboardWrite::Copy);
    assert_eq!(blob.text, "5\t4\n2\t1");
    wired.paste(&blob, PasteSource::Own);
    let copy = wired.selected().expect("the copy is selected");
    assert_ne!(copy.id, first.id);
    assert_eq!(copy.place.size, first.place.size);
    assert_ne!(copy.place.cell, first.place.cell);
    assert_eq!(wired.charts().len(), 2);

    let blob = wired.clip(ClipboardWrite::Cut);
    assert_eq!(wired.charts().len(), 1);
    assert_eq!(wired.selected(), None);
    let cell = wired.rig.view.state.active_cell();
    wired.paste(&blob, PasteSource::Own);
    let back = wired.selected().expect("the chart is back");
    assert_eq!((back.place.cell, back.place.size), (cell, copy.place.size));
    assert_eq!(wired.charts().len(), 2);
}

/// `TRAME-UI-381`: a paste from elsewhere, and a paste as plain text, write
/// the cells and leave the chart, so the user sees what changed.
#[test]
fn a_paste_that_is_no_chart_goes_to_the_cells() {
    let values = ambre_core::PasteForm::Cells(ambre_core::CellsPart::Values);
    for form in [
        ambre_core::PasteForm::Rich,
        ambre_core::PasteForm::Plain,
        values,
    ] {
        let mut wired = Wired::charted();
        let blob = ambre_bus::ClipboardBlob {
            form,
            ..wired.clip(ClipboardWrite::Copy)
        };
        let from = match form {
            ambre_core::PasteForm::Rich => PasteSource::Foreign,
            ambre_core::PasteForm::Plain | ambre_core::PasteForm::Cells(_) => PasteSource::Own,
        };
        wired.paste(&blob, from);
        assert_eq!(wired.charts().len(), 1);
        assert_eq!(wired.selected(), None);
    }

    // Cells copied after the chart take the clipboard from it.
    let mut wired = Wired::charted();
    wired.clip(ClipboardWrite::Copy);
    wired.rig.key(Key::Escape);
    let blob = wired.clip(ClipboardWrite::Copy);
    wired.paste(&blob, PasteSource::Own);
    assert_eq!(wired.charts().len(), 1);
}

/// `CHART-061`: a chart whose title no shipped face draws asks for the face
/// once. A resize call, which the host sends when it lands, draws the chart
/// again.
#[test]
fn a_chart_asks_for_the_face_of_its_title() {
    let mut wired = Wired::charted();
    let asked = |wired: &Wired| wired.rig.cache.lazy_fonts_requested();
    assert!(asked(&wired).is_zero());
    let id = wired.selected().expect("a chart is selected").id;
    let sheet_id = wired.rig.view.state.active_sheet.clone();
    wired.send(TrameCommand::Floating {
        sheet_id,
        write: FloatingWrite::Set {
            id: id.clone(),
            settings: vec![ambre_chart::ChartSetting::Title(Some(
                ambre_core::Validated::new("売上"),
            ))],
        },
    });
    wired.pump();
    let once = asked(&wired);
    assert!(!once.is_zero());
    let drawn = |wired: &Wired| wired.rig.view.state.floating.laid(&id).is_some();
    assert!(drawn(&wired));
    wired.rig.view.resize(ambre_core::Size::new(
        ambre_core::Px::<ambre_core::CanvasCss>::new(1200),
        ambre_core::Px::<ambre_core::CanvasCss>::new(800),
    ));
    assert!(!drawn(&wired), "the old letters are gone");
    wired.pump();
    assert!(drawn(&wired));
    assert_eq!(asked(&wired), once);
}
/// What a press, a key and a paste do to a picture over the cells.
#[path = "pictures_tests.rs"]
mod pictures;
