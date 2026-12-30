use ambre_core::index::Pos;

use super::*;
use crate::logic::gestures;
use crate::message::BlockId;

const A: BlockId = BlockId::new(ambre_core::PeerId::new(1), ambre_core::OpCounter::new(0));

fn run(at: u32, delta: i64) -> TextEdit {
    TextEdit {
        block_id: A,
        at: Pos::<DocChar>::new(at),
        delta: Delta::<DocChar>::new(delta),
    }
}

#[test]
fn a_change_the_view_did_not_draw_is_numbered_and_queued() {
    let mut sync = CatchUp::default();
    let (origin, seq, _, _) = sync.stamp(ChangeSource::Import, vec![run(0, 3).into()]);
    assert_eq!(origin, crate::message::ChangeOrigin::Remote);
    assert_eq!(seq, ambre_core::Seq::nth(1));
    assert_eq!(sync.rebase(run(2, 1)), Some(run(5, 1)));
}

#[test]
fn a_change_the_view_has_seen_moves_nothing() {
    let mut sync = CatchUp::default();
    sync.stamp(ChangeSource::Import, vec![run(0, 3).into()]);
    sync.seen = ambre_core::Seq::nth(1);
    assert_eq!(sync.rebase(run(2, 1)), Some(run(2, 1)));
}

#[test]
fn a_drawing_the_document_did_not_follow_is_taken_back() {
    let mut sync = CatchUp {
        predicting: Prediction::Text(vec![run(4, 2)]),
        ..CatchUp::default()
    };
    let (origin, seq, _, edits) = sync.stamp(ChangeSource::Command, Vec::new());
    assert_eq!(origin, crate::message::ChangeOrigin::Remote);
    assert_eq!(seq, ambre_core::Seq::nth(1));
    assert_eq!(edits, vec![run(4, -2).into()]);
}

/// Several people wrote the text one deletion takes, so the document reports
/// it in several runs. The view drew it all the same.
#[test]
fn a_deletion_reported_in_several_runs_is_the_one_the_view_drew() {
    let mut sync = CatchUp {
        predicting: Prediction::Text(vec![run(0, -5)]),
        ..CatchUp::default()
    };
    let runs = vec![run(0, -1), run(0, -2), run(0, -2)];
    let (origin, _, _, edits) = sync.stamp(
        ChangeSource::Command,
        rebase::joined(runs).into_iter().map(Into::into).collect(),
    );
    assert_eq!(origin, crate::message::ChangeOrigin::Local);
    assert_eq!(edits, vec![run(0, -5).into()]);
}

/// A place in a text: a block, and an offset in it.
type Spot = (BlockId, Pos<DocChar>);

/// Every command that names a place, over `start..end` of `block`, or at
/// `start` for a caret. A field goes to `start` of the header or the footer.
fn at_places(block: BlockId, start: u32, end: u32) -> Vec<ProseCommand> {
    use crate::message as m;
    let (pos, tail) = (Pos::<DocChar>::new(start), Pos::<DocChar>::new(end));
    let range = Span::<DocChar>::new(pos, tail);
    let (anchor, focus): (Spot, Spot) = ((block, pos), (block, tail));
    let bold = || m::mark::MarkRoot::Bold.key();
    let text = || "x".to_owned();
    let word = || ambre_core::Validated::parse("world").expect("a word");
    let field = m::HeaderField::PageNumber;
    let mut commands = vec![
        ProseCommand::InsertText {
            block_id: block,
            pos,
            text: text(),
        },
        ProseCommand::DeleteText {
            block_id: block,
            range,
        },
        ProseCommand::DeleteRange { anchor, focus },
        ProseCommand::SplitBlock {
            block_id: block,
            pos,
        },
        ProseCommand::Typeset(m::Typeset {
            block_id: block,
            at: pos,
            typed: "->".to_owned(),
            form: "\u{2192}",
        }),
        gestures::mark(block, range, bold(), None),
        gestures::unmark(block, range, bold()),
        ProseCommand::UpdateCursor {
            pos: m::CursorPosition {
                block_id: block,
                offset: pos,
                anchor: Some(focus),
            },
            told: crate::message::CaretAudience::Peers,
        },
        ProseCommand::CopyRange {
            ticket: ambre_bus::CopyTicket::FIRST,
            anchor,
            focus,
        },
        ProseCommand::Paste {
            at: anchor,
            over: None,
            text: text(),
            html: None,
            payload: None,
            held: crate::message::HeldMarks::default(),
        },
        ProseCommand::Paste {
            at: anchor,
            over: Some(focus),
            text: text(),
            html: None,
            payload: None,
            held: crate::message::HeldMarks::default(),
        },
        ProseCommand::ToggleSelectionMark {
            anchor,
            focus,
            key: bold(),
        },
        ProseCommand::MarkSelection {
            anchor,
            focus,
            key: bold(),
            value: None,
        },
        ProseCommand::ClearSelectionMarks { anchor, focus },
        ProseCommand::SetSelectionParagraph {
            anchor,
            focus,
            style: m::ParagraphStyle::default(),
        },
        ProseCommand::SetSelectionDropCap {
            anchor,
            focus,
            edit: m::DropCapEdit::default(),
        },
        ProseCommand::SetSelectionCase {
            anchor,
            focus,
            step: m::CaseStep::Next,
        },
        ProseCommand::SetSelectionKind {
            anchor,
            focus,
            kind: m::ParagraphKind::Body,
        },
        ProseCommand::ToggleSelectionHeading {
            anchor,
            focus,
            level: m::HeadingLevel::H2,
        },
        ProseCommand::SetSelectionList {
            anchor,
            focus,
            edit: m::ListEdit::On {
                style: m::ListStyle::Bullet,
                marker: Some(m::ListMarker::default()),
            },
        },
        ProseCommand::SetSelectionStyle {
            anchor,
            focus,
            style: m::StyleId::new("u:1".to_owned()),
        },
        ProseCommand::Style(StyleCommand::CreateStyleFromSelection {
            anchor,
            focus,
            name: ambre_core::Opaque::new("Lead".to_owned()),
            kind: crate::logic::document::sheet::StyleKind::Paragraph,
        }),
        ProseCommand::CopyFormat {
            anchor,
            focus,
            step: m::FormatStep::Take,
        },
        ProseCommand::Style(StyleCommand::UpdateStyleToMatch { anchor, focus }),
        ProseCommand::Style(StyleCommand::ClearSourceProperty {
            anchor,
            focus,
            properties: vec![m::SourceProperty::Mark(bold())],
        }),
        ProseCommand::IndentSelection {
            anchor,
            focus,
            step: m::IndentStep::In,
        },
        ProseCommand::MoveSelection {
            anchor,
            focus,
            step: m::MoveStep::Up,
        },
        ProseCommand::DeleteBlocks { anchor, focus },
        ProseCommand::Spelling(SpellingCommand::CorrectSpelling {
            block_id: block,
            range,
            replacement: word(),
        }),
        ProseCommand::Spelling(SpellingCommand::IgnoreSpelling {
            block_id: block,
            range,
        }),
        ProseCommand::Spelling(SpellingCommand::AddToDictionary {
            block_id: block,
            range,
        }),
        ProseCommand::InsertFootnote {
            block_id: block,
            pos,
            note_text: text(),
        },
        ProseCommand::AddComment {
            block_id: block,
            range,
            text: text(),
            now: ambre_core::Instant::<ambre_core::Authored>::new(10),
        },
        ProseCommand::InsertCrossRef {
            block_id: block,
            pos,
            target: crate::message::CrossRefTarget::Block(block),
            kind: m::CrossRefKind::PageNumber,
        },
        ProseCommand::FollowCrossRef {
            block_id: block,
            pos,
        },
    ];
    for target in [m::HfTarget::Regular, m::HfTarget::FirstPage] {
        commands.push(ProseCommand::InsertHeaderField {
            part: None,
            field,
            target,
            pos,
        });
        commands.push(ProseCommand::InsertFooterField {
            part: None,
            field,
            target,
            pos,
        });
    }
    commands
}

/// A document that holds the four bands, and its first paragraph.
fn banded() -> (ProseState, BlockId) {
    use crate::message::{BandState, FirstPage};
    let mut state = ProseState::new().expect("a fresh document");
    for command in [
        ProseCommand::SetHeaderEnabled {
            shown: BandState::On,
        },
        ProseCommand::SetFooterEnabled {
            shown: BandState::On,
        },
        ProseCommand::SetDifferentFirstPage {
            first_page: FirstPage::OwnBands,
        },
    ] {
        state.handle_command(command);
    }
    let body = state.root_blocks()[0];
    (state, body)
}

/// Three characters land at the start of the body and of each band, and the
/// view has not seen them.
fn three_unseen(state: &mut ProseState, body: BlockId) {
    let bands = state.bands();
    let blocks = [
        Some(body),
        bands.header,
        bands.footer,
        bands.header_first,
        bands.footer_first,
    ];
    let edits = blocks.map(|block| {
        TextStep::Edit(TextEdit {
            block_id: block.expect("the block exists"),
            ..run(0, 3)
        })
    });
    state.catchup.stamp(ChangeSource::Import, edits.to_vec());
}

/// `PROSE-UI-185`: each command that names a place goes in where the user
/// saw it, past the three characters the view had not seen.
#[test]
fn every_place_a_command_names_moves_through_an_unseen_change() {
    let (_, body) = banded();
    let mut unmoved = Vec::new();
    for (index, _) in at_places(body, 6, 11).iter().enumerate() {
        let (mut state, body) = banded();
        three_unseen(&mut state, body);
        let sent = at_places(body, 6, 11).swap_remove(index);
        let name = sent.name();
        let moved = at_places(body, 9, 14).swap_remove(index);
        if state.catch_up(sent).ok() != Some(moved) {
            unmoved.push((index, name));
        }
    }
    assert!(unmoved.is_empty(), "left behind: {unmoved:?}");
}
