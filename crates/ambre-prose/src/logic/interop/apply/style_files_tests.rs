//! The styles a user made, through a Word or an OpenDocument file and back
//! (`features/ambre-spec-prose-style-management.md section 3`, the files).

use crate::logic::ProseState;
use crate::logic::document::sheet::{StyleKind, read_sheet};
use crate::logic::styles::tests::{fresh, made_style};
use crate::message::{
    ExportFormat, ImportFormat, ProseCommand, ProseEvent, ProseImport, ReviewExport, StyleCommand,
    TimeZone, WordExport,
};
use ambre_bus::interop::{InteropAnswer, InteropRequest};
use ambre_core::Opaque;
use ambre_core::id::{Id, User};
use ambre_prose_form::IrBlock;

const ALICE: Id<User> = Id::from_bytes([1; 16]);

/// The two formats a style crosses, each beside the format of its import.
pub(super) fn formats() -> [(ExportFormat, ImportFormat); 2] {
    let options = WordExport {
        review: ReviewExport::Omitted,
        zone: TimeZone::UTC,
    };
    [
        (ExportFormat::Word(options.clone()), ImportFormat::Word),
        (
            ExportFormat::OpenDocument(options),
            ImportFormat::OpenDocument,
        ),
    ]
}

/// The bytes of the file `format` writes of `state`.
pub(super) fn export(state: &mut ProseState, format: ExportFormat) -> Vec<u8> {
    let outcome =
        state.handle_converted_in_family(ProseCommand::Interop(InteropRequest::Export(format)));
    match outcome.display.into_iter().next() {
        Some(ProseEvent::Interop(InteropAnswer::ExportReady { file, .. })) => {
            file.data.into_bytes()
        }
        other => panic!("an export answers with a file: {other:?}"),
    }
}

/// A fresh document that imported `bytes` as `format`.
pub(super) fn imported(bytes: Vec<u8>, format: ImportFormat) -> ProseState {
    let mut state = ProseState::new().expect("a document is built");
    state.set_user_id(ALICE);
    import_into(&mut state, bytes, format);
    state
}

/// Import `bytes` as `format` into `state`.
pub(super) fn import_into(state: &mut ProseState, bytes: Vec<u8>, format: ImportFormat) {
    let outcome = state.handle_converted_in_family(ProseCommand::Interop(InteropRequest::Import(
        ProseImport {
            format,
            data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(bytes),
            now: ambre_core::Instant::new(1_700_000_000_000),
            zone: TimeZone::UTC,
        },
    )));
    let shown = format!("{:?}", outcome.display);
    assert!(
        outcome.display.iter().any(|event| matches!(
            event,
            ProseEvent::Interop(InteropAnswer::ImportCompleted { .. })
        )),
        "the import completes: {shown}"
    );
}

/// The style each paragraph of `state` names, in order, as a file would.
fn paragraph_styles(state: &ProseState) -> Vec<Option<String>> {
    state
        .walk()
        .blocks
        .iter()
        .filter_map(|block| match block {
            IrBlock::Paragraph { style, .. } => Some(style.as_ref().map(|s| s.as_str().to_owned())),
            _ => None,
        })
        .collect()
}

/// `PROSE-STYLE-031`, `PROSE-STYLE-032`, `PROSE-STYLE-077`,
/// `PROSE-STYLE-078`: a deleted style stays out of a Word and an
/// OpenDocument file. A paragraph that names it leaves under its parent.
#[test]
fn a_deleted_style_leaves_no_entry_and_its_paragraph_names_its_parent() {
    for (export_as, import_as) in formats() {
        let (mut state, first, _, anchor, focus) = fresh();
        state.set_user_id(ALICE);
        let lead = made_style(&mut state, anchor, focus, "Lead");
        state.handle_command(ProseCommand::Style(
            StyleCommand::CreateStyleFromSelection {
                anchor,
                focus: anchor,
                name: Opaque::new("Aside".to_owned()),
                kind: StyleKind::Paragraph,
            },
        ));
        let aside = state.style_of(&first).expect("the first block names Aside");
        assert_ne!(aside, lead);
        state.handle_command(ProseCommand::Style(StyleCommand::DeleteStyle {
            style: aside.clone(),
        }));
        let again = imported(export(&mut state, export_as), import_as);
        let sheet = read_sheet(&again.doc, &again.roots);
        let names: Vec<String> = sheet
            .iter()
            .filter_map(|(_, style)| style.name.as_ref().map(|n| n.as_str().to_owned()))
            .collect();
        assert!(
            names.iter().any(|n| n == "Lead"),
            "{import_as:?}: {names:?}"
        );
        assert!(
            !names.iter().any(|n| n == "Aside"),
            "{import_as:?}: {names:?}"
        );
        let lead_again = sheet
            .iter()
            .find(|(_, style)| style.name.as_ref().map(Opaque::as_str) == Some("Lead"))
            .map(|(id, _)| id.as_str().to_owned());
        let shown = paragraph_styles(&again);
        assert_eq!(
            shown.first().cloned().flatten(),
            lead_again,
            "{import_as:?}"
        );
    }
}

/// What each style of `state` reads as in a file. That is its name and its
/// kind, the names of its parent and of its next style, and its fields.
fn named_styles(state: &ProseState) -> Vec<String> {
    let sheet = read_sheet(&state.doc, &state.roots);
    let name_of = |id: &crate::message::StyleId| {
        sheet
            .get(id)
            .and_then(|style| style.name.as_ref().map(|n| n.as_str().to_owned()))
            .unwrap_or_else(|| id.as_str().to_owned())
    };
    let mut out: Vec<String> = sheet
        .live()
        .filter(|(_, style)| style.overrides.is_none())
        .map(|(id, style)| {
            format!(
                "{} {:?} parent={:?} next={:?} numbering={:?} {:?} {:?}",
                name_of(id),
                style.kind,
                style.based_on.as_ref().map(name_of),
                style.next.as_ref().map(name_of),
                style.numbering,
                style.paragraph,
                style.marks,
            )
        })
        .collect();
    out.sort();
    out
}

/// `PROSE-STYLE-033`, `PROSE-STYLE-034`, `PROSE-STYLE-038`. A style a user
/// made reads back from a Word and an OpenDocument file. It keeps its name,
/// its parent, its next style and its fields.
#[test]
fn a_style_a_user_made_reads_back_with_its_parent_next_and_fields() {
    use crate::logic::document::mark::MarkRoot;
    use crate::message::{ParagraphStyle, StyleEdit};
    for (export_as, import_as) in formats() {
        let (mut state, first, _, anchor, focus) = fresh();
        state.set_user_id(ALICE);
        let lead = made_style(&mut state, anchor, focus, "Lead");
        state.handle_command(ProseCommand::Style(
            StyleCommand::CreateStyleFromSelection {
                anchor,
                focus: anchor,
                name: Opaque::new("Aside".to_owned()),
                kind: StyleKind::Paragraph,
            },
        ));
        let aside = state.style_of(&first).expect("the first block names Aside");
        for (style, edit) in [
            (lead.clone(), StyleEdit::SetNext(Some(aside.clone()))),
            (
                aside.clone(),
                StyleEdit::SetMark {
                    key: MarkRoot::Bold.key(),
                    value: None,
                },
            ),
            (
                aside.clone(),
                StyleEdit::SetParagraph(ParagraphStyle {
                    space_after: Some(ambre_core::PrintLength::new(6.0)),
                    ..ParagraphStyle::default()
                }),
            ),
        ] {
            state.handle_command(ProseCommand::Style(StyleCommand::EditStyle { style, edit }));
        }
        let before = named_styles(&state);
        assert!(before.iter().any(|s| s.contains("next=Some(\"Aside\")")));
        let again = imported(export(&mut state, export_as), import_as);
        assert_eq!(named_styles(&again), before, "{import_as:?}");
    }
}

/// `PROSE-STYLE-035`, `PROSE-STYLE-036`, `PROSE-STYLE-039`. A paragraph
/// style that numbers its paragraphs reads back from a Word and an
/// OpenDocument file with that numbering.
#[test]
fn a_numbered_style_reads_back_with_its_numbering() {
    use crate::message::{ListStyle, OrderedStyle, StyleEdit};
    for (export_as, import_as) in formats() {
        let (mut state, _, _, anchor, focus) = fresh();
        state.set_user_id(ALICE);
        let steps = made_style(&mut state, anchor, focus, "Steps");
        state.handle_command(ProseCommand::Style(StyleCommand::EditStyle {
            style: steps,
            edit: StyleEdit::SetNumbering(Some(ListStyle::Ordered(OrderedStyle::LowerRoman))),
        }));
        let before = named_styles(&state);
        assert!(
            before
                .iter()
                .any(|s| s.contains("numbering=Some(Ordered(LowerRoman))"))
        );
        let again = imported(export(&mut state, export_as), import_as);
        assert_eq!(named_styles(&again), before, "{import_as:?}");
    }
}

/// `PROSE-STYLE-037`: an edited built-in reads back from an OpenDocument
/// file, and from a Word file, as a style in the place of that built-in.
/// The heading reads its fields again.
#[test]
fn an_edited_built_in_reads_back_in_the_place_of_its_built_in() {
    use crate::logic::document::BuiltInStyle;
    use crate::message::{HeadingLevel, ParagraphKind, ParagraphStyle, StyleEdit, StyleId};
    let after = Some(ambre_core::PrintLength::new(30.0));
    for (export_as, import_as) in formats() {
        let (mut state, _, _, anchor, _) = fresh();
        state.set_user_id(ALICE);
        state.handle_command(ProseCommand::SetSelectionKind {
            anchor,
            focus: anchor,
            kind: ParagraphKind::Heading(HeadingLevel::H1),
        });
        state.handle_command(ProseCommand::Style(StyleCommand::EditStyle {
            style: StyleId::new(BuiltInStyle::Heading(HeadingLevel::H1).name().to_owned()),
            edit: StyleEdit::SetParagraph(ParagraphStyle {
                space_after: after,
                ..ParagraphStyle::default()
            }),
        }));
        let again = imported(export(&mut state, export_as), import_as);
        let sheet = read_sheet(&again.doc, &again.roots);
        let heading = BuiltInStyle::Heading(HeadingLevel::H1);
        let placed = sheet
            .override_of(heading)
            .expect("an entry takes its place");
        assert_eq!(placed.paragraph.space_after, after, "{import_as:?}");
        let reads = sheet.paragraph_of(&StyleId::new(heading.name().to_owned()));
        assert_eq!(reads.space_after, after, "{import_as:?}");
    }
}

/// The name of the style each list item of `state` names, in order.
fn item_style_names(state: &ProseState) -> Vec<Option<String>> {
    let sheet = read_sheet(&state.doc, &state.roots);
    state
        .root_blocks()
        .iter()
        .filter(|block| state.block_type_of(block) == Some(crate::message::BlockType::ListItem))
        .map(|block| {
            state
                .style_of(block)
                .and_then(|id| sheet.get(&id).and_then(|style| style.name.clone()))
                .map(|name| name.as_str().to_owned())
        })
        .collect()
}

/// `PROSE-STYLE-082`. A list item keeps the style it names through a Word
/// and an OpenDocument file. One item names a plain style, and a numbered
/// style makes the other.
#[test]
fn a_list_item_reads_back_in_the_style_it_names() {
    use crate::message::{ListStyle, OrderedStyle, ParagraphKind, StyleEdit};
    for (export_as, import_as) in formats() {
        let (mut state, first, second, _, _) = fresh();
        state.set_user_id(ALICE);
        let at = |block| {
            (
                block,
                ambre_core::index::Pos::<crate::message::DocChar>::ZERO,
            )
        };
        let lead = made_style(&mut state, at(first), at(first), "Lead");
        // A change of kind sets the built-in of the kind: the style lands
        // after it, and the item keeps its own list kind.
        state.handle_command(ProseCommand::SetSelectionKind {
            anchor: at(first),
            focus: at(first),
            kind: ParagraphKind::List(ListStyle::Bullet),
        });
        state.handle_command(ProseCommand::SetSelectionStyle {
            anchor: at(first),
            focus: at(first),
            style: lead,
        });
        let steps = made_style(&mut state, at(second), at(second), "Steps");
        state.handle_command(ProseCommand::Style(StyleCommand::EditStyle {
            style: steps.clone(),
            edit: StyleEdit::SetNumbering(Some(ListStyle::Ordered(OrderedStyle::Decimal))),
        }));
        state.handle_command(ProseCommand::SetSelectionStyle {
            anchor: at(second),
            focus: at(second),
            style: steps,
        });
        let before = item_style_names(&state);
        assert_eq!(
            before,
            [Some("Lead".to_owned()), Some("Steps".to_owned())],
            "both blocks are items that name their style"
        );
        let again = imported(export(&mut state, export_as), import_as);
        assert_eq!(item_style_names(&again), before, "{import_as:?}");
    }
}

/// A new document with a heading, a paragraph, a table and a list item.
fn new_document_of_each_kind() -> ProseState {
    use crate::message::{DocChar, HeadingLevel, ListStyle, ParagraphKind};
    use ambre_core::index::{Len, Pos};
    let mut state = ProseState::new().expect("a document is built");
    state.set_user_id(ALICE);
    state.handle_command(ProseCommand::SeedNewDocument);
    let first = state.root_blocks()[0];
    for text in ["item", "body", "title"] {
        state.handle_command(ProseCommand::InsertText {
            block_id: first,
            pos: Pos::ZERO,
            text: text.to_owned(),
        });
        state.handle_command(ProseCommand::SplitBlock {
            block_id: first,
            pos: Pos::ZERO,
        });
    }
    let roots = state.root_blocks();
    for (block, kind) in [
        (roots[1], ParagraphKind::Heading(HeadingLevel::H1)),
        (roots[3], ParagraphKind::List(ListStyle::Bullet)),
    ] {
        let at = (block, Pos::<DocChar>::ZERO);
        state.handle_command(ProseCommand::SetSelectionKind {
            anchor: at,
            focus: at,
            kind,
        });
    }
    let body = crate::logic::outcome::tree_id(roots[2]);
    assert!(
        state
            .mint_table(None, Some(body), Len::new(1), Len::new(2))
            .is_ok()
    );
    state.doc.commit();
    state
}

/// The text of each paragraph of `state`, with the space it stores and the
/// space it shows, in points.
fn spaces(state: &ProseState) -> Vec<(String, Option<f32>, Option<f32>)> {
    use crate::logic::document;
    let tree = document::blocks(&state.doc);
    let sheet = state.sheet();
    document::flow(&tree)
        .iter()
        .filter(|id| {
            use crate::message::BlockType::{Heading, ListItem, Paragraph};
            matches!(
                document::block_type_of(&tree, id),
                Some(Heading | ListItem | Paragraph)
            )
        })
        .map(|id| {
            (
                document::get_block_text(&state.doc, id).to_string(),
                document::read_paragraph_style(&tree, id)
                    .space_after
                    .map(ambre_core::PrintLength::get),
                state
                    .space_shown(id, &sheet)
                    .map(ambre_core::PrintLength::get),
            )
        })
        .collect()
}

/// `PROSE-IO-196`, `PROSE-IO-199`: the space of Body leaves in the style of the file, and
/// each paragraph names it. Read back, no paragraph stores a space Body
/// gives, and each shows the space it had.
#[test]
fn a_new_document_reads_back_with_its_space_in_body() {
    let row = |text: &str, own, shown| (text.to_owned(), own, shown);
    let wanted = [
        row("", None, Some(9.0)),
        row("title", None, Some(10.5)),
        row("body", None, Some(9.0)),
        row("", Some(0.0), Some(0.0)),
        row("", Some(0.0), Some(0.0)),
        row("item", None, Some(9.0)),
    ];
    for (export_as, import_as) in formats() {
        let mut state = new_document_of_each_kind();
        assert_eq!(spaces(&state), wanted);
        let again = imported(export(&mut state, export_as), import_as);
        assert_eq!(spaces(&again), wanted, "{import_as:?}");
    }
}

/// `PROSE-IO-197`: a file brought into a document that has text restyles no
/// paragraph of it, though both set Body.
#[test]
fn a_file_brought_in_moves_no_paragraph_already_there() {
    use crate::logic::document::BuiltInStyle;
    use crate::message::{ParagraphStyle, StyleEdit, StyleId};
    for (export_as, import_as) in formats() {
        let mut other = new_document_of_each_kind();
        other.handle_command(ProseCommand::Style(StyleCommand::EditStyle {
            style: StyleId::new(BuiltInStyle::Body.name().to_owned()),
            edit: StyleEdit::SetParagraph(ParagraphStyle {
                space_after: Some(ambre_core::PrintLength::new(30.0)),
                ..ParagraphStyle::default()
            }),
        }));
        let bytes = export(&mut other, export_as);
        let mut state = new_document_of_each_kind();
        let before = spaces(&state);
        import_into(&mut state, bytes, import_as);
        let after = spaces(&state);
        assert_eq!(after[..before.len()], before[..], "{import_as:?}");
        let body = after[before.len()..].iter().find(|row| row.0 == "body");
        assert_eq!(
            body.and_then(|row| row.2),
            Some(30.0),
            "{import_as:?}: the text of the file keeps its own look"
        );
    }
}

/// `PROSE-IO-198`: a Word file of a new document gives the size of its
/// text, so Word does not read it at its own 10 points.
#[test]
fn a_word_file_of_a_new_document_gives_its_size() {
    let mut state = new_document_of_each_kind();
    let [(word, _), _] = formats();
    let read = ambre_docx::read(&export(&mut state, word)).expect("the file reads");
    assert_eq!(
        read.document
            .default_run
            .size
            .map(ambre_core::FontSize::points),
        Some(11.0)
    );
}

/// The gap setting of the style of each item of `state`, with the name the
/// item stores.
fn items(state: &ProseState) -> Vec<(Option<String>, bool)> {
    let sheet = state.sheet();
    let tree = crate::logic::document::blocks(&state.doc);
    state
        .root_blocks()
        .iter()
        .filter(|block| state.block_type_of(block) == Some(crate::message::BlockType::ListItem))
        .map(|block| {
            let id = crate::logic::outcome::tree_id(*block);
            let gap = crate::logic::document::sheet::style_of_block(&tree, &id)
                .and_then(|style| sheet.paragraph_of(&style).same_style_gap)
                .is_some_and(|gap| gap == crate::message::SameStyleGap::Closed);
            (state.style_of(block).map(|s| s.as_str().to_owned()), gap)
        })
        .collect()
}

/// `PROSE-IO-208`, `PROSE-IO-160`: the items of a new document leave under the
/// list style of the format, and read back under List with its setting.
#[test]
fn the_items_of_a_new_document_leave_under_the_list_style() {
    for (export_as, import_as) in formats() {
        let mut state = new_document_of_each_kind();
        assert_eq!(items(&state), [(None, true)]);
        let bytes = export(&mut state, export_as);
        if import_as == ImportFormat::Word {
            let read = ambre_docx::read(&bytes).expect("the file reads").document;
            let list = read.styles.iter().find(|style| style.id == "ListParagraph");
            let list = list.expect("Word's own list style");
            assert_eq!(list.name, "List Paragraph");
            assert_eq!(
                list.paragraph.contextual,
                Some(ambre_docx::model::ContextualSpacing::On)
            );
        }
        assert_eq!(items(&imported(bytes, import_as)), [(None, true)]);
    }
}

/// `PROSE-IO-210`: an item leaves where the page sets it. One item names its
/// own left indent, and the style of the other names one. A file would take
/// the hanging of its list level beside the first, and its step over the
/// second, so each item writes both indents.
#[test]
fn an_item_placed_by_its_indents_leaves_where_the_page_sets_it() {
    use crate::message::{ListEdit, ListStyle, ParagraphStyle, StyleEdit};
    use ambre_core::PrintLength;
    let left = |points: f32| ParagraphStyle {
        indent_left: Some(PrintLength::new(points)),
        ..ParagraphStyle::default()
    };
    for (export_as, import_as) in formats() {
        let (mut state, first, _, anchor, focus) = fresh();
        state.set_user_id(ALICE);
        let lead = made_style(&mut state, focus, focus, "Lead");
        state.handle_command(ProseCommand::Style(StyleCommand::EditStyle {
            style: lead,
            edit: StyleEdit::SetParagraph(left(30.0)),
        }));
        state.handle_command(ProseCommand::SetSelectionList {
            anchor,
            focus,
            edit: ListEdit::On {
                style: ListStyle::Bullet,
                marker: None,
            },
        });
        state.handle_command(ProseCommand::SetParagraphStyle {
            block_id: first,
            style: left(50.0),
        });
        let bytes = export(&mut state, export_as);
        if import_as == ImportFormat::Word {
            let read = ambre_docx::read(&bytes).expect("reads").document;
            let placed: Vec<_> = read
                .body
                .iter()
                .filter_map(|block| match block {
                    ambre_docx::model::Block::Paragraph(p) if p.list.is_some() => Some((
                        p.format.indent_left.map(|l| l.get()),
                        p.format.indent_first.map(|l| l.get()),
                    )),
                    _ => None,
                })
                .collect();
            assert_eq!(placed, [(Some(50.0), Some(0.0)), (Some(30.0), Some(0.0))]);
        }
        let again = imported(bytes, import_as);
        let own: Vec<_> = again
            .root_blocks()
            .iter()
            .filter(|b| again.block_type_of(b) == Some(crate::message::BlockType::ListItem))
            .map(|b| again.paragraph_style_of(b).indent_left.map(|l| l.get()))
            .collect();
        assert_eq!(
            own,
            [Some(50.0), None],
            "{import_as:?}: the style gives the second"
        );
    }
}

/// `PROSE-IO-213`: a document that sets no space after its paragraphs shows
/// none. Its Word file asks for none, in place of the 8 points of a style of
/// Word, and the file reads back with none set.
#[test]
fn a_word_file_asks_for_the_space_the_page_shows() {
    let mut state = ProseState::new().expect("a document is built");
    let block = state.root_blocks()[0];
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: ambre_core::index::Pos::ZERO,
        text: "One.".to_owned(),
    });
    let [(word, _), _] = formats();
    let bytes = export(&mut state, word);
    let read = ambre_docx::read(&bytes).expect("the file reads").document;
    assert!(read.styles.is_empty(), "the styles of the writer");
    let after = read.default_paragraph.space_after.map(|space| space.get());
    assert_eq!(after, Some(0.0));
    let ambre_docx::model::Block::Paragraph(paragraph) = &read.body[0] else {
        panic!("a paragraph");
    };
    assert_eq!(paragraph.format.space_after, None);
    let back = imported(bytes, ImportFormat::Word);
    let first = back.root_blocks()[0];
    assert_eq!(back.paragraph_style_of(&first).space_after, None);
    assert_eq!(back.body_space(), None);
}
