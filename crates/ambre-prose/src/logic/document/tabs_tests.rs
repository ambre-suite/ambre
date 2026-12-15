use crate::logic::ProseState;
use crate::message::{
    Align, ParagraphStyle, ProseCommand, ProseRefusal, TabAlignment, TabLeader, TabStop,
};
use ambre_core::{PrintLength, Pt};

fn stop(points: f32, alignment: TabAlignment, leader: TabLeader) -> TabStop {
    TabStop {
        position: PrintLength::<Pt>::new(points),
        alignment,
        leader,
    }
}

fn place(state: &mut ProseState, from: Option<f32>, to: Option<TabStop>) -> bool {
    let block = state.root_blocks()[0];
    let outcome = state.handle_command(ProseCommand::SetTabStop {
        block_id: block,
        from: from.map(PrintLength::<Pt>::new),
        to,
    });
    outcome.update.is_some()
}

/// The refusal an outcome carries, if any.
fn refusal(outcome: &crate::logic::outcome::ProseOutcome) -> Option<ProseRefusal> {
    outcome.display.iter().find_map(|event| match event {
        crate::message::ProseEvent::Error(error) => Some(error.reason.clone()),
        _ => None,
    })
}

fn document() -> ProseState {
    ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built")
}

/// `PROSE-UI-373`: a placed stop reads back at its position, with its
/// alignment and its leader, the stops in the order of their positions.
#[test]
fn a_placed_stop_reads_back_by_position() {
    let mut state = document();
    let block = state.root_blocks()[0];
    let right = stop(400.0, TabAlignment::Right, TabLeader::Dotted);
    let left = stop(72.0, TabAlignment::Left, TabLeader::None);
    assert!(place(&mut state, None, Some(right)));
    assert!(place(&mut state, None, Some(left)));
    assert_eq!(state.tab_stops_of(&block), vec![left, right]);
}

/// `PROSE-UI-373`: a move is one write and one undo step: the undo puts
/// the stop back where it stood.
#[test]
fn a_move_is_one_write_and_one_undo_step() {
    let mut state = document();
    let block = state.root_blocks()[0];
    let first = stop(72.0, TabAlignment::Center, TabLeader::None);
    let moved = stop(144.0, TabAlignment::Center, TabLeader::None);
    assert!(place(&mut state, None, Some(first)));
    assert!(place(&mut state, Some(72.0), Some(moved)));
    assert_eq!(state.tab_stops_of(&block), vec![moved]);
    let _ = state.handle_command(ProseCommand::Undo);
    assert_eq!(state.tab_stops_of(&block), vec![first]);
}

/// `PROSE-FEAT-356`: a stop outside the column, or past the 64 a paragraph
/// holds, is refused, and the document is left as it was.
#[test]
fn a_stop_outside_the_column_or_past_sixty_four_is_refused() {
    let mut state = document();
    let block = state.root_blocks()[0];
    for points in [-1.0, f32::NAN, 2000.0] {
        let outcome = state.handle_command(ProseCommand::SetTabStop {
            block_id: block,
            from: None,
            to: Some(stop(points, TabAlignment::Left, TabLeader::None)),
        });
        assert!(outcome.update.is_none());
        assert_eq!(refusal(&outcome), Some(ProseRefusal::TabStopRefused));
    }
    for n in 0..64_u16 {
        assert!(place(
            &mut state,
            None,
            Some(stop(
                f32::from(n) * 10.0,
                TabAlignment::Left,
                TabLeader::None
            ))
        ));
    }
    let outcome = state.handle_command(ProseCommand::SetTabStop {
        block_id: block,
        from: None,
        to: Some(stop(700.0, TabAlignment::Left, TabLeader::None)),
    });
    assert_eq!(refusal(&outcome), Some(ProseRefusal::TabStopRefused));
    assert_eq!(state.tab_stops_of(&block).len(), 64);
    // A move among the 64 is not a 65th.
    assert!(place(
        &mut state,
        Some(0.0),
        Some(stop(700.0, TabAlignment::Left, TabLeader::None))
    ));
}

/// `PROSE-UI-374`: a stop write touches no other stop and no other
/// property of the paragraph.
#[test]
fn a_stop_write_touches_no_other_stop_and_no_other_property() {
    let mut state = document();
    let block = state.root_blocks()[0];
    let _ = state.handle_command(ProseCommand::SetParagraphStyle {
        block_id: block,
        style: ParagraphStyle {
            align: Some(Align::Center),
            ..ParagraphStyle::default()
        },
    });
    let kept = stop(36.0, TabAlignment::Left, TabLeader::None);
    assert!(place(&mut state, None, Some(kept)));
    let style = state.paragraph_style_of(&block);
    assert!(place(
        &mut state,
        None,
        Some(stop(200.0, TabAlignment::Decimal, TabLeader::Line))
    ));
    assert!(place(&mut state, Some(200.0), None));
    assert_eq!(state.tab_stops_of(&block), vec![kept]);
    assert_eq!(state.paragraph_style_of(&block), style);
}

/// `PROSE-FEAT-355`: the second half of a split paragraph keeps the stops
/// of the first.
#[test]
fn a_split_keeps_the_stops() {
    let mut state = document();
    let block = state.root_blocks()[0];
    let _ = state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: ambre_core::index::Pos::<crate::message::DocChar>::ZERO,
        text: "Name\tDate".to_owned(),
    });
    let right = stop(300.0, TabAlignment::Right, TabLeader::Dashed);
    assert!(place(&mut state, None, Some(right)));
    let _ = state.handle_command(ProseCommand::SplitBlock {
        block_id: block,
        pos: ambre_core::index::Pos::<crate::message::DocChar>::new(4),
    });
    let blocks = state.root_blocks();
    assert_eq!(blocks.len(), 2);
    for id in blocks {
        assert_eq!(state.tab_stops_of(&id), vec![right]);
    }
}
