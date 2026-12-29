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

/// The two marks of the weight.
const WEIGHTS: [MarkRoot; 2] = [MarkRoot::Bold, MarkRoot::Regular];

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
    assert_eq!(drawn, [(blue, Some(line)), (ink, Some(line))]);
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

/// The three properties a style gives besides the weight, each with its mark.
const LOOKS: [MarkRoot; 3] = [MarkRoot::Italic, MarkRoot::Underline, MarkRoot::Strike];

/// A quote that reads "Title", whose style draws both lines too.
fn quoted() -> (ProseState, BlockId) {
    let (mut state, block) = titled(ParagraphKind::Quote);
    for root in [MarkRoot::Underline, MarkRoot::Strike] {
        state.handle_command(ProseCommand::Style(StyleCommand::EditStyle {
            style: StyleId::new("quote".to_owned()),
            edit: StyleEdit::SetMark {
                key: root.key(),
                value: None,
            },
        }));
    }
    (state, block)
}

fn turn(
    state: &mut ProseState,
    (anchor, focus): (Spot, Spot),
    root: MarkRoot,
    action: MarkAction,
) -> crate::logic::outcome::ProseOutcome {
    state.handle_command(ProseCommand::FormatSelection {
        anchor,
        focus,
        key: root.key(),
        action,
    })
}

/// What the buttons of the three properties show over a selection.
fn shown(state: &mut ProseState, over: (Spot, Spot)) -> [TriState; 3] {
    let marks = read(state, over);
    [marks.italic, marks.underline, marks.strikethrough]
}

/// Whether each run of `block` draws italic, underlined and struck, as the
/// page lays it out over the slant of the block.
fn looks(state: &ProseState, block: BlockId) -> Vec<[bool; 3]> {
    let id = crate::logic::outcome::tree_id(block);
    let tree = document::blocks(&state.doc);
    let defaults = document::read_defaults(&state.doc, &state.roots);
    let style = crate::logic::layout::effective::EffectiveStyle::resolve(
        &defaults,
        &tree,
        &id,
        Weight::Regular,
    );
    let text = document::get_block_text(&state.doc, &id);
    let named = document::sheet::style_of_block(&tree, &id);
    let (_, spans) = marked_text(&text, &state.sheet(), named.as_ref(), &|_| None);
    let looks = spans.into_iter().map(|span| {
        [
            span.italic.unwrap_or(style.slant).as_bool(),
            span.underline.is_some_and(|line| line.as_bool()),
            span.strike.is_some_and(|line| line.as_bool()),
        ]
    });
    looks.collect()
}

/// `PROSE-FEAT-544`: italic, underline and strike-through off over part of a
/// quote whose style gives the three draw it plain. Back on, they leave no
/// mark behind them.
#[test]
fn a_text_turns_off_what_its_style_gives() {
    let (mut state, block) = quoted();
    let (two, all) = (spots(block, 0, 2), spots(block, 0, 5));
    assert_eq!(shown(&mut state, all), [TriState::On; 3]);
    for root in LOOKS {
        let out = turn(&mut state, two, root, MarkAction::Remove);
        assert!(out.update.is_some(), "{root:?} off writes");
    }
    assert_eq!(shown(&mut state, two), [TriState::Off; 3]);
    assert_eq!(shown(&mut state, all), [TriState::Mixed; 3]);
    assert_eq!(looks(&state, block), [[false; 3], [true; 3]]);
    for root in LOOKS {
        turn(&mut state, all, root, MarkAction::Apply);
    }
    assert_eq!(looks(&state, block), [[true; 3]]);
    let body = state.body_of(&crate::logic::outcome::tree_id(block));
    let runs = crate::logic::text::marked_runs(
        &body.expect("the quote"),
        Span::<DocChar>::from_usize_range(0..5),
    );
    assert!(runs.iter().all(|run| run.marks.is_empty()), "{runs:?}");
}

/// `PROSE-FEAT-544`: a style turns off what its parent or its built-in
/// gives, and holds one of the two marks of each property.
#[test]
fn a_style_turns_off_what_it_would_take() {
    let (mut state, block) = quoted();
    let style = StyleId::new("quote".to_owned());
    for root in LOOKS {
        let off = root.off().expect("a mark that turns it off");
        for (key, wanted) in [(off, false), (root, true), (off, false)] {
            state.handle_command(ProseCommand::Style(StyleCommand::EditStyle {
                style: style.clone(),
                edit: StyleEdit::SetMark {
                    key: key.key(),
                    value: None,
                },
            }));
            let held = state.sheet().marks_of(&style);
            let both = [root, off].map(|root| held.contains_key(&root.key()));
            assert_eq!(both, [wanted, !wanted], "{root:?}");
        }
    }
    assert_eq!(shown(&mut state, spots(block, 0, 5)), [TriState::Off; 3]);
    assert!(
        looks(&state, block)
            .into_iter()
            .all(|look| look == [false; 3])
    );
}

/// `PROSE-FEAT-544`: one member takes the look of a quote off while another
/// gives it back over other letters. Both read one text, and each letter shows
/// each property on or off, as the buttons say.
#[test]
fn two_members_take_a_look_off_and_give_it_back_at_once() {
    for root in LOOKS {
        let (mut ours, block) = quoted();
        turn(&mut ours, spots(block, 0, 4), root, MarkAction::Remove);
        let mut theirs = ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a document");
        theirs
            .import_snapshot(&ours.export_snapshot())
            .expect("the document imports");
        let given = turn(&mut ours, spots(block, 0, 2), root, MarkAction::Apply);
        let taken = turn(&mut theirs, spots(block, 1, 5), root, MarkAction::Remove);
        theirs.apply_remote(&given.update.expect("our operations"));
        ours.apply_remote(&taken.update.expect("their operations"));
        assert_eq!(looks(&ours, block), looks(&theirs, block), "{root:?}");
        for at in 0..5 {
            let letter = spots(block, at, at + 1);
            let read = shown(&mut ours, letter);
            assert_eq!(read, shown(&mut theirs, letter), "{root:?} at {at}");
            assert!(!read.contains(&TriState::Mixed), "one letter, one look");
        }
        assert_eq!(shown(&mut ours, spots(block, 0, 1)), [TriState::On; 3]);
    }
}
