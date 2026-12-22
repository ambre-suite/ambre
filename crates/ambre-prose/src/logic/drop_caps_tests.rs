use crate::logic::ProseState;
use crate::logic::outcome::ProseOutcome;
use crate::logic::selection::tests::{two_paragraphs, values};
use crate::message::{
    BlockId, DocChar, DropCap, DropCapEdit, DropCapLines, DropCapPlace, DropCapPosition,
    LetterFont, ProseCommand, ProseEvent, ProseRefusal,
};
use ambre_commands::Reading;
use ambre_core::index::Pos;
use ambre_core::{Bounded, FontFamily, PrintLength, Pt};

type Spot = (BlockId, Pos<DocChar>);

fn set(state: &mut ProseState, anchor: Spot, focus: Spot, edit: DropCapEdit) -> ProseOutcome {
    state.handle_command(ProseCommand::SetSelectionDropCap {
        anchor,
        focus,
        edit,
    })
}

fn place(place: DropCapPlace) -> DropCapEdit {
    DropCapEdit {
        place: Some(place),
        ..DropCapEdit::default()
    }
}

fn refusal(outcome: &ProseOutcome) -> Option<ProseRefusal> {
    outcome.display.iter().find_map(|event| match event {
        ProseEvent::Error(error) => Some(error.reason.clone()),
        _ => None,
    })
}

/// `PROSE-FEAT-435`, `PROSE-FEAT-436`: a field already stored is not written
/// again, so the same edit twice exports nothing. The text, the marks and the
/// paragraph style stay as they were.
#[test]
fn setting_a_drop_cap_writes_only_what_differs() {
    let mut state = ProseState::new().expect("a document");
    let (first, _, anchor, _) = two_paragraphs(&mut state);
    let caret = (first, Pos::<DocChar>::new(2));
    let style = state.paragraph_style_of(&first);
    let runs = state.resolved_runs(&first);
    let edit = DropCapEdit {
        place: Some(DropCapPlace::Dropped),
        lines: Some(Bounded::<DropCapLines>::of_u8::<4>()),
        ..DropCapEdit::default()
    };
    assert!(
        set(&mut state, anchor, caret, edit.clone())
            .update
            .is_some()
    );
    let before = state.export_snapshot();
    let again = set(&mut state, anchor, caret, edit);
    assert!(
        again.update.is_none(),
        "nothing differs, nothing is written"
    );
    assert_eq!(state.export_snapshot(), before);
    // The font alone: the lines stay four.
    let font = DropCapEdit {
        font: Some(LetterFont::Family(FontFamily::Serif)),
        ..DropCapEdit::default()
    };
    assert!(set(&mut state, anchor, caret, font).update.is_some());
    let cap = state.drop_cap_of(&first).expect("a drop cap");
    assert_eq!(cap.lines.get(), 4);
    assert_eq!(cap.font, Some(FontFamily::Serif));
    assert_eq!(state.text_of(&first).unwrap_or_default(), "hello");
    assert_eq!(state.paragraph_style_of(&first), style);
    assert_eq!(state.resolved_runs(&first), runs);
}

/// `PROSE-FEAT-435`: a selection over two paragraphs gives both a drop cap,
/// and one undo takes both off.
#[test]
fn a_selection_takes_one_drop_cap_in_one_undo_step() {
    let mut state = ProseState::new().expect("a document");
    let (first, second, anchor, focus) = two_paragraphs(&mut state);
    assert!(
        set(&mut state, anchor, focus, place(DropCapPlace::InMargin))
            .update
            .is_some()
    );
    for block in [first, second] {
        assert_eq!(
            state.drop_cap_of(&block).map(|cap| cap.position),
            Some(DropCapPosition::InMargin)
        );
    }
    let _ = state.handle_command(ProseCommand::Undo);
    assert_eq!(state.drop_cap_of(&first), None);
    assert_eq!(state.drop_cap_of(&second), None);
}

/// `PROSE-FEAT-434`: a distance out of range refuses the whole command, named,
/// and no paragraph of the selection moves.
#[test]
fn a_refused_drop_cap_leaves_the_selection_as_it_was() {
    let mut state = ProseState::new().expect("a document");
    let (first, second, anchor, focus) = two_paragraphs(&mut state);
    let before = state.export_snapshot();
    let edit = DropCapEdit {
        place: Some(DropCapPlace::Dropped),
        distance: Some(PrintLength::<Pt>::new(100.0)),
        ..DropCapEdit::default()
    };
    let outcome = set(&mut state, anchor, focus, edit);
    assert_eq!(refusal(&outcome), Some(ProseRefusal::DropCapRefused));
    assert!(outcome.update.is_none());
    assert_eq!(state.export_snapshot(), before);
    assert_eq!(state.drop_cap_of(&first), None);
    assert_eq!(state.drop_cap_of(&second), None);
}

/// `PROSE-FEAT-437`: a split keeps the drop cap on the paragraph that keeps
/// the start, and the new paragraph carries none.
#[test]
fn a_split_leaves_the_drop_cap_on_the_first_half() {
    let mut state = ProseState::new().expect("a document");
    let block = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "Once upon a time".to_owned(),
    });
    let at = (block, Pos::<DocChar>::ZERO);
    set(&mut state, at, at, place(DropCapPlace::Dropped));
    state.handle_command(ProseCommand::SplitBlock {
        block_id: block,
        pos: Pos::<DocChar>::new(5),
    });
    let blocks = state.root_blocks();
    assert_eq!(blocks.len(), 2);
    assert_eq!(state.drop_cap_of(&blocks[0]), Some(DropCap::dropped()));
    assert_eq!(state.drop_cap_of(&blocks[1]), None);
}

/// `PROSE-UI-447`: the panel reads the drop cap of the selection, and reads
/// mixed over two paragraphs whose drop caps differ.
#[test]
fn the_panel_reads_the_drop_cap_of_the_selection() {
    let mut state = ProseState::new().expect("a document");
    let (first, _, anchor, focus) = two_paragraphs(&mut state);
    assert_eq!(
        values(&mut state, anchor, focus).drop_cap,
        Reading::Uniform(None)
    );
    set(&mut state, anchor, focus, place(DropCapPlace::Dropped));
    assert_eq!(
        values(&mut state, anchor, focus).drop_cap,
        Reading::Uniform(Some(DropCap::dropped()))
    );
    let start = (first, Pos::<DocChar>::ZERO);
    set(&mut state, start, start, place(DropCapPlace::Off));
    assert_eq!(values(&mut state, anchor, focus).drop_cap, Reading::Mixed);
    assert_eq!(
        values(&mut state, start, start).drop_cap,
        Reading::Uniform(None)
    );
}

/// The letter the next layout draws for `block`, when it draws one.
fn laid_letter(state: &mut ProseState, block: BlockId) -> Option<String> {
    let Some(ProseEvent::LayoutShaped { layout }) = state.layout_event() else {
        panic!("the edit is laid out");
    };
    let shaped = layout
        .get::<crate::logic::layout::run::ShapedLayout>()
        .expect("a shaped layout");
    let run = shaped
        .blocks
        .get(&crate::logic::outcome::tree_id(block))
        .expect("the run");
    run.data().letter().map(|letter| letter.text.to_owned())
}

/// `PROSE-UI-445`: the drop cap is a property of the paragraph, so deleting
/// its letter makes the next grapheme cluster the letter.
#[test]
fn deleting_the_letter_drops_the_next_one() {
    let mut state = ProseState::new().expect("a document");
    let block = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "Once upon a time".to_owned(),
    });
    let caret = (block, Pos::<DocChar>::new(2));
    set(&mut state, caret, caret, place(DropCapPlace::Dropped));
    assert_eq!(laid_letter(&mut state, block).as_deref(), Some("O"));
    state.handle_command(ProseCommand::DeleteText {
        block_id: block,
        range: ambre_core::index::Span::<DocChar>::new(
            Pos::<DocChar>::ZERO,
            Pos::<DocChar>::new(1),
        ),
    });
    assert_eq!(laid_letter(&mut state, block).as_deref(), Some("n"));
    assert!(
        state.drop_cap_of(&block).is_some(),
        "the paragraph keeps it"
    );
}
