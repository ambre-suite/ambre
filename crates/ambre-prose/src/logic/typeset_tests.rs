//! The form a typed character takes, on the document.

use super::*;
use crate::message::{BlockId, BlockInit, EditMode, ProseCommand};
use ambre_core::index::Pos;

fn paragraph(text: &str) -> (ProseState, BlockId) {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    state.set_user_id(ambre_core::id::Id::from_bytes([1; 16]));
    let block = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::ZERO,
        text: text.to_owned(),
    });
    (state, block)
}

fn typeset(block: BlockId, at: u32, typed: &str, form: &'static str) -> ProseCommand {
    ProseCommand::Typeset(Typeset {
        block_id: block,
        at: Pos::new(at),
        typed: typed.to_owned(),
        form,
    })
}

/// `PROSE-FEAT-479`: the form is one step, and an undo gives back what was
/// typed. The form keeps the mark of the character it replaces.
#[test]
fn a_form_is_one_step_and_keeps_the_marks() {
    let (mut state, block) = paragraph("ab 'cd");
    state.handle_command(ProseCommand::ApplyMark {
        block_id: block,
        range: Span::from_usize_range(3..4),
        key: "b".into(),
        value: None,
    });
    let before = format!("{:?}", state.marks_of(&block));
    state.handle_command(typeset(block, 2, " '", "\u{a0}\u{2019}"));
    assert_eq!(state.text_of(&block).as_deref(), Some("ab\u{a0}\u{2019}cd"));
    let marks = format!("{:?}", state.marks_of(&block));
    assert!(marks.contains("\"b\""), "{marks}");
    state.handle_command(ProseCommand::Undo);
    assert_eq!(state.text_of(&block).as_deref(), Some("ab 'cd"));
    assert_eq!(format!("{:?}", state.marks_of(&block)), before);
}

/// `PROSE-FEAT-480`: code keeps its characters, whether its block, a mark or
/// a character style says it is code. A text that changed keeps them too.
#[test]
fn code_and_a_changed_text_keep_their_characters() {
    let (mut state, block) = paragraph("a'");
    for wrong in [
        typeset(block, 0, "'", "\u{2019}"),
        typeset(block, 9, "'", "\u{2019}"),
        typeset(block, 1, "", "\u{2019}"),
    ] {
        let outcome = state.handle_command(wrong);
        assert!(outcome.display.is_empty() && outcome.update.is_none());
    }
    state.handle_command(ProseCommand::ApplyMark {
        block_id: block,
        range: Span::from_usize_range(0..2),
        key: "c".into(),
        value: None,
    });
    assert!(format!("{:?}", state.marks_of(&block)).contains("\"c\""));
    let outcome = state.handle_command(typeset(block, 1, "'", "\u{2019}"));
    assert!(outcome.update.is_none());
    assert_eq!(state.text_of(&block).as_deref(), Some("a'"));

    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(block),
        init: BlockInit::CodeBlock { lang: None },
        style_id: None,
    });
    let code = state.root_blocks()[1];
    state.handle_command(ProseCommand::InsertText {
        block_id: code,
        pos: Pos::ZERO,
        text: "'".to_owned(),
    });
    state.handle_command(typeset(code, 0, "'", "\u{2019}"));
    assert_eq!(state.text_of(&code).as_deref(), Some("'"));
}

/// `PROSE-FEAT-481`: while suggesting, the form is a suggested insertion. A
/// space that stood before it is a suggested deletion, and rejecting both
/// gives the text back.
#[test]
fn a_form_typed_while_suggesting_is_suggested() {
    let (mut state, block) = paragraph("oui ");
    state.handle_command(ProseCommand::EnableTrackChanges {
        mode: EditMode::Suggesting,
    });
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::new(4),
        text: "!".to_owned(),
    });
    state.handle_command(typeset(block, 3, " !", "\u{202f}!"));
    assert_eq!(state.text_of(&block).as_deref(), Some("oui \u{202f}!"));
    let kinds: Vec<_> = state.suggestions().iter().map(|s| s.change()).collect();
    assert_eq!(kinds.len(), 2, "{kinds:?}");
    state.handle_command(ProseCommand::Undo);
    assert_eq!(state.text_of(&block).as_deref(), Some("oui !"));
    state.handle_command(ProseCommand::Redo);
    state.handle_command(ProseCommand::Suggestion(
        crate::message::SuggestionVerdict::RejectAll,
    ));
    assert_eq!(state.text_of(&block).as_deref(), Some("oui "));
}

/// `PROSE-FEAT-478`: the layout tells the view the language of the document,
/// and a document that names none has no form.
#[test]
fn the_layout_carries_the_forms_of_the_language() {
    use crate::logic::typography::Typography;
    let (mut state, _) = paragraph("oui");
    assert_eq!(state.shaped_layout().typography, None);
    for (tag, forms) in [
        ("fr-FR", Some(Typography::French)),
        ("en-US", Some(Typography::English)),
        ("de-DE", None),
    ] {
        state.handle_command(ProseCommand::SetDocumentLocale {
            locale: ambre_client_core::DocumentLocale::parse(tag).expect("a tag"),
        });
        assert_eq!(state.shaped_layout().typography, forms, "{tag}");
    }
}

/// `PROSE-FEAT-473`: a reader who turned the forms off gets a layout with none,
/// and turning them on again brings them back. The document does not move.
#[test]
fn a_reader_who_turned_the_forms_off_gets_none() {
    use ambre_client_core::TypedPunctuation;
    let (mut state, _) = paragraph("oui");
    state.handle_command(ProseCommand::SetDocumentLocale {
        locale: ambre_client_core::DocumentLocale::parse("fr").expect("a tag"),
    });
    assert!(state.layout_event().is_some());
    let mut handed = |punctuation| {
        state.set_typed_punctuation(punctuation);
        state.layout_event().map(|event| match event {
            crate::message::ProseEvent::LayoutShaped { layout } => layout
                .get::<crate::logic::layout::run::ShapedLayout>()
                .is_some_and(|l| l.typography.is_some()),
            other => panic!("a layout, not {other:?}"),
        })
    };
    assert_eq!(handed(TypedPunctuation::AsTyped), Some(false));
    assert_eq!(handed(TypedPunctuation::AsTyped), None, "nothing changed");
    assert_eq!(handed(TypedPunctuation::Typographic), Some(true));
}
