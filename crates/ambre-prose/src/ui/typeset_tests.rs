//! Typed punctuation takes its typographic form
//! (`features/ambre-spec-prose-typographic-punctuation.md`).

use super::*;

/// A rig over one paragraph of a document in `tag`, the caret at its end.
fn written_in(tag: &str, text: &str) -> (Rig, BlockId) {
    let mut rig = Rig::new(&[text]);
    rig.logic.handle_command(ProseCommand::SetDocumentLocale {
        locale: ambre_client_core::DocumentLocale::parse(tag).expect("a tag"),
    });
    rig.lay();
    let block = rig.blocks()[0];
    let end = ambre_core::char_len(text).as_axis::<DocChar>().as_end();
    rig.ui.set_caret((block, end));
    (rig, block)
}

/// Deliver what is in flight, and take the layout it answers.
fn settle(rig: &mut Rig) {
    rig.deliver();
    rig.lay();
}

/// Type `text` one key at a time, each answered before the next. The view
/// shows before the answer what it shows after it.
fn type_slowly(rig: &mut Rig, block: BlockId, text: &str) {
    for key in text.chars() {
        rig.type_text(&key.to_string());
        let (drawn, caret) = (rig.ui.shown_text(block), rig.caret().offset);
        settle(rig);
        assert_eq!(rig.ui.shown_text(block), drawn, "after {key:?}");
        assert_eq!(rig.logic.text_of(&block), drawn, "after {key:?}");
        assert_eq!(rig.caret().offset, caret, "after {key:?}");
        assert!(rig.ui.inflight.is_empty());
    }
}

const TYPED: &str = "l'\"or\" : 'oui' !";
const FRENCH: &str = "l\u{2019}\u{ab}\u{a0}or\u{a0}\u{bb}\u{a0}: \u{2019}oui\u{2019}\u{202f}!";

/// `PROSE-UI-546`: the form is drawn with the key, before any answer. A fast
/// typist, and a run held and replayed, get the text of a slow one.
#[test]
fn a_form_is_drawn_with_its_key_at_any_pace() {
    let (mut rig, block) = written_in("fr", "");
    type_slowly(&mut rig, block, TYPED);
    assert_eq!(rig.logic.text_of(&block).as_deref(), Some(FRENCH));

    let (mut fast, block) = written_in("fr", "");
    for key in TYPED.chars() {
        fast.type_text(&key.to_string());
    }
    assert_eq!(fast.ui.shown_text(block).as_deref(), Some(FRENCH));
    settle(&mut fast);
    assert_eq!(fast.logic.text_of(&block).as_deref(), Some(FRENCH));
    assert_eq!(fast.ui.shown_text(block).as_deref(), Some(FRENCH));

    let (mut held, block) = written_in("fr", "");
    held.key(ProseKey::Enter, false, false);
    held.type_text(TYPED);
    settle(&mut held);
    let opened = held.blocks()[1];
    assert_ne!(opened, block);
    assert_eq!(held.logic.text_of(&opened).as_deref(), Some(FRENCH));
}

/// `PROSE-UI-546`: a peer edits the paragraph before the form lands. Both
/// sides end on one text. A peer that reaches the typed characters leaves
/// them as typed.
#[test]
fn a_form_and_an_edit_the_view_had_not_seen_agree() {
    for (at, want) in [(0, "XXoui\u{202f}!"), (3, "ouiXX\u{202f}!"), (4, "oui XX!")] {
        let (mut rig, block) = written_in("fr", "oui ");
        rig.type_text("!");
        // The change lands on the Logic side, and its events wait.
        let update = a_collaborator(&rig)
            .handle_command(ProseCommand::InsertText {
                block_id: block,
                pos: Pos::new(at),
                text: "XX".to_owned(),
            })
            .update
            .expect("a delta");
        let change = rig.logic.apply_remote(&update);
        let answers: Vec<_> = std::mem::take(&mut rig.outbox)
            .into_iter()
            .map(|command| rig.logic.handle_view_command(command))
            .collect();
        let answers = answers.into_iter().flat_map(|answer| answer.display);
        for event in change.into_iter().chain(answers) {
            rig.ui.apply_event(&event);
        }
        rig.lay();
        assert_eq!(rig.ui.shown_text(block).as_deref(), Some(want), "at {at}");
        assert_eq!(rig.logic.text_of(&block).as_deref(), Some(want), "at {at}");
    }
}

/// `PROSE-FEAT-479`: one undo gives the typed characters back with the caret
/// after them, and the writer goes on.
#[test]
fn one_undo_gives_the_typed_character_back() {
    for (tag, text, key, typed, next, whole) in [
        ("fr", "oui ", "!", "oui !", " non", "oui ! non"),
        ("fr", "dit ", "\"", "dit \"", "oui\" non", "dit \"oui\" non"),
        ("en", "don", "'", "don'", "t go", "don't go"),
        ("fr", "oui", ": ", "oui: ", "non", "oui: non"),
    ] {
        let (mut rig, block) = written_in(tag, text);
        type_slowly(&mut rig, block, key);
        assert_ne!(rig.logic.text_of(&block).as_deref(), Some(typed));
        rig.key(ProseKey::Undo, false, true);
        settle(&mut rig);
        assert_eq!(rig.logic.text_of(&block).as_deref(), Some(typed));
        assert_eq!(rig.caret().offset.to_usize(), typed.chars().count());
        type_slowly(&mut rig, block, next);
        assert_eq!(rig.logic.text_of(&block).as_deref(), Some(whole));
    }
}

/// `PROSE-FEAT-475`: Enter gives the colon its space before it parts the
/// paragraph.
#[test]
fn enter_gives_a_colon_its_space() {
    let (mut rig, block) = written_in("fr", "liste");
    type_slowly(&mut rig, block, ":");
    assert_eq!(rig.logic.text_of(&block).as_deref(), Some("liste:"));
    rig.key(ProseKey::Enter, false, false);
    settle(&mut rig);
    assert_eq!(rig.logic.text_of(&block).as_deref(), Some("liste\u{a0}:"));
    assert_eq!(rig.blocks().len(), 2);
}

/// `PROSE-FEAT-478`: a language with no rule, and no language.
#[test]
fn a_language_with_no_rule_keeps_what_was_typed() {
    let (mut rig, block) = written_in("de", "");
    type_slowly(&mut rig, block, TYPED);
    assert_eq!(rig.logic.text_of(&block).as_deref(), Some(TYPED));
    let mut rig = Rig::new(&[""]);
    let block = rig.blocks()[0];
    rig.ui.set_caret((block, Pos::<DocChar>::ZERO));
    type_slowly(&mut rig, block, TYPED);
    assert_eq!(rig.logic.text_of(&block).as_deref(), Some(TYPED));
}

/// `PROSE-FEAT-480`: code, a paste and a drop. No form is drawn even for one
/// frame, so no command asks for one.
#[test]
fn code_and_a_paste_keep_their_characters() {
    // A code mark over the text before the caret.
    let (mut rig, block) = written_in("fr", "let");
    rig.logic.handle_command(ProseCommand::ApplyMark {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(0..3),
        key: "c".into(),
        value: None,
    });
    rig.lay();
    type_slowly(&mut rig, block, TYPED);
    assert_eq!(rig.logic.text_of(&block), Some(format!("let{TYPED}")));
    // A code block.
    let code = append(&mut rig.logic, BlockInit::CodeBlock { lang: None }, "x");
    rig.lay();
    rig.ui.set_caret((code, Pos::<DocChar>::new(1)));
    type_slowly(&mut rig, code, TYPED);
    assert_eq!(rig.logic.text_of(&code), Some(format!("x{TYPED}")));
    // A paste of one plain line.
    let (mut pasted, block) = written_in("fr", "");
    pasted.input(ProseInput::Paste {
        text: TYPED.to_owned(),
        html: None,
        rich: None,
    });
    settle(&mut pasted);
    assert_eq!(pasted.logic.text_of(&block).as_deref(), Some(TYPED));
    for rig in [&rig, &pasted] {
        assert!(
            !rig.sent
                .iter()
                .any(|sent| matches!(sent, ProseCommand::Typeset(_)))
        );
    }
}

/// `PROSE-UI-547`: a composition keeps its preview as typed, and takes its
/// forms once committed. A quote over a selection takes its place.
#[test]
fn a_composition_takes_its_forms_once_committed() {
    let (mut rig, block) = written_in("fr", "");
    rig.input(ProseInput::Compose("l'".to_owned()));
    assert_eq!(rig.sent, vec![]);
    rig.input(ProseInput::ComposeEnd("l'or".to_owned()));
    settle(&mut rig);
    assert_eq!(rig.logic.text_of(&block).as_deref(), Some("l\u{2019}or"));

    let (mut rig, block) = written_in("en", "say yes now");
    rig.ui.set_caret((block, Pos::<DocChar>::new(7)));
    for _ in 0..3 {
        rig.key(ProseKey::Left, true, false);
    }
    rig.type_text("\"");
    settle(&mut rig);
    assert_eq!(
        rig.logic.text_of(&block).as_deref(),
        Some("say \u{201c} now")
    );
}

/// `PROSE-UI-546`: a cell of a table takes the forms of the document too.
#[test]
fn a_table_cell_takes_the_forms() {
    use crate::logic::tables::tests::{cell_at, first_block_of, the_table};
    let (mut rig, block) = written_in("fr", "one");
    rig.logic.handle_command(ProseCommand::InsertTable {
        parent_id: None,
        after_id: Some(block),
        rows: Len::<ambre_bus::app::grid::Row>::new(1),
        cols: Len::<ambre_bus::app::grid::Col>::new(1),
    });
    rig.lay();
    let table = the_table(&rig.logic);
    let cell = crate::logic::outcome::block_id(first_block_of(
        &rig.logic,
        cell_at(&rig.logic, table, 0, 0),
    ));
    rig.ui.set_caret((cell, Pos::<DocChar>::ZERO));
    type_slowly(&mut rig, cell, TYPED);
    assert_eq!(rig.logic.text_of(&cell).as_deref(), Some(FRENCH));
}

/// `PROSE-FEAT-474`: a list marker starts its list beside a form. It is typed
/// key by key or in one run, and a form never takes part in a marker.
#[test]
fn a_list_marker_and_a_form_keep_to_themselves() {
    use crate::message::BlockType;
    const FORMED: &str = "\u{ab}\u{a0}l\u{2019}or\u{a0}\u{bb}\u{202f}!";
    for marker in ["* ", "- ", "1. "] {
        // The marker, then the marks of the item.
        let (mut rig, block) = written_in("fr", "");
        for key in marker.chars() {
            rig.type_text(&key.to_string());
            settle(&mut rig);
        }
        type_slowly(&mut rig, block, "\"l'or\" !");
        assert_eq!(rig.logic.text_of(&block).as_deref(), Some(FORMED));
        assert_eq!(rig.logic.block_type_of(&block), Some(BlockType::ListItem));

        // Both in one run, answered at the end.
        let (mut rig, block) = written_in("fr", "");
        rig.type_text(&format!("{marker}\"l'or\" !"));
        settle(&mut rig);
        settle(&mut rig);
        assert_eq!(
            rig.logic.text_of(&block).as_deref(),
            Some(FORMED),
            "{marker}"
        );
        assert_eq!(rig.logic.block_type_of(&block), Some(BlockType::ListItem));

        // The marker typed before marks that have their form.
        let (mut rig, block) = written_in("fr", FORMED);
        rig.ui.set_caret((block, Pos::<DocChar>::ZERO));
        for key in marker.chars() {
            rig.type_text(&key.to_string());
            settle(&mut rig);
        }
        assert_eq!(rig.logic.text_of(&block).as_deref(), Some(FORMED));
        assert_eq!(rig.logic.block_type_of(&block), Some(BlockType::ListItem));

        // After a mark, the marker is text.
        let (mut rig, block) = written_in("en", "");
        type_slowly(&mut rig, block, &format!("\"{marker}"));
        let text = format!("\u{201c}{marker}");
        assert_eq!(rig.logic.text_of(&block), Some(text));
        assert_eq!(rig.logic.block_type_of(&block), Some(BlockType::Paragraph));
    }
}

/// `PROSE-FEAT-480`: a paste never takes a form: at a caret, over a selection,
/// of several lines or of a page of the web. What the writer types after it
/// takes one, and leaves the pasted colon alone.
#[test]
fn a_paste_never_takes_a_form() {
    const PASTED: &str = "dit \"l'or\" ! oui:";
    for (text, html, over) in [
        (PASTED.to_owned(), None, false),
        (PASTED.to_owned(), None, true),
        (format!("{PASTED}\n{PASTED}"), None, false),
        (PASTED.to_owned(), Some(format!("<p>{PASTED}</p>")), false),
    ] {
        for enter in [false, true] {
            let (mut rig, _) = written_in("fr", if over { "abc" } else { "" });
            if over {
                rig.key(ProseKey::SelectAll, false, false);
            }
            rig.input(ProseInput::Paste {
                text: text.clone(),
                html: html.clone(),
                rich: None,
            });
            settle(&mut rig);
            settle(&mut rig);
            let last = rig.caret().block_id;
            assert_eq!(rig.logic.text_of(&last).as_deref(), Some(PASTED), "{text}");
            if enter {
                rig.key(ProseKey::Enter, false, false);
            } else {
                rig.type_text(" ");
            }
            settle(&mut rig);
            let kept = if enter { "" } else { " " };
            assert_eq!(rig.logic.text_of(&last), Some(format!("{PASTED}{kept}")));
            for pasted in rig.blocks() {
                let text = rig.logic.text_of(&pasted).unwrap_or_default();
                assert!(text.is_empty() || text.starts_with(PASTED), "{text}");
            }
            assert!(
                !rig.sent
                    .iter()
                    .any(|sent| matches!(sent, ProseCommand::Typeset(_)))
            );
        }
    }
}

/// `PROSE-FEAT-475`: a colon given back by an undo stays as typed at Enter.
#[test]
fn a_colon_given_back_stays_bare_at_enter() {
    let (mut rig, block) = written_in("fr", "");
    type_slowly(&mut rig, block, "oui:");
    rig.key(ProseKey::Enter, false, false);
    settle(&mut rig);
    assert_eq!(rig.logic.text_of(&block).as_deref(), Some("oui\u{a0}:"));
    rig.key(ProseKey::Undo, false, false);
    settle(&mut rig);
    rig.key(ProseKey::Undo, false, false);
    settle(&mut rig);
    assert_eq!(rig.logic.text_of(&block).as_deref(), Some("oui:"));
    rig.key(ProseKey::Enter, false, false);
    settle(&mut rig);
    assert_eq!(rig.logic.text_of(&block).as_deref(), Some("oui:"));
}
