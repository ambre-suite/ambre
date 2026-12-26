//! The notice of a deletion and its Undo
//! (`features/ambre-spec-prose-style-management.md section 3`).

use super::tests::{fresh, made_style, sheet, style_refusal};
use crate::logic::ProseState;
use crate::logic::document::sheet::NamedStyle;
use crate::message::{ProseCommand, ProseEvent, StyleCommand, StyleGone, StyleId, StyleRefusal};
use ambre_core::Opaque;

fn gone_of(state: &mut ProseState, style: &StyleId) -> StyleGone {
    state
        .handle_command(ProseCommand::Style(StyleCommand::DeleteStyle {
            style: style.clone(),
        }))
        .display
        .into_iter()
        .find_map(|event| match event {
            ProseEvent::StyleDeleted(gone) => Some(*gone),
            _ => None,
        })
        .expect("a deletion says what it changed")
}

/// `PROSE-STYLE-066`: a deletion says the style it marked, its name and the
/// count of paragraphs that now read as its parent. The Undo of its notice
/// makes the entry live again, and every paragraph reads it once more.
#[test]
fn a_deletion_names_its_style_and_count_and_its_undo_restores_it() {
    let (mut state, first, second, anchor, focus) = fresh();
    let id = made_style(&mut state, anchor, focus, "Centred");
    let gone = gone_of(&mut state, &id);
    assert_eq!(gone.style, id);
    assert_eq!(gone.stored, id);
    assert_eq!(gone.name.as_ref().map(Opaque::as_str), Some("Centred"));
    assert_eq!(gone.restyled.get(), 2);
    assert!(sheet(&state).get(&id).is_some_and(NamedStyle::is_deleted));
    let out = state.handle_command(ProseCommand::Style(StyleCommand::RestoreStyle {
        style: id.clone(),
    }));
    assert!(out.update.is_some(), "one commit");
    assert!(sheet(&state).get(&id).is_some_and(|s| !s.is_deleted()));
    for block in [first, second] {
        assert_eq!(state.style_of(&block), Some(id.clone()));
    }
    let again = state.handle_command(ProseCommand::Style(StyleCommand::RestoreStyle {
        style: id,
    }));
    assert_eq!(
        style_refusal(&again),
        Some(StyleRefusal::NoSuchStyle),
        "live already"
    );
}

/// `PROSE-STYLE-066`: an Undo that comes after a new style took the name
/// writes nothing, so two live styles never share one name.
#[test]
fn an_undo_after_the_name_was_taken_writes_nothing() {
    let (mut state, _, _, anchor, focus) = fresh();
    let id = made_style(&mut state, anchor, focus, "Centred");
    gone_of(&mut state, &id);
    state.handle_command(ProseCommand::Style(
        StyleCommand::CreateStyleFromSelection {
            anchor,
            focus,
            name: Opaque::new("Centred".to_owned()),
            kind: crate::logic::document::sheet::StyleKind::Paragraph,
        },
    ));
    let out = state.handle_command(ProseCommand::Style(StyleCommand::RestoreStyle {
        style: id.clone(),
    }));
    assert_eq!(style_refusal(&out), Some(StyleRefusal::NameTaken));
    assert!(sheet(&state).get(&id).is_some_and(NamedStyle::is_deleted));
}
