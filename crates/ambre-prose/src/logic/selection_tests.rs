use crate::logic::ProseState;
use crate::logic::document::mark::MarkRoot;
use crate::logic::gestures;
use crate::logic::outcome::ProseOutcome;
use crate::message::{
    Align, BlockId, BlockType, ListStyle, ParagraphStyle, ProseCommand, ProseEvent,
};
use crate::message::{
    DocChar, HeadingLevel, IndentStep, OrderedStyle, ParagraphKind, SelectionValues,
};
use ambre_commands::Reading;
use ambre_core::crdt::CrdtName as _;
use ambre_core::index::Pos;
use ambre_core::{FontFamily, PrintLength, Pt};

type Spot = (BlockId, Pos<DocChar>);

/// A document of two paragraphs, "hello" and "world", and the selection
/// from the start of the first to the end of the second.
pub(crate) fn two_paragraphs(state: &mut ProseState) -> (BlockId, BlockId, Spot, Spot) {
    let first = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: first,
        pos: Pos::<DocChar>::ZERO,
        text: "hello".to_owned(),
    });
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
    (
        first,
        second,
        (first, Pos::<DocChar>::ZERO),
        (second, Pos::<DocChar>::new(5)),
    )
}

fn fresh() -> (ProseState, BlockId, BlockId, Spot, Spot) {
    let mut state = ProseState::new().expect("a document is built");
    let (first, second, anchor, focus) = two_paragraphs(&mut state);
    (state, first, second, anchor, focus)
}

/// The values the selection reads back.
pub(crate) fn values(state: &mut ProseState, anchor: Spot, focus: Spot) -> SelectionValues {
    state
        .handle_command(ProseCommand::ReadMarks { anchor, focus })
        .display
        .into_iter()
        .find_map(|e| match e {
            ProseEvent::SelectionMarks { marks, .. } => Some(marks.values),
            _ => None,
        })
        .expect("the selection is read")
}

fn refused(outcome: &ProseOutcome) -> bool {
    outcome
        .display
        .iter()
        .any(|e| matches!(e, ProseEvent::Error(_)))
}

fn value(key: MarkRoot, raw: &str) -> crate::message::MarkValue {
    crate::logic::document::mark::validate_value(&key.key(), Some(raw)).expect("a valid value")
}

fn mark(
    state: &mut ProseState,
    anchor: Spot,
    focus: Spot,
    key: MarkRoot,
    raw: Option<&str>,
) -> ProseOutcome {
    state.handle_command(ProseCommand::MarkSelection {
        anchor,
        focus,
        key: key.key(),
        value: raw.map(|raw| value(key, raw)),
    })
}

/// A font over two blocks is one command, reads back on the whole
/// selection, and one undo takes it off both.
#[test]
fn a_font_over_two_blocks_is_one_undo_item() {
    let (mut state, _, _, anchor, focus) = fresh();
    let out = mark(
        &mut state,
        anchor,
        focus,
        MarkRoot::FontFamily,
        Some("Lora"),
    );
    assert!(out.update.is_some(), "the font is written");
    assert_eq!(
        values(&mut state, anchor, focus).font_family,
        Reading::Uniform(Some(FontFamily::from_label("Lora")))
    );
    state.handle_command(ProseCommand::Undo);
    assert_eq!(
        values(&mut state, anchor, focus).font_family,
        Reading::Uniform(Some(state.defaults().font_family)),
        "one undo takes the font off both blocks"
    );
}

/// A colour, a highlight and a size reach the whole selection, and a
/// value the registry refuses writes nothing (`PROSE-UI-190`).
#[test]
fn a_colour_a_highlight_and_a_size_reach_the_whole_selection() {
    let (mut state, _, _, anchor, focus) = fresh();
    mark(&mut state, anchor, focus, MarkRoot::Ink, Some("#B4530B"));
    mark(
        &mut state,
        anchor,
        focus,
        MarkRoot::Highlight,
        Some("#ffff00"),
    );
    mark(&mut state, anchor, focus, MarkRoot::FontSize, Some("14.50"));
    let read = values(&mut state, anchor, focus);
    assert_eq!(
        read.color,
        Reading::Uniform(crate::logic::document::mark::parse_color("#b4530b").ok())
    );
    assert_eq!(
        read.highlight,
        Reading::Uniform(crate::logic::document::mark::parse_color("#ffff00").ok())
    );
    assert_eq!(
        read.font_size,
        Reading::Uniform(ambre_core::FontSize::new(14.5))
    );

    let before = state.export_snapshot();
    let out = state.handle_command(ProseCommand::MarkSelection {
        anchor,
        focus,
        key: MarkRoot::FontSize.key(),
        value: Some(crate::logic::document::mark::test_value("2000")),
    });
    assert!(refused(&out), "a size past the cap is shown to the author");
    assert!(out.update.is_none());
    assert_eq!(state.export_snapshot(), before);
}

/// The link covers the selection, and `None` takes it off again
/// (`PROSE-UI-188`).
#[test]
fn a_link_covers_the_selection_and_none_takes_it_off() {
    let (mut state, _, _, anchor, focus) = fresh();
    let out = mark(
        &mut state,
        anchor,
        focus,
        MarkRoot::Link,
        Some("https://example.org"),
    );
    assert!(
        out.display
            .iter()
            .any(|e| matches!(e, ProseEvent::LinksUpdated { links } if !links.is_empty())),
        "the link list follows"
    );
    let read = state.handle_command(ProseCommand::ReadMarks { anchor, focus });
    let link = read.display.iter().find_map(|e| match e {
        ProseEvent::SelectionMarks { marks, .. } => Some(marks.link.clone()),
        _ => None,
    });
    assert_eq!(
        link,
        Some(Some(ambre_core::LinkUrl::new(
            "https://example.org".to_owned()
        )))
    );
    mark(&mut state, anchor, focus, MarkRoot::Link, None);
    let read = state.handle_command(ProseCommand::ReadMarks { anchor, focus });
    assert!(read.display.iter().any(|e| matches!(
        e,
        ProseEvent::SelectionMarks { marks, .. } if marks.link.is_none()
    )));
}

/// The value command takes the five value keys alone: a presence mark
/// and an anchor are refused, and write nothing.
#[test]
fn the_value_command_refuses_a_presence_mark_and_an_anchor() {
    let (mut state, _, _, anchor, focus) = fresh();
    let before = state.export_snapshot();
    for key in [MarkRoot::Bold, MarkRoot::Comment, MarkRoot::Footnote] {
        let out = state.handle_command(ProseCommand::MarkSelection {
            anchor,
            focus,
            key: key.key(),
            value: Some(crate::logic::document::mark::test_value("x")),
        });
        assert!(refused(&out), "{key:?}");
    }
    assert_eq!(state.export_snapshot(), before);
}

/// An alignment and a line spacing over two blocks are one command
/// each, and one undo takes the last back on both (`PROSE-UI-259`).
#[test]
fn a_paragraph_property_over_two_blocks_is_one_undo_item() {
    let (mut state, first, second, anchor, focus) = fresh();
    let centre = ParagraphStyle {
        align: Some(Align::Center),
        indent_left: Some(PrintLength::<Pt>::new(18.0)),
        ..ParagraphStyle::default()
    };
    let out = state.handle_command(ProseCommand::SetSelectionParagraph {
        anchor,
        focus,
        style: centre,
    });
    assert!(out.update.is_some());
    for block in [first, second] {
        assert_eq!(state.paragraph_style_of(&block).align, Some(Align::Center));
    }
    let read = values(&mut state, anchor, focus);
    assert_eq!(read.align, Reading::Uniform(Align::Center));
    assert_eq!(
        read.indent_left,
        Reading::Uniform(PrintLength::<Pt>::new(18.0))
    );
    // The same write again changes nothing, and exports no delta.
    let again = state.handle_command(ProseCommand::SetSelectionParagraph {
        anchor,
        focus,
        style: centre,
    });
    assert!(again.update.is_none());
    state.handle_command(ProseCommand::Undo);
    for block in [first, second] {
        assert_eq!(
            state.paragraph_style_of(&block).align,
            None,
            "one undo, both blocks"
        );
    }
}

/// Two paragraphs become two list items in one command, and back to
/// body in another; each is one undo item (`PROSE-UI-260`).
#[test]
fn a_selection_becomes_a_list_and_back() {
    let (mut state, first, second, anchor, focus) = fresh();
    let list = ParagraphKind::List(ListStyle::Ordered(OrderedStyle::Decimal));
    state.handle_command(ProseCommand::SetSelectionKind {
        anchor,
        focus,
        kind: list,
    });
    for block in [first, second] {
        assert_eq!(state.block_type_of(&block), Some(BlockType::ListItem));
        assert_eq!(state.text_of(&block).as_deref().map(str::len), Some(5));
    }
    assert_eq!(
        values(&mut state, anchor, focus).kind,
        Reading::Uniform(Some(list))
    );
    state.handle_command(ProseCommand::SetSelectionKind {
        anchor,
        focus,
        kind: ParagraphKind::Body,
    });
    for block in [first, second] {
        assert_eq!(state.block_type_of(&block), Some(BlockType::Paragraph));
        assert_eq!(
            state.list_style_of(&block),
            None,
            "no marker is left behind"
        );
    }
    state.handle_command(ProseCommand::Undo);
    for block in [first, second] {
        assert_eq!(
            state.block_type_of(&block),
            Some(BlockType::ListItem),
            "one undo"
        );
    }
    state.handle_command(ProseCommand::Undo);
    for block in [first, second] {
        assert_eq!(state.block_type_of(&block), Some(BlockType::Paragraph));
    }
}

/// A heading, a quote and the body each land on every block of the
/// selection, and the reading names each (`PROSE-UI-189`).
#[test]
fn a_heading_a_quote_and_the_body_land_on_every_block() {
    let (mut state, first, second, anchor, focus) = fresh();
    for kind in [
        ParagraphKind::Heading(HeadingLevel::H2),
        ParagraphKind::Quote,
        ParagraphKind::Heading(HeadingLevel::H1),
        ParagraphKind::Body,
    ] {
        let out = state.handle_command(ProseCommand::SetSelectionKind {
            anchor,
            focus,
            kind,
        });
        assert!(out.update.is_some(), "{kind:?}");
        assert_eq!(
            values(&mut state, anchor, focus).kind,
            Reading::Uniform(Some(kind))
        );
        for block in [first, second] {
            let quoted = state.style_of(&block).map(|s| s.as_str().to_owned());
            assert_eq!(
                quoted.as_deref() == Some("quote"),
                kind == ParagraphKind::Quote,
                "{kind:?}"
            );
        }
    }
    // Two kinds over one selection read mixed.
    state.handle_command(ProseCommand::SetSelectionKind {
        anchor,
        focus: (first, Pos::<DocChar>::new(2)),
        kind: ParagraphKind::Quote,
    });
    assert_eq!(values(&mut state, anchor, focus).kind, Reading::Mixed);
}

/// A heading the tree may not hold where a block sits refuses the whole
/// command, and nothing is written (`PROSE-UI-264`).
#[test]
fn a_heading_inside_a_list_item_refuses_the_whole_command() {
    let (mut state, first, second, anchor, focus) = fresh();
    state.handle_command(ProseCommand::SetSelectionKind {
        anchor,
        focus,
        kind: ParagraphKind::List(ListStyle::Bullet),
    });
    state.handle_command(ProseCommand::IndentList { block_id: second });
    assert_eq!(state.parent_of(&second), Some(first));
    let before = state.export_snapshot();
    let out = state.handle_command(ProseCommand::SetSelectionKind {
        anchor,
        focus,
        kind: ParagraphKind::Heading(HeadingLevel::H1),
    });
    assert!(refused(&out));
    assert_eq!(state.export_snapshot(), before);
}

/// The reading reports a value the whole selection holds, and mixed
/// where two parts disagree (`PROSE-UI-258`).
#[test]
fn the_reading_reports_each_value_and_mixed_where_parts_disagree() {
    let (mut state, first, _, anchor, focus) = fresh();
    let mut fresh_read = values(&mut state, anchor, focus);
    // The looks of the style list hold for every reading: the test of the
    // list reads them (`PROSE-STYLE-012`).
    fresh_read.looks.clear();
    // The text shows the font and the size of the document (`PROSE-UI-747`).
    let defaults = state.defaults();
    let expected = SelectionValues {
        font_family: Reading::Uniform(Some(defaults.font_family)),
        font_size: Reading::Uniform(Some(defaults.font_size)),
        ..SelectionValues::default()
    };
    assert_eq!(fresh_read, expected);
    let head = (first, Pos::<DocChar>::new(2));
    mark(&mut state, anchor, head, MarkRoot::FontSize, Some("20"));
    mark(&mut state, anchor, head, MarkRoot::Ink, Some("#2f6fd6"));
    state.handle_command(ProseCommand::SetSelectionParagraph {
        anchor,
        focus: head,
        style: ParagraphStyle {
            line_height: crate::message::LineSpacingMultiple::new(2.0)
                .map(crate::message::LineHeight::Multiple),
            space_before: Some(PrintLength::<Pt>::new(6.0)),
            ..ParagraphStyle::default()
        },
    });
    let read = values(&mut state, anchor, focus);
    assert_eq!(read.space_before, Reading::Mixed);
    let none = PrintLength::<Pt>::ZERO;
    assert_eq!(read.space_after, Reading::Uniform(none));
    assert_eq!(read.font_size, Reading::Mixed);
    assert_eq!(read.color, Reading::Mixed);
    assert_eq!(read.line_height, Reading::Mixed);
    assert_eq!(
        read.font_family,
        Reading::Uniform(Some(state.defaults().font_family))
    );
    assert_eq!(read.align, Reading::Uniform(Align::Left));
    let part = values(&mut state, anchor, head);
    assert_eq!(
        part.font_size,
        Reading::Uniform(ambre_core::FontSize::new(20.0))
    );
}

/// `PROSE-UI-285`, `PROSE-UI-304`: a new document sets its body in Noto
/// Serif with 9 points after each paragraph. Its headings take Noto Sans,
/// and its margins read 25 mm. A split carries the space, and an undo
/// retracts none of it.
#[test]
fn a_new_document_takes_the_serif_body_the_spacing_and_the_margins() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    let out = state.handle_command(ProseCommand::SeedNewDocument);
    assert!(
        out.update.is_some(),
        "the defaults are an edit that travels"
    );
    let defaults = state.defaults();
    assert_eq!(
        defaults.font_family,
        FontFamily::Other("Noto Serif".to_owned())
    );
    assert_eq!(defaults.heading_font_family, Some(FontFamily::Sans));
    let page = state.page_format();
    for margin in [
        page.margin_top,
        page.margin_bottom,
        page.margin_left,
        page.margin_right,
    ] {
        assert_eq!(margin, PrintLength::<ambre_core::Mm>::new(25.0));
    }
    let root = state.root_blocks()[0];
    let nine = Some(PrintLength::<Pt>::new(9.0));
    assert_eq!(state.body_space(), nine, "Body carries the space");
    assert_eq!(state.paragraph_style_of(&root).space_after, None);
    state.handle_command(ProseCommand::InsertText {
        block_id: root,
        pos: Pos::<DocChar>::ZERO,
        text: "hello world".to_owned(),
    });
    state.handle_command(ProseCommand::SplitBlock {
        block_id: root,
        pos: Pos::<DocChar>::new(5),
    });
    let second = state.root_blocks()[1];
    assert_eq!(state.paragraph_style_of(&second).space_after, None);
    for _ in 0..4 {
        state.handle_command(ProseCommand::Undo);
    }
    assert_eq!(
        state.defaults().font_family,
        FontFamily::Other("Noto Serif".to_owned()),
        "an undo never retracts the opening of the document"
    );
    assert_eq!(state.body_space(), nine);
}

/// A new document indents no first line: the space after marks each
/// body paragraph, and a split adds no indent (`PROSE-UI-352`).
#[test]
fn a_new_document_indents_no_first_line_of_its_body() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    state.handle_command(ProseCommand::SeedNewDocument);
    let root = state.root_blocks()[0];
    assert_eq!(state.paragraph_style_of(&root).indent_first, None);
    state.handle_command(ProseCommand::InsertText {
        block_id: root,
        pos: Pos::<DocChar>::ZERO,
        text: "hello world".to_owned(),
    });
    state.handle_command(ProseCommand::SplitBlock {
        block_id: root,
        pos: Pos::<DocChar>::new(5),
    });
    let second = state.root_blocks()[1];
    assert_eq!(state.paragraph_style_of(&second).indent_first, None);
}

/// A document an earlier release created keeps the 0.5 cm first-line
/// indent its paragraphs store, and a split carries it (`PROSE-UI-352`).
/// The release changes the seed, never a stored value.
#[test]
fn an_earlier_document_keeps_the_first_line_indent_it_stores() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    state.handle_command(ProseCommand::SeedNewDocument);
    let root = state.root_blocks()[0];
    let half_cm = Some(PrintLength::<ambre_core::Mm>::new(5.0).in_unit::<Pt>());
    state.handle_command(ProseCommand::SetParagraphStyle {
        block_id: root,
        style: crate::message::ParagraphStyle {
            indent_first: half_cm,
            ..crate::message::ParagraphStyle::default()
        },
    });
    assert_eq!(state.paragraph_style_of(&root).indent_first, half_cm);
    state.handle_command(ProseCommand::InsertText {
        block_id: root,
        pos: Pos::<DocChar>::ZERO,
        text: "hello world".to_owned(),
    });
    state.handle_command(ProseCommand::SplitBlock {
        block_id: root,
        pos: Pos::<DocChar>::new(5),
    });
    let second = state.root_blocks()[1];
    assert_eq!(state.paragraph_style_of(&second).indent_first, half_cm);
}

/// The body font is written, read, resolved for each run, and one undo
/// takes it back (`PROSE-UI-261`).
#[test]
fn the_body_font_is_written_and_reaches_every_run() {
    let (mut state, first, second, _, _) = fresh();
    let body = FontFamily::from_label("Noto Serif");
    let out = state.handle_command(ProseCommand::SetDefaultFont {
        font: crate::message::DefaultFont::Body(body.clone()),
    });
    assert!(out.update.is_some());
    assert_eq!(state.defaults().font_family, body);
    for block in [first, second] {
        assert_eq!(
            state.resolved_runs(&block)[0].1.font_family,
            Some(body.clone())
        );
    }
    let Some(ProseEvent::LayoutShaped { layout }) = state.layout_event() else {
        panic!("the change is laid out");
    };
    let shaped = layout
        .get::<crate::logic::layout::run::ShapedLayout>()
        .expect("a shaped layout");
    assert_eq!(
        shaped.layout.fonts.body, body,
        "the panel reads the layout's font"
    );
    // The same font again writes nothing.
    let again = state.handle_command(ProseCommand::SetDefaultFont {
        font: crate::message::DefaultFont::Body(FontFamily::from_label("Noto Serif")),
    });
    assert!(again.update.is_none());
    state.handle_command(ProseCommand::Undo);
    assert_eq!(
        state.defaults().font_family,
        crate::logic::document::DocDefaults::default().font_family
    );
}

/// The heading font is written, set on every heading level and on no
/// body run, and a font mark still wins over it. The entry that names
/// no family deletes the key, and one undo takes each write back
/// (`PROSE-UI-266`).
#[test]
fn the_heading_font_reaches_every_heading_and_no_body_run() {
    use crate::message::DefaultFont;
    let (mut state, first, second, _, _) = fresh();
    let body = state.defaults().font_family;
    let heading = FontFamily::from_label("Noto Serif");
    let out = state.handle_command(ProseCommand::SetDefaultFont {
        font: DefaultFont::Heading(Some(heading.clone())),
    });
    assert!(out.update.is_some());
    assert_eq!(state.defaults().heading_font_family, Some(heading.clone()));
    for level in [
        HeadingLevel::H1,
        HeadingLevel::H2,
        HeadingLevel::H3,
        HeadingLevel::H4,
        HeadingLevel::H5,
        HeadingLevel::H6,
    ] {
        state.handle_command(ProseCommand::SetHeadingLevel {
            block_id: first,
            level: Some(level),
        });
        assert_eq!(
            state.resolved_runs(&first)[0].1.font_family,
            Some(heading.clone()),
            "{level:?}"
        );
    }
    assert_eq!(
        state.resolved_runs(&second)[0].1.font_family,
        Some(body.clone()),
        "a body run keeps the body font"
    );
    // The shaper sets the heading in the font, and the body in its own.
    let shaped = |state: &ProseState, block: &BlockId| {
        crate::logic::layout::measure::EffectiveStyle::resolve(
            &state.defaults(),
            &crate::logic::document::blocks(state.document()),
            &crate::logic::outcome::tree_id(*block),
            ambre_core::Weight::Regular,
        )
        .font_family
    };
    assert_eq!(shaped(&state, &first), heading);
    assert_eq!(shaped(&state, &second), body);
    let lora = FontFamily::from_label("Lora");
    mark(
        &mut state,
        (first, Pos::<DocChar>::ZERO),
        (first, Pos::<DocChar>::new(5)),
        MarkRoot::FontFamily,
        Some("Lora"),
    );
    assert_eq!(state.resolved_runs(&first)[0].1.font_family, Some(lora));
    state.handle_command(ProseCommand::Undo);

    let Some(ProseEvent::LayoutShaped { layout }) = state.layout_event() else {
        panic!("the change is laid out");
    };
    let shaped = layout
        .get::<crate::logic::layout::run::ShapedLayout>()
        .expect("a shaped layout");
    assert_eq!(
        shaped.layout.fonts.heading,
        Some(heading.clone()),
        "the panel reads the layout's font"
    );

    // The entry that names no family deletes the key: one write.
    let out = state.handle_command(ProseCommand::SetDefaultFont {
        font: DefaultFont::Heading(None),
    });
    assert!(out.update.is_some());
    assert_eq!(state.defaults().heading_font_family, None);
    assert_eq!(state.resolved_runs(&first)[0].1.font_family, Some(body));
    let again = state.handle_command(ProseCommand::SetDefaultFont {
        font: DefaultFont::Heading(None),
    });
    assert!(again.update.is_none(), "an absent key again writes nothing");
    state.handle_command(ProseCommand::Undo);
    assert_eq!(state.defaults().heading_font_family, Some(heading));
}

/// A document of one paragraph per entry, and the selection from the
/// start of the first to the end of the last.
fn document(texts: &[&str]) -> (ProseState, Vec<BlockId>, Spot, Spot) {
    let mut state = ProseState::new().expect("a document is built");
    let first = state.root_blocks()[0];
    let mut last = first;
    for (at, text) in texts.iter().enumerate() {
        if at > 0 {
            let len = state.text_of(&last).unwrap_or_default().chars().count();
            state.handle_command(ProseCommand::SplitBlock {
                block_id: last,
                pos: Pos::<DocChar>::new(u32::try_from(len).expect("short")),
            });
            last = state.root_blocks()[at];
        }
        state.handle_command(ProseCommand::InsertText {
            block_id: last,
            pos: Pos::<DocChar>::ZERO,
            text: (*text).to_owned(),
        });
    }
    let blocks = state.root_blocks();
    let end = u32::try_from(texts.last().map_or(0, |t| t.chars().count())).expect("short");
    (
        state,
        blocks,
        (first, Pos::<DocChar>::ZERO),
        (last, Pos::<DocChar>::new(end)),
    )
}

fn kind(state: &mut ProseState, anchor: Spot, focus: Spot, kind: ParagraphKind) {
    let out = state.handle_command(ProseCommand::SetSelectionKind {
        anchor,
        focus,
        kind,
    });
    assert!(out.update.is_some(), "{kind:?} writes");
}

fn indent(state: &mut ProseState, anchor: Spot, focus: Spot, step: IndentStep) -> ProseOutcome {
    state.handle_command(ProseCommand::IndentSelection {
        anchor,
        focus,
        step,
    })
}

/// `PROSE-UI-267`: an indent nests each item under the one before it and
/// moves each paragraph one step, and the way out never passes the
/// margin. A selection that ends at the start of a block leaves that
/// block where it is.
#[test]
fn an_indent_moves_each_block_one_step() {
    let (mut state, blocks, anchor, focus) = document(&["one", "two"]);
    let step = PrintLength::<Pt>::new(36.0);
    let left = |state: &ProseState, block: &BlockId| state.paragraph_style_of(block).indent_left;
    assert!(
        indent(
            &mut state,
            anchor,
            (blocks[1], Pos::<DocChar>::ZERO),
            IndentStep::In
        )
        .update
        .is_some()
    );
    assert_eq!(left(&state, &blocks[0]), Some(step));
    assert_eq!(
        left(&state, &blocks[1]),
        None,
        "no character of it is selected"
    );
    state.handle_command(ProseCommand::Undo);

    indent(&mut state, anchor, focus, IndentStep::In);
    assert!(blocks.iter().all(|b| left(&state, b) == Some(step)));
    indent(&mut state, anchor, focus, IndentStep::Out);
    assert!(
        blocks
            .iter()
            .all(|b| left(&state, b) == Some(PrintLength::ZERO))
    );
    let out = indent(&mut state, anchor, focus, IndentStep::Out);
    assert!(out.update.is_none(), "at the margin, nothing moves");

    kind(
        &mut state,
        anchor,
        focus,
        ParagraphKind::List(ListStyle::Bullet),
    );
    indent(&mut state, anchor, focus, IndentStep::In);
    assert_eq!(
        state.parent_of(&blocks[1]),
        Some(blocks[0]),
        "the first has no item before it"
    );
    indent(&mut state, anchor, focus, IndentStep::Out);
    assert_eq!(state.parent_of(&blocks[1]), None);
    assert_eq!(
        state.block_type_of(&blocks[0]),
        Some(BlockType::Paragraph),
        "the top item leaves"
    );
}

/// `PROSE-UI-278`: a nested list leaves for the body with every block in
/// its order and its text, and no paragraph holds a block. One undo
/// puts the nesting back.
#[test]
fn leaving_a_nested_list_keeps_every_block_in_its_order() {
    let (mut state, blocks, anchor, focus) = document(&["one", "two", "three"]);
    kind(
        &mut state,
        anchor,
        focus,
        ParagraphKind::List(ListStyle::Bullet),
    );
    indent(
        &mut state,
        (blocks[1], Pos::<DocChar>::ZERO),
        focus,
        IndentStep::In,
    );
    assert_eq!(state.parent_of(&blocks[1]), Some(blocks[0]));
    assert_eq!(state.parent_of(&blocks[2]), Some(blocks[0]));
    kind(&mut state, anchor, focus, ParagraphKind::Body);
    assert_eq!(state.root_blocks(), blocks, "the order survives");
    assert!(
        blocks
            .iter()
            .all(|b| state.block_type_of(b) == Some(BlockType::Paragraph))
    );
    let texts: Vec<_> = blocks.iter().filter_map(|b| state.text_of(b)).collect();
    assert_eq!(texts, ["one", "two", "three"]);
    state.handle_command(ProseCommand::Undo);
    assert_eq!(state.parent_of(&blocks[2]), Some(blocks[0]), "one undo");
}

/// `PROSE-UI-279`: an item that becomes a heading takes the item it
/// holds out with it, as a list item just after it.
#[test]
fn a_heading_from_an_item_takes_its_items_out() {
    let (mut state, blocks, anchor, focus) = document(&["one", "two"]);
    kind(
        &mut state,
        anchor,
        focus,
        ParagraphKind::List(ListStyle::Bullet),
    );
    indent(
        &mut state,
        (blocks[1], Pos::<DocChar>::ZERO),
        focus,
        IndentStep::In,
    );
    assert_eq!(state.parent_of(&blocks[1]), Some(blocks[0]));
    let first = (blocks[0], Pos::<DocChar>::new(3));
    kind(
        &mut state,
        anchor,
        first,
        ParagraphKind::Heading(HeadingLevel::H1),
    );
    assert_eq!(state.root_blocks(), blocks, "the item follows its heading");
    assert_eq!(state.block_type_of(&blocks[0]), Some(BlockType::Heading));
    assert_eq!(state.block_type_of(&blocks[1]), Some(BlockType::ListItem));
}

/// `PROSE-UI-271`: a size and an alignment over two blocks change no
/// text, no bold and no heading level.
#[test]
fn a_text_section_write_leaves_the_text_and_every_other_property() {
    let (mut state, blocks, anchor, focus) = document(&["hello", "world"]);
    state.handle_command(gestures::mark(
        blocks[0],
        ambre_core::index::Span::<DocChar>::from_usize_range(0..2),
        MarkRoot::Bold.key(),
        None,
    ));
    state.handle_command(ProseCommand::SetHeadingLevel {
        block_id: blocks[1],
        level: Some(HeadingLevel::H3),
    });
    let texts = |state: &ProseState| -> Vec<String> {
        blocks.iter().filter_map(|b| state.text_of(b)).collect()
    };
    let carries = |state: &ProseState, block: &BlockId, key: &str| {
        format!("{:?}", state.marks_of(block)).contains(&format!("\"{key}\""))
    };
    let before = texts(&state);
    mark(&mut state, anchor, focus, MarkRoot::FontSize, Some("18"));
    state.handle_command(ProseCommand::SetSelectionParagraph {
        anchor,
        focus,
        style: ParagraphStyle {
            align: Some(Align::Right),
            ..ParagraphStyle::default()
        },
    });
    assert_eq!(texts(&state), before);
    assert!(carries(&state, &blocks[0], "b"), "the bold stays");
    assert!(!carries(&state, &blocks[1], "b"));
    assert_eq!(
        state.heading_level_of(&blocks[1]).map(|l| l.get()),
        Some(3),
        "the heading keeps its level"
    );
    assert!(
        blocks
            .iter()
            .all(|b| state.paragraph_style_of(b).indent_left.is_none()),
        "no other paragraph setting is written"
    );
}

/// A quote is laid out italic and set in from the left, unless the
/// paragraph names its own indent (`PROSE-UI-263`).
#[test]
fn a_quote_is_laid_out_italic_and_set_in() {
    let (mut state, first, second, anchor, focus) = fresh();
    state.handle_command(ProseCommand::SetSelectionKind {
        anchor,
        focus,
        kind: ParagraphKind::Quote,
    });
    state.handle_command(ProseCommand::SetParagraphStyle {
        block_id: second,
        style: ParagraphStyle {
            indent_left: Some(PrintLength::<Pt>::new(6.0)),
            ..ParagraphStyle::default()
        },
    });
    let defaults = state.defaults();
    let tree = crate::logic::document::blocks(&state.doc);
    let laid = |block: BlockId| {
        crate::logic::layout::measure::EffectiveStyle::resolve(
            &defaults,
            &tree,
            &crate::logic::outcome::tree_id(block),
            ambre_core::Weight::Regular,
        )
    };
    let quote = laid(first);
    assert_eq!(quote.slant, ambre_core::Slant::Italic);
    assert_eq!(
        quote.indent_left,
        crate::logic::document::QUOTE_INDENT.to_doc_px()
    );
    assert_eq!(
        laid(second).indent_left,
        PrintLength::<Pt>::new(6.0).to_doc_px(),
        "the paragraph's own indent wins"
    );
    let _ = MarkRoot::Bold.as_str();
}

/// `PROSE-UI-397`, `PROSE-UI-398`, `PROSE-UI-395`, `PROSE-UI-396`: the
/// reading of a selection lists the paragraph styles of the document under
/// their names. The bar keeps those, and no character style. A pick of one gives it to every
/// block of the selection in one commit, and the reading names it. A pick
/// of the body takes it off.
#[test]
fn a_style_of_the_document_lands_on_every_block_of_the_selection() {
    use crate::logic::document::sheet::{NamedStyle, StyleKind, write_named_style};
    use crate::message::StyleId;
    let (mut state, first, second, anchor, focus) = fresh();
    let fancy = StyleId::new("Fancy".to_owned());
    for (id, kind) in [
        ("Fancy", StyleKind::Paragraph),
        ("Aside", StyleKind::Character),
    ] {
        write_named_style(
            &state.doc,
            &StyleId::new(id.to_owned()),
            &NamedStyle {
                name: Some(ambre_core::Opaque::new(format!("{id} name"))),
                kind,
                ..NamedStyle::default()
            },
        )
        .expect("the style is written");
    }
    // The commit notes the styles root, which a read asks first (`PROSE-142`).
    state.doc.commit();
    // The reading lists the character style too, which the panel's style
    // list offers after the paragraph styles (`PROSE-STYLE-013`).
    let listed: Vec<(String, String)> = values(&mut state, anchor, focus)
        .styles
        .iter()
        .filter(|style| style.kind == StyleKind::Paragraph)
        .map(|style| (style.id.as_str().to_owned(), style.name.as_str().to_owned()))
        .collect();
    assert_eq!(listed, [("Fancy".to_owned(), "Fancy name".to_owned())]);
    state.handle_command(ProseCommand::SetSelectionStyle {
        anchor,
        focus,
        style: fancy.clone(),
    });
    for block in [first, second] {
        assert_eq!(state.style_of(&block), Some(fancy.clone()));
    }
    assert_eq!(
        values(&mut state, anchor, focus).named,
        Reading::Uniform(Some(fancy.clone()))
    );
    let refused = state.handle_command(ProseCommand::SetSelectionStyle {
        anchor,
        focus,
        style: StyleId::new("Aside".to_owned()),
    });
    assert!(refused.update.is_none(), "a character style is no pick");
    state.handle_command(ProseCommand::SetSelectionKind {
        anchor,
        focus,
        kind: ParagraphKind::Body,
    });
    assert_eq!(
        values(&mut state, anchor, focus).named,
        Reading::Uniform(None)
    );
    state.handle_command(ProseCommand::Undo);
    state.handle_command(ProseCommand::Undo);
    for block in [first, second] {
        assert_eq!(state.style_of(&block), None, "one undo takes the pick back");
    }
}

/// `PROSE-FEAT-367`: a change of a stored style lays out again the paragraphs
/// that name it. A peer that adds space after the style moves the paragraph
/// below down by what it added.
#[test]
fn a_change_of_a_stored_style_lays_its_paragraphs_out_again() {
    use crate::logic::document::sheet::{NamedStyle, StyleKind, write_named_style};
    use crate::message::StyleId;
    let (mut state, first, second, _, _) = fresh();
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let fancy = StyleId::new("Fancy".to_owned());
    let write = |state: &ProseState, after: f32| {
        write_named_style(
            &state.doc,
            &fancy,
            &NamedStyle {
                kind: StyleKind::Paragraph,
                paragraph: ParagraphStyle {
                    space_after: Some(PrintLength::<Pt>::new(after)),
                    ..ParagraphStyle::default()
                },
                ..NamedStyle::default()
            },
        )
        .expect("the style is written");
        state.doc.commit();
    };
    write(&state, 6.0);
    let at = (first, Pos::<DocChar>::ZERO);
    state.handle_command(ProseCommand::SetSelectionStyle {
        anchor: at,
        focus: at,
        style: fancy.clone(),
    });
    let below = |state: &mut ProseState| {
        let second = crate::logic::outcome::tree_id(second);
        state
            .paginate(&[])
            .blocks
            .iter()
            .find(|block| block.block_id == second)
            .map(|block| block.y_in_page)
            .expect("the second paragraph is laid out")
    };
    let before = below(&mut state);
    write(&state, 30.0);
    let after = below(&mut state);
    let moved = (after - before).get();
    let added = PrintLength::<Pt>::new(24.0).to_doc_px().get();
    assert!((moved - added).abs() < 0.01, "moved {moved}, added {added}");
}

/// `PROSE-UI-410`: the panel reads what a page break may do to the selected
/// paragraphs, and writes each choice to all of them.
#[test]
fn the_reading_names_what_a_page_break_may_do() {
    use crate::message::{KeepTogether, KeepWithNext, LoneLines, SelectionValues};
    let (mut state, first, _, anchor, focus) = fresh();
    let read = |values: SelectionValues| {
        (
            values.lone_lines,
            values.keep_together,
            values.keep_with_next,
        )
    };
    let plain = (
        LoneLines::Guarded,
        KeepTogether::Splittable,
        KeepWithNext::Free,
    );
    let uniform = |(a, b, c)| {
        (
            Reading::Uniform(a),
            Reading::Uniform(b),
            Reading::Uniform(c),
        )
    };
    assert_eq!(read(values(&mut state, anchor, focus)), uniform(plain));
    let head = (first, Pos::<DocChar>::new(2));
    let set = (
        LoneLines::Allowed,
        KeepTogether::Together,
        KeepWithNext::WithNext,
    );
    state.handle_command(ProseCommand::SetSelectionParagraph {
        anchor,
        focus: head,
        style: ParagraphStyle {
            lone_lines: Some(set.0),
            keep_together: Some(set.1),
            keep_with_next: Some(set.2),
            ..ParagraphStyle::default()
        },
    });
    assert_eq!(read(values(&mut state, anchor, head)), uniform(set));
    let mixed = (Reading::Mixed, Reading::Mixed, Reading::Mixed);
    assert_eq!(read(values(&mut state, anchor, focus)), mixed);
}

/// `PROSE-UI-588`: suggestion mode refuses a heading command
/// as it refuses a pick in the style list, and nothing is written.
#[test]
fn suggestion_mode_refuses_a_heading_command_as_it_does_the_style_list() {
    let level = HeadingLevel::H4;
    let (mut state, blocks, anchor, focus) = document(&["one", "two"]);
    // The mode needs an author for what it records.
    state.set_user_id(ambre_core::Id::from_bytes([1; 16]));
    state.handle_command(ProseCommand::EnableTrackChanges {
        mode: crate::message::EditMode::Suggesting,
    });
    for command in [
        ProseCommand::SetSelectionKind {
            anchor,
            focus,
            kind: ParagraphKind::Heading(level),
        },
        ProseCommand::ToggleSelectionHeading {
            anchor,
            focus,
            level,
        },
    ] {
        let out = state.handle_command(command.clone());
        assert!(out.update.is_none(), "{command:?} writes nothing");
        let said = format!("{:?}", out.display);
        assert!(said.contains("NotWhileSuggesting"), "{command:?}: {said}");
    }
    for block in &blocks {
        assert_eq!(state.paragraph_kind_of(block), Some(ParagraphKind::Body));
    }
}

/// `PROSE-STYLE-087`: a list put on a paragraph and taken off keeps the style
/// its writer picked. A paragraph of Body reads List in the list, and Body
/// again out of it, with no style stored on the way.
#[test]
fn a_list_keeps_the_style_its_writer_picked() {
    use crate::message::{ListEdit, ListStyle, OrderedStyle, TodoMark};
    let mut state = ProseState::new().expect("a document is built");
    let (first, second, anchor, focus) = two_paragraphs(&mut state);
    let lead = crate::logic::styles::tests::made_style(&mut state, anchor, anchor, "Lead");
    for style in [
        ListStyle::Bullet,
        ListStyle::Ordered(OrderedStyle::Decimal),
        ListStyle::Todo(TodoMark::Open),
    ] {
        for edit in [
            ListEdit::On {
                style,
                marker: None,
            },
            ListEdit::Off,
        ] {
            state.handle_command(ProseCommand::SetSelectionList {
                anchor,
                focus,
                edit,
            });
            let list = matches!(edit, ListEdit::On { .. }).then_some(style);
            for block in [first, second] {
                assert_eq!(state.list_style_of(&block), list);
            }
            assert_eq!(state.style_of(&first), Some(lead.clone()), "{edit:?}");
            assert_eq!(state.style_of(&second), None, "{edit:?}");
        }
    }
    // The style list, on the other hand, exchanges the style itself.
    state.handle_command(ProseCommand::SetSelectionKind {
        anchor,
        focus: anchor,
        kind: ParagraphKind::List(ListStyle::Bullet),
    });
    assert_eq!(state.style_of(&first), None);
}

/// `PROSE-UI-761`: the button of a list gives the list to a selection that is
/// not one whole list of its kind, and takes it off one that is. Numbers and
/// ticks make no other kind.
#[test]
fn a_list_button_reads_the_document_it_writes() {
    use crate::message::{ListEdit, ListStyle, OrderedStyle, TodoMark};
    let mut state = ProseState::new().expect("a document is built");
    let (first, second, anchor, focus) = two_paragraphs(&mut state);
    let mut press = |state: &mut ProseState, focus, style| {
        state.handle_command(ProseCommand::SetSelectionList {
            anchor,
            focus,
            edit: ListEdit::Toggle(style),
        });
        [first, second].map(|block| state.list_style_of(&block))
    };
    let roman = ListStyle::Ordered(OrderedStyle::LowerRoman);
    let decimal = ListStyle::Ordered(OrderedStyle::Decimal);
    let bullet = ListStyle::Bullet;
    assert_eq!(press(&mut state, anchor, roman), [Some(roman), None]);
    assert_eq!(press(&mut state, focus, bullet), [Some(bullet); 2]);
    assert_eq!(
        press(&mut state, anchor, roman),
        [Some(roman), Some(bullet)]
    );
    assert_eq!(press(&mut state, anchor, decimal), [None, Some(bullet)]);
    assert_eq!(press(&mut state, focus, bullet), [Some(bullet); 2]);
    assert_eq!(press(&mut state, focus, bullet), [None; 2]);
    let open = ListStyle::Todo(TodoMark::Open);
    assert_eq!(press(&mut state, focus, open), [Some(open); 2]);
    assert_eq!(press(&mut state, focus, open), [None; 2]);
}
