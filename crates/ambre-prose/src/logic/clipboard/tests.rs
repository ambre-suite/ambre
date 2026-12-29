use super::payload::{MAGIC, Payload};
use crate::logic::ProseState;
use crate::logic::document;
use crate::logic::document::link::HREF_MAX;
use crate::logic::gestures;
use crate::logic::outcome::{ProseOutcome, block_id, tree_id};
use crate::logic::text::marked_runs;
use crate::message::{BlockId, BlockInit, ProseCommand, ProseEvent};
use crate::message::{
    BlockType, CodeLang, DocChar, HeadingLevel, ListStyle, MarkKey, OrderedStyle,
};
use crate::ui::tests::append;
use ambre_core::Validated;
use ambre_core::index::{Len, Pos, Span};
use ambre_prose_form::clip::{ClipBlock, ClipKind, ClipRun, ClipValue, FAMILY_MAX};
use loro::LoroValue;

#[test]
fn a_copied_run_prints_its_text_by_length_alone() {
    let run = ClipRun {
        text: "copied".into(),
        marks: vec![(MarkKey::from("ff"), ClipValue::Text("Family".into()))],
    };
    assert!(crate::logic::redact::tests::hides(&run, "copied"));
    assert!(crate::logic::redact::tests::hides(&run, "Family"));
}

fn copied(
    state: &mut ProseState,
    anchor: (BlockId, u32),
    focus: (BlockId, u32),
) -> (
    String,
    ambre_core::Payload<ambre_core::ClipboardBytes>,
    bool,
) {
    let (anchor, focus) = (
        (anchor.0, Pos::<DocChar>::new(anchor.1)),
        (focus.0, Pos::<DocChar>::new(focus.1)),
    );
    let outcome = state.handle_command(ProseCommand::CopyRange {
        ticket: ambre_bus::CopyTicket::FIRST,
        anchor,
        focus,
    });
    let wrote = outcome.update.is_some();
    let Some(ProseEvent::Clipboard { text, payload, .. }) = outcome.display.into_iter().next()
    else {
        panic!("a copy answers with the clipboard");
    };
    (text, payload, wrote)
}

fn document() -> (ProseState, BlockId) {
    let state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    let first = state.root_blocks()[0];
    (state, first)
}

/// `PROSE-UI-040`, `PROSE-UI-108`, `PROSE-UI-109`: a copy covers the whole
/// selection, however many blocks it spans, and writes nothing.
#[test]
fn a_copy_covers_the_whole_selection_and_writes_nothing() {
    let (mut state, _) = document();
    let blocks: Vec<BlockId> = (0..200)
        .map(|n| append(&mut state, BlockInit::Paragraph, &format!("line {n}")))
        .collect();
    let (first, last) = (blocks[0], blocks[199]);
    let (text, _, wrote) = copied(&mut state, (first, 0), (last, 8));
    let lines: Vec<&str> = text.split('\n').collect();
    assert_eq!(lines.len(), 200);
    assert_eq!(lines[0], "line 0");
    assert_eq!(lines[199], "line 199");
    assert!(!wrote, "a copy writes nothing");
}

/// `PROSE-UI-107`: a paste of this application's bytes keeps the block
/// types and the formatting marks, and anchors stay behind.
#[test]
fn a_rich_paste_keeps_types_and_marks() {
    let (mut state, _) = document();
    let heading = append(
        &mut state,
        BlockInit::Heading {
            level: HeadingLevel::H2,
        },
        "Title",
    );
    let bold = append(&mut state, BlockInit::Paragraph, "bold text");
    state.handle_command(gestures::mark(
        bold,
        Span::<DocChar>::from_usize_range(0..4),
        "b".into(),
        None,
    ));
    let item = append(
        &mut state,
        BlockInit::ListItem {
            style: ListStyle::Bullet,
        },
        "item",
    );
    let (text, payload, _) = copied(&mut state, (heading, 0), (item, 4));
    let target = append(&mut state, BlockInit::Paragraph, "");
    state.handle_converted(ProseCommand::Paste {
        at: (target, Pos::<DocChar>::ZERO),
        over: None,
        text,
        html: None,
        payload: Some(payload),
        held: crate::message::HeldMarks::default(),
    });
    let roots = state.root_blocks();
    let pasted = &roots[roots.len() - 3..];
    assert_eq!(state.text_of(&pasted[0]).as_deref(), Some("Title"));
    assert_eq!(state.text_of(&pasted[1]).as_deref(), Some("bold text"));
    assert_eq!(state.text_of(&pasted[2]).as_deref(), Some("item"));
    assert_eq!(state.block_type_of(&pasted[1]), Some(BlockType::Paragraph));
    assert_eq!(state.block_type_of(&pasted[2]), Some(BlockType::ListItem));
    assert!(format!("{:?}", state.marks_of(&pasted[1])).contains("\"b\""));
}

/// A run of one character that carries one mark, as a crafted payload
/// spells it.
fn run(key: &str, value: ClipValue) -> ClipRun {
    ClipRun {
        text: "x".to_owned(),
        marks: vec![(MarkKey::from(key), value)],
    }
}

fn text(raw: &str) -> ClipValue {
    ClipValue::Text(raw.to_owned())
}

/// The marks a paste of `runs`, built by hand, writes into a new document.
fn pasted_marks(runs: Vec<ClipRun>) -> Vec<(String, LoroValue)> {
    let (mut state, first) = document();
    let len = runs.len();
    let payload = Payload {
        magic: MAGIC,
        blocks: vec![ClipBlock {
            kind: ClipKind::Paragraph,
            runs,
        }],
    };
    let bytes = postcard::to_allocvec(&payload).expect("a payload encodes");
    state.handle_converted(ProseCommand::Paste {
        at: (first, Pos::<DocChar>::ZERO),
        over: None,
        text: "x".repeat(len),
        html: None,
        payload: Some(ambre_core::Payload::<ambre_core::ClipboardBytes>::new(
            bytes,
        )),
        held: crate::message::HeldMarks::default(),
    });
    assert_eq!(state.text_of(&first), Some("x".repeat(len)));
    let body = state.body_of(&tree_id(first)).expect("the paragraph");
    let span = Span::<DocChar>::new(
        Pos::<DocChar>::ZERO,
        Len::<DocChar>::of(body.len_unicode()).as_end(),
    );
    marked_runs(&body, span)
        .into_iter()
        .flat_map(|run| run.marks)
        .map(|(key, value)| (key.as_str().to_owned(), value))
        .collect()
}

/// A copy keeps the bytes every earlier build wrote: the magic `APR1`,
/// then the blocks. A payload an earlier build put on the clipboard
/// pastes, and one this build writes reads the same there.
#[test]
fn a_payload_keeps_its_bytes() {
    let payload = Payload {
        magic: MAGIC,
        blocks: vec![ClipBlock {
            kind: ClipKind::Paragraph,
            runs: vec![run("b", text(""))],
        }],
    };
    let earlier = [
        0x41, 0x50, 0x52, 0x31, 0x01, 0x00, 0x01, 0x01, 0x78, 0x01, 0x01, 0x62, 0x03, 0x00,
    ];
    let bytes = postcard::to_allocvec(&payload).expect("a payload encodes");
    assert_eq!(bytes, earlier);
    assert_eq!(
        postcard::from_bytes::<Payload>(&earlier).ok(),
        Some(payload)
    );
}

/// `PROSE-UI-234`: a crafted payload writes only the formatting marks a
/// typed mark may carry. A colour or a flag value the grammar refuses is
/// dropped, and so is an anchor and a value of no mark shape. A size past
/// the cap lands at the cap (`CANVAS-088`).
#[test]
fn a_crafted_payload_writes_only_the_marks_a_typed_mark_may() {
    let written = pasted_marks(vec![
        run("fg", text("red")),
        run("fs", text("9999")),
        run("b", text("yes")),
        run("cm:x", text("a-thread")),
        run("zz", text("")),
        run("fg", ClipValue::Int(5)),
        run("bg", text("#FFFF00")),
        run("i", text("")),
    ]);
    assert_eq!(
        written,
        vec![
            ("fs".to_owned(), LoroValue::from("1638")),
            ("bg".to_owned(), LoroValue::from("#ffff00")),
            ("i".to_owned(), LoroValue::from("")),
        ]
    );
}

/// `PROSE-UI-234`: a pasted link passes the check an HTML paste makes. A target that runs, or one longer than a paste keeps,
/// never lands, so no export writes it.
#[test]
fn a_crafted_link_lands_only_when_a_reader_may_follow_it() {
    let long = format!(
        "https://example.org/{}",
        "a".repeat(HREF_MAX.saturating_len().to_usize())
    );
    let written = pasted_marks(vec![
        run("a", text("javascript:alert(1)")),
        run("a", text("data:text/html,<script>alert(1)</script>")),
        run("a", text(&long)),
        run("a", text("https://example.org/page")),
    ]);
    assert_eq!(
        written,
        vec![("a".to_owned(), LoroValue::from("https://example.org/page"))]
    );
}

/// `PROSE-UI-234`: a pasted family name is capped as an HTML paste caps
/// it, so a crafted payload cannot write a name of any length.
#[test]
fn a_crafted_family_name_lands_only_within_the_cap() {
    let written = pasted_marks(vec![
        run("ff", text(&"A".repeat(100_000))),
        run("ff", text("Georgia")),
    ]);
    assert_eq!(written, vec![("ff".to_owned(), LoroValue::from("Georgia"))]);
}

/// `PROSE-UI-234`: a key lands only when it is a formatting root exactly,
/// as a copy writes it. A root with a suffix is no key of the registry.
#[test]
fn a_crafted_key_lands_only_when_it_names_a_root_exactly() {
    let written = pasted_marks(vec![
        run("b:zz", text("")),
        run("fg:x", text("#ff0000")),
        run("s", text("")),
    ]);
    assert_eq!(written, vec![("s".to_owned(), LoroValue::from(""))]);
}

/// `PROSE-UI-234`: a flag set by a boolean lands in the one spelling of
/// "present", and a flag cleared by one does not land.
#[test]
fn a_crafted_flag_lands_as_present_or_not_at_all() {
    let written = pasted_marks(vec![
        run("u", ClipValue::Bool(false)),
        run("i", ClipValue::Bool(true)),
    ]);
    assert_eq!(written, vec![("i".to_owned(), LoroValue::from(""))]);
}

/// `PROSE-UI-107`: a typed ordinal style and code language keep the bytes
/// a payload of a bare code and a bare string wrote.
#[test]
fn a_typed_kind_keeps_its_payload_bytes() {
    let bytes = |kind: &ClipKind| postcard::to_allocvec(kind).expect("a kind encodes");
    assert_eq!(bytes(&ClipKind::Ordered(OrderedStyle::LowerRoman)), [3, 3]);
    assert_eq!(bytes(&ClipKind::Code(None)), [5, 0]);
    assert_eq!(
        bytes(&ClipKind::Code(Validated::<CodeLang>::parse("rs").ok())),
        [5, 2, b'r', b's']
    );
    assert!(postcard::from_bytes::<ClipKind>(&[3, 9]).is_err());
    assert_eq!(
        postcard::from_bytes::<ClipKind>(&[5, 0]).ok(),
        Some(ClipKind::Code(None))
    );
}

/// `PROSE-UI-042`: bytes this application did not write paste as their
/// plain text, one paragraph per line.
#[test]
fn foreign_bytes_paste_as_plain_text() {
    let (mut state, first) = document();
    state.handle_converted(ProseCommand::Paste {
        at: (first, Pos::<DocChar>::ZERO),
        over: None,
        text: "one\ntwo".to_owned(),
        html: None,
        payload: Some(ambre_core::Payload::<ambre_core::ClipboardBytes>::new(
            b"not a payload".to_vec(),
        )),
        held: crate::message::HeldMarks::default(),
    });
    let roots = state.root_blocks();
    assert_eq!(state.text_of(&roots[0]).as_deref(), Some("one"));
    assert_eq!(state.text_of(&roots[1]).as_deref(), Some("two"));
}

/// `PROSE-UI-112`: a paste in the middle of a paragraph splits it around
/// the pasted blocks and leaves its neighbours alone.
#[test]
fn a_paste_mid_paragraph_leaves_the_neighbours_alone() {
    let (mut state, _) = document();
    let before = append(&mut state, BlockInit::Paragraph, "before");
    let middle = append(&mut state, BlockInit::Paragraph, "headtail");
    let after = append(&mut state, BlockInit::Paragraph, "after");
    let outcome = state.handle_converted(ProseCommand::Paste {
        at: (middle, Pos::<DocChar>::new(4)),
        over: None,
        text: "A\nB".to_owned(),
        html: None,
        payload: None,
        held: crate::message::HeldMarks::default(),
    });
    assert!(outcome.update.is_some());
    let roots = state.root_blocks();
    let at = roots
        .iter()
        .position(|b| *b == middle)
        .expect("the paragraph stays");
    assert_eq!(state.text_of(&before).as_deref(), Some("before"));
    assert_eq!(state.text_of(&roots[at]).as_deref(), Some("headA"));
    assert_eq!(state.text_of(&roots[at + 1]).as_deref(), Some("Btail"));
    assert_eq!(roots[at + 2], after);
    assert_eq!(state.text_of(&after).as_deref(), Some("after"));
}

fn clipboard(state: &mut ProseState, anchor: (BlockId, u32), focus: (BlockId, u32)) -> ProseEvent {
    let (anchor, focus) = (
        (anchor.0, Pos::<DocChar>::new(anchor.1)),
        (focus.0, Pos::<DocChar>::new(focus.1)),
    );
    let outcome = state.handle_command(ProseCommand::CopyRange {
        ticket: ambre_bus::CopyTicket::FIRST,
        anchor,
        focus,
    });
    outcome.display.into_iter().next().expect("a copy answers")
}

/// The text, the type and the marks of each root block past `from`.
fn shape(state: &ProseState, from: usize) -> Vec<(String, Option<BlockType>, String)> {
    state.root_blocks()[from..]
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

/// `PROSE-UI-219`, `PROSE-UI-222`: the HTML half of a copy, pasted alone,
/// lands as the rich half does: the same blocks, types and marks.
#[test]
fn the_html_half_alone_pastes_what_the_rich_half_does() {
    let (mut state, _) = document();
    let heading = append(
        &mut state,
        BlockInit::Heading {
            level: HeadingLevel::H2,
        },
        "Title",
    );
    let body = append(&mut state, BlockInit::Paragraph, "bold and red and linked");
    for (range, key, value) in [
        ((0, 4), "b", None),
        ((9, 12), "fg", Some("#ff0000")),
        ((17, 23), "a", Some("https://example.com/?a=1&b=2")),
    ] {
        state.handle_command(gestures::mark(
            body,
            Span::<DocChar>::new(Pos::<DocChar>::new(range.0), Pos::<DocChar>::new(range.1)),
            key.into(),
            value.map(crate::logic::document::mark::test_value),
        ));
    }
    append(
        &mut state,
        BlockInit::ListItem {
            style: ListStyle::Ordered(OrderedStyle::UpperRoman),
        },
        "item",
    );
    let code = append(
        &mut state,
        BlockInit::CodeBlock {
            lang: ambre_core::Validated::<crate::message::CodeLang>::parse("rust").ok(),
        },
        "a < b && c",
    );
    let ProseEvent::Clipboard {
        ticket: _,
        text,
        html,
        payload,
    } = clipboard(&mut state, (heading, 0), (code, 10))
    else {
        panic!("a copy answers with the clipboard");
    };
    let count = state.root_blocks().len();
    let rich = append(&mut state, BlockInit::Paragraph, "");
    state.handle_converted(ProseCommand::Paste {
        at: (rich, Pos::<DocChar>::ZERO),
        over: None,
        text: text.clone(),
        html: None,
        payload: Some(payload),
        held: crate::message::HeldMarks::default(),
    });
    let middle = state.root_blocks().len();
    let from_html = append(&mut state, BlockInit::Paragraph, "");
    state.handle_converted(ProseCommand::Paste {
        at: (from_html, Pos::<DocChar>::ZERO),
        over: None,
        text,
        html: Some(html),
        payload: None,
        held: crate::message::HeldMarks::default(),
    });
    let original = shape(&state, count - 4);
    assert_eq!(shape(&state, count)[..4], original[..4]);
    assert_eq!(shape(&state, middle)[..4], original[..4]);
}

/// `PROSE-UI-235`: a peer writes mark values straight into the document,
/// unchecked. The HTML half writes no target a paste would refuse, and no
/// colour or size outside its canonical spelling; the text stays.
#[test]
fn a_peer_mark_value_reaches_the_html_half_only_when_safe() {
    let (mut state, _) = document();
    let block = append(&mut state, BlockInit::Paragraph, "link ink mark size");
    let body =
        crate::logic::document::get_block_text(&state.doc, &crate::logic::outcome::tree_id(block));
    let long = format!(
        "https://example.org/{}",
        "a".repeat(HREF_MAX.saturating_len().to_usize())
    );
    let family = "A".repeat(FAMILY_MAX.saturating_len().to_usize() + 1);
    for (range, key, value) in [
        (0..4, "ff", family.as_str()),
        (0..4, "a", "javascript:alert(1)"),
        (5..8, "a", long.as_str()),
        (5..8, "fg", "red;background:url(https://evil/beacon)"),
        (9..13, "bg", "#00ff00\"><img src=x>"),
        (14..18, "fs", "12pt;background:url(https://evil/beacon)"),
    ] {
        body.mark(range, key, value).expect("the peer's mark lands");
    }
    state.doc.commit();
    let ProseEvent::Clipboard { text, html, .. } = clipboard(&mut state, (block, 0), (block, 18))
    else {
        panic!("a copy answers with the clipboard");
    };
    assert_eq!(text, "link ink mark size");
    assert!(html.contains("link ink mark size"), "{html}");
    for unsafe_part in ["href", "url(", "javascript", "<img", "style"] {
        assert!(!html.contains(unsafe_part), "{unsafe_part} in {html}");
    }
}

/// `PROSE-UI-235`: a valid peer value is written in its canonical
/// spelling.
#[test]
fn a_peer_mark_value_is_written_canonical() {
    let (mut state, _) = document();
    let block = append(&mut state, BlockInit::Paragraph, "link ink");
    let body =
        crate::logic::document::get_block_text(&state.doc, &crate::logic::outcome::tree_id(block));
    for (range, key, value) in [
        (0..4, "a", "HTTPS://example.org/"),
        (5..8, "fg", "#FF0000"),
        (5..8, "fs", "12.0"),
    ] {
        body.mark(range, key, value).expect("the peer's mark lands");
    }
    state.doc.commit();
    let ProseEvent::Clipboard { html, .. } = clipboard(&mut state, (block, 0), (block, 8)) else {
        panic!("a copy answers with the clipboard");
    };
    assert!(
        html.contains("<a href=\"HTTPS://example.org/\">link</a>"),
        "{html}"
    );
    assert!(
        html.contains("<span style=\"color:#ff0000;font-size:12pt;\">ink</span>"),
        "{html}"
    );
}

/// `PROSE-UI-042`: the richest half wins. This application's bytes beat
/// the HTML, the HTML beats the text, and HTML that reads as no block
/// leaves the text to land.
#[test]
fn the_richest_half_the_clipboard_holds_wins() {
    let (mut state, first) = document();
    state.handle_command(ProseCommand::InsertText {
        block_id: first,
        pos: Pos::<DocChar>::ZERO,
        text: "own".to_owned(),
    });
    let ProseEvent::Clipboard { payload, .. } = clipboard(&mut state, (first, 0), (first, 3))
    else {
        panic!("a copy answers with the clipboard");
    };
    let paste = |state: &mut ProseState,
                 html: Option<&str>,
                 payload: Option<ambre_core::Payload<ambre_core::ClipboardBytes>>| {
        let target = append(state, BlockInit::Paragraph, "");
        state.handle_converted(ProseCommand::Paste {
            at: (target, Pos::<DocChar>::ZERO),
            over: None,
            text: "plain".to_owned(),
            html: html.map(str::to_owned),
            payload,
            held: crate::message::HeldMarks::default(),
        });
        state.text_of(&target).unwrap_or_default()
    };
    assert_eq!(paste(&mut state, Some("<p>html</p>"), Some(payload)), "own");
    assert_eq!(
        paste(
            &mut state,
            Some("<p>html</p>"),
            Some(ambre_core::Payload::<ambre_core::ClipboardBytes>::new(
                b"foreign".to_vec()
            ))
        ),
        "html"
    );
    assert_eq!(paste(&mut state, Some("<script>x</script>"), None), "plain");
    let deep = format!("{}x", "<div>".repeat(10_000));
    assert_eq!(paste(&mut state, Some(&deep), None), "plain");
}

/// One root block as golden text: its type and attributes on one line.
/// Each run follows on its own line, its text escaped to ASCII and its
/// marks sorted.
fn golden_block(state: &ProseState, block: &BlockId) -> String {
    let mut kind = match state.block_type_of(block) {
        Some(kind) => format!("{kind:?}"),
        None => "?".to_owned(),
    };
    if let Some(level) = state.heading_level_of(block) {
        kind.push_str(&format!(" level={level}"));
    }
    if let Some(style) = state.list_style_of(block) {
        kind.push_str(&format!(" list={style:?}"));
    }
    if let Some(lang) = state.code_lang_of(block) {
        kind.push_str(&format!(" lang={}", lang.as_str()));
    }
    let mut out = kind;
    if state.block_type_of(block) == Some(BlockType::Table) {
        let table = tree_id(*block);
        let tree = document::blocks(state.document());
        for row in state.grid_of(&table).expect("a table").cells {
            let cells: Vec<String> = row
                .iter()
                .map(|cell| {
                    document::children_of(&tree, Some(*cell))
                        .iter()
                        .map(|child| {
                            let text = state.text_of(&block_id(*child)).unwrap_or_default();
                            format!("\"{}\"", text.escape_default())
                        })
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .collect();
            out.push_str(&format!("\n  | {} |", cells.join(" | ")));
        }
        for (_, rect) in state.merged_rects(&table) {
            out.push_str(&format!(
                "\n  merged {},{} to {},{}",
                rect.top_left.row.get(),
                rect.top_left.col.get(),
                rect.bottom_right.row.get(),
                rect.bottom_right.col.get()
            ));
        }
        return out;
    }
    let Some(LoroValue::List(runs)) = state.marks_of(block) else {
        return out;
    };
    for run in runs.iter() {
        let LoroValue::Map(fields) = run else {
            continue;
        };
        let text = match fields.get("insert") {
            Some(LoroValue::String(text)) => text.to_string(),
            _ => String::new(),
        };
        out.push_str(&format!("\n  \"{}\"", text.escape_default()));
        if let Some(LoroValue::Map(marks)) = fields.get("attributes") {
            let mut marks: Vec<String> = marks
                .iter()
                .map(|(key, value)| match value {
                    LoroValue::String(value) if value.is_empty() => key.to_string(),
                    LoroValue::String(value) => {
                        format!("{key}={}", value.escape_default())
                    }
                    other => format!("{key}={other:?}"),
                })
                .collect();
            marks.sort();
            for mark in marks {
                out.push(' ');
                out.push_str(&mark);
            }
        }
    }
    out
}

/// `PROSE-UI-219`, `PROSE-UI-224`: each HTML fixture lands as the golden
/// file beside it says. The paste command writes it into an empty
/// document, and every block, attribute, run and mark value is compared.
///
/// The golden is text a reviewer reads, not a document: a failure names
/// the line that moved. `AMBRE_BLESS=1` rewrites the goldens from what the
/// paste produced, and the diff is then the review.
#[test]
fn each_html_fixture_pastes_as_its_golden_says() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/logic/clipboard/fixtures");
    let bless = std::env::var_os("AMBRE_BLESS").is_some();
    let mut failures = Vec::new();
    for name in ["word", "google-docs", "web-page", "pdfjs"] {
        let html = std::fs::read_to_string(dir.join(format!("{name}.html")))
            .expect("the fixture is committed");
        let (mut state, first) = document();
        state.handle_converted(ProseCommand::Paste {
            at: (first, Pos::<DocChar>::ZERO),
            over: None,
            text: String::new(),
            html: Some(html),
            payload: None,
            held: crate::message::HeldMarks::default(),
        });
        let mut got: String = state
            .root_blocks()
            .iter()
            .map(|block| golden_block(&state, block))
            .collect::<Vec<_>>()
            .join("\n");
        got.push('\n');
        let path = dir.join(format!("{name}.expected"));
        if bless {
            std::fs::write(&path, &got).expect("the golden is written");
            continue;
        }
        let want = std::fs::read_to_string(&path).unwrap_or_default();
        if want != got {
            failures.push(format!("== {name}.expected\n-- want\n{want}-- got\n{got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Paste `html` at `at`, the HTML half alone.
fn paste_html(state: &mut ProseState, at: (BlockId, u32), html: &str) -> ProseOutcome {
    state.handle_converted(ProseCommand::Paste {
        at: (at.0, Pos::<DocChar>::new(at.1)),
        over: None,
        text: String::new(),
        html: Some(html.to_owned()),
        payload: None,
        held: crate::message::HeldMarks::default(),
    })
}

/// Every root block, a table drawn as its rows, as the golden draws it.
fn drawn(state: &ProseState) -> Vec<String> {
    state
        .root_blocks()
        .iter()
        .map(|block| golden_block(state, block))
        .collect()
}

const MERGED_TABLE: &str = concat!(
    "<table><tr><th colspan=\"2\">Region</th><th>Q1</th></tr>",
    "<tr><td rowspan=\"2\">North</td><td>a</td><td><b>12</b></td></tr>",
    "<tr><td>b</td><td><ul><li>one</li><li>two</li></ul></td></tr></table>",
);

/// `PROSE-UI-225`: a pasted table lands as a table of its grid, each
/// cell with its blocks and marks, each merged cell as one region. A
/// paragraph follows it, where the caret lands, and one undo takes the
/// whole paste back.
#[test]
fn an_html_table_pastes_as_a_table_with_its_merged_cells() {
    let (mut state, first) = document();
    let outcome = paste_html(&mut state, (first, 0), MERGED_TABLE);
    assert_eq!(
        drawn(&state),
        [
            concat!(
                "Table\n",
                "  | \"Region\" | \"\" | \"Q1\" |\n",
                "  | \"North\" | \"a\" | \"12\" |\n",
                "  | \"\" | \"b\" | \"one\" \"two\" |\n",
                "  merged 0,0 to 0,1\n",
                "  merged 1,0 to 2,0",
            ),
            "Paragraph",
        ]
    );
    let roots = state.root_blocks();
    assert!(outcome.display.contains(&ProseEvent::CaretPlaced {
        block: roots[1],
        offset: Pos::<DocChar>::ZERO,
    }));
    let table = tree_id(roots[0]);
    let tree = document::blocks(state.document());
    let grid = state.grid_of(&table).expect("a table");
    let cell = |row: usize, col: usize| document::children_of(&tree, Some(grid.cells[row][col]));
    let bold = block_id(cell(1, 2)[0]);
    assert!(format!("{:?}", state.marks_of(&bold)).contains("\"b\""));
    let list = cell(2, 2);
    assert_eq!(
        state.block_type_of(&block_id(list[1])),
        Some(BlockType::ListItem)
    );
    state.handle_command(ProseCommand::Undo);
    assert_eq!(drawn(&state), ["Paragraph"]);
}

/// `PROSE-UI-225`: a table pasted inside a paragraph splits it. The text
/// before the caret joins the first pasted block, and the text after it
/// joins the last one.
#[test]
fn a_table_pasted_inside_a_paragraph_splits_it() {
    let (mut state, _) = document();
    let target = append(&mut state, BlockInit::Paragraph, "headtail");
    paste_html(
        &mut state,
        (target, 4),
        "<p>x</p><table><tr><td>1</td><td>2</td></tr></table><p>y</p>",
    );
    let drawn = drawn(&state);
    assert_eq!(
        drawn[drawn.len() - 3..],
        [
            "Paragraph\n  \"headx\"",
            "Table\n  | \"1\" | \"2\" |",
            "Paragraph\n  \"ytail\""
        ]
    );
}

/// `PROSE-UI-225`: a table pasted at the start of a paragraph lands
/// before it, and the paragraph keeps its text.
#[test]
fn a_table_pasted_at_the_start_of_a_paragraph_lands_before_it() {
    let (mut state, _) = document();
    let target = append(&mut state, BlockInit::Paragraph, "kept");
    paste_html(
        &mut state,
        (target, 0),
        "<table><tr><td>1</td></tr></table>",
    );
    let drawn = drawn(&state);
    assert_eq!(
        drawn[drawn.len() - 2..],
        ["Table\n  | \"1\" |", "Paragraph\n  \"kept\""]
    );
}

/// `PROSE-UI-240`: a table pasted inside a table cell, where no table
/// may sit, lands as one paragraph per cell.
#[test]
fn a_table_pasted_inside_a_cell_lands_as_its_cells() {
    let (mut state, table) =
        crate::logic::tables::tests::document_with_table(ambre_core::PeerId::new(1), 1, 1);
    let cell = crate::logic::tables::tests::cell_at(&state, table, 0, 0);
    let paragraph = crate::logic::tables::tests::first_block_of(&state, cell);
    paste_html(
        &mut state,
        (block_id(paragraph), 0),
        "<table><tr><td>a</td><td>b</td></tr></table>",
    );
    let tree = document::blocks(state.document());
    let texts: Vec<String> = document::children_of(&tree, Some(cell))
        .iter()
        .map(|child| state.text_of(&block_id(*child)).unwrap_or_default())
        .collect();
    assert_eq!(texts, ["a", "b"]);
    assert_eq!(
        state
            .root_blocks()
            .iter()
            .filter(|block| state.block_type_of(block) == Some(BlockType::Table))
            .count(),
        1
    );
}

/// `CHROME-184`: a paste over a selection that writes nothing
/// takes the deletion back. The selected text stands, and both sides of
/// the history stand as they did before the paste.
#[test]
fn a_paste_over_a_selection_that_writes_nothing_leaves_the_selection() {
    let (mut state, _) = document();
    let block = append(&mut state, BlockInit::Paragraph, "hello world");
    state.handle_command(ProseCommand::InsertText {
        block_id: block,
        pos: Pos::<DocChar>::new(11),
        text: "!".into(),
    });
    let _ = state.handle_command(ProseCommand::Undo);
    let empty = postcard::to_allocvec(&Payload {
        magic: MAGIC,
        blocks: Vec::new(),
    })
    .expect("an empty payload encodes");
    let outcome = state.handle_command(ProseCommand::Paste {
        at: (block, Pos::<DocChar>::ZERO),
        over: Some((block, Pos::<DocChar>::new(5))),
        text: String::new(),
        html: None,
        payload: Some(ambre_core::Payload::new(empty)),
        held: crate::message::HeldMarks::default(),
    });
    assert_eq!(state.text_of(&block).as_deref(), Some("hello world"));
    assert!(
        outcome.update.is_some(),
        "the deletion and its inverse leave as a delta"
    );
    let _ = state.handle_command(ProseCommand::Redo);
    assert_eq!(
        state.text_of(&block).as_deref(),
        Some("hello world!"),
        "the redo side stands"
    );
    let _ = state.handle_command(ProseCommand::Undo);
    assert_eq!(
        state.text_of(&block).as_deref(),
        Some("hello world"),
        "the undo side stands"
    );
}

/// A new document, its Body giving the space of each paragraph.
fn new_document() -> (ProseState, BlockId) {
    let (mut state, first) = document();
    state.handle_command(ProseCommand::SeedNewDocument);
    (state, first)
}

/// The space `block` stores and the space it shows, in points.
fn space_of(state: &ProseState, block: BlockId) -> (Option<f32>, Option<f32>) {
    (
        state
            .paragraph_style_of(&block)
            .space_after
            .map(ambre_core::PrintLength::get),
        state
            .space_shown(&tree_id(block), &state.sheet())
            .map(ambre_core::PrintLength::get),
    )
}

/// `PROSE-UI-285`: a pasted paragraph takes the space of the document that
/// receives it. The clipboard carries none, so a document whose Body gives
/// none shows none.
#[test]
fn a_pasted_paragraph_takes_the_space_of_its_new_document() {
    let (mut source, _) = new_document();
    let one = append(&mut source, BlockInit::Paragraph, "one");
    let two = append(&mut source, BlockInit::Paragraph, "two");
    let (text, payload, _) = copied(&mut source, (one, 0), (two, 3));
    for ((mut state, _), wanted) in [
        (new_document(), (None, Some(9.0))),
        (document(), (None, None)),
    ] {
        let target = append(&mut state, BlockInit::Paragraph, "");
        state.handle_converted(ProseCommand::Paste {
            at: (target, Pos::<DocChar>::ZERO),
            over: None,
            text: text.clone(),
            html: None,
            payload: Some(payload.clone()),
            held: crate::message::HeldMarks::default(),
        });
        let roots = state.root_blocks();
        for block in &roots[roots.len() - 2..] {
            assert_eq!(space_of(&state, *block), wanted);
        }
    }
}

/// `PROSE-UI-738`: each paragraph and list item of a pasted table stands
/// tight, the second of a cell as the first.
#[test]
fn a_table_pasted_in_a_new_document_stands_tight() {
    let (mut state, first) = new_document();
    paste_html(
        &mut state,
        (first, 0),
        "<table><tr><td><p>a</p><p>b</p><ul><li>c</li></ul></td></tr></table>",
    );
    let tree = document::blocks(&state.doc);
    let mut seen = Vec::new();
    for id in document::flow(&tree) {
        let block = block_id(id);
        let text = state.text_of(&block).unwrap_or_default();
        if ["a", "b", "c"].contains(&text.as_str()) {
            seen.push((text, space_of(&state, block).1));
        }
    }
    let tight = |text: &str| (text.to_owned(), Some(0.0));
    assert_eq!(seen, [tight("a"), tight("b"), tight("c")]);
}
