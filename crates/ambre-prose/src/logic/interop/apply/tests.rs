use super::build::{Op, Parent, build};
use super::*;
use crate::logic::ProseState;
use crate::logic::document::{self, StoredLevel};
use crate::logic::interop::{
    IrBlock, IrRun, IrTableCell, IrTableRow, Merging, OwnStyle, ProseIr, Warnings,
};
use crate::logic::outcome::{ProseOutcome, tree_id};
use crate::logic::text::MarkedRun;
use crate::message::{
    AnchorState, BlockId, FindCommand, ProseCommand, ProseEvent, SuggestionChange,
};
use crate::message::{
    BlockInit, BlockType, ConversionReport, DocChar, ExportFormat, HeadingLevel, ImportFormat,
    InteropError, LiftedBlock, ProseConstruct, ProseImport, UnsupportedFeature,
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

fn export(state: &mut ProseState) -> (String, ConversionReport) {
    let outcome = state.handle_converted(ProseCommand::Interop(InteropRequest::Export(
        ExportFormat::Markdown,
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

/// `PROSE-FEAT-472`: an export writes the characters the document holds, and
/// an import keeps the characters of the file.
#[test]
fn a_file_keeps_the_characters_on_both_sides() {
    let text = "l\u{2019}or \u{ab}\u{a0}oui\u{a0}\u{bb}\u{202f}! say \"it's\" : no";
    let mut state = document();
    state.handle_command(ProseCommand::SetDocumentLocale {
        locale: ambre_client_core::DocumentLocale::parse("fr").expect("a tag"),
    });
    import(&mut state, text);
    assert_eq!(texts(&state), [text]);
    let (written, _) = export(&mut state);
    // The writer escapes the mark, which a reader of Markdown takes off.
    assert_eq!(written.trim().replace('\\', ""), text);
}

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
    assert_eq!(state.body_space(), nine, "the text reads it off Body");
    for paragraph in &roots[1..] {
        assert_eq!(state.paragraph_style_of(paragraph).space_after, None);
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
        assert_eq!(state.body_space(), nine, "Body gives the space");
        assert_eq!(style.space_after, None);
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
    let (written, _) = export(&mut state);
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
    state.format_cell(
        crate::logic::outcome::block_id(cell),
        crate::message::CellFormat::Fill(Some(ambre_core::Rgb::from_bits(0x00ff_8800))),
    );
    let (_, report) = export(&mut state);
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
        drop_cap: None,
        style: None,
        paragraph: crate::message::ParagraphStyle::default(),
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
    let first = export(&mut state);
    let second = export(&mut state);
    assert_eq!(first, second);
    assert_eq!(state.doc.oplog_vv(), before);
}

/// `PROSE-IO-192`: a file holds one change per kind. A suggested replacement
/// walks out as a deletion and an insertion of one author, each over its run.
#[test]
fn a_suggested_replacement_walks_out_as_a_deletion_and_an_insertion() {
    let mut state = document();
    state.set_user_id(Id::from_bytes([1; 16]));
    append(&mut state, BlockInit::Paragraph, "a work");
    state.handle_command(ProseCommand::EnableTrackChanges {
        mode: crate::message::EditMode::Suggesting,
    });
    let query = ambre_bus::app::find::FindText::new("work".to_owned()).map(|text| {
        ambre_bus::app::find::FindQuery::new(text, crate::message::FindOptions::default())
    });
    state.handle_command(ProseCommand::Find(FindCommand::FindStart { query }));
    state.handle_command(ProseCommand::Find(FindCommand::ReplaceOne {
        replacement: "play".to_owned(),
    }));
    let ir = state.walk();
    let Some(IrBlock::Paragraph { runs, .. }) = ir.blocks.last() else {
        panic!("a paragraph: {:?}", ir.blocks);
    };
    let change = |at: Option<Pos<_>>| at.map(|at: Pos<_>| ir.suggestions[at.to_usize()].kind);
    let read: Vec<_> = runs
        .iter()
        .map(|run| {
            (
                run.text.as_str(),
                change(run.deletion),
                change(run.insertion),
            )
        })
        .collect();
    use crate::message::SuggestionKind::{Deletion, Insertion};
    assert_eq!(
        read,
        [
            ("a ", None, None),
            ("work", Some(Deletion), None),
            ("play", None, Some(Insertion)),
        ]
    );
    assert_eq!(ir.suggestions.len(), 2);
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
        format: Default::default(),
    }));
}

/// `PROSE-IO-018`: the page model is reported on every Markdown export.
#[test]
fn the_page_model_is_reported() {
    let mut state = document();
    let (_, report) = export(&mut state);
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
        let shown = format!("{:?}", outcome.display);
        outcome
            .display
            .into_iter()
            .find_map(|event| match event {
                ProseEvent::Interop(InteropAnswer::ImportCompleted { report }) => Some(report),
                _ => None,
            })
            .unwrap_or_else(|| panic!("the import completes: {shown}"))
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
        let kinds: Vec<(SuggestionChange, Option<&str>)> = suggestions
            .iter()
            .map(|s| (s.change(), s.author.as_ref().map(|a| a.as_str())))
            .collect();
        assert_eq!(
            kinds,
            [
                (SuggestionChange::Insertion, Some("Bob")),
                (SuggestionChange::Deletion, Some("Eve")),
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
                    format: Default::default(),
                    drop_cap: None,
                },
                IrBlock::Table {
                    columns: Vec::new(),
                    rules: ambre_docx::model::TableRules::Drawn,
                    place: ambre_docx::model::TablePlace::Left,
                    merged: Merging::Unmerged,
                    rows: vec![IrTableRow {
                        role: ambre_docx::model::RowRole::Body,
                        min_height: None,
                        cant_split: ambre_prose_form::RowSplit::Splits,
                        cells: vec![IrTableCell {
                            fill: None,
                            border: None,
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

    /// `PROSE-IO-153`: two Word lines of 10 pt sit in a body of 12 pt, spaced
    /// at 1.15 with no space between them. They stand 1.15 lines of their own
    /// size apart, as Word sets them.
    #[test]
    fn small_lines_in_a_larger_body_stand_at_their_own_spacing() {
        use ambre_core::{PrintLength, Pt};
        let line = |text: &str| {
            Block::Paragraph(Paragraph {
                format: ambre_docx::model::ParagraphFormat {
                    line: Some(ambre_docx::model::LineSpacing::Auto(
                        PrintLength::<Pt>::new(13.8),
                    )),
                    indent_first: Some(PrintLength::<Pt>::new(78.0)),
                    ..ambre_docx::model::ParagraphFormat::default()
                },
                inlines: vec![Inline::Run(Run {
                    format: ambre_docx::model::RunFormat {
                        size: ambre_core::FontSize::new(10.0),
                        ..ambre_docx::model::RunFormat::default()
                    },
                    ..Run::plain(text)
                })],
                ..Paragraph::default()
            })
        };
        let model = WordDocument {
            default_run: ambre_docx::model::RunFormat {
                size: ambre_core::FontSize::new(12.0),
                font: Some("Times New Roman".to_owned()),
                ..ambre_docx::model::RunFormat::default()
            },
            body: vec![line("first line"), line("second line")],
            // A file that names a style writes its defaults.
            styles: vec![ambre_docx::model::WordStyle {
                id: "Strong".to_owned(),
                name: "Strong".to_owned(),
                kind: ambre_docx::model::WordStyleKind::Character,
                based_on: None,
                linked: None,
                next: None,
                numbering: None,
                paragraph: ambre_docx::model::ParagraphFormat::default(),
                run: ambre_docx::model::RunFormat::default(),
            }],
            ..WordDocument::default()
        };
        let mut state = signed_in();
        state.load_faces(&crate::logic::layout::fonts::shipped_faces());
        import(
            &mut state,
            ambre_docx::write(&model)
                .expect("the model writes")
                .into_bytes(),
        );
        let layout = state.shaped_layout();
        let tops: Vec<f32> = layout
            .layout
            .blocks
            .iter()
            .map(|block| block.y_in_page.get())
            .collect();
        let gap = tops[tops.len() - 1] - tops[tops.len() - 2];
        // 10 pt x 1.15 x the height of Times New Roman, in pixels.
        let expected = 10.0 * 1.15 * ambre_core::MetricFace::Tinos.line_factor() * 96.0 / 72.0;
        assert!(
            (gap - expected).abs() < 0.5,
            "the lines stand {gap} px apart, not {expected}"
        );
    }

    /// `PROSE-IO-162`: a Word heading keeps the alignment and the indents it
    /// sets of its own, as a paragraph does, and leaves with them.
    #[test]
    fn a_word_heading_keeps_its_own_alignment_and_indent() {
        use ambre_core::{PrintLength, Pt};
        let model = WordDocument {
            body: vec![Block::Paragraph(Paragraph {
                role: ambre_docx::model::ParagraphRole::Heading(
                    ambre_core::Bounded::new(3).expect("a level"),
                ),
                align: Some(ambre_docx::model::Alignment::Justified),
                format: ambre_docx::model::ParagraphFormat {
                    indent_first: Some(PrintLength::<Pt>::new(28.35)),
                    ..ambre_docx::model::ParagraphFormat::default()
                },
                inlines: vec![Inline::Run(Run::plain("Le calme revint"))],
                ..Paragraph::default()
            })],
            ..WordDocument::default()
        };
        let mut state = signed_in();
        import(
            &mut state,
            ambre_docx::write(&model)
                .expect("the model writes")
                .into_bytes(),
        );
        let heading = *state.root_blocks().last().expect("the heading lands");
        let style = state.paragraph_style_of(&heading);
        assert_eq!(style.align, Some(crate::message::Align::Justify));
        assert_eq!(style.indent_first, Some(PrintLength::<Pt>::new(28.35)));
        // The walk hands the format to the export.
        let ir = state.walk();
        let Some(ambre_prose_form::IrBlock::Heading { format, .. }) = ir.blocks.last() else {
            panic!("a heading leaves");
        };
        assert_eq!(format.indent_first, Some(PrintLength::<Pt>::new(28.35)));
        assert_eq!(format.align, Some(ambre_docx::model::Alignment::Justified));
    }

    /// `PROSE-IO-164`: a Word run in all capitals, and a paragraph whose
    /// style sets them, are drawn in capitals over the text as typed. A
    /// Word export writes the capitals back.
    #[test]
    fn a_word_run_in_capitals_is_drawn_in_capitals_over_its_text() {
        use ambre_docx::opc::{PackageWriter, PartName, RelKind, RelTarget};
        let w = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"";
        let styles = format!(
            "<w:styles {w}><w:style w:type=\"paragraph\" w:styleId=\"Shout\"><w:name w:val=\"Shout\"/>\
             <w:rPr><w:caps/></w:rPr></w:style></w:styles>"
        );
        let document = format!(
            "<w:document {w}><w:body>\
             <w:p><w:r><w:rPr><w:caps/></w:rPr><w:t>un tr\u{c9}sor</w:t></w:r><w:r><w:t> ici</w:t></w:r></w:p>\
             <w:p><w:pPr><w:pStyle w:val=\"Shout\"/></w:pPr><w:r><w:t>loud</w:t></w:r></w:p>\
             </w:body></w:document>"
        );
        let part = |name: &str| PartName::new(name).expect("a valid name");
        let mut writer = PackageWriter::new();
        writer.relate(
            &ambre_docx::opc::root(),
            RelKind::OFFICE_DOCUMENT,
            RelTarget::Part(part("word/document.xml")),
        );
        writer.part(
            part("word/document.xml"),
            Some(
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
            ),
            ambre_core::Payload::new(document.into_bytes()),
        );
        writer.relate(
            &part("word/document.xml"),
            ambre_docx::rel::STYLES,
            RelTarget::Part(part("word/styles.xml")),
        );
        writer.part(
            part("word/styles.xml"),
            None,
            ambre_core::Payload::new(styles.into_bytes()),
        );
        let bytes = writer.finish().expect("writes").as_ref().to_vec();
        let mut state = signed_in();
        import(&mut state, bytes);
        let roots = state.root_blocks();
        let tree = crate::logic::document::blocks(&state.doc);
        let defaults = crate::logic::document::read_defaults(&state.doc, &state.roots);
        let sheet = crate::logic::document::sheet::read_sheet(&state.doc, &state.roots);
        let drawn = |at: usize| {
            let block = crate::logic::outcome::tree_id(roots[roots.len() - 2 + at]);
            let style = crate::logic::layout::effective::EffectiveStyle::resolve(
                &defaults,
                &tree,
                &block,
                ambre_core::Weight::Regular,
            );
            let text = crate::logic::document::get_block_text(&state.doc, &block);
            let (body, spans) =
                crate::logic::layout::marked::marked_text(&text, &sheet, None, &|_| None);
            let drawn =
                crate::logic::layout::measure::drawn_text(&body, &spans, style.casing).into_owned();
            (body, drawn)
        };
        assert_eq!(
            drawn(0),
            (
                "un tr\u{c9}sor ici".to_owned(),
                "UN TR\u{c9}SOR ici".to_owned()
            ),
            "the run is drawn in capitals, its text kept as typed"
        );
        assert_eq!(
            drawn(1),
            ("loud".to_owned(), "LOUD".to_owned()),
            "the style sets capitals"
        );
        // The Word export writes the capitals back.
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
        let decoded = ambre_docx::read(file.data.as_bytes()).expect("the package reads");
        let capitals: Vec<(String, ambre_core::Casing)> = decoded
            .document
            .body
            .iter()
            .filter_map(|block| match block {
                Block::Paragraph(paragraph) => Some(paragraph),
                _ => None,
            })
            .flat_map(|paragraph| &paragraph.inlines)
            .filter_map(|inline| match inline {
                Inline::Run(run) if !run.text.is_empty() => {
                    Some((run.text.clone(), run.format.casing))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            capitals[..2],
            [
                ("un tr\u{c9}sor".to_owned(), ambre_core::Casing::Capitals),
                (" ici".to_owned(), ambre_core::Casing::AsTyped),
            ]
        );
    }

    /// `PROSE-IO-161`: a text turns off the bold, the italic and the two
    /// lines of its style. It comes back as it left from a Word file, and from
    /// an OpenDocument one. The text beside it says nothing, and keeps the style.
    #[test]
    fn a_text_that_turns_off_its_style_goes_through_a_file() {
        use crate::logic::document::mark::MarkRoot;
        use crate::message::{MarkAction, ReviewExport, StyleCommand, StyleEdit, WordExport};
        const LOOKS: [MarkRoot; 4] = [
            MarkRoot::Bold,
            MarkRoot::Italic,
            MarkRoot::Underline,
            MarkRoot::Strike,
        ];
        let mut state = signed_in();
        let block = *state.root_blocks().first().expect("a paragraph");
        let at = |at| {
            (
                block,
                ambre_core::index::Pos::<crate::message::DocChar>::new(at),
            )
        };
        state.handle_command(ProseCommand::InsertText {
            block_id: block,
            pos: at(0).1,
            text: "quietloud".to_owned(),
        });
        state.set_selection_kind(at(0), at(9), crate::message::ParagraphKind::Quote);
        for root in LOOKS {
            state.handle_command(ProseCommand::Style(StyleCommand::EditStyle {
                style: crate::message::StyleId::new("quote".to_owned()),
                edit: StyleEdit::SetMark {
                    key: root.key(),
                    value: None,
                },
            }));
            state.handle_command(ProseCommand::FormatSelection {
                anchor: at(0),
                focus: at(5),
                key: root.key(),
                action: MarkAction::Remove,
            });
        }
        let looks = |state: &ProseState| -> Vec<(String, [Option<bool>; 4])> {
            let blocks = state.walk().blocks;
            let runs = blocks.into_iter().filter_map(|block| match block {
                IrBlock::Paragraph { runs, .. } => Some(runs),
                _ => None,
            });
            runs.flatten()
                .filter(|run| !run.text.is_empty())
                .map(|run| {
                    let look = [
                        run.bold.map(ambre_core::Flag::as_bool),
                        run.italic.map(ambre_core::Flag::as_bool),
                        run.underline.map(ambre_core::Flag::as_bool),
                        run.strikethrough.map(ambre_core::Flag::as_bool),
                    ];
                    (run.text, look)
                })
                .collect()
        };
        let wanted = [
            ("quiet".to_owned(), [Some(false); 4]),
            ("loud".to_owned(), [None; 4]),
        ];
        assert_eq!(looks(&state), wanted);
        let options = WordExport {
            review: ReviewExport::Included,
            zone: crate::message::TimeZone::UTC,
        };
        for (out, back) in [
            (ExportFormat::Word(options.clone()), ImportFormat::Word),
            (
                ExportFormat::OpenDocument(options),
                ImportFormat::OpenDocument,
            ),
        ] {
            let outcome = state
                .handle_converted_in_family(ProseCommand::Interop(InteropRequest::Export(out)));
            let Some(ProseEvent::Interop(InteropAnswer::ExportReady { file, .. })) =
                outcome.display.into_iter().next()
            else {
                panic!("an export answers with a file");
            };
            let mut read = signed_in();
            import_as(&mut read, file.data.into_bytes(), back);
            assert_eq!(looks(&read), wanted, "{back:?}");
        }
    }

    /// `PROSE-IO-161`: a run that turns off the bold of its paragraph's style
    /// is set in the regular weight, as Word draws it. It leaves as such in
    /// a Word export.
    #[test]
    fn a_run_that_turns_off_the_bold_of_its_style_is_set_regular() {
        use ambre_docx::opc::{PackageWriter, PartName, RelKind, RelTarget};
        let w = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"";
        let styles = format!(
            "<w:styles {w}><w:style w:type=\"paragraph\" w:styleId=\"Loud\"><w:name w:val=\"Loud\"/>\
             <w:rPr><w:b/></w:rPr></w:style></w:styles>"
        );
        let document = format!(
            "<w:document {w}><w:body><w:p><w:pPr><w:pStyle w:val=\"Loud\"/></w:pPr>\
             <w:r><w:rPr><w:b w:val=\"0\"/></w:rPr><w:t>quiet</w:t></w:r>\
             <w:r><w:t>loud</w:t></w:r></w:p></w:body></w:document>"
        );
        let part = |name: &str| PartName::new(name).expect("a valid name");
        let mut writer = PackageWriter::new();
        writer.relate(
            &ambre_docx::opc::root(),
            RelKind::OFFICE_DOCUMENT,
            RelTarget::Part(part("word/document.xml")),
        );
        writer.part(
            part("word/document.xml"),
            Some(
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
            ),
            ambre_core::Payload::new(document.into_bytes()),
        );
        writer.relate(
            &part("word/document.xml"),
            ambre_docx::rel::STYLES,
            RelTarget::Part(part("word/styles.xml")),
        );
        writer.part(
            part("word/styles.xml"),
            None,
            ambre_core::Payload::new(styles.into_bytes()),
        );
        let bytes = writer.finish().expect("writes").as_ref().to_vec();
        let mut state = signed_in();
        import(&mut state, bytes);
        let block = crate::logic::outcome::tree_id(
            *state.root_blocks().last().expect("the paragraph lands"),
        );
        let tree = crate::logic::document::blocks(&state.doc);
        let defaults = crate::logic::document::read_defaults(&state.doc, &state.roots);
        let style = crate::logic::layout::effective::EffectiveStyle::resolve(
            &defaults,
            &tree,
            &block,
            ambre_core::Weight::Regular,
        );
        assert_eq!(style.weight, ambre_core::Weight::Bold, "the style is bold");
        let text = crate::logic::document::get_block_text(&state.doc, &block);
        let sheet = crate::logic::document::sheet::read_sheet(&state.doc, &state.roots);
        let (body, spans) =
            crate::logic::layout::marked::marked_text(&text, &sheet, None, &|_| None);
        let weight_at = |at: usize| {
            spans
                .iter()
                .find(|span| span.start.to_usize() <= at && at < span.end.to_usize())
                .map_or(style.weight, |span| {
                    crate::logic::layout::measure::span_weight(style.weight, span)
                })
        };
        assert_eq!(body, "quietloud");
        assert_eq!(
            weight_at(0),
            ambre_core::Weight::Regular,
            "quiet is regular"
        );
        assert_eq!(
            weight_at(5),
            ambre_core::Weight::Bold,
            "loud keeps the style"
        );
        // The Word export writes the regular weight back.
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
        let decoded = ambre_docx::read(file.data.as_bytes()).expect("the package reads");
        let weights: Vec<(String, Option<ambre_core::Weight>)> = decoded
            .document
            .body
            .iter()
            .filter_map(|block| match block {
                Block::Paragraph(paragraph) => Some(paragraph),
                _ => None,
            })
            .flat_map(|paragraph| &paragraph.inlines)
            .filter_map(|inline| match inline {
                Inline::Run(run) if !run.text.is_empty() => {
                    Some((run.text.clone(), run.format.bold))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            weights,
            [
                ("quiet".to_owned(), Some(ambre_core::Weight::Regular)),
                ("loud".to_owned(), None),
            ]
        );
    }

    /// `PROSE-IO-158`: a Word file that replaces the empty paragraph of a new
    /// document lands its paragraphs at the spacing the file gives them. The
    /// space after the empty paragraph held is for a file that states none.
    #[test]
    fn a_word_file_in_a_new_document_keeps_its_own_spacing() {
        let mut state = signed_in();
        state.handle_command(crate::message::ProseCommand::SeedNewDocument);
        assert!(state.body_space().is_some(), "Body gives the space first");
        let pt = ambre_core::PrintLength::<ambre_core::Pt>::new;
        // Every Word file gives its page.
        let model = WordDocument {
            page: Some(ambre_docx::model::PageSetup {
                width: pt(612.0),
                height: pt(792.0),
                margins: ambre_docx::model::Margins {
                    top: pt(72.0),
                    bottom: pt(72.0),
                    left: pt(72.0),
                    right: pt(72.0),
                },
                orientation: ambre_docx::model::Orientation::Portrait,
            }),
            body: vec![Block::Paragraph(Paragraph {
                inlines: vec![Inline::Run(Run::plain("plain"))],
                ..Paragraph::default()
            })],
            ..WordDocument::default()
        };
        import(
            &mut state,
            ambre_docx::write(&model)
                .expect("the model writes")
                .into_bytes(),
        );
        let landed = *state.root_blocks().last().expect("the paragraph lands");
        let landed = crate::logic::outcome::tree_id(landed);
        assert_eq!(state.space_shown(&landed, &state.sheet()), None);
    }

    /// `PROSE-IO-165`: the footer of a Word file lands as the document's
    /// footer, its page field drawn as the number of each page. A Word
    /// export writes it back.
    #[test]
    fn a_word_footer_lands_with_its_page_number() {
        let mut state = signed_in();
        state.handle_command(crate::message::ProseCommand::SeedNewDocument);
        let pt = ambre_core::PrintLength::<ambre_core::Pt>::new;
        let model = WordDocument {
            page: Some(ambre_docx::model::PageSetup {
                width: pt(612.0),
                height: pt(792.0),
                margins: ambre_docx::model::Margins {
                    top: pt(72.0),
                    bottom: pt(72.0),
                    left: pt(72.0),
                    right: pt(72.0),
                },
                orientation: ambre_docx::model::Orientation::Portrait,
            }),
            body: vec![Block::Paragraph(Paragraph {
                inlines: vec![Inline::Run(Run::plain("body"))],
                ..Paragraph::default()
            })],
            footer: Some(vec![Block::Paragraph(Paragraph {
                align: Some(ambre_docx::model::Alignment::End),
                inlines: vec![
                    Inline::Run(Run::plain("page ")),
                    Inline::Field(ambre_docx::model::Field {
                        kind: ambre_docx::model::FieldKind::Page,
                        format: ambre_docx::model::RunFormat::default(),
                        shown: "334".to_owned(),
                    }),
                ],
                ..Paragraph::default()
            })]),
            ..WordDocument::default()
        };
        import(
            &mut state,
            ambre_docx::write(&model)
                .expect("the model writes")
                .into_bytes(),
        );
        let bands = crate::logic::document::read_bands(&state.doc, &state.roots);
        assert!(bands.footer_enabled.is_on(), "the footer shows");
        let footer = bands.footer.block.expect("the footer has its block");
        let drawn = |page: usize| {
            crate::logic::document::band::resolve(
                &state.doc,
                &state.roots,
                &crate::logic::layout::ref_texts::RefTexts::default(),
                &footer,
                crate::logic::document::band::BandPage {
                    page: ambre_core::Rank::<crate::message::Page>::new(page as u32 + 1),
                    count: ambre_core::index::Len::<crate::message::Page>::new(3),
                    name: None,
                },
            )
            .text
        };
        assert_eq!(drawn(0), "page 1", "page one draws its number, never 334");
        assert_eq!(drawn(1), "page 2");
        assert_eq!(bands.footer.align, crate::message::Align::Right);
        // The margin of the file holds the footer, and the Prose band stands
        // inside the margins. So the margin gives the line's height back, and
        // the body ends where Word ends it (`PROSE-IO-166`).
        let line = state.band_line(&footer).get();
        assert!(line > 10.0, "a line of text stands {line} pt");
        let bottom = crate::logic::document::read_page_format(&state.doc, &state.roots)
            .margin_bottom
            .in_unit::<ambre_core::Pt>()
            .get();
        assert!(
            (bottom - (72.0 - line)).abs() < 0.2,
            "the bottom margin is {bottom} pt, the line {line} pt"
        );
        // The view draws each page's own number, at the band's alignment
        // (`PROSE-UI-047`).
        let layout = state.shaped_layout();
        let first = layout
            .band_pages
            .get(&(footer, Pos::<crate::message::Page>::ZERO))
            .expect("the first page draws its footer");
        assert_eq!(first.run.data().text(), "page 1");
        assert_eq!(
            first.run.data().style().map(|style| style.align),
            Some(crate::message::Align::Right)
        );
        // The Word export writes the footer back, its field a field.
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
        let decoded = ambre_docx::read(file.data.as_bytes()).expect("the package reads");
        let Some([Block::Paragraph(line)]) = decoded.document.footer.as_deref() else {
            panic!("the export writes the footer's line");
        };
        assert!(matches!(
            line.inlines.as_slice(),
            [Inline::Run(run), Inline::Field(field)]
                if run.text == "page " && field.kind == ambre_docx::model::FieldKind::Page
        ));
    }

    /// `PROSE-IO-167`: a Word paragraph whose style turns its widow control
    /// off lands as a block that lets a line stand alone. The Word
    /// export writes the setting back.
    #[test]
    fn a_word_paragraph_without_widow_control_lets_a_line_stand_alone() {
        let model = WordDocument {
            styles: vec![ambre_docx::model::WordStyle {
                id: "Normal".to_owned(),
                name: "Normal".to_owned(),
                kind: ambre_docx::model::WordStyleKind::Paragraph,
                paragraph: ambre_docx::model::ParagraphFormat {
                    widow_control: Some(ambre_docx::model::WidowControl::Off),
                    ..ambre_docx::model::ParagraphFormat::default()
                },
                ..ambre_docx::model::WordStyle::default()
            }],
            body: vec![Block::Paragraph(Paragraph {
                inlines: vec![Inline::Run(Run::plain("Ils s'engagèrent ensuite."))],
                ..Paragraph::default()
            })],
            ..WordDocument::default()
        };
        let mut state = signed_in();
        import(
            &mut state,
            ambre_docx::write(&model)
                .expect("the model writes")
                .into_bytes(),
        );
        let block = state
            .shaped_layout()
            .layout
            .blocks
            .last()
            .expect("a block")
            .block_id;
        let style = crate::logic::layout::effective::EffectiveStyle::resolve(
            &crate::logic::document::read_defaults(&state.doc, &state.roots),
            &crate::logic::document::blocks(&state.doc),
            &block,
            ambre_core::Weight::Regular,
        );
        assert_eq!(style.lone_lines, crate::message::LoneLines::Allowed);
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
        let xml = String::from_utf8_lossy(file.data.as_bytes()).into_owned();
        let decoded = ambre_docx::read(file.data.as_bytes()).expect("the package reads");
        let off = |format: &ambre_docx::model::ParagraphFormat| {
            format.widow_control == Some(ambre_docx::model::WidowControl::Off)
        };
        let written = decoded
            .document
            .styles
            .iter()
            .any(|style| off(&style.paragraph))
            || decoded.document.body.iter().any(
                |block| matches!(block, Block::Paragraph(paragraph) if off(&paragraph.format)),
            );
        assert!(
            written,
            "the export writes the widow control back ({} bytes)",
            xml.len()
        );
    }

    /// `PROSE-IO-170`: a Word file that sets no line spacing spaces its
    /// lines single, so the document it replaces takes single as its default.
    #[test]
    fn a_word_file_without_a_line_spacing_spaces_its_lines_single() {
        let pt = ambre_core::PrintLength::<ambre_core::Pt>::new;
        // Every Word file gives its page.
        let model = WordDocument {
            page: Some(ambre_docx::model::PageSetup {
                width: pt(612.0),
                height: pt(792.0),
                margins: ambre_docx::model::Margins {
                    top: pt(72.0),
                    bottom: pt(72.0),
                    left: pt(72.0),
                    right: pt(72.0),
                },
                orientation: ambre_docx::model::Orientation::Portrait,
            }),
            styles: vec![ambre_docx::model::WordStyle {
                id: "Normal".to_owned(),
                name: "Normal".to_owned(),
                kind: ambre_docx::model::WordStyleKind::Paragraph,
                ..ambre_docx::model::WordStyle::default()
            }],
            body: vec![Block::Paragraph(Paragraph {
                inlines: vec![Inline::Run(Run::plain("Une ligne."))],
                ..Paragraph::default()
            })],
            ..WordDocument::default()
        };
        let mut state = signed_in();
        import(
            &mut state,
            ambre_docx::write(&model)
                .expect("the model writes")
                .into_bytes(),
        );
        let defaults = crate::logic::document::read_defaults(&state.doc, &state.roots);
        assert_eq!(defaults.line_height.get(), 1.0);
    }

    /// `PROSE-IO-169`: a Word footnote lands as a note of the document, its
    /// call where the file set it. So the page that holds the call holds its
    /// text, as Word lays it out.
    #[test]
    fn a_word_footnote_lands_as_a_note_with_its_call() {
        let id = ambre_docx::model::WordId::new(1);
        let model = WordDocument {
            body: vec![Block::Paragraph(Paragraph {
                inlines: vec![
                    Inline::Run(Run::plain("Les chevaux.")),
                    Inline::NoteCall(ambre_docx::model::NoteKind::Footnote, id),
                ],
                ..Paragraph::default()
            })],
            footnotes: vec![ambre_docx::model::Note {
                id,
                blocks: vec![Block::Paragraph(Paragraph {
                    inlines: vec![Inline::Run(Run::plain("Une race unique."))],
                    ..Paragraph::default()
                })],
            }],
            ..WordDocument::default()
        };
        let mut state = signed_in();
        import(
            &mut state,
            ambre_docx::write(&model)
                .expect("the model writes")
                .into_bytes(),
        );
        let notes = state.footnotes();
        assert_eq!(notes.len(), 1, "the footnote lands as a note");
        let note = notes.first().expect("a note");
        assert!(note.ordinal.is_some(), "a call reaches the note");
        assert!(
            note.text.contains("Une race unique."),
            "the note keeps its text"
        );
    }

    /// `PROSE-IO-157`: an empty Word paragraph stands as high as a line set
    /// in the look of its paragraph mark, as Word lays it out.
    #[test]
    fn an_empty_paragraph_stands_at_the_height_of_its_mark() {
        use ambre_core::{PrintLength, Pt};
        let model = WordDocument {
            default_run: ambre_docx::model::RunFormat {
                size: ambre_core::FontSize::new(12.0),
                font: Some("Times New Roman".to_owned()),
                ..ambre_docx::model::RunFormat::default()
            },
            body: vec![
                Block::Paragraph(Paragraph {
                    format: ambre_docx::model::ParagraphFormat {
                        line: Some(ambre_docx::model::LineSpacing::Auto(
                            PrintLength::<Pt>::new(13.8),
                        )),
                        ..ambre_docx::model::ParagraphFormat::default()
                    },
                    mark: ambre_docx::model::RunFormat {
                        size: ambre_core::FontSize::new(8.0),
                        font: Some("Calibri".to_owned()),
                        ..ambre_docx::model::RunFormat::default()
                    },
                    ..Paragraph::default()
                }),
                Block::Paragraph(Paragraph {
                    inlines: vec![Inline::Run(Run::plain("after"))],
                    ..Paragraph::default()
                }),
            ],
            // A file that names a style writes its defaults.
            styles: vec![ambre_docx::model::WordStyle {
                id: "Strong".to_owned(),
                name: "Strong".to_owned(),
                kind: ambre_docx::model::WordStyleKind::Character,
                based_on: None,
                linked: None,
                next: None,
                numbering: None,
                paragraph: ambre_docx::model::ParagraphFormat::default(),
                run: ambre_docx::model::RunFormat::default(),
            }],
            ..WordDocument::default()
        };
        let mut state = signed_in();
        let mut faces = crate::logic::layout::fonts::shipped_faces();
        let carlito = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../ambre-app/fonts/Carlito-Regular.ttf"
        );
        faces.push(ambre_draw::FontFace::new(ambre_core::Payload::new(
            std::fs::read(carlito).expect("the face ships"),
        )));
        state.load_faces(&faces);
        import(
            &mut state,
            ambre_docx::write(&model)
                .expect("the model writes")
                .into_bytes(),
        );
        let layout = state.shaped_layout();
        let blocks = &layout.layout.blocks;
        let empty = blocks[blocks.len() - 2].height.get();
        // 8 pt x 1.15 x the height of Calibri, in pixels.
        let expected = 8.0 * 1.15 * ambre_core::MetricFace::Carlito.line_factor() * 96.0 / 72.0;
        assert!(
            (empty - expected).abs() < 0.5,
            "the empty line is {empty} px high, not {expected}"
        );
    }

    /// `PROSE-IO-154`: a Word table that draws no lines lands with cells of
    /// no border, which draw no hairline.
    #[test]
    fn a_word_table_of_no_lines_lands_with_no_border() {
        use ambre_docx::model::{Table, TableCell, TableRow, TableRules};
        let cell = TableCell {
            blocks: vec![Block::Paragraph(Paragraph {
                inlines: vec![Inline::Run(Run::plain("a"))],
                ..Paragraph::default()
            })],
            ..TableCell::default()
        };
        let model = WordDocument {
            body: vec![Block::Table(Table {
                columns: Vec::new(),
                rows: vec![TableRow {
                    cells: vec![cell],
                    ..TableRow::default()
                }],
                rules: TableRules::Hidden,
                place: ambre_docx::model::TablePlace::Left,
            })],
            ..WordDocument::default()
        };
        let mut state = signed_in();
        import(
            &mut state,
            ambre_docx::write(&model)
                .expect("the model writes")
                .into_bytes(),
        );
        let tree = document::blocks(&state.doc);
        let table = document::flow(&tree)
            .into_iter()
            .find(|id| document::block_type_of(&tree, id) == Some(crate::message::BlockType::Table))
            .expect("the table lands");
        let grid = crate::logic::tables::Grid::read(&tree, &table).expect("a grid");
        for cell in grid.cells.iter().flatten() {
            let border = crate::logic::layout::pass::cell_style(&tree, cell)
                .border
                .expect("the cell stores a border");
            assert!(
                border.top.get() == 0.0
                    && border.bottom.get() == 0.0
                    && border.left.get() == 0.0
                    && border.right.get() == 0.0,
                "no edge is drawn: {border:?}"
            );
        }
        // And it leaves for Word as a table of no lines.
        let walked = state.walk();
        let rules = walked.blocks.iter().find_map(|block| match block {
            IrBlock::Table { rules, .. } => Some(*rules),
            _ => None,
        });
        assert_eq!(rules, Some(TableRules::Hidden));
    }

    /// `PROSE-IO-171`: a Word row keeps the height it gives as a minimum.
    /// A cell keeps its border, whose width the row counts below its
    /// text, as Word does.
    #[test]
    fn a_word_row_keeps_its_height_and_a_cell_its_border() {
        use ambre_core::{PrintLength, Pt};
        use ambre_docx::model::{CellBorder, Table, TableCell, TableRow, TableRules};
        let color = Some(ambre_core::Rgb::from_bits(0x00cc_cccc));
        let border = CellBorder::uniform(ambre_docx::model::CellEdge {
            width: PrintLength::<Pt>::new(1.0),
            line: ambre_core::BorderLine::Solid,
            color,
        });
        let cell = |text: &str| TableCell {
            blocks: vec![Block::Paragraph(Paragraph {
                inlines: vec![Inline::Run(Run::plain(text))],
                ..Paragraph::default()
            })],
            border: Some(border),
            ..TableCell::default()
        };
        let model = WordDocument {
            body: vec![Block::Table(Table {
                columns: Vec::new(),
                rows: vec![
                    TableRow {
                        min_height: Some(PrintLength::<Pt>::new(100.0)),
                        cells: vec![cell("a")],
                        ..TableRow::default()
                    },
                    TableRow {
                        cells: vec![cell("b")],
                        ..TableRow::default()
                    },
                ],
                rules: TableRules::Drawn,
                place: ambre_docx::model::TablePlace::Left,
            })],
            ..WordDocument::default()
        };
        let mut state = signed_in();
        state.load_faces(&crate::logic::layout::fonts::shipped_faces());
        import(
            &mut state,
            ambre_docx::write(&model)
                .expect("the model writes")
                .into_bytes(),
        );
        let tree = document::blocks(&state.doc);
        let table = document::flow(&tree)
            .into_iter()
            .find(|id| document::block_type_of(&tree, id) == Some(crate::message::BlockType::Table))
            .expect("the table lands");
        let grid = crate::logic::tables::Grid::read(&tree, &table).expect("a grid");
        let pt = |pt: f32| PrintLength::<Pt>::new(pt).to_doc_px().get();
        for cell in grid.cells.iter().flatten() {
            let stored = crate::logic::layout::pass::cell_style(&tree, cell)
                .border
                .expect("the cell stores its border");
            assert!((stored.top.get() - pt(1.0)).abs() < 0.01, "{stored:?}");
            assert_eq!(
                stored.color.map(ambre_core::Rgba::rgb),
                color,
                "and its colour"
            );
        }
        let shape = state
            .shaped_layout()
            .tables
            .get(&table)
            .cloned()
            .expect("the table is laid out");
        let tops = shape.row_tops.as_slice();
        let first = tops[1].get() - tops[0].get();
        let second = tops[2].get() - tops[1].get();
        assert!(
            (first - pt(101.0)).abs() < 0.05,
            "the first row is its height and its border, {} pt",
            first * 0.75
        );
        assert!(
            second < pt(30.0),
            "the second row is its text, {} pt",
            second * 0.75
        );
    }

    /// `PROSE-IO-171`: a cell's text stands inside its border. The left edge
    /// and half the right one narrow the room a line takes, as Word sets it.
    #[test]
    fn a_cell_border_narrows_the_room_of_its_text() {
        use ambre_core::{PrintLength, Pt};
        use ambre_docx::model::{CellBorder, Table, TableCell, TableRow, TableRules};
        const TEXT: &str = "Une ville de pecheurs au bord de la mer";
        let lines = |column: f32, border: Option<f32>| {
            let model = WordDocument {
                body: vec![Block::Table(Table {
                    columns: vec![PrintLength::<Pt>::new(column)],
                    rows: vec![TableRow {
                        cells: vec![TableCell {
                            blocks: vec![Block::Paragraph(Paragraph {
                                inlines: vec![Inline::Run(Run::plain(TEXT))],
                                ..Paragraph::default()
                            })],
                            // A cell of no border names each edge as
                            // drawing nothing, so the table's lines reach
                            // none of them.
                            border: Some(border.map_or(CellBorder::default(), |width| {
                                CellBorder::uniform(ambre_docx::model::CellEdge {
                                    width: PrintLength::<Pt>::new(width),
                                    line: ambre_core::BorderLine::Solid,
                                    color: None,
                                })
                            })),
                            ..TableCell::default()
                        }],
                        ..TableRow::default()
                    }],
                    rules: TableRules::Drawn,
                    place: ambre_docx::model::TablePlace::Left,
                })],
                ..WordDocument::default()
            };
            let mut state = signed_in();
            state.load_faces(&crate::logic::layout::fonts::shipped_faces());
            import(
                &mut state,
                ambre_docx::write(&model)
                    .expect("the model writes")
                    .into_bytes(),
            );
            let shape = state
                .shaped_layout()
                .tables
                .values()
                .next()
                .cloned()
                .expect("the table is laid out");
            let cell = shape.cells.iter().next().expect("a cell");
            let (_, _, run) = cell.blocks.iter().next().expect("its text");
            run.data()
                .lines()
                .map(|(line, _)| line.metrics().advance * 0.75)
                .collect::<Vec<f32>>()
        };
        let natural = lines(400.0, None);
        assert_eq!(natural.len(), 1, "a wide cell holds the text on one line");
        let width = natural[0];
        assert_eq!(lines(width + 0.5, None).len(), 1, "with no border it fits");
        assert_eq!(
            lines(width + 0.5, Some(1.0)).len(),
            2,
            "a border of a point narrows the room below the text"
        );
        assert_eq!(
            lines(width + 1.6, Some(1.0)).len(),
            1,
            "a point and a half holds it"
        );
    }

    /// `PROSE-IO-172`: a Word row that may not split is cut at its top
    /// alone: it moves to the next page whole, as Word moves it.
    #[test]
    fn a_word_row_that_may_not_split_is_cut_at_its_top_alone() {
        use ambre_docx::model::{Table, TableCell, TableRow, TableRules};
        let lines = |count: usize| TableCell {
            blocks: (0..count)
                .map(|at| {
                    Block::Paragraph(Paragraph {
                        inlines: vec![Inline::Run(Run::plain(format!("line {at}")))],
                        ..Paragraph::default()
                    })
                })
                .collect(),
            // No edge draws, so the rows stand as tall as their lines.
            border: Some(ambre_docx::model::CellBorder::default()),
            ..TableCell::default()
        };
        let row = |cant_split: ambre_prose_form::RowSplit| TableRow {
            cant_split,
            cells: vec![lines(3)],
            ..TableRow::default()
        };
        let model = WordDocument {
            body: vec![Block::Table(Table {
                columns: Vec::new(),
                rows: vec![
                    row(ambre_prose_form::RowSplit::Whole),
                    row(ambre_prose_form::RowSplit::Splits),
                ],
                rules: TableRules::Drawn,
                place: ambre_docx::model::TablePlace::Left,
            })],
            ..WordDocument::default()
        };
        let mut state = signed_in();
        state.load_faces(&crate::logic::layout::fonts::shipped_faces());
        import(
            &mut state,
            ambre_docx::write(&model)
                .expect("the model writes")
                .into_bytes(),
        );
        let tree = document::blocks(&state.doc);
        let table = document::flow(&tree)
            .into_iter()
            .find(|id| document::block_type_of(&tree, id) == Some(crate::message::BlockType::Table))
            .expect("the table lands");
        let shape = state
            .shaped_layout()
            .tables
            .get(&table)
            .cloned()
            .expect("the table is laid out");
        let tops = shape.row_tops.as_slice();
        let inside = |row: usize| {
            shape
                .break_tops
                .iter()
                .filter(|cut| **cut > tops[row] && **cut < tops[row + 1])
                .count()
        };
        assert_eq!(inside(0), 0, "the first row is cut at its top alone");
        assert_eq!(inside(1), 2, "the second is cut between its lines");
    }

    /// `PROSE-IO-151`: a Word table keeps the widths of its grid. When the
    /// grid is wider than the text of the page, they scale down as a whole.
    #[test]
    fn a_word_table_keeps_its_column_widths_fitted_to_the_page() {
        use ambre_core::{PrintLength, Pt};
        use ambre_docx::model::{Margins, PageSetup, Table, TableCell, TableRow};
        let cell = |text: &str| TableCell {
            blocks: vec![Block::Paragraph(Paragraph {
                inlines: vec![Inline::Run(Run::plain(text))],
                ..Paragraph::default()
            })],
            ..TableCell::default()
        };
        let pt = PrintLength::<Pt>::new;
        // A text 400 pt wide, a grid of 600 pt in two columns, 2 to 1.
        let model = WordDocument {
            page: Some(PageSetup {
                width: pt(600.0),
                height: pt(800.0),
                margins: Margins {
                    top: pt(50.0),
                    bottom: pt(50.0),
                    left: pt(120.0),
                    right: pt(80.0),
                },
                orientation: ambre_docx::model::Orientation::Portrait,
            }),
            body: vec![Block::Table(Table {
                rules: ambre_docx::model::TableRules::Drawn,
                place: ambre_docx::model::TablePlace::Left,
                columns: vec![pt(400.0), pt(200.0)],
                rows: vec![TableRow {
                    cells: vec![cell("a"), cell("b")],
                    ..TableRow::default()
                }],
            })],
            ..WordDocument::default()
        };
        let mut state = signed_in();
        import(
            &mut state,
            ambre_docx::write(&model)
                .expect("the model writes")
                .into_bytes(),
        );
        let tree = document::blocks(&state.doc);
        let table = document::flow(&tree)
            .into_iter()
            .find(|id| document::block_type_of(&tree, id) == Some(crate::message::BlockType::Table))
            .expect("the table lands");
        let widths = document::col_widths(&tree, &table);
        assert_eq!(widths.len(), 2);
        assert!(
            (widths[0].get() - 400.0 * 2.0 / 3.0).abs() < 0.5
                && (widths[1].get() - 400.0 / 3.0).abs() < 0.5,
            "the grid is scaled to the text: {widths:?}"
        );
    }

    /// `PROSE-IO-149`: the colour, the size and the family a Word run sets
    /// land as its look. `PROSE-IO-150`: the report names the family as
    /// approximated, and no look as lost.
    #[test]
    fn a_word_run_keeps_its_colour_size_and_family() {
        let model = WordDocument {
            body: vec![Block::Paragraph(Paragraph {
                inlines: vec![Inline::Run(Run {
                    format: ambre_docx::model::RunFormat {
                        bold: Some(ambre_core::Weight::Bold),
                        color: Some(ambre_core::Rgb::from_bits(0x00ff_0000)),
                        size: ambre_core::FontSize::new(24.0),
                        font: Some("Garamond".to_owned()),
                        ..ambre_docx::model::RunFormat::default()
                    },
                    ..Run::plain("Title")
                })],
                ..Paragraph::default()
            })],
            ..WordDocument::default()
        };
        let mut state = signed_in();
        let report = import(
            &mut state,
            ambre_docx::write(&model)
                .expect("the model writes")
                .into_bytes(),
        );
        let tree = document::blocks(&state.doc);
        let first = document::flow(&tree)
            .into_iter()
            .next()
            .expect("a block lands");
        let body = state.body_of(&first).expect("a body");
        let runs = crate::logic::text::marked_runs(&body, crate::logic::text::body_span(&body));
        let run = runs
            .iter()
            .find(|run| run.text == "Title")
            .expect("the run lands");
        let mark = |root: crate::message::mark::MarkRoot| {
            run.marks
                .iter()
                .find(|(key, _)| *key == root.key())
                .map(|(_, value)| value.clone())
        };
        let red = crate::message::mark::canonical_color(ambre_core::Rgba::from_channels(
            0xff, 0, 0, 0xff,
        ));
        assert_eq!(
            mark(crate::message::mark::MarkRoot::Ink),
            Some(loro::LoroValue::from(red.as_str())),
            "{runs:?}"
        );
        assert_eq!(
            mark(crate::message::mark::MarkRoot::FontSize),
            Some(loro::LoroValue::from("24")),
            "{runs:?}"
        );
        assert_eq!(
            mark(crate::message::mark::MarkRoot::FontFamily),
            Some(loro::LoroValue::from("Garamond")),
            "{runs:?}"
        );
        assert!(
            mark(crate::message::mark::MarkRoot::Bold).is_some(),
            "{runs:?}"
        );
        let named = |feature: UnsupportedFeature, outcome: Outcome| {
            report
                .count(ProseConstruct::Feature(feature), outcome)
                .get()
        };
        assert_eq!(
            named(UnsupportedFeature::FontFamily, Outcome::Approximated),
            1,
            "{report:?}"
        );
        assert_eq!(
            named(UnsupportedFeature::Styling, Outcome::Dropped),
            0,
            "{report:?}"
        );
    }

    /// `PROSE-IO-150`: Carlito and Arimo hold the widths of Calibri and
    /// Arial. Each line then breaks where it broke, so the report names no
    /// approximation.
    #[test]
    fn a_family_a_face_of_the_same_widths_stands_in_for_is_not_approximated() {
        for family in ["Calibri", "Arial"] {
            let model = WordDocument {
                body: vec![Block::Paragraph(Paragraph {
                    inlines: vec![Inline::Run(Run {
                        format: ambre_docx::model::RunFormat {
                            font: Some(family.to_owned()),
                            ..ambre_docx::model::RunFormat::default()
                        },
                        ..Run::plain("Body")
                    })],
                    ..Paragraph::default()
                })],
                ..WordDocument::default()
            };
            let mut state = signed_in();
            let report = import(
                &mut state,
                ambre_docx::write(&model)
                    .expect("the model writes")
                    .into_bytes(),
            );
            assert_eq!(
                report
                    .count(
                        ProseConstruct::Feature(UnsupportedFeature::FontFamily),
                        Outcome::Approximated
                    )
                    .get(),
                0,
                "{family}: {report:?}"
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
                        bold: Some(ambre_core::Weight::Bold),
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
                            bold: Some(ambre_core::Weight::Bold),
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

    /// The runs of a walk, two neighbours of the same marks joined, and the
    /// widths of its columns to the point. Where a file cuts its runs is no
    /// data the user reads.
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
                IrBlock::Table { rows, columns, .. } => {
                    // A width to the point: each format counts a column in its
                    // own unit, which rounds a hair apart.
                    for width in columns.iter_mut() {
                        *width =
                            ambre_core::PrintLength::<ambre_core::Pt>::new(width.get().round());
                    }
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
            // A band's line stands in the default style of its document,
            // which each format gives apart. The margin and the band's line
            // together put the end of the body where the twin's is
            // (`PROSE-IO-166`).
            for ir in [&mut odt, &mut docx] {
                let (header, footer) = (ir.meta.header.as_mut(), ir.meta.footer.as_mut());
                if let Some(page) = ir.meta.page.as_mut() {
                    for (margin, band) in [
                        (&mut page.margins.top, header),
                        (&mut page.margins.bottom, footer),
                    ] {
                        if let Some(band) = band {
                            let end = ((margin.get() + band.height.get()) * 10.0).round() / 10.0;
                            *margin = ambre_core::PrintLength::new(end);
                            band.height = ambre_core::PrintLength::ZERO;
                        }
                    }
                }
            }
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
            held: crate::message::HeldMarks::default(),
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
            let (file, _) = export(&mut state);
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
