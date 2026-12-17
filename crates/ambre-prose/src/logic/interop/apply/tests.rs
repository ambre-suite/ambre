use super::build::{Op, Parent, build};
use super::*;
use crate::logic::ProseState;
use crate::logic::document::{self, StoredLevel};
use crate::logic::interop::{
    IrBlock, IrRun, IrTableCell, IrTableRow, Merging, OwnStyle, ProseIr, Warnings,
};
use crate::logic::outcome::{ProseOutcome, tree_id};
use crate::logic::text::MarkedRun;
use crate::message::{AnchorState, BlockId, ProseCommand, ProseEvent, SuggestionKind};
use crate::message::{
    BlockInit, BlockType, ConversionReport, DocChar, ExportFormat, HeadingLevel, ImportFormat,
    InteropError, LiftedBlock, MarkdownFlavor, ProseConstruct, ProseImport, UnsupportedFeature,
};
use crate::ui::tests::append;
use crate::{logic::document::comment, logic::document::suggest};
use ambre_bus::interop::{
    Direction, InteropAnswer, InteropFailure, InteropRequest, Outcome, Steps,
};
use ambre_core::Count;
use ambre_core::id::Id;
use ambre_core::index::Pos;

fn document() -> ProseState {
    ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built")
}

/// When a test chooses its file: a whole second, as a Word date is.
const IMPORTED_AT: ambre_core::Instant<ambre_core::Authored> =
    ambre_core::Instant::<ambre_core::Authored>::new(1_800_000_000_000);

fn import(state: &mut ProseState, markdown: &str) -> ProseOutcome {
    state.handle_converted(ProseCommand::Interop(InteropRequest::Import(ProseImport {
        format: ImportFormat::Markdown,
        data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(
            markdown.as_bytes().to_vec(),
        ),
        now: IMPORTED_AT,
        zone: crate::message::TimeZone::UTC,
    })))
}

fn export(state: &mut ProseState, flavor: MarkdownFlavor) -> (String, ConversionReport) {
    let outcome = state.handle_converted(ProseCommand::Interop(InteropRequest::Export(
        ExportFormat::Markdown(flavor),
    )));
    let Some(ProseEvent::Interop(InteropAnswer::ExportReady { file, report })) =
        outcome.display.into_iter().next()
    else {
        panic!("an export answers with a file");
    };
    assert_eq!(file.media_type.as_str(), "text/markdown; charset=utf-8");
    (
        String::from_utf8(file.data.into_bytes()).expect("UTF-8"),
        report,
    )
}

fn texts(state: &ProseState) -> Vec<String> {
    let tree = document::blocks(&state.doc);
    document::flow(&tree)
        .into_iter()
        .filter_map(|id| state.body_of(&id).map(|b| b.to_string()))
        .collect()
}

const SAMPLE: &str = "# Plan\n\nSome **bold** text.\n\n- one\n  - two\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n\n```rust\nlet x = 1;\n```\n";

/// `PROSE-UI-303`: a file that replaces the empty paragraph of a new
/// document lands each top-level paragraph with the space after that
/// paragraph held. A heading keeps its own.
#[test]
fn a_file_in_a_new_document_takes_the_space_after_each_paragraph() {
    let mut state = document();
    state.handle_command(ProseCommand::SeedNewDocument);
    import(&mut state, "## Title\n\nOne.\n\nTwo.\n");
    let nine = Some(ambre_core::PrintLength::<ambre_core::Pt>::new(9.0));
    let roots = state.root_blocks();
    assert_eq!(texts(&state), ["Title", "One.", "Two."]);
    assert_eq!(state.paragraph_style_of(&roots[0]).space_after, None);
    for paragraph in &roots[1..] {
        assert_eq!(state.paragraph_style_of(paragraph).space_after, nine);
    }
    // A document whose empty paragraph names no space lands none.
    let mut plain = document();
    import(&mut plain, "One.\n");
    let only = plain.root_blocks()[0];
    assert_eq!(plain.paragraph_style_of(&only).space_after, None);
}

/// `PROSE-UI-353`: a file that replaces the empty paragraph of a new
/// document takes its space after, and never the first-line indent the
/// empty paragraph held. A paragraph that names no indent lands with none.
#[test]
fn a_file_in_a_new_document_takes_no_first_line_indent_of_the_empty_paragraph() {
    let mut state = document();
    state.handle_command(ProseCommand::SeedNewDocument);
    let blank = state.root_blocks()[0];
    state.handle_command(ProseCommand::SetParagraphStyle {
        block_id: blank,
        style: crate::message::ParagraphStyle {
            indent_first: Some(ambre_core::PrintLength::<ambre_core::Pt>::new(14.0)),
            ..crate::message::ParagraphStyle::default()
        },
    });
    assert!(state.paragraph_style_of(&blank).indent_first.is_some());
    import(&mut state, "One.\n\nTwo.\n");
    let nine = Some(ambre_core::PrintLength::<ambre_core::Pt>::new(9.0));
    for paragraph in &state.root_blocks() {
        let style = state.paragraph_style_of(paragraph);
        assert_eq!(style.indent_first, None, "the file names no indent");
        assert_eq!(style.space_after, nine, "the space still carries");
    }
}

/// `PROSE-IO-027`, `PROSE-IO-002`, `PROSE-IO-050`: a file lands as the
/// blocks it holds, nested as it nests, and a new document's empty
/// paragraph gives way to it.
#[test]
fn a_markdown_file_lands_as_blocks() {
    let mut state = document();
    let outcome = import(&mut state, SAMPLE);
    assert!(
        outcome.display.iter().any(|e| matches!(
            e,
            ProseEvent::Interop(InteropAnswer::ImportCompleted { .. })
        )),
        "{:?}",
        outcome.display
    );
    assert_eq!(
        texts(&state),
        [
            "Plan",
            "Some bold text.",
            "one",
            "two",
            "a",
            "b",
            "1",
            "2",
            "let x = 1;"
        ]
    );
    let (written, _) = export(&mut state, MarkdownFlavor::Gfm);
    assert_eq!(written, SAMPLE);
}

/// `PROSE-IO-004`: a cell's fill does not survive a pipe table, and the
/// report names it.
#[test]
fn a_styled_cell_is_reported_on_export() {
    let mut state = document();
    import(&mut state, SAMPLE);
    let tree = document::blocks(&state.doc);
    let cell = document::flow(&tree)
        .into_iter()
        .find(|id| document::block_type_of(&tree, id) == Some(BlockType::TableCell))
        .expect("the sample holds a table");
    state.handle_command(ProseCommand::SetCellStyle {
        cell_id: crate::logic::outcome::block_id(cell),
        bg: Some(ambre_core::Rgb::from_bits(0x00ff_8800)),
        valign: None,
        border: None,
        padding: None,
    });
    let (_, report) = export(&mut state, MarkdownFlavor::Gfm);
    assert_eq!(
        report
            .count(
                ProseConstruct::Feature(UnsupportedFeature::CellFormatting),
                Outcome::Dropped
            )
            .get(),
        1,
        "{report:?}"
    );
}

/// `PROSE-IO-051`: one undo takes the whole file back.
#[test]
fn one_undo_takes_the_import_back() {
    let mut state = document();
    append(&mut state, BlockInit::Paragraph, "kept");
    let before = texts(&state);
    import(&mut state, SAMPLE);
    assert_ne!(texts(&state), before);
    state.handle_command(ProseCommand::Undo);
    assert_eq!(texts(&state), before);
}

/// `PROSE-IO-011`, `PROSE-IO-047`: a file that does not read is a typed
/// refusal, and the document is untouched.
#[test]
fn a_file_that_does_not_read_changes_nothing() {
    let mut state = document();
    let before = state.doc.oplog_vv();
    let outcome =
        state.handle_converted(ProseCommand::Interop(InteropRequest::Import(ProseImport {
            format: ImportFormat::Markdown,
            data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(vec![0xff, 0xfe, 0xfd]),
            now: IMPORTED_AT,
            zone: crate::message::TimeZone::UTC,
        })));
    assert!(outcome.update.is_none());
    assert!(matches!(
        outcome.display.as_slice(),
        [ProseEvent::Interop(InteropAnswer::Failed(InteropFailure {
            direction: Direction::Import,
            error: InteropError::ParseFailed(_),
        }))]
    ));
    assert_eq!(state.doc.oplog_vv(), before);
}

/// `PROSE-IO-120`: a file that does not read leaves the history alone.
/// The typing before it still undoes, back to the empty paragraph.
#[test]
fn a_file_that_does_not_read_keeps_the_typing_undoable() {
    let mut state = document();
    let block = state.root_blocks()[0];
    let _ = state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: ambre_core::index::Pos::<DocChar>::ZERO,
        text: "Typed".to_owned(),
    });
    let refused =
        state.handle_converted(ProseCommand::Interop(InteropRequest::Import(ProseImport {
            format: ImportFormat::Markdown,
            data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(vec![0xff, 0xfe, 0xfd]),
            now: IMPORTED_AT,
            zone: crate::message::TimeZone::UTC,
        })));
    assert!(refused.update.is_none());
    let _ = state.handle_command(ProseCommand::Undo);
    assert_eq!(state.text_of(&block).as_deref(), Some(""));
    let _ = state.handle_command(ProseCommand::Redo);
    assert_eq!(state.text_of(&block).as_deref(), Some("Typed"));
}

/// `PROSE-IO-011`: an operation the tree refuses after others have
/// written leaves nothing behind. The builder never emits a paragraph
/// under a paragraph, so the list is written by hand.
#[test]
fn a_refusal_midway_leaves_nothing_for_the_next_commit() {
    let mut state = document();
    let before = texts(&state);
    let paragraph = |parent, text: &str| ImportOp::Block {
        parent,
        init: BlockInit::Paragraph,
        runs: vec![MarkedRun {
            text: text.to_owned(),
            marks: Vec::new(),
        }],
        tabs: Vec::new(),
        style: None,
    };
    let ops = [
        paragraph(Parent::Root, "first"),
        paragraph(Parent::Root, "second"),
        paragraph(Parent::Op(Pos::<Op>::new(1)), "refused"),
    ];
    let report = ConversionReport::new(Direction::Import, ambre_bus::interop::FileFormat::Markdown);
    let outcome = state.start_import(
        ops.to_vec(),
        report,
        None,
        super::styles::ImportStyles::default(),
    );
    assert!(outcome.update.is_none());
    assert!(matches!(outcome.display.as_slice(), [ProseEvent::Error(_)]));
    let vv = state.doc.oplog_vv();
    state.doc.commit();
    assert_eq!(state.doc.oplog_vv(), vv, "no write was left pending");
    assert_eq!(texts(&state), before);
}

/// `PROSE-IO-026`, `PROSE-IO-052`: a code block inside a list item, which
/// the tree refuses, lands after the item, and the report says so.
#[test]
fn a_block_the_item_refuses_is_lifted_and_reported() {
    let mut state = document();
    let outcome = import(&mut state, "- item\n\n  ```\n  code\n  ```\n");
    let Some(ProseEvent::Interop(InteropAnswer::ImportCompleted { report })) =
        outcome.display.iter().find(|e| {
            matches!(
                e,
                ProseEvent::Interop(InteropAnswer::ImportCompleted { .. })
            )
        })
    else {
        panic!("no report");
    };
    assert_eq!(
        report
            .count(
                ProseConstruct::Block(LiftedBlock::CodeBlock),
                Outcome::Moved
            )
            .get(),
        1
    );
    let tree = document::blocks(&state.doc);
    let roots = document::roots(&tree);
    assert_eq!(roots.len(), 2);
    assert_eq!(
        document::block_type_of(&tree, &roots[1]),
        Some(BlockType::CodeBlock)
    );
}

/// `PROSE-IO-003`, `PROSE-IO-017`: the same document writes the same
/// bytes twice, and writing them emits no delta.
#[test]
fn an_export_is_idempotent_and_writes_nothing() {
    let mut state = document();
    import(&mut state, SAMPLE);
    let before = state.doc.oplog_vv();
    let first = export(&mut state, MarkdownFlavor::Gfm);
    let second = export(&mut state, MarkdownFlavor::Gfm);
    assert_eq!(first, second);
    assert_eq!(state.doc.oplog_vv(), before);
}

/// `PROSE-FEAT-091`: the walk carries the stored level
/// as it is, even one no heading style has.
#[test]
fn the_walk_keeps_a_stored_level_outside_the_range() {
    let mut state = document();
    let heading: BlockId = append(
        &mut state,
        BlockInit::Heading {
            level: HeadingLevel::H2,
        },
        "deep",
    );
    let tree = document::blocks(&state.doc);
    let attrs = document::attrs_at(&document::node_of(&tree, &tree_id(heading)).expect("node"))
        .expect("attrs");
    attrs
        .insert(document::AttrKey::Level, 9_i64)
        .expect("written");
    state.doc.commit();
    let ir = state.walk();
    assert!(ir.blocks.contains(&IrBlock::Heading {
        style: None,
        level: StoredLevel::from_stored(9),
        runs: vec![IrRun::plain("deep")],
    }));
}

/// `PROSE-IO-018`: the page model is reported on every Markdown export.
#[test]
fn the_page_model_is_reported() {
    let mut state = document();
    let (_, report) = export(&mut state, MarkdownFlavor::CommonMark);
    assert!(
        !report
            .count(
                ProseConstruct::Feature(UnsupportedFeature::PageFormat),
                Outcome::Dropped
            )
            .is_zero()
    );
}

mod word {
    use super::*;
    use ambre_core::id::User;
    use ambre_docx::model::{
        Block, Comment as WordComment, CommentState, Inline, Paragraph, Revision, RevisionKind,
        Run, WordId,
    };
    use ambre_docx::{WordConstruct, WordDocument};

    const ALICE: Id<User> = Id::from_bytes([1; 16]);

    pub(super) fn signed_in() -> ProseState {
        let mut state = document();
        state.set_user_id(ALICE);
        state
    }

    fn run(text: &str, revision: Option<(RevisionKind, u32, &str)>) -> Inline {
        Inline::Run(Run {
            revision: revision.map(|(kind, id, author)| Revision {
                kind,
                id: WordId::new(id),
                author: author.to_owned(),
                date: None,
            }),
            ..Run::plain(text)
        })
    }

    fn body_comment(id: u32, author: &str, text: &str, parent: Option<u32>) -> WordComment {
        WordComment {
            id: WordId::new(id),
            author: author.to_owned(),
            date: Some(ambre_docx::model::WordDate::Zoned {
                utc: ambre_core::Instant::<ambre_core::Authored>::new(1_700_000_000_000),
                wall: ambre_core::Instant::<ambre_core::Authored>::new(1_700_000_000_000),
            }),
            paragraphs: vec![Paragraph {
                inlines: vec![Inline::Run(Run::plain(text))],
                ..Paragraph::default()
            }],
            parent: parent.map(WordId::new),
            state: CommentState::Open,
        }
    }

    /// A Word file of one paragraph: a comment with a reply over
    /// `world`, a tracked insertion by Bob, and a tracked deletion by Eve.
    pub(super) fn reviewed() -> Vec<u8> {
        ambre_docx::write(&reviewed_model())
            .expect("the model writes")
            .into_bytes()
    }

    /// The model [`reviewed`] writes.
    fn reviewed_model() -> WordDocument {
        WordDocument {
            body: vec![Block::Paragraph(Paragraph {
                inlines: vec![
                    run("Hello ", None),
                    Inline::CommentStart(WordId::new(0)),
                    run("world", None),
                    Inline::CommentEnd(WordId::new(0)),
                    run(" new", Some((RevisionKind::Insertion, 2, "Bob"))),
                    run(" old", Some((RevisionKind::Deletion, 3, "Eve"))),
                ],
                ..Paragraph::default()
            })],
            comments: vec![
                body_comment(0, "Ada", "Check this.", None),
                body_comment(1, "Bob", "Done.", Some(0)),
            ],
            ..WordDocument::default()
        }
    }

    pub(super) fn import(state: &mut ProseState, bytes: Vec<u8>) -> ConversionReport {
        let outcome = state.handle_converted_in_family(ProseCommand::Interop(
            InteropRequest::Import(ProseImport {
                format: ImportFormat::Word,
                data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(bytes),
                now: IMPORTED_AT,
                zone: crate::message::TimeZone::UTC,
            }),
        ));
        outcome
            .display
            .into_iter()
            .find_map(|event| match event {
                ProseEvent::Interop(InteropAnswer::ImportCompleted { report }) => Some(report),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the import completes"))
    }

    /// `PROSE-IO-060`: a Word comment lands as a thread with its reply,
    /// each with its author, and the tracked changes land as suggestions
    /// with theirs. No body of a comment reaches the text.
    #[test]
    fn a_word_comment_and_tracked_change_land_as_a_thread_and_a_suggestion() {
        let mut state = signed_in();
        let report = import(&mut state, reviewed());
        let threads = comment::threads(&state.doc, &state.roots, &state.binder());
        let [thread] = threads.as_slice() else {
            panic!("one thread, got {}", threads.len());
        };
        let replies: Vec<(Option<&str>, &str)> = thread
            .replies
            .iter()
            .map(|reply| {
                (
                    reply.author.as_ref().map(|a| a.as_str()),
                    reply.text.as_str(),
                )
            })
            .collect();
        assert_eq!(
            replies,
            [(Some("Ada"), "Check this."), (Some("Bob"), "Done.")]
        );
        assert_eq!(thread.orphaned, AnchorState::Anchored);
        assert_eq!(
            thread.anchor_end.get() - thread.anchor_start.get(),
            5,
            "the thread anchors on `world`"
        );
        let suggestions = suggest::pending(&state.doc, &state.roots, &state.binder());
        let kinds: Vec<(SuggestionKind, Option<&str>)> = suggestions
            .iter()
            .map(|s| (s.kind, s.author.as_ref().map(|a| a.as_str())))
            .collect();
        assert_eq!(
            kinds,
            [
                (SuggestionKind::Insertion, Some("Bob")),
                (SuggestionKind::Deletion, Some("Eve")),
            ]
        );
        assert!(suggestions.iter().all(|s| s.user_id == ALICE));
        let text = texts(&state).concat();
        assert_eq!(text, "Hello world new old");
        assert!(!text.contains("Check this") && !text.contains("Done"));
        assert_eq!(
            report
                .count(
                    ProseConstruct::Word(WordConstruct::Comment),
                    Outcome::Carried
                )
                .get(),
            2
        );
    }

    /// `PROSE-IO-051`: the import writes the replies of its thread in the
    /// step of the blocks. One undo takes back the whole file with the
    /// thread and its replies, and one redo writes it again.
    #[test]
    fn one_undo_takes_back_a_word_import_with_a_reply() {
        let mut state = signed_in();
        append(&mut state, BlockInit::Paragraph, "kept");
        let before = texts(&state);
        let _ = import(&mut state, reviewed());
        let [thread] = comment::threads(&state.doc, &state.roots, &state.binder())
            .try_into()
            .unwrap_or_else(|t: Vec<_>| panic!("one thread, got {}", t.len()));
        assert_eq!(thread.replies.len(), 2);
        state.handle_command(ProseCommand::Undo);
        assert_eq!(texts(&state), before);
        assert!(comment::threads(&state.doc, &state.roots, &state.binder()).is_empty());
        assert!(suggest::pending(&state.doc, &state.roots, &state.binder()).is_empty());
        state.handle_command(ProseCommand::Redo);
        let threads = comment::threads(&state.doc, &state.roots, &state.binder());
        assert_eq!(
            threads.iter().map(|t| t.replies.len()).collect::<Vec<_>>(),
            [2]
        );
        assert_eq!(texts(&state).concat(), "keptHello world new old");
    }

    /// A Word file of `paragraphs` plain paragraphs, then the paragraph
    /// of [`reviewed`]: many more operations than one slice takes.
    fn reviewed_after(paragraphs: usize) -> Vec<u8> {
        let mut document = reviewed_model();
        let plain = (0..paragraphs).map(|i| {
            Block::Paragraph(Paragraph {
                inlines: vec![run(&format!("Paragraph {i}."), None)],
                ..Paragraph::default()
            })
        });
        document.body.splice(0..0, plain);
        ambre_docx::write(&document)
            .expect("the model writes")
            .into_bytes()
    }

    /// `PROSE-IO-112`: the document refuses the last slice of a Word
    /// import once it wrote the replies of its thread, after earlier
    /// slices reached the peer. The author and the peer both read the
    /// document as it was, with no thread, and no redo writes it again.
    #[test]
    fn a_refusal_after_the_replies_takes_the_import_back_on_every_peer() {
        let mut author = signed_in();
        append(&mut author, BlockInit::Paragraph, "kept");
        let mut peer =
            ProseState::with_peer(ambre_core::PeerId::new(2)).expect("a document is built");
        peer.import_snapshot(&author.export_snapshot())
            .expect("the seed imports");
        let before = author.shape();
        let command = ProseCommand::Interop(InteropRequest::Import(ProseImport {
            format: ImportFormat::Word,
            data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(reviewed_after(100)),
            now: IMPORTED_AT,
            zone: crate::message::TimeZone::UTC,
        }));
        let converter = ambre_convert::Converter::load(
            ambre_core::ConverterFamily::Office,
            &ambre_core::Payload::new(Vec::new()),
        )
        .expect("the host links the office engine");
        crate::logic::sliced::fault::arm_after_threads();
        let mut outcomes = vec![author.convert_in_place(command, Ok(&converter))];
        let mut most = Count::<Steps>::ZERO;
        loop {
            if let Some(delta) = outcomes.last().and_then(|o| o.update.as_ref()) {
                let _ = peer.apply_remote(delta);
            }
            most = most.max(Count::of(peer.root_blocks().len()));
            if !author.has_pending_work() {
                break;
            }
            outcomes.push(author.resume_in_place());
        }
        assert!(most.get() > 20, "earlier slices reached the peer");
        assert!(outcomes.iter().flat_map(|o| &o.display).any(|e| matches!(
            e,
            ProseEvent::Interop(InteropAnswer::Failed(InteropFailure {
                direction: Direction::Import,
                error: InteropError::Stopped(ambre_core::StopCause::WriteRefused),
            }))
        )));
        assert_eq!(author.shape(), before);
        assert_eq!(peer.shape(), before, "the peer received the withdrawal");
        for state in [&author, &peer] {
            assert!(comment::threads(&state.doc, &state.roots, &state.binder()).is_empty());
            assert!(suggest::pending(&state.doc, &state.roots, &state.binder()).is_empty());
        }
        assert_eq!(
            author.history.can_redo(),
            ambre_core::Availability::Disabled
        );
    }

    /// `PROSE-IO-083`: a Word comment with no date lands at the time the
    /// user chose the file. The form the module answers marks its date as
    /// unknown.
    #[test]
    fn an_undated_word_comment_lands_at_the_import_time() {
        let document = WordDocument {
            body: vec![Block::Paragraph(Paragraph {
                inlines: vec![
                    Inline::CommentStart(WordId::new(0)),
                    run("dated by nobody", None),
                    Inline::CommentEnd(WordId::new(0)),
                ],
                ..Paragraph::default()
            })],
            comments: vec![WordComment {
                date: None,
                ..body_comment(0, "Ada", "When?", None)
            }],
            ..WordDocument::default()
        };
        let decoded = ambre_docx::read(
            ambre_docx::write(&document)
                .expect("the model writes")
                .as_bytes(),
        )
        .expect("the package reads");
        let (ir, _) = ambre_prose_form::word_read::read_document(
            &decoded.document,
            &decoded.report,
            &ambre_prose_form::zone::Zone::utc(),
        );
        assert_eq!(ir.comments[0].replies[0].created_at, None);
        let mut state = signed_in();
        import(
            &mut state,
            ambre_docx::write(&document)
                .expect("the model writes")
                .into_bytes(),
        );
        let threads = comment::threads(&state.doc, &state.roots, &state.binder());
        assert_eq!(threads[0].replies[0].created_at, IMPORTED_AT);
    }

    /// `PROSE-IO-087`: a look the form flags and carries no value of is
    /// named on import: a styled run, a styled paragraph, a styled cell.
    #[test]
    fn a_look_the_form_flags_is_named_on_import() {
        let ir = ProseIr {
            blocks: vec![
                IrBlock::Paragraph {
                    style: None,
                    styled: OwnStyle::Styled,
                    runs: vec![IrRun {
                        styled: OwnStyle::Styled,
                        ..IrRun::plain("red")
                    }],
                    tabs: Vec::new(),
                },
                IrBlock::Table {
                    merged: Merging::Unmerged,
                    rows: vec![IrTableRow {
                        cells: vec![IrTableCell {
                            styled: OwnStyle::Styled,
                            blocks: Vec::new(),
                        }],
                    }],
                },
            ],
            ..ProseIr::default()
        };
        let mut warnings = Warnings::new(Direction::Import, ambre_bus::interop::FileFormat::Docx);
        build(
            &ir,
            None,
            &super::styles::ImportStyles::default(),
            &mut warnings,
        );
        let report = warnings.report();
        for feature in [
            UnsupportedFeature::Styling,
            UnsupportedFeature::ParagraphFormatting,
            UnsupportedFeature::CellFormatting,
        ] {
            assert_eq!(
                report
                    .count(ProseConstruct::Feature(feature), Outcome::Dropped)
                    .get(),
                1,
                "{feature:?}"
            );
        }
    }

    /// `PROSE-IO-060`: the comments of a file Word's own test set holds
    /// land as threads.
    #[test]
    fn a_real_word_file_lands_its_comments_as_threads() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../ambre-docx/tests/fixtures/pandoc/comments.docx"
        );
        let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let mut state = signed_in();
        import(&mut state, bytes);
        let threads = comment::threads(&state.doc, &state.roots, &state.binder());
        assert!(!threads.is_empty());
        assert!(
            threads
                .iter()
                .all(|t| t.replies.iter().all(|r| r.author.is_some()))
        );
    }

    /// A session with no identity has no one to stamp an annotation
    /// with: each comment and each suggestion is reported, its text kept.
    #[test]
    fn without_an_identity_annotations_are_reported_and_their_text_kept() {
        let mut state = document();
        let report = import(&mut state, reviewed());
        assert!(comment::threads(&state.doc, &state.roots, &state.binder()).is_empty());
        assert!(suggest::pending(&state.doc, &state.roots, &state.binder()).is_empty());
        assert_eq!(texts(&state).concat(), "Hello world new old");
        assert!(
            !report
                .count(
                    ProseConstruct::Feature(UnsupportedFeature::Comment),
                    Outcome::Dropped
                )
                .is_zero()
        );
        assert!(
            !report
                .count(
                    ProseConstruct::Feature(UnsupportedFeature::Suggestion),
                    Outcome::Dropped
                )
                .is_zero()
        );
    }

    /// `PROSE-IO-024`: a macro project lands as nothing but its name in
    /// the report. Its bytes inflate past the bound of a part, so a
    /// reader that read them would fail the import.
    #[test]
    fn a_word_macro_is_reported_and_never_run() {
        use ambre_docx::opc::{PackageWriter, PartName, RelKind, RelTarget};
        let part = |name: &str| PartName::new(name).expect("a part name");
        let main = part("word/document.xml");
        let project = part("word/vbaProject.bin");
        let mut writer = PackageWriter::new();
        writer.relate(
            &ambre_docx::opc::root(),
            RelKind::OFFICE_DOCUMENT,
            RelTarget::Part(main.clone()),
        );
        writer.relate(
            &main,
            ambre_docx::rel::VBA_PROJECT,
            RelTarget::Part(project.clone()),
        );
        writer.part(
            main,
            Some("application/vnd.ms-word.document.macroEnabled.main+xml"),
            ambre_core::Payload::new(
                b"<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body><w:p><w:r><w:t>hi</w:t></w:r></w:p></w:body></w:document>".to_vec(),
            ),
        );
        let size = usize::try_from(ambre_docx::opc::MAX_PART_SIZE.get()).expect("fits") + 1;
        writer.part(
            project,
            Some("application/vnd.ms-office.vbaProject"),
            ambre_core::Payload::new(vec![0; size]),
        );
        let bytes = writer.finish().expect("writes").into_bytes();
        let mut state = signed_in();
        let report = import(&mut state, bytes);
        assert_eq!(texts(&state), ["hi"]);
        assert_eq!(
            report
                .count(ProseConstruct::Word(WordConstruct::Macro), Outcome::Dropped)
                .get(),
            1
        );
    }

    /// A Word file with its own styles. One paragraph style takes the place
    /// of the body, another is based on it, and a run names a character
    /// style.
    fn styled_model() -> WordDocument {
        use ambre_docx::model::{ParagraphFormat, RunFormat, WordStyle, WordStyleKind};
        let named = |id: &str| Some(ambre_core::Redacted::new(id.to_owned()));
        WordDocument {
            styles: vec![
                WordStyle {
                    id: "Fancy".to_owned(),
                    name: "Fancy Body".to_owned(),
                    kind: WordStyleKind::Paragraph,
                    based_on: Some("Normal".to_owned()),
                    paragraph: ParagraphFormat {
                        align: Some(ambre_docx::model::Alignment::Center),
                        ..ParagraphFormat::default()
                    },
                    ..WordStyle::default()
                },
                WordStyle {
                    id: "Normal".to_owned(),
                    name: "Normal".to_owned(),
                    kind: WordStyleKind::Paragraph,
                    paragraph: ParagraphFormat {
                        space_after: Some(ambre_core::PrintLength::new(10.0)),
                        ..ParagraphFormat::default()
                    },
                    ..WordStyle::default()
                },
                WordStyle {
                    id: "Strong".to_owned(),
                    name: "Strong".to_owned(),
                    kind: WordStyleKind::Character,
                    run: RunFormat {
                        bold: ambre_core::Weight::Bold,
                        ..RunFormat::default()
                    },
                    ..WordStyle::default()
                },
            ],
            body: vec![Block::Paragraph(Paragraph {
                style: named("Fancy"),
                align: Some(ambre_docx::model::Alignment::Center),
                inlines: vec![
                    Inline::Run(Run::plain("plain ")),
                    Inline::Run(Run {
                        style: named("Strong"),
                        format: ambre_docx::model::RunFormat {
                            bold: ambre_core::Weight::Bold,
                            ..ambre_docx::model::RunFormat::default()
                        },
                        ..Run::plain("strong")
                    }),
                ],
                ..Paragraph::default()
            })],
            ..WordDocument::default()
        }
    }

    /// `PROSE-IO-136`, `PROSE-IO-137`, `PROSE-IO-138`: a Word import writes
    /// each named style of the file into the store. Each keeps its parent
    /// and the built-in it takes the place of. The paragraph names its style, and
    /// the run its character style without a bold mark of its own. The look
    /// the style carries is no loss the report names.
    #[test]
    fn a_word_import_keeps_the_named_styles_of_the_file() {
        use crate::logic::document::sheet::{StyleKind, read_sheet};
        let mut state = signed_in();
        let report = import(
            &mut state,
            ambre_docx::write(&styled_model())
                .expect("the model writes")
                .into_bytes(),
        );
        let sheet = read_sheet(&state.doc, &state.roots);
        let id = |text: &str| crate::message::StyleId::new(text.to_owned());
        let fancy = sheet.get(&id("Fancy")).expect("the paragraph style lands");
        assert_eq!(fancy.based_on, Some(id("Normal")));
        assert_eq!(fancy.paragraph.align, Some(crate::message::Align::Center));
        let normal = sheet.get(&id("Normal")).expect("the body style lands");
        assert_eq!(normal.overrides, Some(document::BuiltInStyle::Body));
        let strong = sheet.get(&id("Strong")).expect("the character style lands");
        assert_eq!(strong.kind, StyleKind::Character);
        let tree = document::blocks(&state.doc);
        let first = document::flow(&tree)
            .into_iter()
            .next()
            .expect("a block lands");
        assert_eq!(document::style_of(&tree, &first), Some(id("Fancy")));
        let body = state.body_of(&first).expect("a body");
        let runs = crate::logic::text::marked_runs(&body, crate::logic::text::body_span(&body));
        let strong_run = runs
            .iter()
            .find(|run| run.text == "strong")
            .expect("the styled run");
        let keys: Vec<&str> = strong_run.marks.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, ["cs"], "the run names its style and sheds the bold");
        assert!(
            report.entries().iter().all(|e| e.construct
                != ProseConstruct::Feature(
                    crate::message::UnsupportedFeature::ParagraphFormatting
                )),
            "{report:?}"
        );
    }

    /// `PROSE-IO-140`: a Word file that replaces the empty document brings
    /// the family and the size of its text into the document defaults.
    /// `PROSE-IO-141`: the report names a linked pair and a family Ambre
    /// ships no face of.
    #[test]
    fn a_word_file_in_an_empty_document_brings_its_defaults() {
        let mut model = styled_model();
        model.default_run = ambre_docx::model::RunFormat {
            font: Some("Georgia".to_owned()),
            size: ambre_core::FontSize::new(12.0),
            ..ambre_docx::model::RunFormat::default()
        };
        if let Some(fancy) = model.styles.first_mut() {
            fancy.linked = Some("Strong".to_owned());
            fancy.run.font = Some("Garamond".to_owned());
        }
        let mut state = signed_in();
        let report = import(
            &mut state,
            ambre_docx::write(&model)
                .expect("the model writes")
                .into_bytes(),
        );
        let defaults = document::read_defaults(&state.doc, &state.roots);
        assert_eq!(
            defaults.font_family,
            ambre_core::FontFamily::Other("Georgia".to_owned())
        );
        assert_eq!(defaults.font_size.points(), 12.0);
        for feature in [
            UnsupportedFeature::StyleLink,
            UnsupportedFeature::FontFamily,
        ] {
            assert!(
                report
                    .entries()
                    .iter()
                    .any(|e| e.construct == ProseConstruct::Feature(feature)
                        && e.outcome == Outcome::Approximated),
                "{feature:?}: {report:?}"
            );
        }
    }

    /// `PROSE-IO-113`: an import refused after it wrote the styles and the
    /// defaults of the file takes both back. The store holds no style, and
    /// the defaults read as before.
    #[test]
    fn a_refused_import_takes_its_styles_and_defaults_back() {
        let mut model = styled_model();
        model.default_run = ambre_docx::model::RunFormat {
            font: Some("Georgia".to_owned()),
            size: ambre_core::FontSize::new(15.0),
            ..ambre_docx::model::RunFormat::default()
        };
        let reviewed = reviewed_model();
        model.body.extend(reviewed.body);
        model.comments = reviewed.comments;
        let mut state = signed_in();
        let before = document::read_defaults(&state.doc, &state.roots);
        crate::logic::sliced::fault::arm_after_threads();
        let outcome = state.handle_converted_in_family(ProseCommand::Interop(
            InteropRequest::Import(ProseImport {
                format: ImportFormat::Word,
                data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(
                    ambre_docx::write(&model)
                        .expect("the model writes")
                        .into_bytes(),
                ),
                now: IMPORTED_AT,
                zone: crate::message::TimeZone::UTC,
            }),
        ));
        let mut events = outcome.display;
        while state.has_pending_work() {
            events.extend(state.resume_in_place().display);
        }
        assert!(events.iter().any(|e| matches!(
            e,
            ProseEvent::Interop(InteropAnswer::Failed(InteropFailure {
                direction: Direction::Import,
                ..
            }))
        )));
        assert!(
            crate::logic::document::sheet::read_sheet(&state.doc, &state.roots).is_empty(),
            "no style stays"
        );
        let after = document::read_defaults(&state.doc, &state.roots);
        assert_eq!(after.font_family, before.font_family);
        assert_eq!(after.font_size, before.font_size);
    }

    /// `PROSE-IO-134`: a Word export writes the styles the document holds,
    /// and the file imported again lands the same styles and the same names.
    #[test]
    fn a_word_export_keeps_the_named_styles_it_imported() {
        use crate::logic::document::sheet::read_sheet;
        let mut state = signed_in();
        import(
            &mut state,
            ambre_docx::write(&styled_model())
                .expect("the model writes")
                .into_bytes(),
        );
        let before = state.walk();
        let outcome = state.handle_converted_in_family(ProseCommand::Interop(
            InteropRequest::Export(ExportFormat::Word(crate::message::WordExport {
                review: crate::message::ReviewExport::Included,
                zone: crate::message::TimeZone::UTC,
            })),
        ));
        let Some(ProseEvent::Interop(InteropAnswer::ExportReady { file, .. })) =
            outcome.display.into_iter().next()
        else {
            panic!("an export answers with a file");
        };
        let mut again = signed_in();
        import(&mut again, file.data.into_bytes());
        assert_eq!(
            read_sheet(&again.doc, &again.roots),
            read_sheet(&state.doc, &state.roots)
        );
        let after = again.walk();
        assert_eq!(after.styles, before.styles);
        assert_eq!(after.blocks, before.blocks);
    }

    /// `PROSE-IO-014`: a Word export of a reviewed document reads back
    /// with its text, its thread and its tracked changes. It writes no
    /// delta.
    #[test]
    fn a_word_export_reads_back_with_its_threads_and_changes() {
        let mut state = signed_in();
        import(&mut state, reviewed());
        let outcome = state.handle_converted_in_family(ProseCommand::Interop(
            InteropRequest::Export(ExportFormat::Word(crate::message::WordExport {
                review: crate::message::ReviewExport::Included,
                zone: crate::message::TimeZone::UTC,
            })),
        ));
        assert!(outcome.update.is_none(), "an export writes nothing");
        let Some(ProseEvent::Interop(InteropAnswer::ExportReady { file, report })) =
            outcome.display.into_iter().next()
        else {
            panic!("an export answers with a file");
        };
        assert_eq!(
            file.media_type.as_str(),
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
        );
        assert!(file.filename.as_str().ends_with(".docx"));
        let decoded = ambre_docx::read(file.data.as_bytes()).expect("the package reads");
        let (ir, _) = ambre_prose_form::word_read::read_document(
            &decoded.document,
            &decoded.report,
            &ambre_prose_form::zone::Zone::utc(),
        );
        assert_eq!(ir.comments.len(), 1);
        assert_eq!(ir.comments[0].replies.len(), 2);
        assert_eq!(ir.suggestions.len(), 2);
        assert!(
            report
                .entries()
                .iter()
                .all(|e| e.outcome != Outcome::Dropped)
        );
    }

    /// `PROSE-IO-081`: the plain Word export carries no thread and no
    /// suggestion. Its text is the text before the review: the suggested
    /// insertion is left out, and the suggested deletion stays.
    #[test]
    fn a_word_export_without_the_review_carries_none_of_it() {
        let mut state = signed_in();
        import(&mut state, reviewed());
        let outcome = state.handle_converted_in_family(ProseCommand::Interop(
            InteropRequest::Export(ExportFormat::Word(crate::message::WordExport {
                review: crate::message::ReviewExport::Omitted,
                zone: crate::message::TimeZone::UTC,
            })),
        ));
        let Some(ProseEvent::Interop(InteropAnswer::ExportReady { file, .. })) =
            outcome.display.into_iter().next()
        else {
            panic!("an export answers with a file");
        };
        let decoded = ambre_docx::read(file.data.as_bytes()).expect("the package reads");
        assert!(decoded.document.comments.is_empty());
        let (ir, _) = ambre_prose_form::word_read::read_document(
            &decoded.document,
            &decoded.report,
            &ambre_prose_form::zone::Zone::utc(),
        );
        assert!(ir.suggestions.is_empty());
        let text: String = ir
            .blocks
            .iter()
            .flat_map(|block| match block {
                IrBlock::Paragraph { runs, .. } => runs.clone(),
                _ => Vec::new(),
            })
            .map(|run| run.text)
            .collect();
        assert_eq!(text, "Hello world old");
    }

    /// The fixture pairs of the OpenDocument codec: one source written
    /// as an `.odt` and as a `.docx`.
    const ODT_PAIRS: [&str; 3] = ["libreoffice/features", "pandoc/inline", "pandoc/structure"];

    fn import_as(state: &mut ProseState, bytes: Vec<u8>, format: ImportFormat) -> ConversionReport {
        let outcome = state.handle_converted_in_family(ProseCommand::Interop(
            InteropRequest::Import(ProseImport {
                format,
                data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(bytes),
                now: IMPORTED_AT,
                zone: crate::message::TimeZone::UTC,
            }),
        ));
        outcome
            .display
            .into_iter()
            .find_map(|event| match event {
                ProseEvent::Interop(InteropAnswer::ImportCompleted { report }) => Some(report),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the import completes"))
    }

    /// The runs of a walk, two neighbours of the same marks joined.
    /// Where a file cuts its runs is no data the user reads.
    fn joined(blocks: &mut [IrBlock]) {
        for block in blocks {
            match block {
                IrBlock::Paragraph { runs, .. } | IrBlock::Heading { runs, .. } => {
                    join(runs);
                }
                IrBlock::ListItem { runs, children, .. } => {
                    join(runs);
                    joined(children);
                }
                IrBlock::Table { rows, .. } => {
                    for cell in rows.iter_mut().flat_map(|row| row.cells.iter_mut()) {
                        joined(&mut cell.blocks);
                    }
                }
                _ => {}
            }
        }
    }

    fn join(runs: &mut Vec<IrRun>) {
        let mut out: Vec<IrRun> = Vec::new();
        for run in runs.drain(..) {
            if let Some(last) = out.last_mut() {
                let (mut a, mut b) = (last.clone(), run.clone());
                a.text.clear();
                b.text.clear();
                if a == b {
                    last.text.push_str(&run.text);
                    continue;
                }
            }
            out.push(run);
        }
        *runs = out;
    }

    /// `PROSE-IO-088`: an OpenDocument text lands as the document its
    /// Word twin lands as. The blocks, the threads, the suggestions and
    /// the report are the same.
    #[test]
    fn an_odt_file_lands_as_the_document_its_word_twin_lands_as() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../ambre-odt/tests/fixtures");
        for pair in ODT_PAIRS {
            let file = |extension: &str| {
                let path = format!("{dir}/{pair}.{extension}");
                std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
            };
            let mut from_odt = signed_in();
            let odt_report = import_as(&mut from_odt, file("odt"), ImportFormat::OpenDocument);
            let mut from_docx = signed_in();
            let docx_report = import_as(&mut from_docx, file("docx"), ImportFormat::Word);
            // Each format names its styles apart: the documents compare
            // with their styles aside.
            let (mut odt, mut docx) = (
                from_odt.walk().without_styles(),
                from_docx.walk().without_styles(),
            );
            joined(&mut odt.blocks);
            joined(&mut docx.blocks);
            assert!(!odt.blocks.is_empty(), "{pair}");
            assert_eq!(odt, docx, "{pair}");
            // What the styles of each lose is the styles' own.
            let unstyled = |report: &ConversionReport| -> Vec<_> {
                report
                    .entries()
                    .iter()
                    .filter(|entry| {
                        !matches!(
                            entry.construct,
                            ProseConstruct::Feature(
                                UnsupportedFeature::FontFamily | UnsupportedFeature::StyleLink
                            )
                        )
                    })
                    .cloned()
                    .collect()
            };
            assert_eq!(unstyled(&odt_report), unstyled(&docx_report), "{pair}");
            assert_eq!(odt_report.format(), ambre_bus::interop::FileFormat::Odt);
        }
    }

    /// `PROSE-IO-089`: an OpenDocument export, imported again, lands as
    /// the document the Word export lands as. The threads, the replies,
    /// the suggestions and the report are the same both ways.
    #[test]
    fn an_odt_export_reimports_as_the_word_export_does() {
        use crate::message::{ReviewExport, WordExport};
        for review in [ReviewExport::Omitted, ReviewExport::Included] {
            let mut state = signed_in();
            import(&mut state, reviewed());
            let mut export = |format| {
                let outcome = state.handle_converted_in_family(ProseCommand::Interop(
                    InteropRequest::Export(format),
                ));
                assert!(outcome.update.is_none(), "an export writes nothing");
                match outcome.display.into_iter().next() {
                    Some(ProseEvent::Interop(InteropAnswer::ExportReady { file, report })) => {
                        (file, report)
                    }
                    _ => panic!("an export answers with a file"),
                }
            };
            let options = WordExport {
                review,
                zone: crate::message::TimeZone::UTC,
            };
            let (odt, odt_report) = export(ExportFormat::OpenDocument(options.clone()));
            let (docx, docx_report) = export(ExportFormat::Word(options));
            assert_eq!(
                odt.media_type.as_str(),
                "application/vnd.oasis.opendocument.text"
            );
            assert!(odt.filename.as_str().ends_with(".odt"));
            assert_eq!(odt_report.entries(), docx_report.entries());
            let mut from_odt = signed_in();
            let back_odt = import_as(
                &mut from_odt,
                odt.data.into_bytes(),
                ImportFormat::OpenDocument,
            );
            let mut from_docx = signed_in();
            let back_docx = import_as(&mut from_docx, docx.data.into_bytes(), ImportFormat::Word);
            let (mut a, mut b) = (from_odt.walk(), from_docx.walk());
            joined(&mut a.blocks);
            joined(&mut b.blocks);
            assert_eq!(a, b, "{review:?}");
            assert_eq!(back_odt.entries(), back_docx.entries(), "{review:?}");
            if review == ReviewExport::Included {
                assert_eq!(a.comments.len(), 1);
                assert_eq!(a.comments[0].replies.len(), 2);
                assert_eq!(a.suggestions.len(), 2);
            }
        }
    }
}

mod html {
    use super::*;
    use crate::message::{DroppedElement, ReviewExport};

    fn import_html(state: &mut ProseState, html: &str) -> ConversionReport {
        let outcome =
            state.handle_converted(ProseCommand::Interop(InteropRequest::Import(ProseImport {
                format: ImportFormat::Html,
                data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(
                    html.as_bytes().to_vec(),
                ),
                now: IMPORTED_AT,
                zone: crate::message::TimeZone::UTC,
            })));
        outcome
            .display
            .into_iter()
            .find_map(|e| match e {
                ProseEvent::Interop(InteropAnswer::ImportCompleted { report }) => Some(report),
                _ => None,
            })
            .expect("the import completes")
    }

    fn export_html(state: &mut ProseState, review: ReviewExport) -> (String, ConversionReport) {
        let outcome = state.handle_converted(ProseCommand::Interop(InteropRequest::Export(
            ExportFormat::Html(review),
        )));
        let Some(ProseEvent::Interop(InteropAnswer::ExportReady { file, report })) =
            outcome.display.into_iter().next()
        else {
            panic!("an export answers with a file");
        };
        assert_eq!(file.media_type.as_str(), "text/html; charset=utf-8");
        assert!(file.filename.as_str().ends_with(".html"));
        (
            String::from_utf8(file.data.into_bytes()).expect("UTF-8"),
            report,
        )
    }

    /// The text, the type and the marks of each root block.
    fn shape(state: &ProseState) -> Vec<(String, Option<crate::message::BlockType>, String)> {
        state
            .root_blocks()
            .iter()
            .map(|block| {
                (
                    state.text_of(block).unwrap_or_default(),
                    state.block_type_of(block),
                    format!("{:?}", state.marks_of(block)),
                )
            })
            .collect()
    }

    const PAGE: &str = concat!(
        "<!DOCTYPE html><html><head><title>Plan</title>",
        "<style>p{color:red}</style></head><body>",
        "<h1>Plan</h1><p>Some <b>bold</b>, <span style=\"color:#c00000\">red</span> ",
        "and <a href=\"https://example.com/\">linked</a> text.</p>",
        "<ul><li>one</li><li>two</li></ul>",
        "<pre class=\"language-rust\">let x = 1;</pre></body></html>"
    );

    /// `PROSE-IO-027`: an HTML file lands as the blocks it holds, with its
    /// marks and its look.
    #[test]
    fn an_html_file_lands_as_blocks() {
        let mut state = document();
        import_html(&mut state, PAGE);
        assert_eq!(
            texts(&state),
            [
                "Plan",
                "Some bold, red and linked text.",
                "one",
                "two",
                "let x = 1;"
            ]
        );
    }

    /// `PROSE-IO-025`: a page imported and the same page pasted land the
    /// same blocks, with the same types and the same marks.
    #[test]
    fn a_page_imported_lands_as_the_page_pasted() {
        let mut imported = document();
        import_html(&mut imported, PAGE);
        let mut pasted = document();
        let block = pasted.root_blocks()[0];
        pasted.handle_converted(ProseCommand::Paste {
            at: (block, Pos::<DocChar>::ZERO),
            over: None,
            text: String::new(),
            html: Some(PAGE.to_owned()),
            payload: None,
        });
        assert_eq!(shape(&imported), shape(&pasted));
        assert!(
            shape(&imported)[1].2.contains("fg"),
            "{:?}",
            shape(&imported)
        );
    }

    /// `PROSE-IO-016`, `PROSE-IO-062`, `PROSE-IO-054`: a script, a
    /// stylesheet, a frame and a remote picture reach no block, and the
    /// report the user reads names each.
    #[test]
    fn what_a_page_may_not_run_or_fetch_is_named_and_never_lands() {
        let mut state = document();
        let report = import_html(
            &mut state,
            concat!(
                "<head><link rel=\"stylesheet\" href=\"https://t.example/a.css\">",
                "<script>steal()</script></head><body onload=\"steal()\">",
                "<p>text<img src=\"https://t.example/p.gif\"></p>",
                "<iframe src=\"https://t.example/f\"></iframe></body>"
            ),
        );
        assert_eq!(texts(&state), ["text"]);
        for (element, count) in [
            (DroppedElement::Script, 2),
            (DroppedElement::Stylesheet, 1),
            (DroppedElement::EmbeddedContent, 1),
            (DroppedElement::UnresolvedImage, 1),
        ] {
            assert_eq!(
                report
                    .count(ProseConstruct::Element(element), Outcome::Dropped)
                    .get(),
                count,
                "{element:?}"
            );
        }
    }

    /// `PROSE-IO-010`: bytes that are not text and a file nested past the
    /// bound fail typed, and change nothing.
    #[test]
    fn a_hostile_html_file_fails_typed_and_changes_nothing() {
        for bytes in [vec![0xff, 0xfe, 0x00], "<div>".repeat(4096).into_bytes()] {
            let mut state = document();
            let before = texts(&state);
            let outcome = state.handle_converted(ProseCommand::Interop(InteropRequest::Import(
                ProseImport {
                    format: ImportFormat::Html,
                    data: ambre_core::Payload::<ambre_client_core::FileBytes>::new(bytes),
                    now: IMPORTED_AT,
                    zone: crate::message::TimeZone::UTC,
                },
            )));
            assert!(
                outcome
                    .display
                    .iter()
                    .any(|e| matches!(e, ProseEvent::Interop(InteropAnswer::Failed(_)))),
                "{:?}",
                outcome.display
            );
            assert_eq!(texts(&state), before);
        }
    }

    /// `PROSE-IO-019`: an HTML export of a document with a header names
    /// the bands in its report.
    #[test]
    fn the_bands_are_reported_on_an_html_export() {
        let (mut state, _) = crate::logic::bands::tests::with_header();
        let (_, report) = export_html(&mut state, ReviewExport::Omitted);
        assert_eq!(
            report
                .count(
                    ProseConstruct::Feature(UnsupportedFeature::HeaderAndFooter),
                    Outcome::Dropped
                )
                .get(),
            1
        );
    }

    /// `PROSE-IO-022`: the plain HTML export carries no thread and no
    /// suggestion, and its text is the text before the review. The
    /// second entry carries both.
    #[test]
    fn an_html_export_carries_the_review_only_when_asked() {
        let mut state = super::word::signed_in();
        super::word::import(&mut state, super::word::reviewed());
        let (plain, _) = export_html(&mut state, ReviewExport::Omitted);
        for absent in [
            "data-comment",
            "data-suggestion",
            "<ins",
            "<del",
            "Bob",
            "Ada",
        ] {
            assert!(!plain.contains(absent), "{absent}: {plain}");
        }
        assert!(plain.contains("<p>Hello world old</p>"), "{plain}");
        let (reviewed, _) = export_html(&mut state, ReviewExport::Included);
        for present in [
            "data-comment=\"0\"",
            "<ins data-suggestion",
            "<del data-suggestion",
        ] {
            assert!(reviewed.contains(present), "{present}: {reviewed}");
        }
    }

    /// An HTML export reads back through the HTML import as the same
    /// blocks, types and marks.
    #[test]
    fn an_html_export_reimports_as_the_same_document() {
        let mut state = document();
        import_html(&mut state, PAGE);
        let (file, _) = export_html(&mut state, ReviewExport::Omitted);
        let mut back = document();
        import_html(&mut back, &file);
        assert_eq!(shape(&back), shape(&state));
    }
}

/// The deepest nesting of list items in `blocks`, the top level counting one.
fn list_depth(blocks: &[IrBlock]) -> usize {
    let mut deepest = 0;
    let mut stack: Vec<(&IrBlock, usize)> = blocks.iter().map(|block| (block, 1)).collect();
    while let Some((block, depth)) = stack.pop() {
        deepest = deepest.max(depth);
        if let IrBlock::ListItem { children, .. } = block {
            stack.extend(children.iter().map(|child| (child, depth + 1)));
        }
    }
    deepest
}

/// `PROSE-147`, audit `W462`: ten thousand list items, each nested in the
/// one before, export on a small stack. The form holds the nesting bound,
/// so the walk, the writer and the drop each recurse a bounded depth.
#[test]
fn a_chain_of_ten_thousand_nested_items_exports_on_a_small_stack() {
    let exported = std::thread::Builder::new()
        .stack_size(4 * 1024 * 1024)
        .spawn(|| {
            let mut state = document();
            let mut parent = None;
            for _ in 0..10_000 {
                parent = document::create_block(&state.doc, parent, BlockType::ListItem);
            }
            state.doc.commit();
            let mut walk = state.walk_start();
            let _ = state.walk_roots(&mut walk, Count::new(u32::MAX));
            let depth = list_depth(&walk.ir.blocks);
            let (file, _) = export(&mut state, MarkdownFlavor::Gfm);
            (depth, file.is_empty())
        })
        .expect("a thread")
        .join()
        .expect("no stack overflow");
    assert_eq!(
        exported.0,
        usize::try_from(super::walk::EXPORT_MAX_DEPTH.get()).expect("fits") + 1
    );
    assert!(!exported.1, "the export answers a file");
}
