use super::{AnnotationIntent, Offered, review_intent};
use crate::logic::layout::run::RunChar;
use crate::message::DocChar;
use crate::message::{ProseCommand, SpellingCommand};
use ambre_core::id::{self, Comment, Id, User};
use ambre_core::index::{Pos, Span};
use ambre_core::{Doc, Point, Px, View};

fn px(value: f32) -> Px<View> {
    Px::<View>::new(value)
}

use crate::logic::outcome::block_id;
use crate::message::{
    BlockId, CommentThread, ProseEvent, Suggestion, SuggestionKind, SuggestionSpan,
};
use crate::ui::state::ProseUiState;
use crate::ui::tests::{down, laid_out};
use ambre_core::{Authored, Instant};

fn view(paragraphs: usize) -> ProseUiState {
    let (_, shaped) = laid_out(paragraphs, 20);
    let mut ui = ProseUiState::default();
    ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
    ui.apply_layout(shaped);
    ui
}

fn text_block(ui: &ProseUiState, nth: usize) -> BlockId {
    let block = ui
        .shaped
        .layout
        .blocks
        .iter()
        .filter(|block| !ui.shaped.blocks[&block.block_id].data().is_empty())
        .nth(nth)
        .expect("a block with text");
    block_id(block.block_id)
}

fn suggestion(block: BlockId, kind: SuggestionKind, start: u32, end: u32) -> Suggestion {
    Suggestion {
        suggestion_id: Id::<id::Suggestion>::mint(),
        author: ambre_core::Validated::<ambre_core::DisplayName>::parse("Ann").ok(),
        user_id: Id::<User>::from_bytes([3; 16]),
        spans: vec![SuggestionSpan {
            kind,
            block_id: block,
            start: Pos::<DocChar>::new(start),
            end: Pos::<DocChar>::new(end),
        }],
    }
}

/// The middle of the characters `start..end` of `block`, on the canvas.
fn middle(ui: &ProseUiState, block: BlockId, start: u32, end: u32) -> Point<Px<View>> {
    let index = ui
        .flow_index(&crate::logic::outcome::tree_id(block))
        .expect("laid out");
    let layout = &ui.shaped.layout.blocks[index.to_usize()];
    let run = ui.shaped.blocks[&layout.block_id].data();
    let part = run.range_boxes(Span::<RunChar>::new(
        Pos::<RunChar>::new(start),
        Pos::<RunChar>::new(end),
    ))[0];
    let piece =
        crate::ui::hit::fragment(layout, layout.page_start, &run.line_tops()).expect("a fragment");
    ui.to_screen(
        block,
        layout.page_start,
        piece,
        Point::new(
            Px::<Doc>::new(((part.x0 + part.x1) / 2.0) as f32),
            Px::<Doc>::new(((part.y0 + part.y1) / 2.0) as f32),
        ),
    )
}

#[test]
fn a_hover_names_the_suggestion_under_the_pointer_and_no_other() {
    let mut ui = view(2);
    let (a, b) = (text_block(&ui, 0), text_block(&ui, 1));
    let first = suggestion(a, SuggestionKind::Insertion, 2, 6);
    let second = suggestion(b, SuggestionKind::Deletion, 3, 8);
    ui.apply_event(&ProseEvent::SuggestionsUpdated {
        mode: crate::message::EditMode::Editing,
        suggestions: vec![first.clone(), second.clone()],
    });
    let at = middle(&ui, a, 2, 6);
    assert!(ui.hover(at));
    let hovered = ui.hovered.expect("a suggestion");
    assert_eq!(hovered.suggestion_id, first.suggestion_id);
    assert!(hovered.rect.x0 <= at.x && at.x < hovered.rect.x1);
    // Moving within it changes nothing; moving onto the other names it.
    assert!(!ui.hover(Point::new(at.x + Px::<View>::new(0.5), at.y)));
    assert!(ui.hover(middle(&ui, b, 3, 8)));
    assert_eq!(
        ui.hovered.map(|h| h.suggestion_id),
        Some(second.suggestion_id)
    );
    // Plain text beside a suggestion names none.
    assert!(ui.hover(middle(&ui, a, 12, 16)));
    assert_eq!(ui.hovered, None);
}

/// A view whose first block underlines its characters 2 to 6.
fn underlined_view() -> (ProseUiState, BlockId, Span<DocChar>) {
    let mut ui = view(2);
    let a = text_block(&ui, 0);
    let range = Span::<DocChar>::new(Pos::<DocChar>::new(2), Pos::<DocChar>::new(6));
    ui.apply_event(&ProseEvent::Misspelled {
        block_id: a,
        ranges: vec![range],
    });
    (ui, a, range)
}

/// `PROSE-UI-248`: a primary press on an underlined word opens nothing and
/// asks for no suggestion, and ends a word a menu named.
#[test]
fn a_primary_press_on_a_misspelled_word_opens_nothing() {
    let (mut ui, a, range) = underlined_view();
    let at = middle(&ui, a, 2, 6);
    assert!(
        ui.misspelling_at(at).is_some(),
        "the word is underlined there"
    );
    assert!(ui.secondary_press_spelling(at).is_some());
    ui.primary_press_spelling();
    assert_eq!(ui.spelling, None, "a primary press ends the menu's word");
    ui.primary_press_spelling();
    assert_eq!(ui.spelling, None, "and opens nothing");
    assert_eq!(ui.misspelling_at(at).map(|(_, r, _)| r), Some(range));
}

/// `PROSE-UI-464`: a secondary press on an underlined word names it for the
/// page menu and asks for its suggestions; the answer fills the group. A
/// secondary press on plain text names none, and a check that no longer
/// finds the word ends it.
#[test]
fn a_secondary_press_on_a_misspelled_word_names_it_and_asks_for_its_suggestions() {
    let (mut ui, a, range) = underlined_view();
    assert_eq!(ui.secondary_press_spelling(middle(&ui, a, 12, 16)), None);
    assert_eq!(ui.spelling, None, "plain text names nothing");
    let at = middle(&ui, a, 2, 6);
    assert_eq!(
        ui.secondary_press_spelling(at),
        Some(ProseCommand::Spelling(SpellingCommand::SuggestSpelling {
            block_id: a,
            range
        }))
    );
    let open = ui.spelling.clone().expect("the menu names the word");
    assert_eq!(open.suggestions, Offered::Waiting);
    let word =
        ambre_core::Validated::<ambre_convert::spelling::SpellWord>::parse("word").expect("a word");
    ui.apply_event(&ProseEvent::SpellingSuggestions {
        block_id: a,
        range,
        suggestions: vec![word.clone()],
    });
    assert_eq!(
        ui.spelling.as_ref().map(|open| open.suggestions.clone()),
        Some(Offered::Ready(vec![word]))
    );
    ui.apply_event(&ProseEvent::Misspelled {
        block_id: a,
        ranges: Vec::new(),
    });
    assert_eq!(ui.spelling, None);
    assert_eq!(ui.misspelling_at(at), None, "nothing is underlined there");
}

/// `PROSE-UI-470`: a finger held still on a misspelled word opens the page
/// menu where it held. The menu leads with the spelling group of the word.
/// A short tap, or a long press on plain text, opens nothing.
#[test]
fn a_long_press_on_a_misspelled_word_opens_its_spelling_menu() {
    let ms = Instant::<ambre_core::PageLoad>::new;
    let (mut ui, a, range) = underlined_view();
    let plain = middle(&ui, a, 12, 16);
    ui.touch_down(plain, ms(0.0));
    assert_eq!(ui.touch_up(ms(600.0)), Some(plain));
    assert_eq!(
        (ui.menu_at, ui.spelling_ask.clone()),
        (None, None),
        "plain text"
    );
    let at = middle(&ui, a, 2, 6);
    ui.touch_down(at, ms(1000.0));
    assert_eq!(ui.touch_up(ms(1100.0)), Some(at));
    assert_eq!(ui.menu_at, None, "a short tap opens nothing");
    ui.touch_down(at, ms(2000.0));
    assert_eq!(ui.touch_up(ms(2600.0)), Some(at), "the tap still lands");
    assert_eq!(ui.menu_at, Some(at));
    assert_eq!(
        ui.spelling_ask,
        Some(ProseCommand::Spelling(SpellingCommand::SuggestSpelling {
            block_id: a,
            range
        }))
    );
    let open = ui.spelling.clone().expect("the menu names the word");
    assert_eq!(open.suggestions, Offered::Waiting);
}

/// `PROSE-UI-466`: each row of the group sends its command for the word the
/// menu names, and ends the menu's word. A pick with no word named sends
/// nothing.
#[test]
fn each_row_of_the_spelling_group_sends_its_command() {
    use crate::ui::commands::SpellingPick;
    let (mut ui, a, range) = underlined_view();
    let at = middle(&ui, a, 2, 6);
    let now = Instant::<Authored>::new(0);
    let word = |text: &str| {
        ambre_core::Validated::<ambre_convert::spelling::SpellWord>::parse(text).expect("a word")
    };
    ui.secondary_press_spelling(at);
    ui.apply_event(&ProseEvent::SpellingSuggestions {
        block_id: a,
        range,
        suggestions: vec![word("one"), word("two")],
    });
    assert_eq!(
        ui.take_intent(
            AnnotationIntent::Spelling(SpellingPick::Suggestion(Pos::from_usize(1))),
            now
        ),
        Some(ProseCommand::Spelling(SpellingCommand::CorrectSpelling {
            block_id: a,
            range,
            replacement: word("two"),
        }))
    );
    assert_eq!(ui.spelling, None, "a pick ends the menu's word");
    assert_eq!(
        ui.take_intent(AnnotationIntent::Spelling(SpellingPick::IgnoreAll), now),
        None,
        "no word, no command"
    );
    ui.secondary_press_spelling(at);
    assert_eq!(
        ui.take_intent(AnnotationIntent::Spelling(SpellingPick::IgnoreAll), now),
        Some(ProseCommand::Spelling(SpellingCommand::IgnoreSpelling {
            block_id: a,
            range
        }))
    );
    ui.secondary_press_spelling(at);
    assert_eq!(
        ui.take_intent(
            AnnotationIntent::Spelling(SpellingPick::AddToDictionary),
            now
        ),
        Some(ProseCommand::Spelling(SpellingCommand::AddToDictionary {
            block_id: a,
            range
        }))
    );
    ui.secondary_press_spelling(at);
    assert_eq!(
        ui.take_intent(
            AnnotationIntent::Spelling(SpellingPick::Suggestion(Pos::from_usize(0))),
            now
        ),
        None,
        "no suggestion answered yet"
    );
}

#[test]
fn each_open_thread_is_lined_up_with_its_anchor() {
    let mut ui = view(3);
    let (a, c) = (text_block(&ui, 0), text_block(&ui, 2));
    let thread = |block, resolved| CommentThread {
        comment_id: Id::<Comment>::mint(),
        anchor_block: Some(block),
        anchor_start: Pos::<DocChar>::new(4),
        anchor_end: Pos::<DocChar>::new(9),
        orphaned: crate::message::AnchorState::Anchored,
        resolved,
        replies: Vec::new(),
    };
    let (first, last, done) = (
        thread(a, ambre_core::ThreadState::Open),
        thread(c, ambre_core::ThreadState::Open),
        thread(a, ambre_core::ThreadState::Resolved),
    );
    ui.apply_event(&ProseEvent::CommentsUpdated {
        threads: vec![first.clone(), done, last.clone()],
    });
    let anchors = ui.thread_anchors();
    let ids: Vec<_> = anchors.iter().map(|anchor| anchor.comment_id).collect();
    assert_eq!(ids, vec![first.comment_id, last.comment_id]);
    let y = middle(&ui, a, 4, 9).y;
    assert!(anchors[0].y <= y && y - anchors[0].y < Px::<View>::new(40.0));
    assert!(anchors[1].y > anchors[0].y);
    // Scrolling moves the anchors with the text.
    ui.scroll_by(down(100.0));
    let moved = ui.thread_anchors();
    assert!(((anchors[0].y - moved[0].y).get() - 100.0 * ui.viewport.scale()).abs() < 0.5);
}

#[test]
fn two_anchors_on_one_line_are_stacked_and_the_first_stays() {
    assert_eq!(
        super::stack(&[px(10.0), px(10.0), px(200.0)], px(64.0)),
        vec![px(10.0), px(74.0), px(200.0)]
    );
}

#[test]
fn the_panel_lists_open_threads_top_to_bottom() {
    let mut ui = view(3);
    let (a, c) = (text_block(&ui, 0), text_block(&ui, 2));
    let thread = |block| CommentThread {
        comment_id: Id::<Comment>::mint(),
        anchor_block: Some(block),
        anchor_start: Pos::<DocChar>::ZERO,
        anchor_end: Pos::<DocChar>::new(3),
        orphaned: crate::message::AnchorState::Anchored,
        resolved: ambre_core::ThreadState::Open,
        replies: Vec::new(),
    };
    let (low, high) = (thread(c), thread(a));
    ui.apply_event(&ProseEvent::CommentsUpdated {
        threads: vec![low.clone(), high.clone()],
    });
    let listed: Vec<_> = ui
        .panel_threads()
        .into_iter()
        .map(|entry| entry.thread.comment_id)
        .collect();
    assert_eq!(listed, vec![high.comment_id, low.comment_id]);
}

#[test]
fn each_intent_becomes_its_command_and_a_focus_scrolls() {
    use super::AnnotationIntent;
    use crate::message::ProseCommand;
    let mut ui = view(80);
    let far = text_block(&ui, 60);
    let id = Id::<Comment>::mint();
    ui.apply_event(&ProseEvent::CommentsUpdated {
        threads: vec![CommentThread {
            comment_id: id,
            anchor_block: Some(far),
            anchor_start: Pos::<DocChar>::ZERO,
            anchor_end: Pos::<DocChar>::new(3),
            orphaned: crate::message::AnchorState::Anchored,
            resolved: ambre_core::ThreadState::Open,
            replies: Vec::new(),
        }],
    });
    assert_eq!(
        ui.take_intent(
            AnnotationIntent::Focus { comment_id: id },
            Instant::<Authored>::new(5)
        ),
        None
    );
    assert!(ui.viewport.scroll_y > Px::<Doc>::new(0.0));
    let reply = AnnotationIntent::Reply {
        comment_id: id,
        text: "ok".to_owned(),
    };
    assert_eq!(
        ui.take_intent(reply, Instant::<Authored>::new(5)),
        Some(ProseCommand::ReplyToComment {
            comment_id: id,
            text: "ok".to_owned(),
            now: Instant::<Authored>::new(5)
        })
    );
    let blank = AnnotationIntent::Reply {
        comment_id: id,
        text: "  ".to_owned(),
    };
    assert_eq!(ui.take_intent(blank, Instant::<Authored>::new(5)), None);
    assert_eq!(
        ui.take_intent(
            AnnotationIntent::Resolve { comment_id: id },
            Instant::<Authored>::new(5)
        ),
        Some(ProseCommand::ResolveComment { comment_id: id })
    );
    let suggestion = Id::<id::Suggestion>::mint();
    assert_eq!(
        ui.take_intent(
            AnnotationIntent::Accept {
                suggestion_id: suggestion
            },
            Instant::<Authored>::new(5)
        ),
        Some(ProseCommand::Suggestion(
            crate::message::SuggestionVerdict::Accept {
                suggestion_id: suggestion
            }
        ))
    );
    assert_eq!(
        ui.take_intent(
            AnnotationIntent::Reject {
                suggestion_id: suggestion
            },
            Instant::<Authored>::new(5)
        ),
        Some(ProseCommand::Suggestion(
            crate::message::SuggestionVerdict::Reject {
                suggestion_id: suggestion
            }
        ))
    );
}

#[test]
fn a_draft_outlives_a_move_and_its_thread_leaving_is_told() {
    use super::LostReply;
    let mut ui = view(3);
    let a = text_block(&ui, 0);
    let thread = || CommentThread {
        comment_id: Id::<Comment>::mint(),
        anchor_block: Some(a),
        anchor_start: Pos::<DocChar>::new(4),
        anchor_end: Pos::<DocChar>::new(9),
        orphaned: crate::message::AnchorState::Anchored,
        resolved: ambre_core::ThreadState::Open,
        replies: Vec::new(),
    };
    let (moved, gone, closed, cut, blank) = (thread(), thread(), thread(), thread(), thread());
    let drafts: std::collections::HashMap<_, _> = [
        (moved.comment_id, "half a reply".to_owned()),
        (gone.comment_id, "lost".to_owned()),
        (closed.comment_id, "lost".to_owned()),
        (cut.comment_id, "lost".to_owned()),
        (blank.comment_id, " ".to_owned()),
    ]
    .into();
    let all = vec![
        moved.clone(),
        gone.clone(),
        closed.clone(),
        cut.clone(),
        blank.clone(),
    ];
    ui.apply_event(&ProseEvent::CommentsUpdated {
        threads: all.clone(),
    });
    assert!(ui.lost_drafts(&drafts).is_empty(), "every thread is open");

    // A scroll and a peer's text above move the thread: its draft stays.
    ui.scroll_by(down(120.0));
    let mut shifted = all.clone();
    shifted[0].anchor_start = Pos::<DocChar>::new(7);
    ui.apply_event(&ProseEvent::CommentsUpdated { threads: shifted });
    assert!(ui.lost_drafts(&drafts).is_empty(), "a move keeps the draft");

    // A peer deletes one, resolves one and cuts the text of another.
    let mut after = vec![moved.clone(), closed, cut];
    after[1].resolved = ambre_core::ThreadState::Resolved;
    after[2].orphaned = crate::message::AnchorState::Orphaned;
    ui.apply_event(&ProseEvent::CommentsUpdated { threads: after });
    let mut lost = ui.lost_drafts(&drafts);
    lost.sort_by_key(|(id, _)| *id.as_bytes());
    let mut expected = vec![
        (gone.comment_id, Some(LostReply::Deleted)),
        (all[2].comment_id, Some(LostReply::Resolved)),
        (all[3].comment_id, Some(LostReply::Orphaned)),
        (blank.comment_id, None),
    ];
    expected.sort_by_key(|(id, _)| *id.as_bytes());
    assert_eq!(
        lost, expected,
        "each departure is told, an empty field is not"
    );
}

/// The caret just before `offset` of `block`, with no selection.
fn caret(ui: &mut ProseUiState, block: BlockId, offset: u32) {
    ui.cursor = Some(crate::message::CursorPosition {
        block_id: block,
        offset: Pos::<DocChar>::new(offset),
        anchor: None,
    });
}

/// `PROSE-UI-272`: with no pointer over any suggestion, the popover sits
/// on the suggestion that holds the character after the caret, over that
/// character. A caret at the end of a suggestion, where typing goes on,
/// names none. A hover still wins over the caret.
#[test]
fn the_caret_in_a_suggestion_raises_its_popover_with_no_hover() {
    let mut ui = view(2);
    let (a, b) = (text_block(&ui, 0), text_block(&ui, 1));
    let first = suggestion(a, SuggestionKind::Insertion, 2, 6);
    let second = suggestion(b, SuggestionKind::Deletion, 3, 8);
    ui.apply_event(&ProseEvent::SuggestionsUpdated {
        mode: crate::message::EditMode::Editing,
        suggestions: vec![first.clone(), second.clone()],
    });
    assert_eq!(ui.hovered, None);
    caret(&mut ui, a, 1);
    assert_eq!(ui.popover_suggestion(), None, "before the suggestion");
    for offset in 2..6 {
        caret(&mut ui, a, offset);
        let at = ui.popover_suggestion().expect("the caret's suggestion");
        assert_eq!(at.suggestion_id, first.suggestion_id, "offset {offset}");
        let glyph = middle(&ui, a, offset, offset + 1);
        assert!(at.rect.contains(glyph), "over the glyph after the caret");
    }
    caret(&mut ui, a, 6);
    assert_eq!(ui.popover_suggestion(), None, "at its end");
    caret(&mut ui, b, 3);
    assert_eq!(
        ui.suggestion_at_caret().map(|s| s.suggestion_id),
        Some(second.suggestion_id)
    );
    ui.hover(middle(&ui, a, 2, 6));
    assert_eq!(
        ui.popover_suggestion().map(|s| s.suggestion_id),
        Some(first.suggestion_id),
        "the pointer wins"
    );
}

/// `PROSE-UI-273`: the accept and reject commands each hand the view the
/// popover's own intent for the suggestion at the caret. With no
/// suggestion there, or for another command, they hand nothing.
#[test]
fn the_review_commands_rule_on_the_suggestion_at_the_caret() {
    use crate::ui::commands::{ACCEPT_SUGGESTION, BOLD, REJECT_SUGGESTION};
    let mut ui = view(1);
    let a = text_block(&ui, 0);
    let one = suggestion(a, SuggestionKind::Insertion, 2, 6);
    ui.apply_event(&ProseEvent::SuggestionsUpdated {
        mode: crate::message::EditMode::Editing,
        suggestions: vec![one.clone()],
    });
    caret(&mut ui, a, 3);
    let at = ui.suggestion_at_caret();
    let id = one.suggestion_id;
    assert_eq!(
        review_intent(ACCEPT_SUGGESTION, at),
        Some(AnnotationIntent::Accept { suggestion_id: id })
    );
    assert_eq!(
        review_intent(REJECT_SUGGESTION, at),
        Some(AnnotationIntent::Reject { suggestion_id: id })
    );
    assert_eq!(review_intent(BOLD, at), None);
    assert_eq!(review_intent(ACCEPT_SUGGESTION, None), None);
    let now = Instant::<Authored>::new(0);
    assert_eq!(
        ui.take_intent(AnnotationIntent::Accept { suggestion_id: id }, now),
        Some(ProseCommand::Suggestion(
            crate::message::SuggestionVerdict::Accept { suggestion_id: id }
        ))
    );
}

#[test]
fn a_suggestion_that_leaves_the_list_takes_its_popover_along() {
    let mut ui = view(1);
    let a = text_block(&ui, 0);
    let one = suggestion(a, SuggestionKind::Insertion, 2, 6);
    ui.apply_event(&ProseEvent::SuggestionsUpdated {
        mode: crate::message::EditMode::Editing,
        suggestions: vec![one.clone()],
    });
    ui.hover(middle(&ui, a, 2, 6));
    assert!(ui.hovered.is_some());
    ui.apply_event(&ProseEvent::SuggestionsUpdated {
        mode: crate::message::EditMode::Editing,
        suggestions: Vec::new(),
    });
    assert_eq!(ui.hovered, None);
}
