use crate::logic::ProseState;
use crate::message::DocChar;
use crate::message::{Align, ParagraphStyle, ProseCommand, ProseEvent};
use ambre_core::Flag as _;
use ambre_core::index::{Pos, Span};
use ambre_core::{PrintLength, Pt};

/// The fold of one key reads as the count of the runs that carry it and
/// of the runs that lack it. Every order of up to four runs holds it.
#[test]
fn a_folded_key_reads_as_the_counts_of_its_runs() {
    use super::KeySeen;
    use crate::message::TriState;
    for runs in 0_u32..(1 << 4) {
        for len in 0..=4 {
            let carried: Vec<bool> = (0..len).map(|at| runs & (1 << at) != 0).collect();
            let on = carried.iter().filter(|c| **c).count();
            let off = carried.len() - on;
            let counted = match (on, off) {
                (0, _) => TriState::Off,
                (_, 0) => TriState::On,
                _ => TriState::Mixed,
            };
            let folded = carried
                .iter()
                .fold(KeySeen::Unseen, |seen, c| seen.with(*c));
            assert_eq!(folded.state(), counted, "{carried:?}");
        }
    }
}

fn document_with_text(text: &str) -> (ProseState, crate::message::BlockId) {
    let mut state = ProseState::new().expect("a document is built");
    let block = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::ZERO,
        text: text.to_owned(),
    });
    (state, block)
}

/// Whether the rich-text value carries `key` anywhere.
#[test]
fn clearing_a_selection_over_two_blocks_is_one_undo_item() {
    let (mut state, first) = document_with_text("hello");
    state.handle_command(ProseCommand::SplitBlock {
        block_id: first,
        pos: Pos::<DocChar>::new(5),
    });
    let second = state.root_blocks()[1];
    state.handle_command(ProseCommand::InsertText {
        block_id: second,
        pos: Pos::<DocChar>::ZERO,
        text: "world".to_owned(),
    });
    let anchor = (first, Pos::<DocChar>::ZERO);
    let focus = (second, Pos::<DocChar>::new(5));
    for key in [
        crate::logic::document::mark::MarkRoot::Bold,
        crate::logic::document::mark::MarkRoot::Italic,
    ] {
        state.handle_command(ProseCommand::FormatSelection {
            anchor,
            focus,
            key: key.key(),
            action: crate::message::MarkAction::Apply,
        });
    }
    let out = state.handle_command(ProseCommand::ClearSelectionMarks { anchor, focus });
    assert!(out.update.is_some());
    for block in [first, second] {
        assert!(!carries_mark(&state, &block, "\"b\""), "bold is gone");
        assert!(!carries_mark(&state, &block, "\"i\""), "italic is gone");
    }
    state.handle_command(ProseCommand::Undo);
    for block in [first, second] {
        assert!(
            carries_mark(&state, &block, "\"b\""),
            "one undo puts bold back"
        );
        assert!(carries_mark(&state, &block, "\"i\""));
    }
}

#[test]
fn superscript_from_the_panel_applies_and_reads_back_on() {
    let (mut state, block) = document_with_text("x2");
    let anchor = (block, Pos::<DocChar>::new(1));
    let focus = (block, Pos::<DocChar>::new(2));
    let out = state.handle_command(ProseCommand::FormatSelection {
        anchor,
        focus,
        key: crate::logic::document::mark::MarkRoot::Superscript.key(),
        action: crate::message::MarkAction::Apply,
    });
    assert!(out.update.is_some(), "the panel's mark is accepted");
    let read = state.handle_command(ProseCommand::ReadMarks { anchor, focus });
    let marks = read
        .display
        .iter()
        .find_map(|e| match e {
            ProseEvent::SelectionMarks { marks, .. } => Some(marks.clone()),
            _ => None,
        })
        .expect("the marks are read");
    assert_eq!(marks.superscript, crate::message::TriState::On);
    assert_eq!(marks.subscript, crate::message::TriState::Off);
}

/// `PROSE-UI-293`: a selection reads the measure system of the document
/// locale: inches under `en-US`, the metric system under `fr-FR` or no
/// locale.
#[test]
fn a_selection_reads_the_measure_system_of_the_document_locale() {
    use ambre_client_core::{DocumentLocale, MeasureSystem};
    let (mut state, block) = document_with_text("x2");
    let anchor = (block, Pos::<DocChar>::new(0));
    let focus = (block, Pos::<DocChar>::new(2));
    let measure = |state: &mut ProseState| {
        state
            .handle_command(ProseCommand::ReadMarks { anchor, focus })
            .display
            .into_iter()
            .find_map(|e| match e {
                ProseEvent::SelectionMarks { marks, .. } => Some(marks.values.measure),
                _ => None,
            })
            .expect("the marks are read")
    };
    assert_eq!(measure(&mut state), MeasureSystem::Metric);
    for (tag, system) in [
        ("en-US", MeasureSystem::UsCustomary),
        ("fr-FR", MeasureSystem::Metric),
    ] {
        state.handle_command(ProseCommand::SetDocumentLocale {
            locale: DocumentLocale::parse(tag).expect("a tag"),
        });
        assert_eq!(measure(&mut state), system, "{tag}");
    }
}

fn carries_mark(state: &ProseState, block: &crate::message::BlockId, key: &str) -> bool {
    format!("{:?}", state.marks_of(block)).contains(key)
}

/// The width of the first line `block` is laid out in, on the layout
/// the view is handed.
fn laid_width(state: &mut ProseState, block: crate::message::BlockId) -> f32 {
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
    (run.data().full_width()).get()
}

/// `PROSE-UI-207`: a bold or italic mark reaches the glyphs it covers
/// on the next layout, and leaves them when it is removed.
#[test]
fn a_bold_or_italic_mark_reaches_the_glyphs() {
    let (mut state, block) = document_with_text("mmmm mmmm");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let plain = laid_width(&mut state, block);
    for key in ["b", "i"] {
        state.handle_command(ProseCommand::ApplyMark {
            block_id: block,
            range: Span::<DocChar>::from_usize_range(0..4),
            key: key.into(),
            value: None,
        });
        let marked = laid_width(&mut state, block);
        assert!((marked - plain).abs() > 0.5, "{key} changes the glyphs");
        state.handle_command(ProseCommand::RemoveMark {
            block_id: block,
            range: Span::<DocChar>::from_usize_range(0..4),
            key: key.into(),
        });
        let back = laid_width(&mut state, block);
        assert!((back - plain).abs() < 0.01, "removing {key} restores them");
    }
}

/// `PROSE-UI-210`: a size or a font mark reaches the glyphs it covers
/// on the next layout, and leaves them when it is removed.
#[test]
fn a_size_or_font_mark_reaches_the_glyphs() {
    let (mut state, block) = document_with_text("mmmm mmmm");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let plain = laid_width(&mut state, block);
    for (key, value) in [("fs", "24"), ("ff", "Serif"), ("ff", "Monospace")] {
        state.handle_command(ProseCommand::ApplyMark {
            block_id: block,
            range: Span::<DocChar>::from_usize_range(0..4),
            key: key.into(),
            value: Some(crate::logic::document::mark::test_value(value)),
        });
        let marked = laid_width(&mut state, block);
        assert!(
            (marked - plain).abs() > 0.5,
            "{key} {value} changes the glyphs"
        );
        state.handle_command(ProseCommand::RemoveMark {
            block_id: block,
            range: Span::<DocChar>::from_usize_range(0..4),
            key: key.into(),
        });
        let back = laid_width(&mut state, block);
        assert!((back - plain).abs() < 0.01, "removing {key} restores them");
    }
}

#[test]
fn a_size_reaches_the_document_in_its_canonical_spelling() {
    let (mut state, block) = document_with_text("hello");
    state.handle_command(ProseCommand::ApplyMark {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(0..5),
        key: "fs".into(),
        value: Some(crate::logic::document::mark::test_value("11.0")),
    });
    let rendered = format!("{:?}", state.marks_of(&block));
    assert!(rendered.contains("\"11\""), "{rendered}");
}

#[test]
fn a_key_the_registry_does_not_declare_is_refused() {
    let (mut state, block) = document_with_text("hello");
    let outcome = state.handle_command(ProseCommand::ApplyMark {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(0..5),
        key: "no-such-key".into(),
        value: None,
    });
    assert!(outcome.update.is_none());
}

#[test]
fn clearing_the_formatting_leaves_an_anchor_in_place() {
    let (mut state, block) = document_with_text("hello");
    state.handle_command(ProseCommand::ApplyMark {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(0..5),
        key: "b".into(),
        value: None,
    });
    anchor(&mut state, &block, 0..5);
    state.handle_command(ProseCommand::ClearInlineMarks {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(0..5),
    });
    assert!(carries_mark(&state, &block, "cm"));
    assert!(!carries_mark(&state, &block, "\"b\""));
}

#[test]
fn an_empty_range_is_refused() {
    let (mut state, block) = document_with_text("hello");
    let outcome = state.handle_command(ProseCommand::ApplyMark {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(2..2),
        key: "b".into(),
        value: None,
    });
    assert!(outcome.update.is_none());
}

/// Whether an outcome is the refusal rather than a change.
fn refused(outcome: &crate::logic::outcome::ProseOutcome) -> bool {
    matches!(outcome.display.as_slice(), [ProseEvent::Error(_)])
}

/// Anchors a comment over `range` the way its own command does: straight
/// on the text, since a style command refuses the key.
pub(crate) fn anchor(
    state: &mut ProseState,
    block: &crate::message::BlockId,
    range: std::ops::Range<usize>,
) {
    let text =
        crate::logic::document::get_block_text(&state.doc, &crate::logic::outcome::tree_id(*block));
    text.mark(range, "cm", "a-comment-id")
        .expect("the anchor lands");
    state.doc.commit();
}

/// The reason an outcome was refused for, when it was.
fn refusal(outcome: &crate::logic::outcome::ProseOutcome) -> Option<crate::message::ProseRefusal> {
    outcome.display.iter().find_map(|event| match event {
        ProseEvent::Error(error) => Some(error.reason.clone()),
        _ => None,
    })
}

/// The runs of one block, as text and resolved style.
fn runs(
    state: &ProseState,
    block: &crate::message::BlockId,
) -> Vec<(String, crate::logic::document::style::ResolvedStyle)> {
    state.resolved_runs(block)
}

/// The mark covers the range asked for and no character outside it
/// (`PROSE-FEAT-178`).
#[test]
fn a_mark_covers_the_range_and_no_character_outside_it() {
    let (mut state, block) = document_with_text("one two");
    state.handle_command(ProseCommand::ApplyMark {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(0..3),
        key: "b".into(),
        value: None,
    });
    let bolded: String = runs(&state, &block)
        .into_iter()
        .filter(|(_, style)| style.bold.as_bool())
        .map(|(text, _)| text)
        .collect();
    assert_eq!(bolded, "one");
}

/// The value stored is the canonical form of the value supplied
/// (`PROSE-FEAT-290`, `PROSE-FEAT-175`).
#[test]
fn a_colour_reaches_the_document_in_one_spelling() {
    let (mut state, block) = document_with_text("hello");
    state.handle_command(ProseCommand::ApplyMark {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(0..5),
        key: "fg".into(),
        // The opaque eight-digit spelling of the same colour.
        value: Some(crate::logic::document::mark::test_value("#3366CCFF")),
    });
    let rendered = format!("{:?}", state.marks_of(&block));
    assert!(rendered.contains("#3366cc\""), "{rendered}");
}

/// Reading a stored colour and writing it back leaves the bytes unchanged
/// (`PROSE-FEAT-023`).
#[test]
fn a_stored_colour_written_back_leaves_the_bytes_unchanged() {
    for spelling in ["#3366cc", "#3366cc80", "#000000"] {
        let parsed = crate::logic::document::mark::parse_color(spelling).expect("a colour");
        let canonical = crate::logic::document::mark::canonical_color(parsed);
        assert_eq!(
            crate::logic::document::mark::canonical_color(
                crate::logic::document::mark::parse_color(&canonical).expect("a colour")
            ),
            canonical,
            "{spelling}"
        );
    }
}

/// A value the key's grammar refuses is refused before the document is
/// written, and reported (`PROSE-FEAT-022`).
#[test]
fn a_value_the_grammar_refuses_never_reaches_the_document() {
    let (mut state, block) = document_with_text("hello");
    let before = state.export_snapshot();
    for (key, value) in [
        ("fg", Some("not-a-colour")),
        ("fg", Some("#12345")),
        ("fs", Some("0.5")),
        ("fs", Some("2000")),
        ("fs", Some("eleven")),
        // A flag key takes no value, and a keyed one requires one.
        ("b", Some("true")),
        ("ff", None),
    ] {
        let outcome = state.handle_command(ProseCommand::ApplyMark {
            block_id: block,
            range: Span::<DocChar>::from_usize_range(0..5),
            key: key.into(),
            value: value.map(crate::logic::document::mark::test_value),
        });
        assert!(refused(&outcome), "{key} took {value:?}");
        assert!(outcome.update.is_none(), "{key} took {value:?}");
    }
    assert_eq!(state.export_snapshot(), before);
}

/// The style path refuses every anchor its own command owns, and takes
/// the link, which it owns (`PROSE-FEAT-298`).
#[test]
fn a_style_command_never_writes_an_anchor_it_does_not_own() {
    let (mut state, block) = document_with_text("hello");
    let before = state.export_snapshot();
    let thread = format!("cm:{}", ambre_core::Uuid::new().to_hyphenated());
    for key in ["cm", thread.as_str(), "si", "sd", "fn", "ref", "f:pn"] {
        let outcome = state.handle_command(ProseCommand::ApplyMark {
            block_id: block,
            range: Span::<DocChar>::from_usize_range(0..5),
            key: key.into(),
            value: Some(crate::logic::document::mark::test_value("x")),
        });
        assert!(
            matches!(
                refusal(&outcome),
                Some(crate::message::ProseRefusal::AnchorKey(_))
            ),
            "{key} was written"
        );
    }
    assert_eq!(state.export_snapshot(), before);
    let link = state.handle_command(ProseCommand::ApplyMark {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(0..5),
        key: "a".into(),
        value: Some(crate::logic::document::mark::test_value(
            "https://example.org",
        )),
    });
    assert!(link.update.is_some(), "the link is a style command's");
}

/// The style path cannot take an anchor off: a footnote call keeps its
/// mark (`PROSE-FEAT-299`).
#[test]
fn a_style_command_never_removes_an_anchor_it_does_not_own() {
    let (mut state, block) = document_with_text("hello");
    state.handle_command(ProseCommand::InsertFootnote {
        block_id: block,
        pos: Pos::<DocChar>::new(5),
        note_text: "A note.".to_owned(),
    });
    let before = state.export_snapshot();
    let outcome = state.handle_command(ProseCommand::RemoveMark {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(0..6),
        key: "fn".into(),
    });
    assert!(matches!(
        refusal(&outcome),
        Some(crate::message::ProseRefusal::AnchorKey(_))
    ));
    assert_eq!(state.export_snapshot(), before);
}

/// Applying one mark leaves the text, the other marks over the range, and
/// the paragraph settings alone (`PROSE-FEAT-179`).
#[test]
fn applying_a_mark_leaves_the_text_and_the_other_keys_alone() {
    let (mut state, block) = document_with_text("hello");
    state.handle_command(ProseCommand::ApplyMark {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(0..5),
        key: "b".into(),
        value: None,
    });
    state.handle_command(ProseCommand::SetParagraphStyle {
        block_id: block,
        style: ParagraphStyle {
            align: Some(Align::Center),
            ..ParagraphStyle::default()
        },
    });

    state.handle_command(ProseCommand::ApplyMark {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(0..5),
        key: "i".into(),
        value: None,
    });

    assert_eq!(state.text_of(&block).unwrap_or_default(), "hello");
    let (_, style) = runs(&state, &block).remove(0);
    assert!(style.bold.as_bool() && style.italic.as_bool());
    assert_eq!(state.paragraph_style_of(&block).align, Some(Align::Center));
}

/// Removing one key clears it over the range, keeps it outside, and leaves
/// the text and the other keys alone (`PROSE-FEAT-180`, `PROSE-FEAT-287`,
/// `PROSE-FEAT-181`).
#[test]
fn removing_one_key_clears_the_range_and_keeps_the_rest() {
    let (mut state, block) = document_with_text("one two");
    for key in ["b", "i"] {
        state.handle_command(ProseCommand::ApplyMark {
            block_id: block,
            range: Span::<DocChar>::from_usize_range(0..7),
            key: key.into(),
            value: None,
        });
    }

    state.handle_command(ProseCommand::RemoveMark {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(0..3),
        key: "b".into(),
    });

    assert_eq!(state.text_of(&block).unwrap_or_default(), "one two");
    let resolved = runs(&state, &block);
    let bold: String = resolved
        .iter()
        .filter(|(_, style)| style.bold.as_bool())
        .map(|(text, _)| text.clone())
        .collect();
    // The key covers no character of the range, and every one outside it.
    assert_eq!(bold, " two");
    assert!(
        resolved.iter().all(|(_, style)| style.italic.as_bool()),
        "the other key is untouched"
    );
}

/// Clearing removes the presentation marks and the link, keeps the text,
/// and spares an anchor (`PROSE-FEAT-024`, `PROSE-FEAT-288`,
/// `PROSE-FEAT-182`).
#[test]
fn clearing_strips_the_formatting_and_spares_the_anchors() {
    let (mut state, block) = document_with_text("hello");
    for (key, value) in [
        ("b", None),
        ("i", None),
        ("fg", Some("#3366cc")),
        ("a", Some("https://example.org")),
    ] {
        state.handle_command(ProseCommand::ApplyMark {
            block_id: block,
            range: Span::<DocChar>::from_usize_range(0..5),
            key: key.into(),
            value: value.map(crate::logic::document::mark::test_value),
        });
    }

    anchor(&mut state, &block, 0..5);
    state.handle_command(ProseCommand::ClearInlineMarks {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(0..5),
    });

    assert_eq!(state.text_of(&block).unwrap_or_default(), "hello");
    let (_, style) = runs(&state, &block).remove(0);
    assert!(!style.bold.as_bool() && !style.italic.as_bool());
    assert_eq!(style.color, None);
    assert_eq!(style.link, None, "the link is presentation, and it goes");
    assert!(
        carries_mark(&state, &block, "cm"),
        "the comment carries an identity a reset must not destroy"
    );
}

/// Setting a paragraph's settings writes only what differs, and touches no
/// other block (`PROSE-FEAT-025`, `PROSE-FEAT-183`).
#[test]
fn setting_a_paragraph_writes_only_what_differs() {
    let (mut state, block) = document_with_text("hello");
    state.handle_command(ProseCommand::ApplyMark {
        block_id: block,
        range: Span::<DocChar>::from_usize_range(0..5),
        key: "b".into(),
        value: None,
    });
    let wanted = ParagraphStyle {
        align: Some(Align::Center),
        space_before: Some(PrintLength::<Pt>::new(4.0)),
        ..ParagraphStyle::default()
    };
    state.handle_command(ProseCommand::SetParagraphStyle {
        block_id: block,
        style: wanted,
    });
    // A second block, to hold the row that says no other block moves.
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id: Some(block),
        init: crate::message::BlockInit::Paragraph,
        style_id: None,
    });
    let other = *state.root_blocks().last().expect("the paragraph landed");
    let before = state.export_snapshot();

    // The same settings again: every property is already stored, so there
    // is nothing to write and no delta to export.
    let outcome = state.handle_command(ProseCommand::SetParagraphStyle {
        block_id: block,
        style: wanted,
    });
    assert!(outcome.update.is_none());
    assert_eq!(state.export_snapshot(), before);

    assert_eq!(state.text_of(&block).unwrap_or_default(), "hello");
    assert!(runs(&state, &block).remove(0).1.bold.as_bool());
    assert_eq!(
        state.paragraph_style_of(&other).align,
        None,
        "no other block's settings moved"
    );
}

/// Typing at the edge of a span continues it, or does not, by the registry
/// alone (`PROSE-FEAT-007`).
///
/// The applying command names no policy. The document was configured from
/// the registry at construction, so the same key behaves the same way
/// whichever path wrote it.
#[test]
fn typing_at_a_span_edge_follows_the_registry() {
    for (key, value, continues) in [("b", None, true), ("a", Some("https://example.org"), false)] {
        let (mut state, block) = document_with_text("one");
        state.handle_command(ProseCommand::ApplyMark {
            block_id: block,
            range: Span::<DocChar>::from_usize_range(0..3),
            key: key.into(),
            value: value.map(crate::logic::document::mark::test_value),
        });
        state.handle_command(ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::new(3),
            text: "X".to_owned(),
        });
        let covered: String = runs(&state, &block)
            .into_iter()
            .filter(|(_, style)| style.bold.as_bool() || style.link.is_some())
            .map(|(text, _)| text)
            .collect();
        assert_eq!(covered == "oneX", continues, "{key}");
    }
}
