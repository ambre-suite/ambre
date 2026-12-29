//! The charts of the board, from the entry of a menu to the board and back.

use super::*;
use crate::message::{ChartWrite, DisplayGeom, LockState, SharedChart, TableCell, ToileExport};
use crate::ui::menu;
use crate::ui::menu_bar::{CHART_PICTURES, COPY_CHART_PICTURE, INSERT_CHART, SAVE_CHART_PICTURE};
use ambre_bus::interop::InteropRequest;
use ambre_bus::{PictureStep, PictureTarget};
use ambre_core::Validated;

/// The chart of the board, and its box.
fn chart(wired: &Wired) -> Option<(Id<Element>, Rect, SharedChart)> {
    let elements = wired.elements();
    elements.into_iter().find_map(|e| match e.geom {
        DisplayGeom::Chart(chart) => Some((e.id, e.bounds, chart)),
        _ => None,
    })
}

/// A board that holds one chart of the entry, selected.
fn charted() -> Wired {
    let mut wired = Wired::selecting(0);
    wired.rig.view.apply_menu_command(INSERT_CHART);
    wired.settle();
    wired.rig.frame();
    wired
}

/// `TOILE-UI-613`: the entry puts a chart of sample values in the middle of
/// the view and selects it. Delete takes it off.
#[test]
fn insert_a_chart_puts_one_in_the_middle_of_the_view() {
    let mut wired = charted();
    let (id, bounds, drawn) = chart(&wired).expect("the board holds a chart");
    let middle = bounds.center() - wired.rig.view.cam.center;
    assert!(middle.hypot() < 1.0, "{middle:?}");
    assert_eq!(wired.rig.view.selection, [id]);
    assert_eq!(wired.rig.view.machine.tool(), Tool::Select);
    assert_eq!(drawn.series.len(), 2);
    assert!(drawn.drawing.blank().is_none(), "a new chart draws nothing");
    wired.rig.view.apply_menu_command(menu::DELETE);
    wired.settle();
    assert!(chart(&wired).is_none());
}

/// `TOILE-UI-613`: a show adds no chart.
#[test]
fn a_show_adds_no_chart() {
    let mut wired = Wired::selecting(0);
    wired.rig.view.present = PresentMode::Presenting;
    wired.rig.sent();
    wired.rig.view.apply_menu_command(INSERT_CHART);
    assert!(wired.rig.sent().is_empty());
}

/// Rest the pointer on each point of a net over the chart, until a mark says
/// its value.
fn point_at_a_mark(wired: &mut Wired) -> Option<(Point, String)> {
    // The marks stand where the painter laid them.
    wired.rig.paint();
    let (_, bounds, _) = chart(wired)?;
    let element = wired.elements().into_iter().find(|e| e.bounds == bounds)?;
    for step in 0..1600 {
        let (x, y) = (f64::from(step % 40) / 40.0, f64::from(step / 40) / 40.0);
        let local = Point::new(
            bounds.x0 + x * bounds.width(),
            bounds.y0 + y * bounds.height(),
        );
        let at = wired.rig.view.cam.world_to_screen() * (element.transform * local);
        wired
            .rig
            .input(InputEvent::PointerMove { at: view_point(at) });
        if let Some(mark) = &wired.rig.view.mark {
            return Some((at, mark.text.clone()));
        }
    }
    None
}

/// `TOILE-UI-614`: the pointer at rest on a mark says its value, on a turned
/// chart too. A press, a scroll or the empty board says nothing.
#[test]
fn the_pointer_over_a_mark_says_its_value() {
    let mut wired = charted();
    let (at, text) = point_at_a_mark(&mut wired).expect("a mark answers the pointer");
    // The tallest bar is the first one from the top.
    assert_eq!(text, "Series 1, Label 3: 5");
    let at = view_point(at);
    wired.rig.input(InputEvent::Wheel {
        delta: ambre_canvas::WheelDelta::pixels(ambre_core::Vector::new(
            ambre_canvas::WheelAmount::new(0.0),
            ambre_canvas::WheelAmount::new(3.0),
        )),
        mods: ModifierKeys::NONE,
    });
    assert!(wired.rig.view.mark.is_none());
    wired.rig.input(InputEvent::PointerMove { at });
    let press = InputEvent::PointerDown {
        at,
        button: PointerButton::Primary,
        mods: ModifierKeys::NONE,
    };
    wired.rig.input(press);
    assert!(wired.rig.view.mark.is_none());
}

/// `TOILE-UI-614`: the bubble is drawn over the board, and goes with the
/// value it named.
#[test]
fn a_bubble_goes_when_its_chart_changes() {
    let mut wired = charted();
    let plain = wired.rig.paint().ops().len();
    point_at_a_mark(&mut wired).expect("a mark answers the pointer");
    assert!(wired.rig.paint().ops().len() > plain);
    let (id, _, _) = chart(&wired).expect("a chart");
    let title = ambre_chart::ChartSetting::Title(None);
    let gap = ambre_chart::ChartSetting::Empty(ambre_chart::EmptyCells::Zero);
    let out = wired.state.handle_command(ToileCommand::EditChart {
        id,
        write: ChartWrite::Set(vec![title, gap]),
    });
    for event in out.display {
        wired.rig.answer(event);
    }
    wired.settle();
    assert_eq!(wired.rig.paint().ops().len(), plain);
}

/// `TOILE-UI-614`: a chart that turns still answers under its own marks.
#[test]
fn a_turned_chart_says_the_value_of_a_mark() {
    let mut wired = charted();
    let (id, _, _) = chart(&wired).expect("a chart");
    let turned = wired.state.handle_command(ToileCommand::RotateElement {
        id,
        radians: ambre_core::Radians::new(1.2),
    });
    for event in turned.display {
        wired.rig.answer(event);
    }
    wired.settle();
    let (_, text) = point_at_a_mark(&mut wired).expect("a mark answers the pointer");
    assert!(text.starts_with("Series "), "{text}");
}

/// `CHART-048`, `CHART-049`: the two entries of the menu ask for the picture
/// of the one selected chart, a locked one too, and write nothing.
#[test]
fn the_menu_asks_for_the_picture_of_the_chart() {
    let mut wired = charted();
    let (id, _, _) = chart(&wired).expect("a chart");
    wired.state.handle_command(ToileCommand::LockElements {
        ids: vec![id.clone()],
        lock: LockState::Locked,
    });
    wired.settle();
    let target = |wired: &mut Wired, entry| {
        wired.rig.view.apply_menu_command(entry);
        let sent = wired.rig.sent();
        let [ToileCommand::Interop(InteropRequest::Export(ToileExport::Picture(asked)))] =
            sent.as_slice()
        else {
            panic!("one picture: {sent:?}");
        };
        assert_eq!(asked.chart, id);
        asked.to
    };
    let copied = target(&mut wired, COPY_CHART_PICTURE);
    let PictureTarget::Clipboard(ticket) = copied else {
        panic!("a copy: {copied:?}");
    };
    let steps = wired.rig.view.take_picture_steps();
    assert!(matches!(steps.as_slice(), [PictureStep::Asked(asked)] if *asked == ticket));
    wired.rig.answer(ToileEvent::Picture(ticket, None));
    wired.rig.view.update();
    let steps = wired.rig.view.take_picture_steps();
    assert!(
        matches!(steps.as_slice(), [PictureStep::Answered(answered, None)] if *answered == ticket)
    );
    assert_eq!(target(&mut wired, SAVE_CHART_PICTURE), PictureTarget::File);
    assert!(wired.rig.view.take_picture_steps().is_empty());
}

/// `CHART-048`: the menu over one chart holds the two pictures, and the menu
/// over two elements holds none.
#[test]
fn the_menu_over_a_chart_holds_its_pictures() {
    let mut wired = charted();
    let entries = |wired: &Wired| -> Vec<_> {
        let view = &wired.rig.view;
        let ids = menu::context_menu_ids(&view.menu_scope())
            .into_iter()
            .flatten();
        ids.filter(|id| CHART_PICTURES.contains(id)).collect()
    };
    assert_eq!(entries(&wired), CHART_PICTURES);
    let all = wired.elements().into_iter().map(|e| e.id).collect();
    wired.rig.view.selection = all;
    wired.settle();
    assert!(entries(&wired).is_empty());
}

/// A value of the panel reaches the board as one write.
#[test]
fn an_edit_of_the_panel_reaches_the_chart() {
    let mut wired = charted();
    let (id, _, drawn) = chart(&wired).expect("a chart");
    let at = TableCell {
        row: drawn.rows[1].clone(),
        column: drawn.columns[1].clone(),
    };
    let cell = ambre_chart::FileCell::Number(ambre_core::Bounded::new(9.0).expect("a figure"));
    let write = ChartWrite::Fill {
        at,
        cells: vec![vec![cell.clone()]],
    };
    wired
        .rig
        .view
        .apply_panel_edit(crate::ui::panel::PanelEdit::Chart(id, write));
    wired.settle();
    let (_, _, after) = chart(&wired).expect("the chart stays");
    assert_eq!(after.cells[1][1], cell);
}

/// `CHART-027`, `CHART-028`: a selected chart is said by its values, or by the
/// words the user wrote.
#[test]
fn a_chart_is_spoken_and_the_user_may_say_it_better() {
    let mut wired = charted();
    let (id, _, _) = chart(&wired).expect("a chart");
    let said = |wired: &Wired| {
        let view = &wired.rig.view;
        crate::ui::a11y::selection_announcement(&view.selection, &wired.elements())
    };
    assert_eq!(
        said(&wired).as_deref(),
        Some(
            "Chart, Columns. Series: 2. Points: 3. Highest: Series 1, Label 3: 5. \
             Lowest: Series 2, Label 1: 2."
        )
    );
    let words = Validated::new("Votes rise".to_owned());
    wired
        .rig
        .view
        .apply_panel_edit(crate::ui::panel::PanelEdit::Chart(
            id,
            ChartWrite::Describe(words),
        ));
    wired.settle();
    assert_eq!(said(&wired).as_deref(), Some("Votes rise"));
}
