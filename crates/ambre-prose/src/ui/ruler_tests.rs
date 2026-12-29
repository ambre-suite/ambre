use super::{
    OnRuler, RulerDrag, RulerHandle, RulerHandles, RulerRelease, RulerSheets, RulerState,
    length_text, next_alignment, snapped, unit_points,
};
use crate::logic::ProseState;
use crate::message::DocChar;
use crate::message::{BlockInit, CursorPosition, ParagraphStyle, ProseCommand};
use crate::message::{TabAlignment, TabLeader, TabStop};
use crate::ui::state::ProseUiState;
use crate::ui::tests::{append, laid_out};
use ambre_client_core::MeasureSystem;
use ambre_core::index::Pos;
use ambre_core::{PrintLength, Pt};
use ambre_core::{Px, View};

/// A length in points, on the canvas.
fn on_canvas(ruler: &RulerState, points: f32) -> Px<View> {
    ruler.point_width * points
}

/// A document of two paragraphs, the second indented, and a view on it.
fn indented() -> (ProseState, ProseUiState, [crate::message::BlockId; 2]) {
    let (mut state, _) = laid_out(0, 0);
    let plain = append(&mut state, BlockInit::Paragraph, "plain text");
    let quoted = append(&mut state, BlockInit::Paragraph, "indented text");
    state.handle_command(ProseCommand::SetParagraphStyle {
        block_id: quoted,
        style: ParagraphStyle {
            indent_first: Some(PrintLength::<Pt>::new(24.0)),
            indent_left: Some(PrintLength::<Pt>::new(36.0)),
            indent_right: Some(PrintLength::<Pt>::new(18.0)),
            ..ParagraphStyle::default()
        },
    });
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(state.shaped_layout());
    (state, ui, [plain, quoted])
}

fn caret_in(ui: &mut ProseUiState, block_id: crate::message::BlockId) {
    ui.cursor = Some(CursorPosition {
        block_id,
        offset: Pos::<DocChar>::ZERO,
        anchor: None,
    });
}

/// `PROSE-UI-064`, `PROSE-UI-075`: the handles follow the caret's block,
/// and show what the page lays it out with.
#[test]
fn the_handles_show_the_caret_blocks_laid_out_indents() {
    let (_, mut ui, [plain, quoted]) = indented();
    assert_eq!(ui.ruler().visible, RulerHandles::Hidden);
    caret_in(&mut ui, quoted);
    let ruler = ui.ruler();
    assert_eq!(ruler.visible, RulerHandles::Visible);
    assert!((ruler.indent_first.get() - 24.0).abs() < 1e-3);
    assert!((ruler.indent_left.get() - 36.0).abs() < 1e-3);
    assert!((ruler.indent_right.get() - 18.0).abs() < 1e-3);
    // A block with no stored indent shows the zero it is laid out with.
    caret_in(&mut ui, plain);
    let ruler = ui.ruler();
    assert_eq!(ruler.visible, RulerHandles::Visible);
    assert_eq!(
        (ruler.indent_first, ruler.indent_left, ruler.indent_right),
        (
            PrintLength::<Pt>::ZERO,
            PrintLength::<Pt>::ZERO,
            PrintLength::<Pt>::ZERO
        )
    );
}

/// `PROSE-UI-065`: the scale is the content column, wherever the column
/// sits and at any zoom.
#[test]
fn the_scale_follows_the_column_at_any_zoom() {
    let (_, mut ui, [_, quoted]) = indented();
    caret_in(&mut ui, quoted);
    for zoom in [0.5, 1.0, 1.75] {
        ui.viewport.zoom =
            ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(f64::from(zoom));
        let ruler = ui.ruler();
        let layout = &ui.shaped.layout;
        let left =
            ui.column.left(&ui.viewport).get() + layout.first_part.sheet.margin_left.get() * zoom;
        assert!((ruler.page_left.get() - left).abs() < 1e-3);
        assert!(
            (ruler.content_width.get() - layout.first_part.sheet.content_width.get() * zoom).abs()
                < 1e-3
        );
        // A handle placed at its value reads back the same value.
        for handle in [
            RulerHandle::IndentFirst,
            RulerHandle::IndentLeft,
            RulerHandle::IndentRight,
        ] {
            let back = ruler.points_at(handle, ruler.handle_at(handle));
            // The value comes back on the nearest quarter of the scale,
            // which counts from the left margin.
            let on_scale = |at: PrintLength<Pt>| snapped(at, ruler.measure);
            let column = PrintLength::<Pt>::new(ruler.content_width / ruler.point_width);
            let value = match handle {
                RulerHandle::IndentFirst => {
                    on_scale(ruler.indent_left + ruler.indent_first) - ruler.indent_left
                }
                RulerHandle::IndentRight => column - on_scale(column - ruler.indent_right),
                _ => on_scale(ruler.indent_left),
            };
            assert!(
                (back - value).abs().get() < 1e-3,
                "{handle:?} at zoom {zoom}"
            );
        }
    }
}

/// `PROSE-UI-063`, `PROSE-UI-076`: a drag of any length is one command,
/// sent on release, and moving the handle writes nothing.
#[test]
fn a_drag_of_any_length_writes_the_paragraph_once() {
    let (mut state, mut ui, [_, quoted]) = indented();
    caret_in(&mut ui, quoted);
    let ruler = ui.ruler();
    let before = state.export_snapshot();
    let mut drag = RulerDrag::press(
        RulerHandle::IndentLeft,
        ruler.handle_at(RulerHandle::IndentLeft),
    );
    for step in 0..500 {
        drag.move_to(ruler.page_left + Px::<View>::new(step as f32));
    }
    drag.move_to(ruler.page_left + on_canvas(&ruler, 72.0));
    // The motion touched nothing.
    assert_eq!(state.export_snapshot(), before);
    let release = drag.release(&ruler, TabAlignment::Left);
    let dropped = snapped(PrintLength::<Pt>::new(72.0), ruler.measure);
    assert_eq!(release.points, dropped);
    let command = ui.ruler_release(release).expect("one command");
    assert_eq!(
        command,
        ProseCommand::SetParagraphStyle {
            block_id: quoted,
            style: ParagraphStyle {
                indent_left: Some(dropped),
                ..ParagraphStyle::default()
            },
        }
    );
    state.handle_command(command);
    ui.apply_layout(state.shaped_layout());
    assert!((ui.ruler().indent_left.get() - dropped.get()).abs() < 1e-3);
    // A release where the handle started writes nothing.
    let ruler = ui.ruler();
    let still = RulerDrag::press(
        RulerHandle::IndentLeft,
        ruler.handle_at(RulerHandle::IndentLeft),
    );
    assert_eq!(
        ui.ruler_release(still.release(&ruler, TabAlignment::Left)),
        None
    );
}

/// `PROSE-UI-228`, `PROSE-UI-229`: a handle stops inside the column and short of the
/// other one.
#[test]
fn a_handle_stays_inside_the_column_and_short_of_the_other() {
    let (_, mut ui, [_, quoted]) = indented();
    caret_in(&mut ui, quoted);
    let ruler = ui.ruler();
    let column_width = PrintLength::<Pt>::new(ruler.content_width / ruler.point_width);
    let short = PrintLength::<Pt>::new(36.0 - 1e-3);
    let far_right = ruler.page_left + ruler.content_width * 3.0;
    let far_left = ruler.page_left - ruler.content_width;
    assert_eq!(
        ruler.points_at(RulerHandle::IndentLeft, far_left),
        PrintLength::<Pt>::ZERO
    );
    assert_eq!(
        ruler.points_at(RulerHandle::IndentRight, far_right),
        PrintLength::<Pt>::ZERO
    );
    let left = ruler.points_at(RulerHandle::IndentLeft, far_right);
    assert!(left + ruler.indent_right <= column_width - short);
    let right = ruler.points_at(RulerHandle::IndentRight, far_left);
    assert!(right + ruler.indent_left <= column_width - short);
    // The first line counts from the left indent, stops on the left margin
    // (`PROSE-UI-414`), and stops as short of the right indent.
    assert_eq!(
        ruler.points_at(RulerHandle::IndentFirst, far_left),
        -ruler.indent_left
    );
    let first = ruler.points_at(RulerHandle::IndentFirst, far_right);
    assert!(first + ruler.indent_left + ruler.indent_right <= column_width - short);
    // No caret, no command.
    ui.cursor = None;
    let release = RulerRelease {
        handle: RulerHandle::IndentLeft,
        points: PrintLength::<Pt>::new(10.0),
        on: OnRuler::Over,
        alignment: TabAlignment::Left,
    };
    assert_eq!(ui.ruler_release(release), None);
}

/// `PROSE-UI-230`: the first-line handle sits past the left indent, and
/// its release writes the first-line indent alone.
#[test]
fn the_first_line_handle_writes_the_first_line_indent_alone() {
    let (_, mut ui, [_, quoted]) = indented();
    caret_in(&mut ui, quoted);
    let ruler = ui.ruler();
    let expected = ruler.page_left + on_canvas(&ruler, 36.0 + 24.0);
    assert!(
        (ruler.handle_at(RulerHandle::IndentFirst) - expected)
            .abs()
            .get()
            < 1e-3
    );
    let mut drag = RulerDrag::press(RulerHandle::IndentFirst, expected);
    drag.move_to(ruler.page_left + on_canvas(&ruler, 36.0 + 48.0));
    let command = ui.ruler_release(drag.release(&ruler, TabAlignment::Left));
    // The first line snaps on the scale, which counts from the margin.
    let first =
        snapped(PrintLength::<Pt>::new(36.0 + 48.0), ruler.measure) - PrintLength::<Pt>::new(36.0);
    assert_eq!(
        command,
        Some(ProseCommand::SetParagraphStyle {
            block_id: quoted,
            style: ParagraphStyle {
                indent_first: Some(first),
                ..ParagraphStyle::default()
            },
        })
    );
}

/// A view of `indented`, the caret in the indented paragraph.
fn ruler_on_quoted() -> (ProseState, ProseUiState, crate::message::BlockId) {
    let (state, mut ui, [_, quoted]) = indented();
    caret_in(&mut ui, quoted);
    (state, ui, quoted)
}

/// `PROSE-UI-375`: the scale reads in centimetres, and in inches once the
/// document's locale is in a region that measures in US units.
#[test]
fn the_scale_reads_in_the_unit_of_the_document_locale() {
    let (mut state, mut ui, _) = ruler_on_quoted();
    assert_eq!(ui.ruler().measure, MeasureSystem::Metric);
    state.handle_command(ProseCommand::SetDocumentLocale {
        locale: ambre_client_core::DocumentLocale::parse("en-US").expect("a tag"),
    });
    ui.apply_layout(state.shaped_layout());
    assert_eq!(ui.ruler().measure, MeasureSystem::UsCustomary);
}

/// `PROSE-UI-376`: a figure on each unit and a tick on each half, zero on
/// the left margin, the figures counting outward into both margins.
#[test]
fn the_scale_carries_a_figure_each_unit_and_a_tick_each_half() {
    let (_, ui, _) = ruler_on_quoted();
    let ruler = ui.ruler();
    let ticks = ruler.ticks();
    let unit = on_canvas(&ruler, unit_points(ruler.measure).get());
    assert!(ticks.len() > 20);
    for pair in ticks.windows(2) {
        let [a, b] = pair else { continue };
        assert!(((b.x - a.x) - unit * 0.5).abs().get() < 1e-2);
        let at_zero = |x: Px<View>| (x - ruler.page_left).abs().get() < 1e-2;
        if !at_zero(a.x) && !at_zero(b.x) {
            assert_ne!(
                a.figure.is_some(),
                b.figure.is_some(),
                "a figure, then a tick"
            );
        }
    }
    let zero = ticks
        .iter()
        .position(|tick| (tick.x - ruler.page_left).abs().get() < 1e-2)
        .expect("a mark on the left margin");
    assert_eq!(ticks[zero].figure, None, "no figure on the zero");
    let two = |at: usize| ticks.get(at).and_then(|tick| tick.figure).map(|n| n.get());
    assert_eq!(two(zero + 2), Some(1));
    assert_eq!(two(zero + 4), Some(2));
    // Into the left margin the figures count outward again.
    if zero >= 2 {
        assert_eq!(two(zero - 2), Some(1));
    }
    assert!(
        ticks.iter().all(
            |tick| tick.x >= ruler.sheet_left && tick.x <= ruler.sheet_left + ruler.sheet_width
        )
    );
}

/// `PROSE-UI-377`: the margins lie on the sheet on both sides of the
/// column, and a press over a margin places no stop.
#[test]
fn the_margins_lie_beside_the_column_and_take_no_stop() {
    let (_, ui, _) = ruler_on_quoted();
    let ruler = ui.ruler();
    assert!(ruler.sheet_left < ruler.page_left);
    assert!(ruler.page_left + ruler.content_width < ruler.sheet_left + ruler.sheet_width);
    assert!(!ruler.takes_new_stop(ruler.sheet_left + Px::<View>::new(2.0)));
    assert!(!ruler.takes_new_stop(ruler.page_left + ruler.content_width + Px::<View>::new(2.0)));
    assert!(ruler.takes_new_stop(ruler.page_left + Px::<View>::new(2.0)));
}

/// `PROSE-UI-378`: the ruler shows the stops of the caret's paragraph, each
/// at its position.
#[test]
fn the_ruler_shows_the_stops_of_the_caret_paragraph() {
    let (mut state, mut ui, quoted) = ruler_on_quoted();
    let stop = TabStop {
        position: PrintLength::<Pt>::new(144.0),
        alignment: TabAlignment::Decimal,
        leader: TabLeader::Dotted,
    };
    state.handle_command(ProseCommand::SetTabStop {
        block_id: quoted,
        from: None,
        to: Some(stop),
    });
    ui.apply_layout(state.shaped_layout());
    let ruler = ui.ruler();
    assert_eq!(ruler.tab_stops, vec![stop]);
    let at = ruler.handle_at(RulerHandle::Stop(stop));
    assert!(
        (at - (ruler.page_left + on_canvas(&ruler, 144.0)))
            .abs()
            .get()
            < 1e-3
    );
}

/// `PROSE-UI-381`: a release snaps to the nearest quarter of the unit, in
/// either system.
#[test]
fn a_release_snaps_to_a_quarter_unit() {
    let quarter_cm = PrintLength::<Pt>::new(72.0 / 2.54 / 4.0);
    let near = snapped(
        quarter_cm * 3.0 + PrintLength::<Pt>::new(1.0),
        MeasureSystem::Metric,
    );
    assert!((near - quarter_cm * 3.0).abs().get() < 1e-3);
    let near = snapped(PrintLength::<Pt>::new(40.0), MeasureSystem::UsCustomary);
    assert_eq!(near, PrintLength::<Pt>::new(36.0));
    let (_, ui, _) = ruler_on_quoted();
    let ruler = ui.ruler();
    let dropped = ruler.points_at(
        RulerHandle::NewStop,
        ruler.page_left + on_canvas(&ruler, 100.0),
    );
    let steps = dropped / (unit_points(ruler.measure) * 0.25);
    assert!((steps - steps.round()).abs() < 1e-3, "{steps} quarters");
}

/// `PROSE-UI-383`: a value reads to 0.05 of its unit, with the unit, and
/// no trailing zero.
#[test]
fn a_value_reads_to_five_hundredths_of_its_unit() {
    let cm = |value: f32| PrintLength::<Pt>::new(value * 72.0 / 2.54);
    assert_eq!(length_text(cm(6.0), MeasureSystem::Metric), "6 cm");
    assert_eq!(length_text(cm(2.25), MeasureSystem::Metric), "2.25 cm");
    assert_eq!(length_text(cm(1.27), MeasureSystem::Metric), "1.25 cm");
    assert_eq!(length_text(cm(1.5), MeasureSystem::Metric), "1.5 cm");
    assert_eq!(
        length_text(PrintLength::<Pt>::new(90.0), MeasureSystem::UsCustomary),
        "1.25 in"
    );
}

/// `PROSE-UI-384`: the hanging key moves the left indent and leaves the
/// first line where it is, and past the first line it leaves it hanging.
#[test]
fn the_hanging_key_moves_the_rest_and_keeps_the_first_line() {
    let (_, ui, quoted) = ruler_on_quoted();
    let ruler = ui.ruler();
    let mut drag = RulerDrag::press(RulerHandle::Hanging, ruler.handle_at(RulerHandle::Hanging));
    drag.move_to(ruler.page_left + on_canvas(&ruler, 50.0));
    let release = drag.release(&ruler, TabAlignment::Left);
    let first_at = ruler.indent_left + ruler.indent_first;
    let Some(ProseCommand::SetParagraphStyle { block_id, style }) = ui.ruler_release(release)
    else {
        panic!("one paragraph write");
    };
    assert_eq!(block_id, quoted);
    let (left, first) = (
        style.indent_left.expect("the left indent"),
        style.indent_first.expect("the first line"),
    );
    assert_eq!(left, release.points);
    assert!(((left + first) - first_at).abs().get() < 1e-3);
    // Past the first line, the rest moves on and the first line hangs.
    let mut drag = RulerDrag::press(RulerHandle::Hanging, ruler.handle_at(RulerHandle::Hanging));
    drag.move_to(ruler.page_left + on_canvas(&ruler, 108.0));
    let release = drag.release(&ruler, TabAlignment::Left);
    assert!(release.points > first_at);
    let Some(ProseCommand::SetParagraphStyle { style, .. }) = ui.ruler_release(release) else {
        panic!("one paragraph write");
    };
    let (left, first) = (
        style.indent_left.expect("the left indent"),
        style.indent_first.expect("the first line"),
    );
    assert!(
        first < PrintLength::<Pt>::ZERO,
        "the first line hangs: {first:?}"
    );
    assert!(((left + first) - first_at).abs().get() < 1e-3);
}

/// A view of a paragraph whose first line hangs 18 pt left of the rest, set
/// 36 pt in: a bibliography entry.
fn hanging() -> (ProseState, ProseUiState, crate::message::BlockId) {
    let (mut state, _) = laid_out(0, 0);
    let entry = append(
        &mut state,
        BlockInit::Paragraph,
        "Author, A. A title. 2026.",
    );
    state.handle_command(ProseCommand::SetParagraphStyle {
        block_id: entry,
        style: ParagraphStyle {
            indent_first: Some(PrintLength::<Pt>::new(-18.0)),
            indent_left: Some(PrintLength::<Pt>::new(36.0)),
            ..ParagraphStyle::default()
        },
    });
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(state.shaped_layout());
    caret_in(&mut ui, entry);
    (state, ui, entry)
}

/// `PROSE-UI-413`: a first line laid out left of the rest shows its key
/// that far left of the left block.
#[test]
fn a_hanging_first_line_shows_its_key_left_of_the_block() {
    let (_, ui, _) = hanging();
    let ruler = ui.ruler();
    assert!((ruler.indent_first.get() + 18.0).abs() < 1e-3);
    let gap = ruler.handle_at(RulerHandle::IndentLeft) - ruler.handle_at(RulerHandle::IndentFirst);
    assert!((gap - on_canvas(&ruler, 18.0)).abs().get() < 1e-3);
}

/// `PROSE-UI-414`: the first-line key drags left of the left block and
/// writes a negative first-line indent, down to the left margin.
#[test]
fn the_first_line_key_hangs_left_of_the_block_down_to_the_margin() {
    let (_, ui, quoted) = ruler_on_quoted();
    let ruler = ui.ruler();
    let mut drag = RulerDrag::press(
        RulerHandle::IndentFirst,
        ruler.handle_at(RulerHandle::IndentFirst),
    );
    drag.move_to(ruler.page_left + on_canvas(&ruler, 18.0));
    let command = ui.ruler_release(drag.release(&ruler, TabAlignment::Left));
    let first = snapped(PrintLength::<Pt>::new(18.0), ruler.measure) - ruler.indent_left;
    assert!(first < PrintLength::<Pt>::ZERO);
    assert_eq!(
        command,
        Some(ProseCommand::SetParagraphStyle {
            block_id: quoted,
            style: ParagraphStyle {
                indent_first: Some(first),
                ..ParagraphStyle::default()
            },
        })
    );
    // Past the margin, the first line stops on it.
    let far_left = ruler.page_left - ruler.content_width;
    assert_eq!(
        ruler.points_at(RulerHandle::IndentFirst, far_left),
        -ruler.indent_left
    );
}

/// `PROSE-UI-415`: the left block carries a hanging first line with it,
/// and stops where that first line meets the left margin.
#[test]
fn the_left_block_keeps_a_hanging_first_line_on_the_column() {
    let (_, ui, _) = hanging();
    let ruler = ui.ruler();
    let far_left = ruler.page_left - ruler.content_width;
    let left = ruler.points_at(RulerHandle::IndentLeft, far_left);
    assert!(
        (left.get() - 18.0).abs() < 1e-3,
        "the block stops at 18 pt: {left:?}"
    );
    assert!(left + ruler.indent_first >= PrintLength::<Pt>::ZERO);
}

/// `PROSE-UI-385`: the left block moves the whole paragraph: the write
/// carries the left indent alone, and the first line, counted from it,
/// moves with it.
#[test]
fn the_left_block_moves_the_first_line_with_the_paragraph() {
    let (mut state, mut ui, quoted) = ruler_on_quoted();
    let ruler = ui.ruler();
    let mut drag = RulerDrag::press(
        RulerHandle::IndentLeft,
        ruler.handle_at(RulerHandle::IndentLeft),
    );
    drag.move_to(ruler.page_left + on_canvas(&ruler, 90.0));
    let release = drag.release(&ruler, TabAlignment::Left);
    let command = ui.ruler_release(release).expect("one write");
    let ProseCommand::SetParagraphStyle { style, .. } = &command else {
        panic!("a paragraph write");
    };
    assert_eq!(style.indent_first, None);
    let first_before =
        ruler.handle_at(RulerHandle::IndentFirst) - ruler.handle_at(RulerHandle::IndentLeft);
    state.handle_command(command);
    ui.apply_layout(state.shaped_layout());
    caret_in(&mut ui, quoted);
    let after = ui.ruler();
    let first_after =
        after.handle_at(RulerHandle::IndentFirst) - after.handle_at(RulerHandle::IndentLeft);
    assert!((first_after - first_before).abs().get() < 1e-3);
}

/// `PROSE-UI-386` to `PROSE-UI-388`: a press on the scale places a stop of
/// the picked alignment. A dragged stop moves in one write, and one pulled
/// off the ruler is removed.
#[test]
fn a_stop_is_placed_moved_and_removed_from_the_ruler() {
    let (mut state, mut ui, quoted) = ruler_on_quoted();
    let ruler = ui.ruler();
    let at = ruler.page_left + on_canvas(&ruler, 100.0);
    let placed = RulerDrag::press(RulerHandle::NewStop, at).release(&ruler, TabAlignment::Right);
    let command = ui.ruler_release(placed).expect("a placement");
    let Some(stop) = (match &command {
        ProseCommand::SetTabStop { from: None, to, .. } => *to,
        _ => None,
    }) else {
        panic!("a placement, not {command:?}");
    };
    assert_eq!(stop.alignment, TabAlignment::Right);
    assert_eq!(stop.position, placed.points);
    state.handle_command(command);
    ui.apply_layout(state.shaped_layout());
    caret_in(&mut ui, quoted);
    let ruler = ui.ruler();
    // Moved: the old position goes, the new one comes, in one command.
    let mut moved = RulerDrag::press(
        RulerHandle::Stop(stop),
        ruler.handle_at(RulerHandle::Stop(stop)),
    );
    moved.move_to(ruler.page_left + on_canvas(&ruler, 200.0));
    let release = moved.release(&ruler, TabAlignment::Left);
    assert_eq!(
        ui.ruler_release(release),
        Some(ProseCommand::SetTabStop {
            block_id: quoted,
            from: Some(stop.position),
            to: Some(TabStop {
                position: release.points,
                ..stop
            }),
        })
    );
    // Pulled off: removed.
    let mut pulled = RulerDrag::press(
        RulerHandle::Stop(stop),
        ruler.handle_at(RulerHandle::Stop(stop)),
    );
    pulled.pull(OnRuler::PulledOff);
    assert_eq!(
        ui.ruler_release(pulled.release(&ruler, TabAlignment::Left)),
        Some(ProseCommand::SetTabStop {
            block_id: quoted,
            from: Some(stop.position),
            to: None,
        })
    );
    // A key cannot be pulled off: an indent stays an indent.
    let mut key = RulerDrag::press(
        RulerHandle::IndentLeft,
        ruler.handle_at(RulerHandle::IndentLeft),
    );
    key.pull(OnRuler::PulledOff);
    assert_eq!(key.on, OnRuler::Over);
}

/// `PROSE-UI-389`: the selector steps through the four alignments, back to
/// left.
#[test]
fn the_selector_steps_through_the_four_alignments() {
    let mut alignment = TabAlignment::Left;
    let mut seen = Vec::new();
    for _ in 0..4 {
        alignment = next_alignment(alignment);
        seen.push(alignment);
    }
    assert_eq!(
        seen,
        vec![
            TabAlignment::Center,
            TabAlignment::Right,
            TabAlignment::Decimal,
            TabAlignment::Left
        ]
    );
}

/// A document long enough for three pages.
fn three_pages() -> (ProseState, ProseUiState) {
    let (mut state, _) = laid_out(40, 80);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(state.shaped_layout());
    (state, ui)
}

/// `PROSE-UI-457`: the vertical scale counts from the top margin, a tick
/// each half unit, the figures counting outward, across the sheet in view.
#[test]
fn the_vertical_scale_counts_from_the_top_margin() {
    let (_, ui, _) = ruler_on_quoted();
    let ruler = ui.ruler();
    assert_eq!(ruler.sheets, RulerSheets::Pages);
    assert!(ruler.sheet_top < ruler.body_top);
    assert!(ruler.body_top + ruler.body_height < ruler.sheet_top + ruler.sheet_height);
    let ticks = ruler.ticks_down();
    let unit = on_canvas(&ruler, unit_points(ruler.measure).get());
    assert!(ticks.len() > 20);
    for pair in ticks.windows(2) {
        let [a, b] = pair else { continue };
        assert!(((b.x - a.x) - unit * 0.5).abs().get() < 1e-2);
    }
    let zero = ticks
        .iter()
        .position(|tick| (tick.x - ruler.body_top).abs().get() < 1e-2)
        .expect("a mark on the top margin");
    assert_eq!(ticks[zero].figure, None, "no figure on the zero");
    let figure = |at: usize| ticks.get(at).and_then(|tick| tick.figure).map(|n| n.get());
    assert_eq!(figure(zero + 2), Some(1));
    assert_eq!(figure(zero - 2), Some(1), "outward into the top margin");
    assert!(ticks.iter().all(|tick| tick.x >= ruler.sheet_top
        && tick.x <= ruler.sheet_top + ruler.sheet_height));
}

/// `PROSE-UI-458`: the vertical ruler measures the sheet that fills most of
/// the canvas, and moves with it as the column scrolls.
#[test]
fn the_vertical_ruler_follows_the_page_in_view() {
    let (_, mut ui) = three_pages();
    assert!(ui.column.page_count.get() >= 3, "three pages");
    let second = Pos::<crate::message::Page>::new(1);
    let top_of = |ui: &ProseUiState, page| {
        ui.column
            .doc_to_screen(
                &ui.viewport,
                page,
                ambre_core::Px::ZERO,
                ambre_core::Px::ZERO,
            )
            .y
    };
    // A third of the canvas on the first sheet: the second fills most.
    ui.viewport.scroll_y = ui.column.page_top_y(second) - ambre_core::Px::new(300.0);
    let ruler = ui.ruler();
    assert!((ruler.sheet_top - top_of(&ui, second)).abs().get() < 1e-3);
    assert!((ruler.sheet_top.get() - 300.0).abs() < 1e-3);
    let margin = ui.shaped.layout.first_part.sheet.margin_top.get();
    assert!((ruler.body_top - ruler.sheet_top).get() - margin < 1e-3);
    // Two thirds on the first sheet: it fills most, and the ruler follows it
    // up, above the canvas.
    ui.viewport.scroll_y = ui.column.page_top_y(second) - ambre_core::Px::new(600.0);
    let ruler = ui.ruler();
    let first = Pos::<crate::message::Page>::ZERO;
    assert!((ruler.sheet_top - top_of(&ui, first)).abs().get() < 1e-3);
    assert!(ruler.sheet_top < Px::<View>::ZERO);
}

/// `PROSE-UI-459`: a flow shows no vertical ruler, and a margin edge
/// released over it writes nothing.
#[test]
fn a_flow_shows_no_vertical_ruler() {
    let (mut state, _) = laid_out(2, 20);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(370.0), Px::<View>::new(700.0));
    ui.apply_event(&state.layout_event().expect("a first layout"));
    crate::ui::tests::follow(&mut ui, &mut state);
    assert!(ui.shaped.layout.flow.is_some(), "a flow");
    let ruler = ui.ruler();
    assert_eq!(ruler.sheets, RulerSheets::Flow);
    for handle in [RulerHandle::MarginLeft, RulerHandle::MarginTop] {
        let drag = RulerDrag::press(handle, ruler.handle_at(handle) + Px::<View>::new(30.0));
        assert_eq!(
            ui.ruler_release(drag.release(&ruler, TabAlignment::Left)),
            None,
            "{handle:?}"
        );
    }
    let (_, paged) = three_pages();
    assert_eq!(paged.ruler().sheets, RulerSheets::Pages);
}

/// The margin `handle` sets in a page format.
fn margin_of(format: &crate::logic::document::PageFormat, handle: RulerHandle) -> PrintLength<Pt> {
    match handle {
        RulerHandle::MarginLeft => format.margin_left,
        RulerHandle::MarginRight => format.margin_right,
        RulerHandle::MarginTop => format.margin_top,
        _ => format.margin_bottom,
    }
    .in_unit::<Pt>()
}

/// Where an edge sits once its margin is `points` wide, on its band.
fn edge_for(ruler: &RulerState, handle: RulerHandle, points: f32) -> Px<View> {
    let width = on_canvas(ruler, points);
    match handle {
        RulerHandle::MarginLeft => ruler.sheet_left + width,
        RulerHandle::MarginRight => ruler.sheet_left + ruler.sheet_width - width,
        RulerHandle::MarginTop => ruler.sheet_top + width,
        _ => ruler.sheet_top + ruler.sheet_height - width,
    }
}

const MARGINS: [RulerHandle; 4] = [
    RulerHandle::MarginLeft,
    RulerHandle::MarginRight,
    RulerHandle::MarginTop,
    RulerHandle::MarginBottom,
];

/// `PROSE-UI-460`: a drag of any length on the edge of a margin is one page
/// format. That margin alone changes, and the motion writes nothing.
#[test]
fn a_margin_edge_writes_its_margin_once() {
    for handle in MARGINS {
        let (mut state, ui, _) = ruler_on_quoted();
        let ruler = ui.ruler();
        let before = state.export_snapshot();
        let page = ui.shaped.layout.first_part.sheet.format;
        let mut drag = RulerDrag::press(handle, ruler.handle_at(handle));
        for step in 0..300 {
            drag.move_to(ruler.handle_at(handle) + Px::<View>::new(step as f32 / 3.0));
        }
        drag.move_to(edge_for(&ruler, handle, 85.0));
        assert_eq!(state.export_snapshot(), before, "{handle:?} in motion");
        let release = drag.release(&ruler, TabAlignment::Left);
        let dropped = snapped(PrintLength::<Pt>::new(85.0), ruler.measure);
        assert!((release.points - dropped).abs().get() < 1e-3, "{handle:?}");
        let Some(ProseCommand::SetPageFormat { format }) = ui.ruler_release(release) else {
            panic!("{handle:?}: one page format");
        };
        assert!((margin_of(&format, handle) - dropped).abs().get() < 1e-3);
        for other in MARGINS.into_iter().filter(|&other| other != handle) {
            assert_eq!(
                margin_of(&format, other),
                margin_of(&page, other),
                "{handle:?}"
            );
        }
        assert_eq!((format.width, format.height), (page.width, page.height));
        state.handle_command(ProseCommand::SetPageFormat { format });
        assert!(
            (margin_of(
                &state.shaped_layout().layout.first_part.sheet.format,
                handle
            ) - dropped)
                .abs()
                .get()
                < 1e-3
        );
    }
}

/// `PROSE-UI-462`: a margin stops on the edge of the sheet, and short of a
/// text column of 72 pt.
#[test]
fn a_margin_stays_on_the_sheet_and_leaves_a_column() {
    let (_, ui, _) = ruler_on_quoted();
    let ruler = ui.ruler();
    let format = ui.shaped.layout.first_part.sheet.format;
    for handle in MARGINS {
        let far_out = edge_for(&ruler, handle, -500.0);
        assert_eq!(
            ruler.points_at(handle, far_out),
            PrintLength::<Pt>::ZERO,
            "{handle:?}"
        );
        let (across, other) = match handle {
            RulerHandle::MarginLeft => (format.width, RulerHandle::MarginRight),
            RulerHandle::MarginRight => (format.width, RulerHandle::MarginLeft),
            RulerHandle::MarginTop => (format.height, RulerHandle::MarginBottom),
            _ => (format.height, RulerHandle::MarginTop),
        };
        let ceiling =
            across.in_unit::<Pt>() - margin_of(&format, other) - PrintLength::<Pt>::new(72.0);
        let far_in = edge_for(&ruler, handle, 5000.0);
        assert!(
            (ruler.points_at(handle, far_in) - ceiling).abs().get() < 0.05,
            "{handle:?}"
        );
    }
}

/// `PROSE-UI-463`: a margin snaps to the nearest quarter unit from the edge
/// of the sheet. A click on an edge whose margin sits between two marks
/// writes nothing.
#[test]
fn a_margin_snaps_from_the_edge_of_the_sheet() {
    let (mut state, mut ui, _) = ruler_on_quoted();
    state.handle_command(ProseCommand::SetDocumentLocale {
        locale: ambre_client_core::DocumentLocale::parse("en-US").expect("a tag"),
    });
    ui.apply_layout(state.shaped_layout());
    let ruler = ui.ruler();
    assert_eq!(ruler.measure, MeasureSystem::UsCustomary);
    // 20 mm sits between two quarter inches.
    let held = margin_of(
        &ui.shaped.layout.first_part.sheet.format,
        RulerHandle::MarginLeft,
    );
    assert_ne!(snapped(held, ruler.measure), held);
    let click = RulerDrag::press(
        RulerHandle::MarginLeft,
        ruler.handle_at(RulerHandle::MarginLeft),
    );
    assert_eq!(
        ui.ruler_release(click.release(&ruler, TabAlignment::Left)),
        None
    );
    for (handle, points) in [
        (RulerHandle::MarginLeft, 100.3),
        (RulerHandle::MarginBottom, 40.0),
    ] {
        let at = edge_for(&ruler, handle, points);
        let expected = snapped(PrintLength::<Pt>::new(points), ruler.measure);
        assert_eq!(expected.get() % 18.0, 0.0, "a quarter inch");
        assert!((ruler.points_at(handle, at) - expected).abs().get() < 1e-3);
    }
}
