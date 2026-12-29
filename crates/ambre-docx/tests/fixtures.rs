//! The codec on files it did not write. Word files come from the test sets
//! of pandoc and of the Open XML SDK. LibreOffice writes one file from a
//! committed source. Each other test assembles a package from XML parts.
//! `fixtures/THIRD_PARTY.md` names the source of each copied file.

#![expect(
    clippy::panic,
    clippy::expect_used,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

mod support;

use std::fmt::Write as _;

use ambre_core::Payload;
use ambre_docx::model::{
    Block, CommentState, ContextualSpacing, Inline, LinkTarget, ListKind, NoteKind, NumberFormat,
    Paragraph, ParagraphRole, Revision, RevisionKind, Run, VerticalPosition, WordDate,
    WordDocument,
};
use ambre_docx::opc::{OpcError, PackageWriter, PartName, RelKind, RelTarget};
use ambre_docx::{DocxError, Outcome, WordConstruct, WordReport, XmlError, read, rel, write};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

fn fixture(name: &str) -> Vec<u8> {
    let path = format!("{DIR}/{name}");
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Every file a test reads, from the three sources.
const FIXTURES: [&str; 18] = [
    "pandoc/block_quotes.docx",
    "pandoc/codeblock.docx",
    "pandoc/comments.docx",
    "pandoc/headers.docx",
    "pandoc/image.docx",
    "pandoc/inline_formatting.docx",
    "pandoc/links.docx",
    "pandoc/lists.docx",
    "pandoc/notes.docx",
    "pandoc/tables.docx",
    "pandoc/track_changes_deletion.docx",
    "pandoc/track_changes_insertion.docx",
    "pandoc/track_changes_move.docx",
    "pandoc/track_changes_scrubbed_metadata.docx",
    "open-xml-sdk/Comment004.docx",
    "open-xml-sdk/strict-numbering.docx",
    "libreoffice/features.docx",
    "styles/styles.docx",
];

fn paragraphs(blocks: &[Block]) -> Vec<&Paragraph> {
    let mut out = Vec::new();
    for block in blocks {
        match block {
            Block::Paragraph(paragraph) => out.push(paragraph),
            Block::Table(table) => {
                for cell in table.rows.iter().flat_map(|row| &row.cells) {
                    out.extend(paragraphs(&cell.blocks));
                }
            }
        }
    }
    out
}

fn runs(paragraph: &Paragraph) -> Vec<&Run> {
    paragraph
        .inlines
        .iter()
        .flat_map(|inline| match inline {
            Inline::Run(run) => vec![run],
            Inline::Link(link) => link.runs.iter().collect(),
            _ => Vec::new(),
        })
        .collect()
}

fn text(paragraph: &Paragraph) -> String {
    runs(paragraph)
        .iter()
        .map(|run| run.text.as_str())
        .collect()
}

fn revisions(document: &WordDocument) -> Vec<(Revision, String)> {
    paragraphs(&document.body)
        .into_iter()
        .flat_map(runs)
        .filter_map(|run| Some((run.revision.clone()?, run.text.clone())))
        .collect()
}

/// The canonical dump of a document: one line per block and per note,
/// comment and band, with the text of each run. A change to what the reader
/// reads changes the dump, and the `.expected` file beside the fixture
/// holds the dump a person accepted.
fn dump(document: &WordDocument) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "title {:?}", document.title);
    if let Some(page) = &document.page {
        let _ = writeln!(
            out,
            "page {}x{} {:?} margins {} {} {} {}",
            page.width.get(),
            page.height.get(),
            page.orientation,
            page.margins.top.get(),
            page.margins.right.get(),
            page.margins.bottom.get(),
            page.margins.left.get()
        );
    }
    for style in &document.styles {
        let _ = writeln!(
            out,
            "style {:?} {:?} {:?} based on {:?} linked {:?} {:?} {:?}",
            style.id,
            style.name,
            style.kind,
            style.based_on,
            style.linked,
            style.paragraph,
            style.run
        );
    }
    dump_blocks(&mut out, &document.body, 0);
    for (label, blocks) in [("header", &document.header), ("footer", &document.footer)] {
        if let Some(blocks) = blocks {
            let _ = writeln!(out, "{label}");
            dump_blocks(&mut out, blocks, 1);
        }
    }
    for (label, notes) in [
        ("footnote", &document.footnotes),
        ("endnote", &document.endnotes),
    ] {
        for note in notes {
            let _ = writeln!(out, "{label} {}", note.id.get());
            dump_blocks(&mut out, &note.blocks, 1);
        }
    }
    for comment in &document.comments {
        let _ = writeln!(
            out,
            "comment {} by {:?} at {:?} parent {:?} {:?}",
            comment.id.get(),
            comment.author,
            comment.date,
            comment.parent.map(ambre_docx::model::WordId::get),
            comment.state
        );
        for paragraph in &comment.paragraphs {
            dump_paragraph(&mut out, paragraph, 1);
        }
    }
    out
}

fn dump_blocks(out: &mut String, blocks: &[Block], depth: usize) {
    for block in blocks {
        match block {
            Block::Paragraph(paragraph) => dump_paragraph(out, paragraph, depth),
            Block::Table(table) => {
                let columns: Vec<_> = table.columns.iter().map(|c| c.get()).collect();
                let _ = writeln!(out, "{}table {columns:?}", "  ".repeat(depth));
                for row in &table.rows {
                    let _ = writeln!(out, "{}row {:?}", "  ".repeat(depth + 1), row.role);
                    for cell in &row.cells {
                        let _ = writeln!(
                            out,
                            "{}cell span {} {:?} {:?}",
                            "  ".repeat(depth + 2),
                            cell.span.get(),
                            cell.merge,
                            cell.fill
                        );
                        dump_blocks(out, &cell.blocks, depth + 3);
                    }
                }
            }
        }
    }
}

fn dump_paragraph(out: &mut String, paragraph: &Paragraph, depth: usize) {
    let _ = write!(
        out,
        "{}p {:?} {:?} {:?} |",
        "  ".repeat(depth),
        paragraph.role,
        paragraph
            .list
            .map(|l| (l.list.get(), l.level.get(), l.kind)),
        paragraph.align
    );
    if let Some(style) = &paragraph.style {
        let _ = write!(out, " style {:?} |", style.as_str());
    }
    for inline in &paragraph.inlines {
        match inline {
            Inline::Run(run) => dump_run(out, run),
            Inline::Link(link) => {
                let target = match &link.target {
                    LinkTarget::External(url) => url.as_str().to_owned(),
                    LinkTarget::Anchor(name) => format!("#{name}"),
                };
                let _ = write!(out, " <link {target}>");
                for run in &link.runs {
                    dump_run(out, run);
                }
                out.push_str(" </link>");
            }
            Inline::Image(image) => {
                let _ = write!(
                    out,
                    " <image {:?} {}x{} {:?} {} bytes>",
                    image.description.as_str(),
                    image.width.get(),
                    image.height.get(),
                    image.format,
                    image.bytes.as_ref().len()
                );
            }
            other => {
                let _ = write!(out, " {other:?}");
            }
        }
    }
    out.push('\n');
}

fn dump_run(out: &mut String, run: &Run) {
    let format = &run.format;
    let mut marks = String::new();
    for (on, mark) in [
        (format.bold == Some(ambre_core::Weight::Bold), 'b'),
        (format.italic.is_some_and(ambre_core::Flag::as_bool), 'i'),
        (format.underline.is_some_and(ambre_core::Flag::as_bool), 'u'),
        (format.strike.is_some_and(ambre_core::Flag::as_bool), 's'),
        (format.position == VerticalPosition::Superscript, '^'),
        (format.position == VerticalPosition::Subscript, '_'),
    ] {
        if on {
            marks.push(mark);
        }
    }
    let _ = write!(out, " [{:?}", run.text);
    if let Some(style) = &run.style {
        let _ = write!(out, " style {:?}", style.as_str());
    }
    if !marks.is_empty() {
        let _ = write!(out, " {marks}");
    }
    if let Some(size) = format.size {
        let _ = write!(out, " {}pt", size.points());
    }
    if let Some(color) = format.color {
        let _ = write!(out, " {color}");
    }
    if let Some(fill) = format.fill {
        let _ = write!(out, " on {fill}");
    }
    if let Some(font) = &format.font {
        let _ = write!(out, " {font:?}");
    }
    if let Some(revision) = &run.revision {
        let _ = write!(
            out,
            " {:?} {} by {:?} at {:?}",
            revision.kind,
            revision.id.get(),
            revision.author,
            revision.date
        );
    }
    out.push(']');
}

/// The report as the sentence the user reads, in the words of the shared
/// report for an import (`ambre_bus::interop::ConversionReport::sentence`).
/// It names what arrived first, then each loss, worst last, three constructs
/// each. The codec names no bus type, so the dump spells the sentence here.
fn sentence(report: &WordReport) -> Option<String> {
    let noun = |construct: WordConstruct, count: u32| {
        if count == 1 {
            construct.label()
        } else {
            construct.plural()
        }
    };
    let carried: Vec<String> = report
        .entries()
        .iter()
        .filter(|e| e.outcome == Outcome::Carried)
        .map(|e| format!("{} {}", e.count.get(), noun(e.construct, e.count.get())))
        .collect();
    let head = carried.split_last().map(|(last, rest)| {
        if rest.is_empty() {
            format!("imported {last}")
        } else {
            format!("imported {} and {last}", rest.join(", "))
        }
    });
    let losses = [
        (Outcome::Approximated, "approximated"),
        (Outcome::Dropped, "dropped"),
    ]
    .into_iter()
    .filter_map(|(outcome, verb)| {
        let met: Vec<_> = report
            .entries()
            .iter()
            .filter(|e| e.outcome == outcome)
            .collect();
        if met.is_empty() {
            return None;
        }
        let named: Vec<String> = met
            .iter()
            .take(3)
            .map(|e| match e.count.get() {
                1 => e.construct.label().to_owned(),
                n => format!("{} ({n})", e.construct.label()),
            })
            .collect();
        let rest = met.len().saturating_sub(named.len());
        let list = if rest == 0 {
            named.join(", ")
        } else {
            format!("{}, and {rest} more", named.join(", "))
        };
        Some(format!("{verb}: {list}"))
    });
    let mut parts: Vec<String> = head.into_iter().chain(losses).collect();
    let first = parts.first_mut()?;
    if let Some(initial) = first.get(..1) {
        let capital = initial.to_ascii_uppercase();
        first.replace_range(..1, &capital);
    }
    Some(parts.join("; "))
}

/// `PROSE-IO-074`: each fixture reads as the dump a person accepted. Set
/// `AMBRE_ACCEPT_DOCX=1` to write a missing or changed dump; a reviewer then
/// reads the diff of the `.expected` file.
#[test]
fn every_fixture_reads_as_its_expected_dump() {
    let accept = std::env::var_os("AMBRE_ACCEPT_DOCX").is_some();
    let mut stale = Vec::new();
    for name in FIXTURES {
        let decoded = read(&fixture(name)).expect(name);
        let actual = format!(
            "{}report {:?}\n",
            dump(&decoded.document),
            sentence(&decoded.report)
        );
        let path = format!("{DIR}/{}.expected", name.trim_end_matches(".docx"));
        let expected = std::fs::read_to_string(&path).unwrap_or_default();
        if expected != actual {
            if accept {
                std::fs::write(&path, &actual).expect("writes the dump");
            } else {
                stale.push(name);
            }
        }
    }
    assert!(stale.is_empty(), "dumps differ: {stale:?}");
}

/// `PROSE-IO-070`: a tracked insertion and a tracked deletion read as
/// revisions with their author and their date, never as plain text.
#[test]
fn a_word_tracked_change_reads_as_a_revision_with_its_author() {
    let inserted = revisions(
        &read(&fixture("pandoc/track_changes_insertion.docx"))
            .expect("reads")
            .document,
    );
    let [(revision, text)] = inserted.as_slice() else {
        panic!("one inserted run, got {}", inserted.len());
    };
    assert_eq!(revision.kind, RevisionKind::Insertion);
    assert_eq!(revision.author, "eng-dept");
    assert!(revision.date.is_some());
    assert_eq!(text, "two exciting ");

    let deleted = read(&fixture("pandoc/track_changes_deletion.docx")).expect("reads");
    let revisions = revisions(&deleted.document);
    assert!(
        revisions
            .iter()
            .any(|(r, t)| r.kind == RevisionKind::Deletion && t.contains("excessively"))
    );
    assert_eq!(
        deleted
            .report
            .count(WordConstruct::TrackedChange, Outcome::Carried)
            .get(),
        1
    );
}

/// `PROSE-IO-074`: a tracked move is named as approximated: it reads as a
/// deletion and an insertion.
#[test]
fn a_tracked_move_is_named_as_approximated() {
    let decoded = read(&fixture("pandoc/track_changes_move.docx")).expect("reads");
    let kinds: Vec<_> = revisions(&decoded.document)
        .into_iter()
        .map(|(r, _)| r.kind)
        .collect();
    assert!(kinds.contains(&RevisionKind::Insertion) && kinds.contains(&RevisionKind::Deletion));
    assert_eq!(
        decoded
            .report
            .count(WordConstruct::TrackedMove, Outcome::Approximated)
            .get(),
        2
    );
}

/// `PROSE-IO-070`: comments read with their author, their body and their
/// anchor, one across two paragraphs and one inside another included.
#[test]
fn a_word_comment_reads_with_its_author_body_and_anchor() {
    let document = read(&fixture("pandoc/comments.docx"))
        .expect("reads")
        .document;
    assert_eq!(document.comments.len(), 5);
    assert!(
        document
            .comments
            .iter()
            .all(|c| c.author == "Jesse Rosenthal" && c.date.is_some())
    );
    assert_eq!(
        text(&document.comments[0].paragraphs[0]),
        "I left a comment."
    );
    assert_eq!(document.comments[2].paragraphs.len(), 3);
    let body = paragraphs(&document.body);
    let across = document.comments[1].id;
    assert!(body[1].inlines.contains(&Inline::CommentStart(across)));
    assert!(body[2].inlines.contains(&Inline::CommentEnd(across)));

    let other = read(&fixture("open-xml-sdk/Comment004.docx"))
        .expect("reads")
        .document;
    let [comment] = other.comments.as_slice() else {
        panic!("one comment");
    };
    assert_eq!(text(&comment.paragraphs[0]), "Test comment");
    assert!(
        paragraphs(&other.body)[0]
            .inlines
            .contains(&Inline::CommentStart(comment.id))
    );
}

/// `PROSE-IO-070`: LibreOffice's comment and tracked changes read as Word's.
/// The fixture's source, `libreoffice/features.fodt`, states each construct.
#[test]
fn a_libreoffice_file_reads_every_construct_it_states() {
    let decoded = read(&fixture("libreoffice/features.docx")).expect("reads");
    let document = &decoded.document;
    assert_eq!(document.title.as_deref(), Some("Ambre fixture"));
    let body = paragraphs(&document.body);
    assert!(matches!(body[0].role, ParagraphRole::Heading(level) if level.get() == 1));
    let styled = runs(body[1]);
    assert!(
        styled
            .iter()
            .any(|r| r.text == "bold" && r.format.bold == Some(ambre_core::Weight::Bold))
    );
    let link = body[1]
        .inlines
        .iter()
        .find_map(|i| match i {
            Inline::Link(link) => Some(link),
            _ => None,
        })
        .expect("a link");
    assert!(
        matches!(&link.target, LinkTarget::External(url) if url.as_str() == "https://example.org/page")
    );
    // The link style draws the link and stays off its runs.
    assert!(
        !link.runs[0]
            .format
            .underline
            .is_some_and(ambre_core::Flag::as_bool)
    );
    let [comment] = document.comments.as_slice() else {
        panic!("one comment");
    };
    assert_eq!(comment.author, "Carol Petit");
    let authors: Vec<_> = revisions(document)
        .into_iter()
        .map(|(r, t)| (r.kind, r.author, t))
        .collect();
    assert!(authors.contains(&(
        RevisionKind::Insertion,
        "Alice Martin".to_owned(),
        "inserted words".to_owned()
    )));
    assert!(authors.contains(&(
        RevisionKind::Deletion,
        "Bob Durand".to_owned(),
        "removed words".to_owned()
    )));
}

/// A package in the shape Word writes a reply and a resolved thread. Each
/// comment's last paragraph carries a `w14:paraId`. `commentsExtended.xml`
/// keys the parent and the state by it.
fn thread_package() -> Vec<u8> {
    const W: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
                     xmlns:w14=\"http://schemas.microsoft.com/office/word/2010/wordml\" \
                     xmlns:w15=\"http://schemas.microsoft.com/office/word/2012/wordml\"";
    let body = "<w:p><w:commentRangeStart w:id=\"0\"/><w:commentRangeStart w:id=\"1\"/>\
                <w:r><w:t>anchored</w:t></w:r><w:commentRangeEnd w:id=\"0\"/>\
                <w:commentRangeEnd w:id=\"1\"/></w:p>";
    let comments = format!(
        "<w:comments {W}>\
         <w:comment w:id=\"0\" w:author=\"Ann\" w:date=\"2024-01-02T03:04:05Z\">\
         <w:p w14:paraId=\"1A2B3C4D\"><w:r><w:t>Why?</w:t></w:r></w:p></w:comment>\
         <w:comment w:id=\"1\" w:author=\"Ben\" w:date=\"2024-01-02T04:00:00Z\">\
         <w:p w14:paraId=\"0F00BA44\"><w:r><w:t>Because.</w:t></w:r></w:p></w:comment>\
         </w:comments>"
    );
    let extended = format!(
        "<w15:commentsEx {W}>\
         <w15:commentEx w15:paraId=\"1A2B3C4D\" w15:done=\"1\"/>\
         <w15:commentEx w15:paraId=\"0F00BA44\" w15:paraIdParent=\"1A2B3C4D\" w15:done=\"0\"/>\
         </w15:commentsEx>"
    );
    package_with(body, |writer| {
        let main = part("word/document.xml");
        for (kind, name, bytes) in [
            (rel::COMMENTS, "word/comments.xml", comments),
            (
                rel::COMMENTS_EXTENDED,
                "word/commentsExtended.xml",
                extended,
            ),
        ] {
            writer.relate(&main, kind, RelTarget::Part(part(name)));
            writer.part(part(name), None, Payload::new(bytes.into_bytes()));
        }
    })
}

/// `PROSE-IO-070`: a reply names its parent and a thread keeps its state,
/// read from `commentsExtended.xml`.
#[test]
fn a_reply_and_a_resolved_thread_read_from_the_extended_part() {
    let document = read(&thread_package()).expect("reads").document;
    let [first, reply] = document.comments.as_slice() else {
        panic!("two comments");
    };
    assert_eq!(first.state, CommentState::Resolved);
    assert_eq!(first.parent, None);
    assert_eq!(reply.parent, Some(first.id));
    assert_eq!(reply.state, CommentState::Open);
}

/// `PROSE-IO-073`: a reply and a resolved thread survive the round trip.
#[test]
fn a_reply_and_a_resolved_thread_survive_the_round_trip() {
    let document = read(&thread_package()).expect("reads").document;
    let again = read(write(&document).expect("writes").as_ref())
        .expect("reads")
        .document;
    assert!(support::keeps_styles(&document, &again));
    assert_eq!(
        support::styleless(again.clone()),
        support::styleless(document.renumbered())
    );
    assert_eq!(again.comments[1].parent, Some(again.comments[0].id));
}

#[test]
fn word_lists_read_their_levels_and_formats() {
    let document = read(&fixture("pandoc/lists.docx")).expect("reads").document;
    let items: Vec<_> = paragraphs(&document.body)
        .iter()
        .filter_map(|p| p.list)
        .map(|item| (item.level.get(), item.kind))
        .collect();
    assert!(items.contains(&(0, ListKind::Numbered(NumberFormat::Decimal))));
    assert!(items.contains(&(1, ListKind::Numbered(NumberFormat::LowerLetter))));
    assert!(items.contains(&(2, ListKind::Bullet)));
    // A list that starts again is another list.
    let lists: std::collections::BTreeSet<_> = paragraphs(&document.body)
        .iter()
        .filter_map(|p| p.list.map(|l| l.list))
        .collect();
    assert!(lists.len() > 1);
}

/// A part in the strict namespaces of ISO/IEC 29500 reads as a transitional
/// one.
#[test]
fn a_strict_package_reads_as_a_transitional_one() {
    let document = read(&fixture("open-xml-sdk/strict-numbering.docx"))
        .expect("reads")
        .document;
    assert!(paragraphs(&document.body).iter().any(|p| p.list.is_some()));
}

#[test]
fn word_notes_read_with_their_bodies() {
    let document = read(&fixture("pandoc/notes.docx")).expect("reads").document;
    let calls: Vec<_> = paragraphs(&document.body)
        .iter()
        .flat_map(|p| &p.inlines)
        .filter_map(|i| match i {
            Inline::NoteCall(kind, id) => Some((*kind, *id)),
            _ => None,
        })
        .collect();
    assert!(calls.contains(&(NoteKind::Footnote, document.footnotes[0].id)));
    assert!(calls.contains(&(NoteKind::Endnote, document.endnotes[0].id)));
    assert_eq!(
        text(paragraphs(&document.footnotes[0].blocks)[0]),
        " My note."
    );
}

#[test]
fn word_formatting_headings_tables_and_pictures_read() {
    let inline = read(&fixture("pandoc/inline_formatting.docx"))
        .expect("reads")
        .document;
    let all: Vec<_> = paragraphs(&inline.body)
        .into_iter()
        .flat_map(runs)
        .collect();
    assert!(
        all.iter()
            .any(|r| r.text == "italics" && r.format.italic.is_some_and(ambre_core::Flag::as_bool))
    );
    assert!(all.iter().any(
        |r| r.text == "strikethrough" && r.format.strike.is_some_and(ambre_core::Flag::as_bool)
    ));
    assert!(
        all.iter()
            .any(|r| r.format.underline.is_some_and(ambre_core::Flag::as_bool))
    );
    assert!(
        all.iter()
            .any(|r| r.format.position == VerticalPosition::Superscript)
    );
    assert!(
        all.iter()
            .any(|r| r.format.position == VerticalPosition::Subscript)
    );

    let headers = read(&fixture("pandoc/headers.docx"))
        .expect("reads")
        .document;
    let levels: Vec<_> = paragraphs(&headers.body)
        .iter()
        .filter_map(|p| match p.role {
            ParagraphRole::Heading(level) => Some(level.get()),
            _ => None,
        })
        .collect();
    assert_eq!(levels[..6], [1, 2, 3, 4, 5, 6]);

    let tables = read(&fixture("pandoc/tables.docx"))
        .expect("reads")
        .document;
    let Some(Block::Table(table)) = tables.body.iter().find(|b| matches!(b, Block::Table(_)))
    else {
        panic!("a table");
    };
    assert_eq!(table.rows.len(), 4);
    assert!(table.rows.iter().all(|row| row.cells.len() == 4));

    let picture = read(&fixture("pandoc/image.docx")).expect("reads").document;
    let image = paragraphs(&picture.body)
        .iter()
        .flat_map(|p| &p.inlines)
        .find_map(|i| match i {
            Inline::Image(image) => Some(image.clone()),
            _ => None,
        })
        .expect("a picture");
    assert!(!image.bytes.as_ref().is_empty());
    assert!(image.width.get() > 0.0 && !image.description.as_str().is_empty());

    let code = read(&fixture("pandoc/codeblock.docx"))
        .expect("reads")
        .document;
    assert!(
        paragraphs(&code.body)
            .iter()
            .any(|p| p.role == ParagraphRole::Code)
    );
    let quotes = read(&fixture("pandoc/block_quotes.docx"))
        .expect("reads")
        .document;
    assert_eq!(
        paragraphs(&quotes.body)
            .iter()
            .filter(|p| p.role == ParagraphRole::Quote)
            .count(),
        2
    );
}

/// `PROSE-IO-073`: every structure a file carries survives the codec's own
/// round trip, ids numbered again.
#[test]
fn every_fixture_survives_a_round_trip() {
    for name in FIXTURES {
        let document = read(&fixture(name)).expect(name).document;
        let bytes = write(&document).expect(name);
        let again = read(bytes.as_ref()).expect(name).document;
        assert!(support::keeps_styles(&document, &again), "{name}");
        assert_eq!(
            support::styleless(again),
            support::styleless(document.renumbered()),
            "{name}"
        );
    }
}

/// `PROSE-IO-076`: the same document writes the same bytes.
#[test]
fn a_document_writes_the_same_bytes_twice() {
    for name in FIXTURES {
        let document = read(&fixture(name)).expect(name).document;
        assert_eq!(
            write(&document).expect(name),
            write(&document).expect(name),
            "{name}"
        );
    }
}

fn part(name: &str) -> PartName {
    PartName::new(name).expect("a valid name")
}

/// A package holding a minimal document, and the parts `extra` adds.
fn package(extra: impl FnOnce(&mut PackageWriter)) -> Vec<u8> {
    package_with("<w:p><w:r><w:t>hi</w:t></w:r></w:p>", extra)
}

/// A package whose body holds `body`, and the parts `extra` adds.
fn package_with(body: &str, extra: impl FnOnce(&mut PackageWriter)) -> Vec<u8> {
    package_of(
        &format!(
            "<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
             xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
             xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" \
             xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
             xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\" \
             xmlns:w16du=\"http://schemas.microsoft.com/office/word/2023/wordml/word16du\">\
             <w:body>{body}</w:body></w:document>"
        ),
        extra,
    )
}

/// A package whose main part holds `document`, and the parts `extra` adds.
fn package_of(document: &str, extra: impl FnOnce(&mut PackageWriter)) -> Vec<u8> {
    let mut writer = PackageWriter::new();
    let main = part("word/document.xml");
    writer.relate(
        &ambre_docx::opc::root(),
        RelKind::OFFICE_DOCUMENT,
        RelTarget::Part(main.clone()),
    );
    writer.part(
        main,
        Some("application/vnd.ms-word.document.macroEnabled.main+xml"),
        Payload::new(document.as_bytes().to_vec()),
    );
    extra(&mut writer);
    writer.finish().expect("writes").as_ref().to_vec()
}

/// `PROSE-IO-072`: a part declaring an external entity is refused whole;
/// the reader never resolves the entity.
#[test]
fn an_external_entity_is_refused() {
    let bytes = package_of(
        "<?xml version=\"1.0\"?><!DOCTYPE d [<!ENTITY x SYSTEM \"file:///etc/passwd\">]>\
         <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
         <w:body><w:p><w:r><w:t>&x;</w:t></w:r></w:p></w:body></w:document>",
        |_| {},
    );
    assert_eq!(
        read(&bytes).err(),
        Some(DocxError::Xml(XmlError::DocumentType))
    );
}

/// `PROSE-IO-072`: a table nested past any editor fails typed, and the
/// stack holds.
#[test]
fn a_hostile_nesting_fails_typed() {
    let depth = 2000;
    let body = format!(
        "{}<w:p/>{}",
        "<w:tbl><w:tr><w:tc>".repeat(depth),
        "</w:tc></w:tr></w:tbl>".repeat(depth)
    );
    assert_eq!(
        read(&package_with(&body, |_| {})).err(),
        Some(DocxError::Xml(XmlError::TooDeep))
    );
}

/// `W72`: a body of empty elements past the node bound of a tree fails
/// typed, though it reads under the bound of a part.
#[test]
fn a_body_past_the_node_bound_fails_typed() {
    let past = usize::try_from(ambre_docx::opc::MAX_TREE_NODES.get()).expect("fits");
    let body = "<w:p/>".repeat(past);
    assert_eq!(
        read(&package_with(&body, |_| {})).err(),
        Some(DocxError::Xml(XmlError::TooLarge))
    );
}

/// `W305`: fields opened and separated, never ended, leave each run of
/// their result to read in time: a run asks a count, not the stack.
#[test]
fn fields_left_open_cost_no_scan_per_run() {
    let fields = 100_000;
    let body = format!(
        "<w:p>{}{}</w:p>",
        "<w:r><w:fldChar w:fldCharType=\"begin\"/><w:fldChar w:fldCharType=\"separate\"/></w:r>"
            .repeat(fields),
        "<w:r><w:t>a</w:t></w:r>".repeat(fields)
    );
    let document = read(&package_with(&body, |_| {})).expect("reads").document;
    let paragraph = paragraphs(&document.body);
    assert_eq!(
        paragraph.first().map(|p| text(p).len()),
        Some(fields),
        "the result of each field is kept"
    );
}

/// `PROSE-IO-072`: every prefix of a real file fails typed or reads.
#[test]
fn a_truncated_file_fails_typed() {
    let bytes = fixture("pandoc/comments.docx");
    for len in (0..bytes.len()).step_by(97) {
        let _ = read(&bytes[..len]);
    }
    assert!(matches!(
        read(&bytes[..bytes.len() / 2]),
        Err(DocxError::Package(_))
    ));
}

/// `PROSE-IO-072`: flipped bytes anywhere in a real file never panic.
#[test]
fn a_corrupted_file_never_panics() {
    let bytes = fixture("libreoffice/features.docx");
    for at in (0..bytes.len()).step_by(29) {
        let mut corrupted = bytes.clone();
        corrupted[at] ^= 0xA5;
        let _ = read(&corrupted);
    }
}

/// `PROSE-IO-071`: a macro project is named in the report and never read.
/// The project here inflates past the bound of a part, so a reader that
/// read it would fail.
#[test]
fn a_macro_project_is_named_and_never_read() {
    let bytes = package(|writer| {
        let size = usize::try_from(ambre_docx::opc::MAX_PART_SIZE.get()).expect("fits") + 1;
        let project = part("word/vbaProject.bin");
        writer.relate(
            &part("word/document.xml"),
            rel::VBA_PROJECT,
            RelTarget::Part(project.clone()),
        );
        writer.part(
            project,
            Some("application/vnd.ms-office.vbaProject"),
            Payload::new(vec![0; size]),
        );
    });
    let decoded = read(&bytes).expect("reads the text");
    assert_eq!(text(paragraphs(&decoded.document.body)[0]), "hi");
    assert_eq!(
        decoded
            .report
            .count(WordConstruct::Macro, Outcome::Dropped)
            .get(),
        1
    );
}

/// `PROSE-IO-072`: a part that inflates past its bound fails typed.
#[test]
fn a_zip_bomb_fails_typed() {
    let bytes = package(|writer| {
        let size = usize::try_from(ambre_docx::opc::MAX_PART_SIZE.get()).expect("fits") + 1;
        writer.relate(
            &part("word/document.xml"),
            rel::STYLES,
            RelTarget::Part(part("word/styles.xml")),
        );
        writer.part(
            part("word/styles.xml"),
            None,
            Payload::new(vec![b' '; size]),
        );
    });
    assert!(bytes.len() < 1024 * 1024);
    assert!(matches!(
        read(&bytes),
        Err(DocxError::Package(OpcError::TooLarge(_)))
    ));
}

#[test]
fn a_package_of_another_format_is_refused() {
    let mut writer = PackageWriter::new();
    let main = part("xl/workbook.xml");
    writer.relate(
        &ambre_docx::opc::root(),
        RelKind::OFFICE_DOCUMENT,
        RelTarget::Part(main.clone()),
    );
    writer.part(
        main,
        Some("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"),
        Payload::new(b"<workbook/>".to_vec()),
    );
    let bytes = writer.finish().expect("writes");
    assert_eq!(read(bytes.as_ref()).err(), Some(DocxError::NotWord));
}

/// `PROSE-IO-075`: a picture linked from outside the package is reported,
/// and its address is never fetched.
#[test]
fn a_linked_picture_is_reported_and_never_fetched() {
    let body = r#"<w:p><w:r><w:drawing><wp:inline><wp:extent cx="12700" cy="12700"/><wp:docPr id="1" name="p"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:blipFill><a:blip r:link="rId1"/></pic:blipFill></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r><w:hyperlink r:id="rId1"><w:r><w:t>away</w:t></w:r></w:hyperlink></w:p>"#;
    let bytes = package_with(body, |writer| {
        // The first relationship of the main part takes the id `rId1`.
        writer.relate(
            &part("word/document.xml"),
            rel::IMAGE,
            RelTarget::External("https://tracker.example/pixel.png".to_owned()),
        );
    });
    let decoded = read(&bytes).expect("reads");
    assert_eq!(
        decoded
            .report
            .count(WordConstruct::LinkedPicture, Outcome::Dropped)
            .get(),
        1
    );
    let inlines = &paragraphs(&decoded.document.body)[0].inlines;
    assert!(!inlines.iter().any(|i| matches!(i, Inline::Image(_))));
    // The link keeps the address as text, for the user to open or not.
    assert!(inlines.iter().any(|i| matches!(
        i,
        Inline::Link(link) if matches!(&link.target, LinkTarget::External(url) if url.as_str() == "https://tracker.example/pixel.png")
    )));
}

/// `PROSE-IO-077`: an element the reader does not recognise is reported,
/// and the text under it is kept.
#[test]
fn an_unknown_element_is_reported_and_its_text_kept() {
    let body = "<w:p><w:r><w:t>a</w:t></w:r><w:futureThing><w:r><w:t>kept</w:t></w:r></w:futureThing></w:p>";
    let decoded = read(&package_with(body, |_| {})).expect("reads");
    assert_eq!(text(paragraphs(&decoded.document.body)[0]), "akept");
    assert_eq!(
        decoded
            .report
            .count(WordConstruct::UnknownElement, Outcome::Dropped)
            .get(),
        1
    );
}

/// `PROSE-IO-086`: a run effect the model has no form for is named in the
/// report, never dropped in silence. Small capitals are dropped, hidden
/// text and a double strikethrough approximated. All capitals has a form
/// now and is kept, named nowhere (`PROSE-IO-164`).
#[test]
fn a_run_effect_the_model_lacks_is_named_in_the_report() {
    let run = |effect: &str, text: &str| {
        format!("<w:r><w:rPr><w:{effect}/></w:rPr><w:t>{text}</w:t></w:r>")
    };
    let body = format!(
        "<w:p>{}{}{}{}</w:p>",
        run("smallCaps", "a"),
        run("caps", "b"),
        run("vanish", "c"),
        run("dstrike", "d")
    );
    let decoded = read(&package_with(&body, |_| {})).expect("reads");
    assert_eq!(text(paragraphs(&decoded.document.body)[0]), "abcd");
    let count = |construct, outcome| decoded.report.count(construct, outcome).get();
    assert_eq!(count(WordConstruct::SmallCaps, Outcome::Dropped), 1);
    assert_eq!(count(WordConstruct::AllCaps, Outcome::Dropped), 0);
    let runs: Vec<_> = paragraphs(&decoded.document.body)[0]
        .inlines
        .iter()
        .filter_map(|inline| match inline {
            ambre_docx::model::Inline::Run(run) => Some((run.text.as_str(), run.format.casing)),
            _ => None,
        })
        .collect();
    assert!(runs.contains(&("b", ambre_core::Casing::Capitals)));
    assert_eq!(count(WordConstruct::HiddenText, Outcome::Approximated), 1);
    assert_eq!(count(WordConstruct::DoubleStrike, Outcome::Approximated), 1);
}

/// `PROSE-IO-084`: a tracked change that carries `w16du:dateUtc` reads its
/// true instant beside the wall time of `w:date`. One with `w:date` alone
/// reads a wall time with no zone.
#[test]
fn a_date_reads_its_utc_instant_when_the_part_gives_one() {
    let body = "<w:p><w:ins w:id=\"1\" w:author=\"A\" w:date=\"2016-05-09T16:13:00Z\" \
                w16du:dateUtc=\"2016-05-09T14:13:00Z\"><w:r><w:t>new</w:t></w:r></w:ins>\
                <w:del w:id=\"2\" w:author=\"B\" w:date=\"2016-05-09T16:13:00Z\">\
                <w:r><w:delText>old</w:delText></w:r></w:del></w:p>";
    let decoded = read(&package_with(body, |_| {})).expect("reads");
    let dates: Vec<_> = revisions(&decoded.document)
        .into_iter()
        .map(|(revision, _)| revision.date)
        .collect();
    let wall = ambre_core::Instant::new(1_462_810_380_000);
    assert_eq!(
        dates,
        [
            Some(WordDate::Zoned {
                utc: ambre_core::Instant::new(1_462_803_180_000),
                wall,
            }),
            Some(WordDate::Floating(wall)),
        ]
    );
}

/// `PROSE-IO-152`: the text of a paragraph of no style takes the run
/// properties of the default paragraph style over `w:docDefaults`, as Word
/// sets it. Its family and its size are the document's defaults. The
/// style's spacing stays with the style.
#[test]
fn the_default_paragraph_style_sets_the_defaults_over_doc_defaults() {
    let styles = r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri"/></w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:pPr><w:spacing w:after="120"/></w:pPr><w:rPr><w:rFonts w:ascii="Times New Roman" w:hAnsi="Times New Roman"/><w:sz w:val="24"/></w:rPr></w:style></w:styles>"#;
    let bytes = package(|writer| {
        writer.relate(
            &part("word/document.xml"),
            rel::STYLES,
            RelTarget::Part(part("word/styles.xml")),
        );
        writer.part(
            part("word/styles.xml"),
            None,
            Payload::new(styles.as_bytes().to_vec()),
        );
    });
    let decoded = read(&bytes).expect("reads");
    let defaults = &decoded.document.default_run;
    assert_eq!(defaults.font.as_deref(), Some("Times New Roman"));
    assert_eq!(defaults.size.map(ambre_core::FontSize::points), Some(12.0));
    assert_eq!(decoded.document.default_paragraph.space_after, None);
}

/// `PROSE-IO-154`: a table that names no style and no border draws none, as
/// Word lays it out. One that names a style, or a border it draws, keeps its
/// lines.
#[test]
fn a_table_of_no_style_and_no_border_reads_as_unruled() {
    let table = |properties: &str| {
        format!(
            "<w:tbl><w:tblPr>{properties}</w:tblPr><w:tblGrid><w:gridCol w:w=\"2000\"/></w:tblGrid>\
             <w:tr><w:tc><w:p><w:r><w:t>a</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"
        )
    };
    let rules = |properties: &str| {
        let decoded = read(&package_with(&table(properties), |_| {})).expect("reads");
        match &decoded.document.body[0] {
            ambre_docx::model::Block::Table(table) => table.rules,
            other => panic!("a table, not {other:?}"),
        }
    };
    use ambre_docx::model::TableRules;
    assert_eq!(
        rules("<w:tblW w:w=\"0\" w:type=\"auto\"/>"),
        TableRules::Hidden
    );
    assert_eq!(
        rules("<w:tblBorders><w:top w:val=\"nil\"/><w:insideH w:val=\"none\"/></w:tblBorders>"),
        TableRules::Hidden
    );
    assert_eq!(
        rules("<w:tblStyle w:val=\"TableGrid\"/>"),
        TableRules::Drawn
    );
    assert_eq!(
        rules("<w:tblBorders><w:top w:val=\"single\" w:sz=\"4\"/></w:tblBorders>"),
        TableRules::Drawn
    );
}

/// `PROSE-IO-159`: a footer that reaches above the bottom margin pushes the
/// body up, as Word lays it out. The body ends above the footer, which
/// stands at its distance from the edge of the paper. A header pushes the
/// body down the same way. A band that stays inside its margin moves
/// nothing.
#[test]
fn a_band_taller_than_its_margin_pushes_the_body() {
    let line = "<w:p><w:r><w:rPr><w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\"/><w:sz w:val=\"24\"/></w:rPr><w:t>1</w:t></w:r></w:p>";
    let read_with = |lines: usize| {
        let band = format!(
            "<w:ftr xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">{}</w:ftr>",
            line.repeat(lines)
        );
        let body = "<w:p><w:r><w:t>hi</w:t></w:r></w:p><w:sectPr>\
                    <w:footerReference w:type=\"default\" r:id=\"rId1\"/>\
                    <w:pgSz w:w=\"12240\" w:h=\"15840\"/>\
                    <w:pgMar w:top=\"851\" w:right=\"1350\" w:bottom=\"851\" w:left=\"1980\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/>\
                    </w:sectPr>";
        let bytes = package_with(body, |writer| {
            // The first relationship of the main part, `rId1`.
            writer.relate(
                &part("word/document.xml"),
                rel::FOOTER,
                RelTarget::Part(part("word/footer1.xml")),
            );
            writer.part(
                part("word/footer1.xml"),
                None,
                Payload::new(band.into_bytes()),
            );
        });
        let decoded = read(&bytes).expect("reads");
        decoded.document.page.expect("a page").margins
    };
    // Two lines of Times New Roman 12 at 36 pt from the edge.
    // Rounded to the twip, as the margins of a file are.
    let expected =
        ((36.0 + 2.0 * 12.0 * ambre_core::MetricFace::Tinos.line_factor()) * 20.0).round() / 20.0;
    let pushed = read_with(2);
    assert!(
        (pushed.bottom.get() - expected).abs() < 0.05,
        "the body ends {} pt from the edge, not {expected}",
        pushed.bottom.get()
    );
    assert!(
        (pushed.top.get() - 42.55).abs() < 0.01,
        "no header, no push"
    );
    // No band at all: the margin stands.
    let bare = read_with(0);
    assert!((bare.bottom.get() - 42.55).abs() < 0.01);
}

/// `PROSE-IO-160`: contextual spacing reads as a setting of the style, or of
/// the paragraph that asks for it itself. No space of a paragraph changes, so
/// a paragraph moved elsewhere takes its space back.
#[test]
fn contextual_spacing_reads_as_a_setting_of_the_style_or_the_paragraph() {
    let styles = r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:style w:type="paragraph" w:styleId="Verse"><w:name w:val="Verse"/><w:pPr><w:spacing w:before="100" w:after="200"/><w:contextualSpacing/></w:pPr></w:style><w:style w:type="paragraph" w:styleId="Prose"><w:name w:val="Prose"/></w:style></w:styles>"#;
    let line = |style: &str| {
        format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr><w:r><w:t>a</w:t></w:r></w:p>")
    };
    let alone = r#"<w:p><w:pPr><w:pStyle w:val="Verse"/><w:contextualSpacing w:val="0"/></w:pPr><w:r><w:t>a</w:t></w:r></w:p>"#;
    let body = [
        line("Verse"),
        line("Verse"),
        alone.to_owned(),
        line("Prose"),
    ]
    .concat();
    let bytes = package_with(&body, |writer| {
        writer.relate(
            &part("word/document.xml"),
            rel::STYLES,
            RelTarget::Part(part("word/styles.xml")),
        );
        writer.part(
            part("word/styles.xml"),
            None,
            Payload::new(styles.as_bytes().to_vec()),
        );
    });
    let decoded = read(&bytes).expect("reads");
    let verse = decoded.document.styles.iter().find(|s| s.id == "Verse");
    assert_eq!(
        verse.and_then(|style| style.paragraph.contextual),
        Some(ContextualSpacing::On)
    );
    let own: Vec<_> = decoded
        .document
        .body
        .iter()
        .map(|block| match block {
            Block::Paragraph(paragraph) => {
                let format = paragraph.format;
                (format.contextual, format.space_before, format.space_after)
            }
            other => panic!("a paragraph, not {other:?}"),
        })
        .collect();
    assert_eq!(
        own,
        [
            (None, None, None),
            (None, None, None),
            (Some(ContextualSpacing::Off), None, None),
            (None, None, None),
        ]
    );
}

/// The marker each numbered level of `levels` reads as, its level text
/// written into a numbering part, and the report of the read.
fn list_markers(levels: &[&str]) -> (Vec<Option<ambre_docx::model::MarkerText>>, WordReport) {
    let mut numbering = String::from(
        "<w:numbering xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">",
    );
    let mut body = String::new();
    for (at, text) in levels.iter().enumerate() {
        let _ = write!(
            numbering,
            "<w:abstractNum w:abstractNumId=\"{at}\"><w:lvl w:ilvl=\"0\"><w:numFmt w:val=\"decimal\"/>\
             <w:lvlText w:val=\"{text}\"/></w:lvl></w:abstractNum>"
        );
        let _ = write!(
            body,
            "<w:p><w:pPr><w:numPr><w:ilvl w:val=\"0\"/><w:numId w:val=\"{}\"/></w:numPr></w:pPr>\
             <w:r><w:t>item</w:t></w:r></w:p>",
            at + 1
        );
    }
    for at in 0..levels.len() {
        let _ = write!(
            numbering,
            "<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"{at}\"/></w:num>",
            at + 1
        );
    }
    numbering.push_str("</w:numbering>");
    let bytes = package_with(&body, |writer| {
        writer.relate(
            &part("word/document.xml"),
            rel::NUMBERING,
            RelTarget::Part(part("word/numbering.xml")),
        );
        writer.part(
            part("word/numbering.xml"),
            None,
            Payload::new(numbering.into_bytes()),
        );
    });
    let decoded = read(&bytes).expect("reads");
    let markers = paragraphs(&decoded.document.body)
        .iter()
        .map(|p| p.list.expect("a list item").marker)
        .collect();
    (markers, decoded.report)
}

/// `PROSE-FEAT-378`: a Word level text of one number between one
/// character at most on each side is carried, as `%1-` and `(%1)`. Any
/// other, as `%1.%2.`, draws the plain marker and is named approximated.
#[test]
fn a_word_marker_is_carried_or_named_approximated() {
    use ambre_docx::model::MarkerText;
    let (markers, report) = list_markers(&["%1-", "(%1)", "%1."]);
    assert_eq!(
        markers,
        vec![
            Some(MarkerText {
                before: None,
                after: Some('-'),
            }),
            Some(MarkerText {
                before: Some('('),
                after: Some(')'),
            }),
            None,
        ]
    );
    assert_eq!(
        report
            .count(WordConstruct::ListFormat, Outcome::Approximated)
            .get(),
        0,
        "a carried marker is no loss"
    );
    let (markers, report) = list_markers(&["%1.%2.", "Step %1"]);
    assert_eq!(markers, vec![None, None], "the plain marker stands in");
    assert!(
        report
            .count(WordConstruct::ListFormat, Outcome::Approximated)
            .get()
            > 0,
        "the report names the marker it approximated"
    );
}

/// The cells of the first table of a package, row by row, and the report.
/// The main part holds `body`, and the styles part `styles`.
fn table_cells(body: &str, styles: &str) -> (Vec<Vec<ambre_docx::model::TableCell>>, WordReport) {
    let styles = format!(
        "<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
         {styles}</w:styles>"
    );
    let bytes = package_with(body, |writer| {
        writer.relate(
            &part("word/document.xml"),
            rel::STYLES,
            RelTarget::Part(part("word/styles.xml")),
        );
        writer.part(
            part("word/styles.xml"),
            None,
            Payload::new(styles.into_bytes()),
        );
    });
    let decoded = read(&bytes).expect("reads");
    let cells = match decoded.document.body.first() {
        Some(Block::Table(table)) => table.rows.iter().map(|row| row.cells.clone()).collect(),
        other => panic!("a table, not {other:?}"),
    };
    (cells, decoded.report)
}

/// A table of `rows` rows of two cells, with `properties` on the table and
/// `first` on the cell at the top left.
fn grid_table(properties: &str, rows: usize, first: &str) -> String {
    let cell = |props: &str| format!("<w:tc><w:tcPr>{props}</w:tcPr><w:p/></w:tc>");
    let mut body = format!(
        "<w:tbl><w:tblPr>{properties}</w:tblPr><w:tblGrid><w:gridCol w:w=\"2000\"/>\
         <w:gridCol w:w=\"2000\"/></w:tblGrid>"
    );
    for row in 0..rows {
        let head = if row == 0 { first } else { "" };
        body.push_str(&format!("<w:tr>{}{}</w:tr>", cell(head), cell("")));
    }
    body.push_str("</w:tbl><w:p/>");
    body
}

/// `PROSE-IO-185`: a Word table style lands as the direct format of each
/// cell it reaches. Its outer edges reach the outer cells and its inside
/// edges the cells within. A style it is based on fills what it leaves.
/// The first row takes its own fill when the table looks for it. A cell's
/// own edge wins.
#[test]
fn a_word_table_style_lands_as_the_format_of_each_cell() {
    use ambre_core::{BorderLine, PrintLength, Rgb};
    use ambre_docx::model::CellEdge;
    let styles = "<w:style w:type=\"table\" w:styleId=\"Base\"><w:name w:val=\"Base\"/>\
        <w:tblPr><w:tblBorders><w:insideV w:val=\"dotted\" w:sz=\"4\" w:color=\"00FF00\"/>\
        </w:tblBorders></w:tblPr><w:tcPr><w:shd w:val=\"clear\" w:fill=\"EEEEEE\"/></w:tcPr></w:style>\
        <w:style w:type=\"table\" w:styleId=\"Grid\"><w:name w:val=\"Grid\"/>\
        <w:basedOn w:val=\"Base\"/><w:tblPr><w:tblBorders>\
        <w:top w:val=\"single\" w:sz=\"12\" w:color=\"FF0000\"/>\
        <w:left w:val=\"single\" w:sz=\"4\"/><w:bottom w:val=\"double\" w:sz=\"4\"/>\
        <w:right w:val=\"single\" w:sz=\"4\"/><w:insideH w:val=\"dashed\" w:sz=\"8\"/>\
        </w:tblBorders></w:tblPr>\
        <w:tblStylePr w:type=\"firstRow\"><w:tcPr><w:shd w:val=\"clear\" w:fill=\"1F4E79\"/>\
        </w:tcPr></w:tblStylePr></w:style>";
    let body = grid_table(
        "<w:tblStyle w:val=\"Grid\"/><w:tblLook w:val=\"04A0\" w:firstRow=\"1\"/>",
        2,
        "<w:tcBorders><w:top w:val=\"nil\"/></w:tcBorders>",
    );
    let (cells, _) = table_cells(&body, styles);
    let edge = |eighths: f32, line, color: Option<u32>| {
        Some(CellEdge {
            width: PrintLength::new(eighths / 8.0),
            line,
            color: color.map(Rgb::from_bits),
        })
    };
    let cell = |row: usize, col: usize| {
        cells
            .get(row)
            .and_then(|cells| cells.get(col))
            .expect("the cell")
    };
    let border = |row: usize, col: usize| cell(row, col).border.expect("a border lands");
    let red = edge(12.0, BorderLine::Medium, Some(0x00FF_0000));
    let dashed = edge(8.0, BorderLine::Dashed, None);
    let dotted = edge(4.0, BorderLine::Dotted, Some(0x0000_FF00));
    assert_eq!(border(0, 0).top, None, "the cell's own nil wins");
    assert_eq!(border(0, 1).top, red, "an outer edge reaches the first row");
    assert_eq!(
        border(0, 0).bottom,
        dashed,
        "an inside edge reaches between rows"
    );
    assert_eq!(border(0, 0).right, dotted, "the base style's inside edge");
    assert_eq!(border(0, 0).left, edge(4.0, BorderLine::Solid, None));
    assert_eq!(border(1, 1).bottom, edge(4.0, BorderLine::Double, None));
    assert_eq!(
        cell(0, 1).fill,
        Some(Rgb::from_bits(0x001F_4E79)),
        "the first row"
    );
    assert_eq!(
        cell(1, 0).fill,
        Some(Rgb::from_bits(0x00EE_EEEE)),
        "the base fill"
    );
}

/// `PROSE-IO-179`: a border line Prose cannot draw lands as a solid line
/// of its width, and the report names it.
#[test]
fn a_line_prose_cannot_draw_lands_as_a_solid_line_of_its_width() {
    use ambre_core::{BorderLine, PrintLength};
    let body = grid_table(
        "",
        1,
        "<w:tcBorders><w:top w:val=\"wave\" w:sz=\"6\"/><w:left w:val=\"triple\" w:sz=\"4\"/>\
         <w:bottom w:val=\"single\" w:sz=\"4\"/></w:tcBorders>",
    );
    let (cells, report) = table_cells(&body, "");
    let border = cells
        .first()
        .and_then(|cells| cells.first())
        .and_then(|cell| cell.border)
        .expect("a border lands");
    let top = border.top.expect("the wave lands");
    assert_eq!(
        (top.line, top.width),
        (BorderLine::Solid, PrintLength::new(0.75))
    );
    assert_eq!(border.left.map(|edge| edge.line), Some(BorderLine::Solid));
    assert_eq!(
        border.right, None,
        "an edge the cell does not name draws none"
    );
    assert!(
        report.entries().iter().any(|entry| {
            entry.construct == WordConstruct::BorderLine && entry.outcome == Outcome::Approximated
        }),
        "the report names the line"
    );
    let (_, plain) = table_cells(&grid_table("", 1, ""), "");
    assert!(
        plain
            .entries()
            .iter()
            .all(|entry| entry.construct != WordConstruct::BorderLine),
        "a table of no odd line reports none"
    );
}

/// `PROSE-IO-190`: a floating picture reads with the side its frame names,
/// and with its text beside it (`PROSE-IO-201`). The report names the picture
/// that lands elsewhere than its frame: one in the middle, and one placed by a
/// distance.
#[test]
fn a_floating_picture_reads_with_the_side_its_frame_names() {
    use ambre_docx::floating::{Beside, Side};
    use ambre_docx::model::Alignment;
    for (position, side, beside, lost) in [
        (
            "<wp:align>right</wp:align>",
            Some(Alignment::End),
            Some((Side::Right, 9.0)),
            0,
        ),
        (
            "<wp:align>center</wp:align>",
            Some(Alignment::Center),
            None,
            1,
        ),
        (
            "<wp:align>left</wp:align>",
            Some(Alignment::Start),
            Some((Side::Left, 12.0)),
            0,
        ),
        (
            "<wp:posOffset>914400</wp:posOffset>",
            Some(Alignment::Start),
            Some((Side::Left, 12.0)),
            1,
        ),
    ] {
        let body = format!(
            "<w:p><w:r><w:drawing><wp:anchor distL=\"114300\" distR=\"152400\">\
             <wp:positionH relativeFrom=\"column\">{position}</wp:positionH>\
             <wp:extent cx=\"12700\" cy=\"12700\"/><wp:wrapSquare wrapText=\"bothSides\"/>\
             <a:graphic><a:graphicData><pic:pic><pic:blipFill><a:blip r:embed=\"rId1\"/>\
             </pic:blipFill></pic:pic></a:graphicData></a:graphic>\
             </wp:anchor></w:drawing></w:r></w:p>"
        );
        let bytes = package_with(&body, |writer| {
            writer.relate(
                &part("word/document.xml"),
                rel::IMAGE,
                RelTarget::Part(part("word/media/a.png")),
            );
            writer.part(part("word/media/a.png"), None, Payload::new(vec![0]));
        });
        let decoded = read(&bytes).expect("reads");
        let paragraphs = paragraphs(&decoded.document.body);
        let [Inline::Image(image)] = paragraphs[0].inlines.as_slice() else {
            panic!("one picture, got {:?}", paragraphs[0].inlines);
        };
        assert_eq!(image.place, side, "{position}");
        let beside = beside.map(|(side, distance)| Beside {
            side,
            distance: ambre_core::PrintLength::new(distance),
        });
        assert_eq!(image.beside, beside, "{position}");
        assert_eq!(
            decoded
                .report
                .count(
                    ambre_docx::WordConstruct::FloatingPicture,
                    ambre_docx::Outcome::Approximated
                )
                .get(),
            lost,
            "{position}"
        );
    }
}

/// `PROSE-IO-206`: a picture in an alternate content, as `LibreOffice` writes
/// a floating one, is read once and is not named.
#[test]
fn a_picture_in_an_alternate_content_is_read() {
    let body = "<w:p><w:r><mc:AlternateContent \
         xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\">\
         <mc:Choice Requires=\"wps\"><w:drawing><wp:anchor distL=\"107950\" distR=\"0\">\
         <wp:positionH relativeFrom=\"margin\"><wp:align>right</wp:align></wp:positionH>\
         <wp:positionV relativeFrom=\"paragraph\"><wp:posOffset>635</wp:posOffset></wp:positionV>\
         <wp:extent cx=\"12700\" cy=\"12700\"/><wp:wrapSquare wrapText=\"bothSides\"/>\
         <a:graphic><a:graphicData><pic:pic><pic:blipFill><a:blip r:embed=\"rId1\"/>\
         </pic:blipFill></pic:pic></a:graphicData></a:graphic>\
         </wp:anchor></w:drawing></mc:Choice>\
         <mc:Fallback><w:pict/></mc:Fallback></mc:AlternateContent></w:r></w:p>";
    let bytes = package_with(body, |writer| {
        writer.relate(
            &part("word/document.xml"),
            rel::IMAGE,
            RelTarget::Part(part("word/media/a.png")),
        );
        writer.part(part("word/media/a.png"), None, Payload::new(vec![0]));
    });
    let decoded = read(&bytes).expect("reads");
    let paragraphs = paragraphs(&decoded.document.body);
    let [Inline::Image(image)] = paragraphs[0].inlines.as_slice() else {
        panic!("one picture, got {:?}", paragraphs[0].inlines);
    };
    assert_eq!(
        image.beside,
        Some(ambre_docx::floating::Beside {
            side: ambre_docx::floating::Side::Right,
            distance: ambre_core::PrintLength::new(8.5),
        })
    );
    assert!(
        decoded
            .report
            .entries()
            .iter()
            .all(|entry| entry.outcome == ambre_docx::Outcome::Carried),
        "{:?}",
        decoded.report
    );
}

/// `PROSE-IO-219`: Prose starts each section on a new page. A section Word
/// starts on the same page joins the one before. One it starts on an odd page
/// starts on the next. Each is reported. A change of sheet starts a new page
/// whatever the file says, as Word lays it out.
#[test]
fn a_section_of_another_start_is_named() {
    let settings = |kind: &str, sheet: &str| {
        format!("<w:sectPr><w:type w:val=\"{kind}\"/><w:pgSz {sheet}/></w:sectPr>")
    };
    let (upright, side) = (
        "w:w=\"11906\" w:h=\"16838\"",
        "w:w=\"16838\" w:h=\"11906\" w:orient=\"landscape\"",
    );
    let read_with = |kind: &str, sheet: &str| {
        let body = format!(
            "<w:p><w:pPr>{}</w:pPr><w:r><w:t>one</w:t></w:r></w:p>\
             <w:p><w:r><w:t>two</w:t></w:r></w:p>{}",
            settings("nextPage", upright),
            settings(kind, sheet)
        );
        let decoded = read(&package_with(&body, |_| {})).expect("reads");
        let named = decoded
            .report
            .count(WordConstruct::Section, Outcome::Approximated)
            .get();
        (
            decoded.document.sections.len(),
            decoded.document.body.len(),
            named,
        )
    };
    assert_eq!(read_with("nextPage", side), (1, 1, 0));
    assert_eq!(read_with("continuous", upright), (0, 2, 1));
    assert_eq!(read_with("continuous", side), (1, 1, 0));
    assert_eq!(read_with("oddPage", upright), (1, 1, 1));
}

/// `PROSE-IO-215`: a section that names no header draws the one of the
/// section before. A small file cannot ask for a large header in each section.
/// Past a bound, a section keeps the one before, and the report names it.
#[test]
fn the_bands_a_file_repeats_are_bounded() {
    let read_with = |sections: usize, bytes: usize| {
        let ends = |at: usize| match at % 3 {
            2 => "<w:sectPr/>".to_owned(),
            at => format!(
                "<w:sectPr><w:headerReference w:type=\"default\" r:id=\"rId{}\"/></w:sectPr>",
                at + 1
            ),
        };
        let mut body: String = (0..sections)
            .map(|at| format!("<w:p><w:pPr>{}</w:pPr></w:p>", ends(at)))
            .collect();
        body.push_str("<w:p/><w:sectPr/>");
        let bytes = package_with(&body, |writer| {
            for band in ["one", "two"] {
                let name = part(&format!("word/{band}.xml"));
                writer.relate(
                    &part("word/document.xml"),
                    rel::HEADER,
                    RelTarget::Part(name.clone()),
                );
                let text = band.repeat(bytes);
                let xml = format!(
                    "<w:hdr xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
                     <w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:hdr>"
                );
                writer.part(name, None, Payload::new(xml.into_bytes()));
            }
        });
        read(&bytes).expect("reads")
    };
    let small = read_with(3, 1);
    let shown: Vec<_> = small
        .document
        .sections
        .iter()
        .map(|section| section.header.is_some())
        .collect();
    assert_eq!(shown, [true, false, false], "{:?}", small.document);
    assert!(small.report.is_lossless(), "{:?}", small.report);

    let large = read_with(300, 100_000);
    let copies = large
        .document
        .sections
        .iter()
        .filter(|section| section.header.is_some())
        .count();
    assert!(copies < 20, "{copies} copies of the header");
    assert!(
        !large
            .report
            .count(WordConstruct::Section, Outcome::Approximated)
            .is_zero()
    );
}
