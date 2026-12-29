use super::*;
use crate::logic::ProseState;
use crate::message::{BlockInit, DocChar, PageEdit, ProseCommand, SectionEdit};
use crate::ui::column::{DocPos, GUTTER};
use ambre_core::{Mm, PrintLength, View};

/// A page that stands, then one on its side, a paragraph on each.
fn two_sheets() -> (ProseState, ProseUiState, [BlockId; 3]) {
    let mut state = ProseState::new().expect("a document");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let mut append = |init, text: &str| {
        let after_id = state.root_blocks().last().copied();
        state.handle_command(ProseCommand::InsertBlock {
            parent_id: None,
            after_id,
            init,
            style_id: None,
        });
        let block_id = *state.root_blocks().last().expect("a block");
        if !text.is_empty() {
            state.handle_command(ProseCommand::InsertText {
                block_id,
                pos: Pos::<DocChar>::ZERO,
                text: text.to_owned(),
            });
        }
        block_id
    };
    let first = append(BlockInit::Paragraph, "the first part");
    let opened = append(BlockInit::SectionBreak, "");
    let second = append(BlockInit::Paragraph, "the second part");
    state.handle_command(ProseCommand::SetSection {
        block_id: opened,
        edit: SectionEdit::Page(PageEdit::Sheet {
            width: PrintLength::<Mm>::new(297.0),
            height: PrintLength::<Mm>::new(210.0),
        }),
    });
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1600.0), Px::<View>::new(1000.0));
    ui.apply_layout(state.shaped_layout());
    (state, ui, [first, opened, second])
}

/// `PROSE-UI-755`: the sheets stand one under the other, each on the middle
/// of the widest, and a gutter parts them whatever their heights.
#[test]
fn each_sheet_stands_on_the_middle_of_the_widest() {
    let (_, ui, _) = two_sheets();
    let (first, second) = (Pos::<Page>::ZERO, Pos::<Page>::new(1));
    let (tall, wide) = (ui.sheet_rect(first), ui.sheet_rect(second));
    assert!(tall.width() < wide.width() && tall.height() > wide.height());
    assert_eq!(wide.x0, 0.0);
    assert!((tall.center().x - wide.center().x).abs() < 0.01);
    assert!((wide.y0 - tall.y1 - f64::from(GUTTER.get())).abs() < 0.01);
    let end = f64::from(ui.column.total_height.get());
    assert!((end - wide.y1 - f64::from(ui.column.inset.get())).abs() < 0.01);
}

/// `PROSE-UI-755`: a press on the text of any sheet lands in that text, and a
/// caret drawn there stands over the same place.
#[test]
fn a_press_on_any_sheet_lands_in_its_text() {
    let (_, mut ui, [first, _, second]) = two_sheets();
    for (page, block) in [(0, first), (1, second)] {
        let page = Pos::<Page>::new(page);
        ui.viewport.scroll_y = ui.column.page_top_y(page);
        let part = *ui.part(page);
        let down = ui.block_layout(block).expect("placed").y_in_page;
        let (x, y) = (part.sheet.margin_left, part.body_top() + down);
        let nudge = Px::<Doc>::new(4.0);
        let at = ui
            .column
            .doc_to_screen(&ui.viewport, page, x + nudge * 10.0, y + nudge);
        let (hit, offset) = ui.place_at(at).expect("a place");
        assert_eq!(hit, block);
        assert!(offset > Pos::<DocChar>::ZERO, "past the first letter");
        let DocPos::OnPage {
            page: on,
            x_in_page,
            ..
        } = ui.column.screen_to_doc(&ui.viewport, at)
        else {
            panic!("on a page");
        };
        assert_eq!(on, page);
        assert!((x_in_page - x - nudge * 10.0).abs() < Px::<Doc>::new(0.01));
        let left = ui.run_to_screen(block, Point::new(Px::<Doc>::ZERO, Px::<Doc>::ZERO));
        let edge = ui.column.doc_to_screen(&ui.viewport, page, x, y);
        assert!((left.expect("drawn").x - edge.x).abs() < Px::<View>::new(0.01));
        assert!(ui.column.on_sheet(&ui.viewport, at));
    }
    // Beside the page that stands, the ground shows, though the page on its
    // side is as wide as that.
    ui.viewport.scroll_y = Px::<Doc>::ZERO;
    let middle = ui.column.inset + Px::<Doc>::new(300.0);
    let beside = Px::<Doc>::new(-20.0);
    let at = ui
        .column
        .doc_to_screen(&ui.viewport, Pos::<Page>::ZERO, beside, middle);
    assert!(!ui.column.on_sheet(&ui.viewport, at));
}

/// `PROSE-UI-750`: a margin dragged on the page of a part is written in that
/// part. On the first pages it is written in the document.
#[test]
fn a_margin_drag_moves_the_margin_of_its_part() {
    use crate::message::PageMargin;
    use crate::ui::ruler::{OnRuler, RulerHandle, RulerRelease};
    let (_, mut ui, [first, opened, second]) = two_sheets();
    let release = |handle| RulerRelease {
        handle,
        points: PrintLength::<ambre_core::Pt>::new(144.0),
        on: OnRuler::Over,
        alignment: crate::message::TabAlignment::Left,
    };
    let left = release(RulerHandle::MarginLeft);
    ui.set_caret((second, Pos::<DocChar>::ZERO));
    let sent = ui.ruler_release(left);
    let Some(ProseCommand::SetSection { block_id, edit }) = sent else {
        panic!("{sent:?}");
    };
    assert_eq!(block_id, opened);
    let SectionEdit::Page(PageEdit::Margin { margin, to }) = edit else {
        panic!("{edit:?}");
    };
    assert_eq!(margin, PageMargin::Left);
    assert!((to.get() - 50.8).abs() < 0.01);
    ui.set_caret((first, Pos::<DocChar>::ZERO));
    let sent = ui.ruler_release(left);
    assert!(matches!(sent, Some(ProseCommand::SetPageFormat { .. })));
}
