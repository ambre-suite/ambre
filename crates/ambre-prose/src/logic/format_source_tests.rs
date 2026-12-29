//! The format source and the clear of a direct row.

use crate::logic::ProseState;
use crate::logic::document::mark::MarkRoot;
use crate::logic::document::sheet::{StyleKind, read_sheet};
use crate::logic::selection::tests::two_paragraphs;
use crate::message::{
    Align, BlockId, DocChar, HeadingLevel, MarkAction, ParagraphField, ParagraphStyle,
    ProseCommand, ProseEvent, SourceLevel, SourceProperty, SourceRow, StyleCommand, StyleEdit,
    StyleId,
};
use ambre_core::index::Pos;
use ambre_core::{Opaque, PrintLength, Pt};

type Spot = (BlockId, Pos<DocChar>);

fn at(block: BlockId, pos: u32) -> Spot {
    (block, Pos::<DocChar>::new(pos))
}

fn rows(state: &mut ProseState, anchor: Spot, focus: Spot) -> Vec<SourceRow> {
    state
        .handle_command(ProseCommand::ReadMarks { anchor, focus })
        .display
        .into_iter()
        .find_map(|e| match e {
            ProseEvent::SelectionMarks { marks, .. } => Some(marks.source),
            _ => None,
        })
        .expect("the reading of the selection")
}

fn level_of(rows: &[SourceRow], property: &SourceProperty) -> Option<SourceLevel> {
    rows.iter()
        .find(|row| row.property == *property)
        .map(|row| row.level.clone())
}

fn mark(root: MarkRoot) -> SourceProperty {
    SourceProperty::Mark(root.key())
}

fn format(state: &mut ProseState, anchor: Spot, focus: Spot, root: MarkRoot) {
    state.handle_command(ProseCommand::FormatSelection {
        anchor,
        focus,
        key: root.key(),
        action: MarkAction::Apply,
    });
}

fn make(state: &mut ProseState, spot: Spot, name: &str) -> StyleId {
    state.handle_command(ProseCommand::Style(
        StyleCommand::CreateStyleFromSelection {
            anchor: spot,
            focus: spot,
            name: Opaque::new(name.to_owned()),
            kind: StyleKind::Paragraph,
        },
    ));
    state
        .style_of(&spot.0)
        .expect("the block names the new style")
}

/// A first block in "Lead", based on "Base", which sets italic and a centred
/// alignment. Lead sets a space after. The first two characters are bold.
fn styled() -> (ProseState, BlockId, BlockId, StyleId, StyleId) {
    let mut state = ProseState::new().expect("a document is built");
    let (first, second, _, _) = two_paragraphs(&mut state);
    format(&mut state, at(first, 0), at(first, 5), MarkRoot::Italic);
    state.handle_command(ProseCommand::SetSelectionParagraph {
        anchor: at(first, 0),
        focus: at(first, 0),
        style: ParagraphStyle {
            align: Some(Align::Center),
            ..ParagraphStyle::default()
        },
    });
    let base = make(&mut state, at(first, 0), "Base");
    let lead = make(&mut state, at(first, 0), "Lead");
    state.handle_command(ProseCommand::Style(StyleCommand::EditStyle {
        style: lead.clone(),
        edit: StyleEdit::SetParagraph(ParagraphStyle {
            space_after: Some(PrintLength::<Pt>::new(6.0)),
            ..ParagraphStyle::default()
        }),
    }));
    format(&mut state, at(first, 0), at(first, 2), MarkRoot::Bold);
    (state, first, second, base, lead)
}

/// `PROSE-STYLE-019`, `PROSE-STYLE-020`, `PROSE-STYLE-021`: each property
/// of the first character names its level. A parent that gives a property
/// is named after the style the block names. A later start reads its own
/// first character.
#[test]
fn each_property_names_the_level_that_gives_it() {
    let (mut state, first, second, base, lead) = styled();
    let read = rows(&mut state, at(first, 0), at(second, 3));
    assert_eq!(
        level_of(&read, &mark(MarkRoot::Bold)),
        Some(SourceLevel::Direct)
    );
    assert_eq!(
        level_of(&read, &mark(MarkRoot::Italic)),
        Some(SourceLevel::ParagraphStyle {
            style: lead.clone(),
            giver: Some(base.clone()),
        })
    );
    assert_eq!(
        level_of(
            &read,
            &SourceProperty::Paragraph(ParagraphField::SpaceAfter)
        ),
        Some(SourceLevel::ParagraphStyle {
            style: lead.clone(),
            giver: None,
        })
    );
    assert_eq!(
        level_of(&read, &SourceProperty::Paragraph(ParagraphField::Align)),
        Some(SourceLevel::ParagraphStyle {
            style: lead,
            giver: Some(base),
        })
    );
    assert_eq!(
        level_of(&read, &mark(MarkRoot::FontSize)),
        Some(SourceLevel::Default)
    );
    let later = rows(&mut state, at(first, 3), at(first, 5));
    assert_eq!(
        level_of(&later, &mark(MarkRoot::Bold)),
        None,
        "the third character is not bold"
    );
}

/// `PROSE-STYLE-019`: a heading reads its weight and its size from the
/// built-in, below any style.
#[test]
fn a_heading_reads_its_weight_and_size_from_the_built_in() {
    let mut state = ProseState::new().expect("a document is built");
    let (first, _, _, _) = two_paragraphs(&mut state);
    state.handle_command(ProseCommand::SetSelectionKind {
        anchor: at(first, 0),
        focus: at(first, 0),
        kind: crate::message::ParagraphKind::Heading(HeadingLevel::H1),
    });
    let read = rows(&mut state, at(first, 0), at(first, 0));
    let heading = SourceLevel::BuiltIn(StyleId::new("heading-1".to_owned()));
    assert_eq!(
        level_of(&read, &mark(MarkRoot::Bold)),
        Some(heading.clone())
    );
    assert_eq!(level_of(&read, &mark(MarkRoot::FontSize)), Some(heading));
}

/// `PROSE-STYLE-075`, `PROSE-STYLE-076`: the clear of a direct row takes that
/// one property off every character or block of the selection. It leaves
/// every other property, the styles and the text.
#[test]
fn a_clear_takes_one_direct_property_off_the_selection() {
    let (mut state, first, second, _, lead) = styled();
    format(&mut state, at(first, 0), at(second, 5), MarkRoot::Underline);
    state.handle_command(ProseCommand::SetSelectionParagraph {
        anchor: at(first, 0),
        focus: at(second, 5),
        style: ParagraphStyle {
            indent_left: Some(PrintLength::<Pt>::new(12.0)),
            ..ParagraphStyle::default()
        },
    });
    let sheet_before = read_sheet(&state.doc, &state.roots);
    let clear = |state: &mut ProseState, property: SourceProperty| {
        let out = state.handle_command(ProseCommand::Style(StyleCommand::ClearSourceProperty {
            anchor: at(first, 0),
            focus: at(second, 5),
            properties: vec![property],
        }));
        assert!(out.update.is_some(), "one commit");
    };
    clear(&mut state, mark(MarkRoot::Underline));
    clear(
        &mut state,
        SourceProperty::Paragraph(ParagraphField::IndentLeft),
    );
    for (block, end) in [(first, 5), (second, 5)] {
        let read = rows(&mut state, at(block, 0), at(block, end));
        assert_eq!(
            level_of(&read, &mark(MarkRoot::Underline)),
            None,
            "underline is off"
        );
        assert_eq!(
            level_of(
                &read,
                &SourceProperty::Paragraph(ParagraphField::IndentLeft)
            ),
            None,
            "the indent is off"
        );
        assert_eq!(state.text_of(&block).as_deref().map(str::len), Some(5));
    }
    let read = rows(&mut state, at(first, 0), at(first, 1));
    assert_eq!(
        level_of(&read, &mark(MarkRoot::Bold)),
        Some(SourceLevel::Direct)
    );
    assert_eq!(state.style_of(&first), Some(lead));
    assert_eq!(read_sheet(&state.doc, &state.roots), sheet_before);
}

/// `PROSE-STYLE-017`: the edit view reads, for each property of a style,
/// whether the style sets it or which parent gives it.
#[test]
fn the_sources_of_a_style_name_its_own_fields_and_its_parent() {
    let (state, _, _, base, lead) = styled();
    let read = state.style_sources(&lead);
    assert_eq!(
        level_of(
            &read,
            &SourceProperty::Paragraph(ParagraphField::SpaceAfter)
        ),
        Some(SourceLevel::ParagraphStyle {
            style: lead.clone(),
            giver: None,
        })
    );
    assert_eq!(
        level_of(&read, &SourceProperty::Paragraph(ParagraphField::Align)),
        Some(SourceLevel::ParagraphStyle {
            style: lead,
            giver: Some(base),
        })
    );
    assert_eq!(
        level_of(&read, &mark(MarkRoot::Bold)),
        None,
        "no direct mark"
    );
}
