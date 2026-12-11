use super::{RulerDrag, RulerHandle, RulerHandles, RulerRelease, RulerState};
use crate::logic::ProseState;
use crate::message::DocChar;
use crate::message::{BlockInit, CursorPosition, ParagraphStyle, ProseCommand};
use crate::ui::state::ProseUiState;
use crate::ui::tests::{append, laid_out};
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
        let left = ui.column.left(&ui.viewport).get() + layout.margin_left.get() * zoom;
        assert!((ruler.page_left.get() - left).abs() < 1e-3);
        assert!((ruler.content_width.get() - layout.content_width.get() * zoom).abs() < 1e-3);
        // A handle placed at its value reads back the same value.
        for handle in [
            RulerHandle::IndentFirst,
            RulerHandle::IndentLeft,
            RulerHandle::IndentRight,
        ] {
            let back = ruler.points_at(handle, ruler.handle_x(handle));
            let value = match handle {
                RulerHandle::IndentFirst => ruler.indent_first,
                RulerHandle::IndentLeft => ruler.indent_left,
                RulerHandle::IndentRight => ruler.indent_right,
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
        ruler.handle_x(RulerHandle::IndentLeft),
    );
    for step in 0..500 {
        drag.move_to(ruler.page_left + Px::<View>::new(step as f32));
    }
    drag.move_to(ruler.page_left + on_canvas(&ruler, 72.0));
    // The motion touched nothing.
    assert_eq!(state.export_snapshot(), before);
    let release = drag.release(&ruler);
    assert_eq!(release.points, PrintLength::<Pt>::new(72.0));
    let command = ui.ruler_release(release).expect("one command");
    assert_eq!(
        command,
        ProseCommand::SetParagraphStyle {
            block_id: quoted,
            style: ParagraphStyle {
                indent_left: Some(PrintLength::<Pt>::new(72.0)),
                ..ParagraphStyle::default()
            },
        }
    );
    state.handle_command(command);
    ui.apply_layout(state.shaped_layout());
    assert!((ui.ruler().indent_left.get() - 72.0).abs() < 1e-3);
    // A release where the handle started writes nothing.
    let ruler = ui.ruler();
    let still = RulerDrag::press(
        RulerHandle::IndentLeft,
        ruler.handle_x(RulerHandle::IndentLeft),
    );
    assert_eq!(ui.ruler_release(still.release(&ruler)), None);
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
    // The first line counts from the left indent, and stops as short.
    assert_eq!(
        ruler.points_at(RulerHandle::IndentFirst, far_left),
        PrintLength::<Pt>::ZERO
    );
    let first = ruler.points_at(RulerHandle::IndentFirst, far_right);
    assert!(first + ruler.indent_left + ruler.indent_right <= column_width - short);
    // No caret, no command.
    ui.cursor = None;
    let release = RulerRelease {
        handle: RulerHandle::IndentLeft,
        points: PrintLength::<Pt>::new(10.0),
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
        (ruler.handle_x(RulerHandle::IndentFirst) - expected)
            .abs()
            .get()
            < 1e-3
    );
    let mut drag = RulerDrag::press(RulerHandle::IndentFirst, expected);
    drag.move_to(ruler.page_left + on_canvas(&ruler, 36.0 + 48.0));
    let command = ui.ruler_release(drag.release(&ruler));
    assert_eq!(
        command,
        Some(ProseCommand::SetParagraphStyle {
            block_id: quoted,
            style: ParagraphStyle {
                indent_first: Some(PrintLength::<Pt>::new(48.0)),
                ..ParagraphStyle::default()
            },
        })
    );
}
