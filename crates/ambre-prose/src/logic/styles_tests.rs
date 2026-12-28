//! The style commands over one document and over two peers
//! (`features/ambre-spec-prose-style-management.md`).

use crate::logic::ProseState;
use crate::logic::document::mark::MarkRoot;
use crate::logic::document::sheet::{NamedStyle, StyleKind, StyleSheet, read_sheet};
use crate::logic::outcome::{ProseOutcome, tree_id};
use crate::logic::selection::tests::{two_paragraphs, values};
use crate::message::{
    Align, BlockId, DocChar, MarkAction, ParagraphField, ParagraphStyle, ProseCommand, ProseEvent,
    ProseRefusal, SourceProperty, StyleCommand, StyleEdit, StyleId, StyleRefusal,
};
use ambre_core::index::{Pos, Span};
use ambre_core::{Opaque, PrintLength, Pt};

type Spot = (BlockId, Pos<DocChar>);

pub(in crate::logic) fn fresh() -> (ProseState, BlockId, BlockId, Spot, Spot) {
    let mut state = ProseState::new().expect("a document is built");
    let (first, second, anchor, focus) = two_paragraphs(&mut state);
    (state, first, second, anchor, focus)
}

pub(super) fn sheet(state: &ProseState) -> StyleSheet {
    read_sheet(&state.doc, &state.roots)
}

pub(super) fn style_refusal(outcome: &ProseOutcome) -> Option<StyleRefusal> {
    outcome.display.iter().find_map(|event| match event {
        ProseEvent::Error(error) => match &error.reason {
            ProseRefusal::Style(refusal) => Some(*refusal),
            _ => None,
        },
        _ => None,
    })
}

fn centred() -> ParagraphStyle {
    ParagraphStyle {
        align: Some(Align::Center),
        ..ParagraphStyle::default()
    }
}

fn spaced(after: f32) -> ParagraphStyle {
    ParagraphStyle {
        space_after: Some(PrintLength::<Pt>::new(after)),
        ..ParagraphStyle::default()
    }
}

fn create(
    state: &mut ProseState,
    anchor: Spot,
    focus: Spot,
    name: &str,
    kind: StyleKind,
) -> ProseOutcome {
    state.handle_command(ProseCommand::Style(
        StyleCommand::CreateStyleFromSelection {
            anchor,
            focus,
            name: Opaque::new(name.to_owned()),
            kind,
        },
    ))
}

fn edit(state: &mut ProseState, style: &StyleId, edit: StyleEdit) -> ProseOutcome {
    state.handle_command(ProseCommand::Style(StyleCommand::EditStyle {
        style: style.clone(),
        edit,
    }))
}

/// A paragraph style made of two centred paragraphs, both named on it.
pub(in crate::logic) fn made_style(
    state: &mut ProseState,
    anchor: Spot,
    focus: Spot,
    name: &str,
) -> StyleId {
    state.handle_command(ProseCommand::SetSelectionParagraph {
        anchor,
        focus,
        style: centred(),
    });
    let out = create(state, anchor, focus, name, StyleKind::Paragraph);
    assert!(out.update.is_some(), "the style is made");
    state
        .style_of(&anchor.0)
        .expect("the block names the new style")
}

fn body() -> StyleId {
    StyleId::new("body".to_owned())
}

/// `PROSE-STYLE-043`, `PROSE-STYLE-044`, `PROSE-STYLE-045`,
/// `PROSE-STYLE-048`, `PROSE-STYLE-009`. A style made of a selection takes
/// what its first block sets. It is based on the style of that block, and
/// every block names it. One undo takes the whole gesture back.
#[test]
fn a_style_made_of_a_selection_takes_its_settings_and_names_every_block() {
    let (mut state, first, second, anchor, focus) = fresh();
    let id = made_style(&mut state, anchor, focus, "Centred");
    assert!(id.as_str().starts_with("u:"), "{}", id.as_str());
    let sheet = sheet(&state);
    let style = sheet.get(&id).expect("the style is stored");
    assert_eq!(style.name.as_ref().map(Opaque::as_str), Some("Centred"));
    assert_eq!(style.kind, StyleKind::Paragraph);
    assert_eq!(style.based_on, Some(body()));
    assert_eq!(style.paragraph.align, Some(Align::Center));
    for block in [first, second] {
        assert_eq!(state.style_of(&block), Some(id.clone()));
        assert_eq!(
            state.paragraph_style_of(&block).align,
            None,
            "the block no longer sets what its style holds"
        );
    }
    state.handle_command(ProseCommand::Undo);
    for block in [first, second] {
        assert_eq!(state.style_of(&block), None, "one undo, the whole gesture");
        assert_eq!(state.paragraph_style_of(&block).align, Some(Align::Center));
    }
}

/// `PROSE-STYLE-046`, `PROSE-STYLE-047`: a character style takes the marks
/// the whole range shares, and the range names it in their place.
#[test]
fn a_character_style_takes_the_shared_marks_and_names_the_range() {
    let (mut state, first, _, _, _) = fresh();
    let anchor = (first, Pos::<DocChar>::ZERO);
    let focus = (first, Pos::<DocChar>::new(3));
    for key in [MarkRoot::Bold, MarkRoot::Italic] {
        state.handle_command(ProseCommand::FormatSelection {
            anchor,
            focus: if key == MarkRoot::Bold {
                focus
            } else {
                (first, Pos::<DocChar>::new(1))
            },
            key: key.key(),
            action: MarkAction::Apply,
        });
    }
    let out = create(&mut state, anchor, focus, "Strong", StyleKind::Character);
    assert!(out.update.is_some());
    let sheet = sheet(&state);
    let (id, style) = sheet.live().next().expect("one style is stored");
    assert_eq!(style.kind, StyleKind::Character);
    let keys: Vec<&str> = style.marks.keys().map(|key| key.as_str()).collect();
    assert_eq!(keys, ["b"], "italic covers part of the range alone");
    let body = state.body_of(&tree_id(first)).expect("a body");
    let runs = crate::logic::text::marked_runs(&body, Span::<DocChar>::from_usize_range(0..3));
    for run in &runs {
        let keys: Vec<&str> = run.marks.iter().map(|(key, _)| key.as_str()).collect();
        assert!(keys.contains(&"cs"), "{keys:?}");
        assert!(
            !keys.contains(&"b"),
            "the run sheds the bold its style holds"
        );
    }
    let named = runs.first().and_then(|run| {
        run.marks
            .iter()
            .find(|(key, _)| key.as_str() == "cs")
            .map(|(_, value)| value.clone())
    });
    assert_eq!(named, Some(loro::LoroValue::from(id.as_str())));
}

/// An empty name or a taken one is refused, and the refusal writes nothing.
/// The rows of the name check also hold where the panel says why, so the
/// panel tests name them.
#[test]
fn an_empty_or_taken_name_is_refused_and_writes_nothing() {
    let (mut state, first, _, anchor, focus) = fresh();
    made_style(&mut state, anchor, focus, "Centred");
    for (name, refusal) in [
        ("  ", StyleRefusal::EmptyName),
        ("centred", StyleRefusal::NameTaken),
    ] {
        let out = create(&mut state, anchor, focus, name, StyleKind::Paragraph);
        assert!(out.update.is_none(), "{name:?} writes nothing");
        assert_eq!(style_refusal(&out), Some(refusal));
    }
    assert_eq!(sheet(&state).live().count(), 1);
    assert!(state.style_of(&first).is_some());
}

/// `PROSE-STYLE-051`, `PROSE-STYLE-052`, `PROSE-STYLE-009`: an edit writes
/// one field, a reset takes it back, and each is one undo step.
#[test]
fn an_edit_writes_one_field_and_a_reset_takes_it_back() {
    let (mut state, _, _, anchor, focus) = fresh();
    let id = made_style(&mut state, anchor, focus, "Centred");
    assert!(
        edit(&mut state, &id, StyleEdit::SetParagraph(spaced(12.0)))
            .update
            .is_some()
    );
    let paragraph = sheet(&state).paragraph_of(&id);
    assert_eq!(
        paragraph.align,
        Some(Align::Center),
        "the other field stays"
    );
    assert_eq!(paragraph.space_after, Some(PrintLength::<Pt>::new(12.0)));
    edit(
        &mut state,
        &id,
        StyleEdit::Reset(vec![SourceProperty::Paragraph(ParagraphField::Align)]),
    );
    assert_eq!(sheet(&state).paragraph_of(&id).align, None);
    state.handle_command(ProseCommand::Undo);
    let paragraph = sheet(&state).paragraph_of(&id);
    assert_eq!(paragraph.align, Some(Align::Center), "one undo, the reset");
    assert_eq!(paragraph.space_after, Some(PrintLength::<Pt>::new(12.0)));
    let mark = edit(
        &mut state,
        &id,
        StyleEdit::SetMark {
            key: MarkRoot::Italic.key(),
            value: None,
        },
    );
    assert!(mark.update.is_some());
    assert!(
        sheet(&state)
            .marks_of(&id)
            .contains_key(&MarkRoot::Italic.key())
    );
    let link = edit(
        &mut state,
        &id,
        StyleEdit::SetMark {
            key: MarkRoot::Link.key(),
            value: None,
        },
    );
    assert_eq!(style_refusal(&link), Some(StyleRefusal::NotAFormat));
}

/// `PROSE-STYLE-053`, `PROSE-STYLE-068`, `PROSE-STYLE-070`. The first edit
/// of a built-in makes the style that takes its place. The next edits write
/// into it, and its deletion gives the built-in its settings back.
#[test]
fn an_edit_of_a_built_in_writes_into_one_override() {
    let mut state = ProseState::new().expect("a document is built");
    let heading = StyleId::new("heading-1".to_owned());
    let refused = state.handle_command(ProseCommand::Style(StyleCommand::DeleteStyle {
        style: heading.clone(),
    }));
    assert_eq!(style_refusal(&refused), Some(StyleRefusal::BuiltIn));
    edit(&mut state, &heading, StyleEdit::SetParagraph(centred()));
    edit(&mut state, &heading, StyleEdit::SetParagraph(spaced(6.0)));
    let read = sheet(&state);
    let stored: Vec<&StyleId> = read.live().map(|(id, _)| id).collect();
    assert_eq!(stored, [&StyleId::new("o:heading-1".to_owned())]);
    let paragraph = read.paragraph_of(&heading);
    assert_eq!(paragraph.align, Some(Align::Center));
    assert_eq!(paragraph.space_after, Some(PrintLength::<Pt>::new(6.0)));
    let rename = state.handle_command(ProseCommand::Style(StyleCommand::RenameStyle {
        style: StyleId::new("o:heading-1".to_owned()),
        name: Opaque::new("Title".to_owned()),
    }));
    assert_eq!(style_refusal(&rename), Some(StyleRefusal::BuiltIn));
    state.handle_command(ProseCommand::Style(StyleCommand::DeleteStyle {
        style: heading.clone(),
    }));
    assert_eq!(
        sheet(&state).paragraph_of(&heading),
        ParagraphStyle::default()
    );
}

/// `PROSE-STYLE-005`, `PROSE-STYLE-054`, `PROSE-STYLE-055`. A parent of the
/// same kind is taken, and the style keeps its own fields. A cycle or a
/// parent of the other kind is refused.
#[test]
fn a_parent_must_be_of_the_same_kind_and_close_no_cycle() {
    let (mut state, first, second, _, _) = fresh();
    let at = |block| (block, Pos::<DocChar>::ZERO);
    let outer = made_style(&mut state, at(first), at(first), "Outer");
    edit(&mut state, &outer, StyleEdit::SetParagraph(spaced(12.0)));
    state.handle_command(ProseCommand::SetSelectionParagraph {
        anchor: at(second),
        focus: at(second),
        style: spaced(3.0),
    });
    create(
        &mut state,
        at(second),
        at(second),
        "Inner",
        StyleKind::Paragraph,
    );
    let inner = state
        .style_of(&second)
        .expect("the second block names Inner");
    assert!(
        edit(&mut state, &inner, StyleEdit::SetParent(outer.clone()))
            .update
            .is_some()
    );
    let paragraph = sheet(&state).paragraph_of(&inner);
    assert_eq!(paragraph.space_after, Some(PrintLength::<Pt>::new(3.0)));
    assert_eq!(
        paragraph.align,
        Some(Align::Center),
        "read through the parent"
    );
    let cycle = edit(&mut state, &outer, StyleEdit::SetParent(inner.clone()));
    assert_eq!(style_refusal(&cycle), Some(StyleRefusal::Cycle));
    let span = (first, Pos::<DocChar>::new(2));
    state.handle_command(ProseCommand::FormatSelection {
        anchor: at(first),
        focus: span,
        key: MarkRoot::Bold.key(),
        action: MarkAction::Apply,
    });
    create(&mut state, at(first), span, "Strong", StyleKind::Character);
    let strong = sheet(&state)
        .live()
        .find(|(_, style)| style.kind == StyleKind::Character)
        .map(|(id, _)| id.clone())
        .expect("a character style");
    let other = edit(&mut state, &inner, StyleEdit::SetParent(strong.clone()));
    assert_eq!(style_refusal(&other), Some(StyleRefusal::OtherKind));
    let next = edit(&mut state, &inner, StyleEdit::SetNext(Some(strong)));
    assert_eq!(style_refusal(&next), Some(StyleRefusal::OtherKind));
}

/// `PROSE-STYLE-001`, `PROSE-STYLE-061`, `PROSE-STYLE-063`: a rename writes
/// the name alone, every block keeps the id, and a taken name is refused.
#[test]
fn a_rename_keeps_the_id_every_block_names() {
    let (mut state, first, second, anchor, focus) = fresh();
    let id = made_style(&mut state, anchor, focus, "Centred");
    let out = state.handle_command(ProseCommand::Style(StyleCommand::RenameStyle {
        style: id.clone(),
        name: Opaque::new("Middle".to_owned()),
    }));
    assert!(out.update.is_some());
    let read = sheet(&state);
    let style = read.get(&id).expect("the style is stored");
    assert_eq!(style.name.as_ref().map(Opaque::as_str), Some("Middle"));
    for block in [first, second] {
        assert_eq!(state.style_of(&block), Some(id.clone()));
    }
    let same = state.handle_command(ProseCommand::Style(StyleCommand::RenameStyle {
        style: id.clone(),
        name: Opaque::new("middle".to_owned()),
    }));
    assert_eq!(
        style_refusal(&same),
        None,
        "a style may take its own name in other capitals"
    );
    let empty = state.handle_command(ProseCommand::Style(StyleCommand::RenameStyle {
        style: id,
        name: Opaque::new(String::new()),
    }));
    assert_eq!(style_refusal(&empty), Some(StyleRefusal::EmptyName));
}

/// `PROSE-STYLE-002`, `PROSE-STYLE-003`, `PROSE-STYLE-010`,
/// `PROSE-STYLE-065`, `PROSE-STYLE-067`. A deleted style stays stored and
/// named, and it leaves the list. The cascade reads on through its parent.
/// One undo brings it back.
#[test]
fn a_deleted_style_leaves_the_list_and_the_cascade_reads_through_it() {
    let (mut state, first, second, anchor, focus) = fresh();
    let id = made_style(&mut state, anchor, focus, "Centred");
    let listed = |state: &mut ProseState| values(state, anchor, focus).styles.len();
    assert_eq!(listed(&mut state), 1);
    let out = state.handle_command(ProseCommand::Style(StyleCommand::DeleteStyle {
        style: id.clone(),
    }));
    assert!(out.update.is_some());
    let read = sheet(&state);
    assert!(read.get(&id).is_some_and(NamedStyle::is_deleted), "kept");
    assert_eq!(read.paragraph_of(&id).align, None, "the cascade skips it");
    for block in [first, second] {
        assert_eq!(state.style_of(&block), Some(id.clone()), "no block written");
    }
    assert_eq!(listed(&mut state), 0);
    let again = state.handle_command(ProseCommand::Style(StyleCommand::DeleteStyle {
        style: id.clone(),
    }));
    assert_eq!(style_refusal(&again), Some(StyleRefusal::NoSuchStyle));
    let pick = state.handle_command(ProseCommand::SetSelectionStyle {
        anchor,
        focus,
        style: id.clone(),
    });
    assert!(pick.update.is_none(), "a deleted style is no pick");
    state.handle_command(ProseCommand::Undo);
    assert_eq!(sheet(&state).paragraph_of(&id).align, Some(Align::Center));
    assert_eq!(listed(&mut state), 1);
}

/// `PROSE-STYLE-057`, `PROSE-STYLE-059`: an update to match moves what the
/// first block sets into its style, and off every block that names it. With
/// nothing to move, it writes nothing and the reading disables its control.
#[test]
fn an_update_to_match_moves_the_settings_into_the_style() {
    let (mut state, first, second, anchor, focus) = fresh();
    let id = made_style(&mut state, anchor, focus, "Centred");
    let none = state.handle_command(ProseCommand::Style(StyleCommand::UpdateStyleToMatch {
        anchor,
        focus,
    }));
    assert_eq!(style_refusal(&none), Some(StyleRefusal::NothingToMatch));
    let matchable = |state: &mut ProseState| values(state, anchor, focus).matchable;
    assert_eq!(matchable(&mut state), ambre_core::Availability::Disabled);
    state.handle_command(ProseCommand::SetSelectionParagraph {
        anchor,
        focus,
        style: spaced(9.0),
    });
    assert_eq!(matchable(&mut state), ambre_core::Availability::Enabled);
    let out = state.handle_command(ProseCommand::Style(StyleCommand::UpdateStyleToMatch {
        anchor,
        focus,
    }));
    assert!(out.update.is_some());
    assert_eq!(
        sheet(&state).paragraph_of(&id).space_after,
        Some(PrintLength::<Pt>::new(9.0))
    );
    for block in [first, second] {
        assert_eq!(state.paragraph_style_of(&block).space_after, None);
    }
}

/// `PROSE-STYLE-007`, `PROSE-STYLE-072`, `PROSE-STYLE-073`,
/// `PROSE-STYLE-074`. A split at the end opens a paragraph of the next
/// style, and a split inside carries the style. A deleted next style gives
/// the style of the paragraph it ends. A based-on style takes no next.
#[test]
fn a_split_at_the_end_opens_a_paragraph_of_the_next_style() {
    let (mut state, first, second, _, _) = fresh();
    let at = |block, pos| (block, Pos::<DocChar>::new(pos));
    let lead = made_style(&mut state, at(first, 0), at(first, 0), "Lead");
    state.handle_command(ProseCommand::SetSelectionParagraph {
        anchor: at(second, 0),
        focus: at(second, 0),
        style: spaced(4.0),
    });
    create(
        &mut state,
        at(second, 0),
        at(second, 0),
        "Text",
        StyleKind::Paragraph,
    );
    let text = state
        .style_of(&second)
        .expect("the second block names Text");
    edit(&mut state, &lead, StyleEdit::SetNext(Some(text.clone())));
    let split = |state: &mut ProseState, pos: u32| {
        state.handle_command(ProseCommand::SplitBlock {
            block_id: first,
            pos: Pos::<DocChar>::new(pos),
        });
        state.root_blocks()[1]
    };
    let opened = split(&mut state, 5);
    assert_eq!(state.style_of(&opened), Some(text.clone()));
    assert_eq!(
        state.style_of(&first),
        Some(lead.clone()),
        "the source keeps its style"
    );
    assert_eq!(state.paragraph_style_of(&opened), ParagraphStyle::default());
    let inside = split(&mut state, 2);
    assert_eq!(
        state.style_of(&inside),
        Some(lead.clone()),
        "a split inside carries"
    );
    state.handle_command(ProseCommand::SetSelectionStyle {
        anchor: at(first, 0),
        focus: at(first, 0),
        style: text.clone(),
    });
    edit(&mut state, &text, StyleEdit::SetParent(lead.clone()));
    let inherited = split(&mut state, 2);
    assert_eq!(
        state.style_of(&inherited),
        Some(text.clone()),
        "a next style is never inherited"
    );
    state.handle_command(ProseCommand::SetSelectionStyle {
        anchor: at(first, 0),
        focus: at(first, 0),
        style: lead.clone(),
    });
    state.handle_command(ProseCommand::Style(StyleCommand::DeleteStyle {
        style: text,
    }));
    let end = state.text_of(&first).map_or(0, |text| text.chars().count());
    let gone = split(&mut state, u32::try_from(end).expect("a short text"));
    assert_eq!(state.style_of(&gone), Some(lead));
}

/// What a frame row holds still: the text, the style name and the own
/// paragraph fields of every root block.
fn blocks_held(state: &ProseState) -> Vec<(String, Option<StyleId>, ParagraphStyle)> {
    state
        .root_blocks()
        .into_iter()
        .map(|block| {
            (
                state.text_of(&block).unwrap_or_default(),
                state.style_of(&block),
                state.paragraph_style_of(&block),
            )
        })
        .collect()
}

/// `PROSE-STYLE-056`, `PROSE-STYLE-064`, `PROSE-STYLE-071`: an edit, a
/// rename and a deletion write no block, and an edit writes no other style.
#[test]
fn an_edit_a_rename_and_a_deletion_write_no_block() {
    let (mut state, first, second, _, _) = fresh();
    let at = |block| (block, Pos::<DocChar>::ZERO);
    let one = made_style(&mut state, at(first), at(first), "One");
    state.handle_command(ProseCommand::SetSelectionParagraph {
        anchor: at(second),
        focus: at(second),
        style: spaced(2.0),
    });
    create(
        &mut state,
        at(second),
        at(second),
        "Two",
        StyleKind::Paragraph,
    );
    let two = state.style_of(&second).expect("the second block names Two");
    let before = blocks_held(&state);
    let other = sheet(&state).get(&two).cloned();
    edit(&mut state, &one, StyleEdit::SetParagraph(spaced(20.0)));
    assert_eq!(sheet(&state).get(&two).cloned(), other, "no other style");
    state.handle_command(ProseCommand::Style(StyleCommand::RenameStyle {
        style: one.clone(),
        name: Opaque::new("First".to_owned()),
    }));
    state.handle_command(ProseCommand::Style(StyleCommand::DeleteStyle {
        style: one,
    }));
    assert_eq!(blocks_held(&state), before);
}

/// `PROSE-STYLE-006`: where two live styles take the place of one built-in,
/// the built-in resolves to the one of least id.
#[test]
fn several_overrides_resolve_to_the_one_of_least_id() {
    use crate::logic::document::BuiltInStyle;
    use crate::logic::document::sheet::write_named_style;
    let state = ProseState::new().expect("a document is built");
    let quote = StyleId::new("quote".to_owned());
    let built_in = BuiltInStyle::of(&quote).expect("a built-in name");
    for (id, after) in [("u:b", 9.0), ("o:quote", 3.0)] {
        write_named_style(
            &state.doc,
            &StyleId::new(id.to_owned()),
            &NamedStyle {
                overrides: Some(built_in),
                paragraph: spaced(after),
                ..NamedStyle::default()
            },
        )
        .expect("the style is written");
    }
    // The commit notes the styles root, which a read asks first (`PROSE-142`).
    state.doc.commit();
    assert_eq!(
        sheet(&state).paragraph_of(&quote).space_after,
        Some(PrintLength::<Pt>::new(3.0))
    );
}

/// `PROSE-STYLE-008`, `PROSE-STYLE-040`. A style that numbers makes each
/// paragraph of the selection a list item that names it. The item takes the
/// list kind of the style, and follows an edit of that numbering.
#[test]
fn a_style_that_numbers_makes_list_items_that_follow_it() {
    use crate::message::{BlockType, ListStyle, OrderedStyle};
    let (mut state, first, second, anchor, focus) = fresh();
    let id = made_style(&mut state, anchor, focus, "Steps");
    let numbered = ListStyle::Ordered(OrderedStyle::Decimal);
    edit(&mut state, &id, StyleEdit::SetNumbering(Some(numbered)));
    state.handle_command(ProseCommand::SetSelectionStyle {
        anchor,
        focus,
        style: id.clone(),
    });
    for block in [first, second] {
        assert_eq!(state.block_type_of(&block), Some(BlockType::ListItem));
        assert_eq!(state.list_style_of(&block), Some(numbered));
        assert_eq!(state.style_of(&block), Some(id.clone()));
    }
    edit(
        &mut state,
        &id,
        StyleEdit::SetNumbering(Some(ListStyle::Bullet)),
    );
    for block in [first, second] {
        assert_eq!(state.list_style_of(&block), Some(ListStyle::Bullet));
    }
}

/// `PROSE-STYLE-041`, `PROSE-STYLE-042`. A style with no numbering makes a
/// paragraph of each item with no list kind of its own, and keeps an item
/// that has one. The text and the blocks outside the selection stay.
#[test]
fn a_style_with_no_numbering_makes_paragraphs_of_items_without_a_kind() {
    use crate::message::{BlockType, ListStyle, ParagraphKind};
    let (mut state, first, second, anchor, focus) = fresh();
    let at = |block| (block, Pos::<DocChar>::ZERO);
    let numbered = made_style(&mut state, at(first), at(first), "Steps");
    edit(
        &mut state,
        &numbered,
        StyleEdit::SetNumbering(Some(ListStyle::Bullet)),
    );
    state.handle_command(ProseCommand::SetSelectionStyle {
        anchor: at(first),
        focus: at(first),
        style: numbered,
    });
    state.handle_command(ProseCommand::SetSelectionKind {
        anchor: at(second),
        focus: at(second),
        kind: ParagraphKind::List(ListStyle::Bullet),
    });
    state.handle_command(ProseCommand::SplitBlock {
        block_id: second,
        pos: Pos::<DocChar>::new(5),
    });
    let outside = state.root_blocks()[2];
    state.handle_command(ProseCommand::InsertText {
        block_id: outside,
        pos: Pos::<DocChar>::ZERO,
        text: "after".to_owned(),
    });
    let held = blocks_held(&state)[2].clone();
    state.handle_command(ProseCommand::SetSelectionParagraph {
        anchor: at(second),
        focus: at(second),
        style: spaced(1.0),
    });
    create(
        &mut state,
        at(second),
        at(second),
        "Plain",
        StyleKind::Paragraph,
    );
    let plain = state
        .style_of(&second)
        .expect("the second block names Plain");
    state.handle_command(ProseCommand::SetSelectionStyle {
        anchor,
        focus,
        style: plain,
    });
    assert_eq!(state.block_type_of(&first), Some(BlockType::Paragraph));
    assert_eq!(state.block_type_of(&second), Some(BlockType::ListItem));
    assert_eq!(state.list_style_of(&second), Some(ListStyle::Bullet));
    assert_eq!(state.text_of(&first).as_deref(), Some("hello"));
    assert_eq!(state.text_of(&second).as_deref(), Some("world"));
    assert_eq!(blocks_held(&state)[2], held);
}

/// A run takes a live character style through the value write of the
/// panel, and a paragraph style or a deleted one is refused.
#[test]
fn a_range_takes_a_live_character_style() {
    let (mut state, first, second, _, _) = fresh();
    let range = |block| {
        (
            (block, Pos::<DocChar>::ZERO),
            (block, Pos::<DocChar>::new(3)),
        )
    };
    let (anchor, focus) = range(first);
    state.handle_command(ProseCommand::FormatSelection {
        anchor,
        focus,
        key: MarkRoot::Bold.key(),
        action: MarkAction::Apply,
    });
    create(&mut state, anchor, focus, "Strong", StyleKind::Character);
    let strong = sheet(&state)
        .live()
        .next()
        .map(|(id, _)| id.clone())
        .expect("a character style");
    let apply = |state: &mut ProseState, style: &StyleId| {
        let (anchor, focus) = range(second);
        state.handle_command(ProseCommand::MarkSelection {
            anchor,
            focus,
            key: MarkRoot::CharStyle.key(),
            value: crate::logic::document::mark::validate_value(
                &MarkRoot::CharStyle.key(),
                Some(style.as_str()),
            )
            .ok(),
        })
    };
    assert!(apply(&mut state, &strong).update.is_some());
    let text = state.body_of(&tree_id(second)).expect("a body");
    let runs = crate::logic::text::marked_runs(&text, Span::<DocChar>::from_usize_range(0..3));
    assert!(
        runs.iter()
            .all(|run| run.marks.iter().any(|(key, _)| key.as_str() == "cs"))
    );
    assert!(apply(&mut state, &body()).update.is_none());
    state.handle_command(ProseCommand::Style(StyleCommand::DeleteStyle {
        style: strong.clone(),
    }));
    assert!(
        apply(&mut state, &strong).update.is_none(),
        "a deleted style"
    );
}

/// The values of a style read as the panel reads a selection. Each local
/// edit of the style sends them again, so the edit view follows it.
#[test]
fn a_style_reads_its_values_and_an_edit_sends_them_again() {
    let (mut state, _, _, anchor, _) = fresh();
    create(&mut state, anchor, anchor, "Lead", StyleKind::Paragraph);
    let lead = sheet(&state)
        .live()
        .next()
        .map(|(id, _)| id.clone())
        .expect("a style");
    let read = |outcome: &ProseOutcome| {
        outcome.display.iter().find_map(|event| match event {
            ProseEvent::StyleValues(shown) => Some((shown.style.clone(), shown.marks.clone())),
            _ => None,
        })
    };
    edit(&mut state, &lead, StyleEdit::SetParagraph(centred()));
    let (style, marks) = read(&state.handle_command(ProseCommand::Style(
        StyleCommand::ReadStyle {
            style: lead.clone(),
        },
    )))
    .expect("the values of the style");
    assert_eq!(style, lead);
    assert_eq!(
        marks.values.align,
        ambre_commands::Reading::Uniform(Align::Center)
    );
    assert_eq!(
        marks.values.named,
        ambre_commands::Reading::Uniform(Some(lead.clone()))
    );
    let after = edit(&mut state, &lead, StyleEdit::SetParagraph(spaced(6.0)));
    assert!(read(&after).is_some(), "an edit sends the values again");
    let unknown = state.handle_command(ProseCommand::Style(StyleCommand::ReadStyle {
        style: StyleId::new("u:none".to_owned()),
    }));
    assert_eq!(style_refusal(&unknown), Some(StyleRefusal::NoSuchStyle));
}
