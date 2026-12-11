use super::*;
use ambre_docx::model::Comment;

fn comment(id: u32, parent: Option<u32>) -> Comment {
    Comment {
        id: WordId::new(id),
        author: String::new(),
        date: None,
        paragraphs: Vec::new(),
        parent: parent.map(WordId::new),
        state: CommentState::Open,
    }
}

fn text(text: &str) -> Inline {
    Inline::Run(Run {
        text: text.to_owned(),
        ..Run::default()
    })
}

/// `W304`: thousands of threads are opened and never closed. Each run
/// holds at most the bound of open threads, and the report names the
/// starts past it.
#[test]
fn threads_left_open_are_bounded_per_run() {
    let threads: u32 = 2_000;
    let mut inlines: Vec<Inline> = (0..threads)
        .map(|id| Inline::CommentStart(WordId::new(id)))
        .collect();
    inlines.extend((0..2_000).map(|_| text("a")));
    let document = WordDocument {
        body: vec![Block::Paragraph(Paragraph {
            inlines,
            ..Paragraph::default()
        })],
        comments: (0..threads).map(|id| comment(id, None)).collect(),
        ..WordDocument::default()
    };
    let (ir, report) = read_document(&document, &WordReport::default(), &Zone::utc());
    let bound = usize::try_from(MAX_OPEN_THREADS.get()).expect("fits");
    let Some(IrBlock::Paragraph { runs, .. }) = ir.blocks.first() else {
        panic!("a paragraph");
    };
    assert!(!runs.is_empty());
    assert!(runs.iter().all(|run| run.comments.len() <= bound));
    assert_eq!(
        report
            .count(
                FormConstruct::Feature(UnsupportedFeature::Comment),
                FormOutcome::Approximated
            )
            .get(),
        threads - MAX_OPEN_THREADS.get()
    );
}

/// `W305`: a chain of replies, each the child of the one before, joins
/// one thread, each comment climbed once.
#[test]
fn a_long_chain_of_replies_joins_one_thread() {
    let length: u32 = 100_000;
    let document = WordDocument {
        comments: (0..length)
            .map(|id| comment(id, id.checked_sub(1)))
            .collect(),
        ..WordDocument::default()
    };
    let (ir, _) = read_document(&document, &WordReport::default(), &Zone::utc());
    assert_eq!(ir.comments.len(), 1);
    assert_eq!(
        ir.comments.first().map(|thread| thread.replies.len()),
        Some(usize::try_from(length).expect("fits"))
    );
}

/// A loop of parents still ends, and opens one thread.
#[test]
fn a_loop_of_parents_opens_one_thread() {
    let document = WordDocument {
        comments: vec![
            comment(0, Some(2)),
            comment(1, Some(0)),
            comment(2, Some(1)),
        ],
        ..WordDocument::default()
    };
    let (ir, _) = read_document(&document, &WordReport::default(), &Zone::utc());
    assert_eq!(ir.comments.len(), 1);
}
