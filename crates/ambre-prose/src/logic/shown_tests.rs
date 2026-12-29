use super::*;
use crate::logic::layout::marked::marked_text;
use crate::message::{
    ActiveMarks, BlockId, HeadingLevel, MarkValue, ParagraphKind, ProseCommand, ProseEvent,
    StyleCommand, StyleEdit, TriState,
};
use ambre_commands::Reading;
use ambre_core::index::Pos;

type Spot = (BlockId, Pos<DocChar>);

/// A new document whose first paragraph reads "Title", of the kind given.
fn titled(kind: ParagraphKind) -> (ProseState, BlockId) {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    state.handle_command(ProseCommand::SeedNewDocument);
    let block = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: "Title".to_owned(),
    });
    let at = (block, Pos::<DocChar>::ZERO);
    state.set_selection_kind(at, at, kind);
    (state, block)
}

fn spots(block: BlockId, from: u32, to: u32) -> (Spot, Spot) {
    let at = |at| (block, Pos::<DocChar>::new(at));
    (at(from), at(to))
}

fn read(state: &mut ProseState, (anchor, focus): (Spot, Spot)) -> ActiveMarks {
    let events = state.handle_command(ProseCommand::ReadMarks { anchor, focus });
    let marks = events.display.into_iter().find_map(|event| match event {
        ProseEvent::SelectionMarks { marks, .. } => Some(*marks),
        _ => None,
    });
    marks.expect("the marks of the selection")
}

fn bold(state: &mut ProseState, (anchor, focus): (Spot, Spot), action: MarkAction) {
    let out = state.handle_command(ProseCommand::FormatSelection {
        anchor,
        focus,
        key: MarkRoot::Bold.key(),
        action,
    });
    assert!(out.update.is_some(), "the weight is written");
}

/// The weight each run of `block` draws in, where its marks name one.
fn drawn(state: &ProseState, block: BlockId) -> Vec<Option<Weight>> {
    let id = crate::logic::outcome::tree_id(block);
    let text = document::get_block_text(&state.doc, &id);
    let (_, spans) = marked_text(&text, &state.sheet(), None, &|_| None);
    spans.into_iter().map(|span| span.bold).collect()
}

const H1: ParagraphKind = ParagraphKind::Heading(HeadingLevel::H1);

/// `PROSE-UI-747`: a heading reads the font, the size and the bold it draws
/// in, with text and with none. A quote reads its italic.
#[test]
fn a_block_reads_the_look_its_style_gives() {
    let (mut state, block) = titled(H1);
    for (from, to) in [(0, 5), (2, 2)] {
        let marks = read(&mut state, spots(block, from, to));
        let family = Reading::Uniform(Some(ambre_core::FontFamily::Sans));
        assert_eq!(marks.values.font_family, family);
        let size = Reading::Uniform(ambre_core::FontSize::new(22.0));
        assert_eq!(marks.values.font_size, size);
        assert_eq!((marks.bold, marks.italic), (TriState::On, TriState::Off));
    }
    let (anchor, focus) = spots(block, 0, 5);
    state.handle_command(ProseCommand::DeleteRange { anchor, focus });
    assert_eq!(read(&mut state, spots(block, 0, 0)).bold, TriState::On);
    let (mut state, block) = titled(ParagraphKind::Quote);
    let marks = read(&mut state, spots(block, 0, 5));
    assert_eq!((marks.bold, marks.italic), (TriState::Off, TriState::On));
}

/// `PROSE-UI-747`, `PROSE-FEAT-020`: a colour and an underline of a stored
/// style read and draw on the text of the paragraph that names it.
#[test]
fn a_paragraph_reads_the_colour_and_the_line_of_its_style() {
    let (mut state, block) = titled(H1);
    let style = StyleId::new("heading-1".to_owned());
    let red = mark::validate_value(&MarkRoot::Ink.key(), Some("#c00000")).expect("a colour");
    let edit = |state: &mut ProseState, root: MarkRoot, value: Option<MarkValue>| {
        state.handle_command(ProseCommand::Style(StyleCommand::EditStyle {
            style: style.clone(),
            edit: StyleEdit::SetMark {
                key: root.key(),
                value,
            },
        }))
    };
    edit(&mut state, MarkRoot::Ink, Some(red));
    edit(&mut state, MarkRoot::Underline, None);
    let marks = read(&mut state, spots(block, 0, 5));
    let ink = Some(ambre_core::Rgba::from_bits(0xc000_00ff));
    assert_eq!(marks.values.color, Reading::Uniform(ink));
    assert_eq!(marks.underline, TriState::On);
    // The page draws both, and a colour of the text wins (`PROSE-FEAT-020`).
    let blue = mark::validate_value(&MarkRoot::Ink.key(), Some("#0000ff")).expect("a colour");
    let (anchor, focus) = spots(block, 0, 2);
    state.handle_command(ProseCommand::MarkSelection {
        anchor,
        focus,
        key: MarkRoot::Ink.key(),
        value: Some(blue),
    });
    let id = crate::logic::outcome::tree_id(block);
    let text = document::get_block_text(&state.doc, &id);
    let (_, spans) = marked_text(&text, &state.sheet(), Some(&style), &|_| None);
    let drawn: Vec<_> = spans
        .iter()
        .map(|span| (span.ink, span.underline))
        .collect();
    let line = ambre_core::Underline::Underlined;
    let blue = Some(ambre_core::Rgba::from_bits(0x0000_ffff));
    assert_eq!(drawn, [(blue, line), (ink, line)]);
}

/// `PROSE-FEAT-544`: bold off over two letters of a heading draws them
/// regular, and bold back on leaves no mark of the weight.
#[test]
fn bold_off_in_a_heading_sets_the_regular_weight() {
    let (mut state, block) = titled(H1);
    let (two, all) = (spots(block, 0, 2), spots(block, 0, 5));
    bold(&mut state, two, MarkAction::Remove);
    assert_eq!(read(&mut state, two).bold, TriState::Off);
    assert_eq!(read(&mut state, all).bold, TriState::Mixed);
    assert_eq!(drawn(&state, block), [Some(Weight::Regular)]);
    bold(&mut state, all, MarkAction::Apply);
    assert_eq!(read(&mut state, all).bold, TriState::On);
    assert_eq!(drawn(&state, block), []);
}

/// `PROSE-FEAT-544`: in a paragraph, bold off leaves no mark behind it.
#[test]
fn bold_off_in_a_paragraph_leaves_no_mark() {
    let (mut state, block) = titled(ParagraphKind::Body);
    let all = spots(block, 0, 5);
    bold(&mut state, all, MarkAction::Apply);
    assert_eq!(drawn(&state, block), [Some(Weight::Bold)]);
    bold(&mut state, all, MarkAction::Remove);
    assert_eq!(drawn(&state, block), []);
}

/// `PROSE-FEAT-544`: the text turns off the bold of its character style, and
/// a style turns off the bold of its parent.
#[test]
fn the_nearest_weight_wins() {
    let named = |id: &str, parent: Option<&str>, root: MarkRoot| {
        let style = document::sheet::NamedStyle {
            based_on: parent.map(|parent| StyleId::new(parent.to_owned())),
            marks: [(root.key(), Opaque::default())].into_iter().collect(),
            ..Default::default()
        };
        (StyleId::new(id.to_owned()), style)
    };
    let sheet = StyleSheet::of([
        named("strong", None, MarkRoot::Bold),
        named("quiet", Some("strong"), MarkRoot::Regular),
    ]);
    let weights = |marks: &StyleMarks| WEIGHTS.map(|root| marks.contains_key(&root.key()));
    let quiet = sheet.marks_of(&StyleId::new("quiet".to_owned()));
    assert_eq!(weights(&quiet), [false, true]);
    let direct: StyleMarks = [
        (MarkRoot::CharStyle.key(), Opaque::new("strong".to_owned())),
        (MarkRoot::Regular.key(), Opaque::default()),
    ]
    .into_iter()
    .collect();
    assert_eq!(weights(&styled_marks(&direct, None, &sheet)), [false, true]);
}

/// `PROSE-FEAT-544`: Bold in the edit view of a heading turns the bold off,
/// then on, and the style keeps one of the two marks.
#[test]
fn a_style_holds_one_weight() {
    let (mut state, block) = titled(H1);
    let style = StyleId::new("heading-1".to_owned());
    for (root, wanted) in [
        (MarkRoot::Regular, TriState::Off),
        (MarkRoot::Bold, TriState::On),
    ] {
        state.handle_command(ProseCommand::Style(StyleCommand::EditStyle {
            style: style.clone(),
            edit: StyleEdit::SetMark {
                key: root.key(),
                value: None,
            },
        }));
        assert_eq!(read(&mut state, spots(block, 0, 5)).bold, wanted);
        let held = state.sheet().marks_of(&style);
        assert_eq!(
            WEIGHTS.map(|r| held.contains_key(&r.key())),
            WEIGHTS.map(|r| r == root)
        );
    }
}
