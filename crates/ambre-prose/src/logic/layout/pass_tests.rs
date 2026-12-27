use super::*;
use crate::message::FootnoteCall;
use ambre_core::id::{Footnote, Id};

#[test]
fn a_note_key_prints_its_text_by_length_alone() {
    let key = NoteKey {
        id: Id::<Footnote>::mint(),
        ordinal: Ordinal::<FootnoteCall>::FIRST,
        text: "private note".into(),
        marks: Vec::new(),
        style: None,
    };
    assert!(crate::logic::redact::tests::hides(&key, "private note"));
}

/// A document with one block per type the caller names, all at the root.
fn document_of(types: &[BlockType]) -> (LoroDoc, Vec<TreeID>) {
    let document = LoroDoc::new();
    let ids = types
        .iter()
        .filter_map(|kind| document::create_block(&document, None, *kind))
        .collect();
    (document, ids)
}

fn write_text(document: &LoroDoc, id: &TreeID, text: &str) {
    let body = document::get_block_text(document, id);
    let _ = body.insert(0, text);
}

fn ids_of(blocks: &[MeasuredBlock]) -> Vec<TreeID> {
    blocks.iter().map(|block| block.block_id).collect()
}

#[test]
fn the_walk_visits_the_tree_depth_first() {
    let document = LoroDoc::new();
    let Some(first) = document::create_block(&document, None, BlockType::Paragraph) else {
        return;
    };
    let nested = document::create_block(&document, Some(first), BlockType::ListItem);
    let deeper =
        nested.and_then(|id| document::create_block(&document, Some(id), BlockType::ListItem));
    let Some(second) = document::create_block(&document, None, BlockType::Paragraph) else {
        return;
    };
    let mut measurer = crate::logic::layout::measure::shipped_measurer();
    let roots = crate::logic::Roots::watch(&document);
    let measured = measure_document(&mut measurer, &document, &roots, Px::<Doc>::new(400.0));
    let mut expected = vec![first];
    expected.extend(nested);
    expected.extend(deeper);
    expected.push(second);
    assert_eq!(ids_of(&measured), expected);
}

#[test]
fn a_page_break_costs_nothing_and_a_rule_costs_one_pixel() {
    let (document, _) = document_of(&[BlockType::PageBreak, BlockType::HRule]);
    let mut measurer = crate::logic::layout::measure::shipped_measurer();
    let roots = crate::logic::Roots::watch(&document);
    let measured = measure_document(&mut measurer, &document, &roots, Px::<Doc>::new(400.0));
    assert_eq!(measured.len(), 2);
    assert_eq!(measured[0].height, Px::<Doc>::new(0.0));
    assert_eq!(measured[1].height, Px::<Doc>::new(RULE_HEIGHT.get()));
}

#[test]
fn an_image_that_declares_no_size_is_measured_on_what_it_carries() {
    let (document, _) = document_of(&[BlockType::Image]);
    let mut measurer = crate::logic::layout::measure::shipped_measurer();
    let roots = crate::logic::Roots::watch(&document);
    let measured = measure_document(&mut measurer, &document, &roots, Px::<Doc>::new(400.0));
    assert_eq!(measured.len(), 1);
    // Nothing here decodes the file, so an image with no display height
    // and no caption takes no room at all.
    assert_eq!(measured[0].height, Px::<Doc>::new(0.0));
    assert!(!measured[0].splittable());
}

#[test]
fn a_table_is_one_block_and_each_of_its_rows_is_a_break() {
    let document = LoroDoc::new();
    let Some(table) = document::create_block(&document, None, BlockType::Table) else {
        return;
    };
    for _ in 0..3 {
        let Some(row) = document::create_block(&document, Some(table), BlockType::TableRow) else {
            return;
        };
        let Some(cell) = document::create_block(&document, Some(row), BlockType::TableCell) else {
            return;
        };
        let Some(paragraph) = document::create_block(&document, Some(cell), BlockType::Paragraph)
        else {
            return;
        };
        write_text(&document, &paragraph, "a cell of one short line");
    }
    let mut measurer = crate::logic::layout::measure::shipped_measurer();
    let roots = crate::logic::Roots::watch(&document);
    let measured = measure_document(&mut measurer, &document, &roots, Px::<Doc>::new(400.0));
    // The rows and the cells are inside the table's own height, so the
    // walk emits the table and stops there.
    assert_eq!(ids_of(&measured), vec![table]);
    let Some(metrics) = measured[0].metrics.as_ref() else {
        return;
    };
    assert_eq!(metrics.line_count.get(), 3);
    assert_eq!(metrics.line_tops.len(), 4);
    assert!(metrics.text_height > Px::<Doc>::new(0.0));
}

/// `PROSE-168`: a row is not a line. A table may leave one row at the foot of
/// a page or at the head of the next, as Word lets it.
#[test]
fn a_table_may_leave_one_row_alone_on_a_page() {
    let document = LoroDoc::new();
    let Some(table) = document::create_block(&document, None, BlockType::Table) else {
        return;
    };
    for _ in 0..3 {
        let Some(row) = document::create_block(&document, Some(table), BlockType::TableRow) else {
            return;
        };
        let Some(cell) = document::create_block(&document, Some(row), BlockType::TableCell) else {
            return;
        };
        let Some(paragraph) = document::create_block(&document, Some(cell), BlockType::Paragraph)
        else {
            return;
        };
        write_text(&document, &paragraph, "a cell of one short line");
    }
    let mut measurer = crate::logic::layout::measure::shipped_measurer();
    let roots = crate::logic::Roots::watch(&document);
    let measured = measure_document(&mut measurer, &document, &roots, Px::<Doc>::new(400.0));
    assert_eq!(measured[0].lone_lines, LoneLines::Allowed);
}

#[test]
fn measuring_the_document_writes_nothing_to_it() {
    let (document, ids) = document_of(&[BlockType::Paragraph, BlockType::Heading]);
    for id in &ids {
        write_text(&document, id, "a line of text long enough to be shaped");
    }
    // Every document past its first operation carries its version in `meta`
    // (`PROSE-028`), and the reader of `meta` takes the root it holds.
    crate::logic::document::schema::stamp(&document);
    let before = format!("{:?}", document.get_deep_value());
    let mut measurer = crate::logic::layout::measure::shipped_measurer();
    let roots = crate::logic::Roots::watch(&document);
    let _ = lay_out(&mut measurer, &document, &roots);
    // `PROSE-079`: laying out reads, and reading never mints a container.
    assert_eq!(format!("{:?}", document.get_deep_value()), before);
}

#[test]
fn an_empty_document_lays_out_on_one_blank_page() {
    let document = LoroDoc::new();
    let before = format!("{:?}", document.get_deep_value());
    let mut measurer = crate::logic::layout::measure::shipped_measurer();
    let roots = crate::logic::Roots::watch(&document);
    let layout = lay_out(&mut measurer, &document, &roots);
    // A document with no register at all is the case a reader that mints
    // one would be caught by (`PROSE-079`).
    assert_eq!(format!("{:?}", document.get_deep_value()), before);
    assert_eq!(layout.page_count, Len::<crate::message::Page>::new(1));
    assert_eq!(
        layout
            .blocks_on_page(Pos::<crate::message::Page>::new(0))
            .count(),
        0
    );
    assert!(layout.page_width > Px::<Doc>::new(0.0));
    assert!(layout.body_height() > Px::<Doc>::new(0.0));
}

#[test]
fn a_manual_break_puts_what_follows_it_on_the_next_page() {
    let (document, ids) = document_of(&[
        BlockType::Paragraph,
        BlockType::PageBreak,
        BlockType::Paragraph,
    ]);
    for id in [&ids[0], &ids[2]] {
        write_text(&document, id, "a paragraph of one line");
    }
    let mut measurer = crate::logic::layout::measure::shipped_measurer();
    let roots = crate::logic::Roots::watch(&document);
    let layout = lay_out(&mut measurer, &document, &roots);
    assert_eq!(layout.page_count, Len::<crate::message::Page>::new(2));
    let Some(last) = layout.blocks.last() else {
        return;
    };
    assert_eq!(last.page_start, Pos::<crate::message::Page>::new(1));
    assert_eq!(
        layout
            .blocks_on_page(Pos::<crate::message::Page>::new(1))
            .count(),
        1
    );
}

#[test]
fn a_document_taller_than_a_page_takes_more_than_one() {
    let paragraphs = vec![BlockType::Paragraph; 60];
    let (document, ids) = document_of(&paragraphs);
    for id in &ids {
        write_text(&document, id, "a paragraph that takes a line of its own");
    }
    let mut measurer = crate::logic::layout::measure::shipped_measurer();
    let roots = crate::logic::Roots::watch(&document);
    let layout = lay_out(&mut measurer, &document, &roots);
    assert!(layout.page_count.get() > 1);
    // Every page the layout reports is one a reader can ask for
    // (`PROSE-011`).
    for page in layout.page_count.span() {
        let _ = layout.blocks_on_page(page).count();
    }
}

/// Run `work` on a thread whose call stack holds 1 MiB, far less than
/// one frame per level of the trees below needs.
fn on_small_stack<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(work)
        .expect("a thread")
        .join()
        .expect("no stack overflow")
}

/// Ten thousand blocks, each one the child of the block before, measure
/// and count on a small stack. The walk recursed once per level and
/// overflowed the stack of the Logic thread (`PROSE-140`, audit `P36`).
#[test]
fn a_chain_of_ten_thousand_nested_blocks_measures_on_a_small_stack() {
    let (measured, paragraphs) = on_small_stack(|| {
        let document = LoroDoc::new();
        let mut parent = None;
        for _ in 0..10_000 {
            parent = document::create_block(&document, parent, BlockType::Paragraph);
            if let Some(id) = &parent {
                write_text(&document, id, "a");
            }
        }
        let mut measurer = crate::logic::layout::measure::shipped_measurer();
        let roots = crate::logic::Roots::watch(&document);
        let measured = measure_document(&mut measurer, &document, &roots, Px::<Doc>::new(400.0));
        let count = crate::logic::document::count::compute_word_count(&document, &roots);
        (measured.len(), count.paragraphs)
    });
    assert_eq!(measured, 10_000);
    assert_eq!(paragraphs.get(), 10_000);
}

/// A table inside a cell breaks the nesting rules, and a peer may write
/// one anyway, two thousand deep. The outer table still measures on a
/// small stack, and each nested table measures as nothing (`PROSE-140`).
#[test]
fn tables_nested_in_cells_measure_on_a_small_stack() {
    let measured = on_small_stack(|| {
        let document = LoroDoc::new();
        let mut parent = None;
        for _ in 0..2_000 {
            let table = document::create_block(&document, parent, BlockType::Table);
            let row =
                table.and_then(|t| document::create_block(&document, Some(t), BlockType::TableRow));
            parent =
                row.and_then(|r| document::create_block(&document, Some(r), BlockType::TableCell));
        }
        let mut measurer = crate::logic::layout::measure::shipped_measurer();
        let roots = crate::logic::Roots::watch(&document);
        measure_document(&mut measurer, &document, &roots, Px::<Doc>::new(400.0)).len()
    });
    assert_eq!(measured, 1, "the outer table is one block of the flow");
}

/// `PROSE-UI-656`: a code block keeps the room of its name over its text, with
/// a language and with none.
#[test]
fn a_code_block_keeps_the_room_of_its_name() {
    let (document, ids) = document_of(&[BlockType::CodeBlock, BlockType::Paragraph]);
    let mut measurer = crate::logic::layout::measure::shipped_measurer();
    let roots = crate::logic::Roots::watch(&document);
    let measured = measure_document(&mut measurer, &document, &roots, Px::<Doc>::new(400.0));
    let code = measured
        .iter()
        .find(|b| b.block_id == ids[0])
        .expect("the code");
    assert_eq!(code.code, Some(crate::message::CodeName::Plain));
    assert!(code.space_before >= NAME_ROOM);
    let text = measured
        .iter()
        .find(|b| b.block_id == ids[1])
        .expect("the text");
    assert_eq!(text.code, None);
    assert!(text.space_before < NAME_ROOM);
}

/// `PROSE-UI-679`: a code block is laid out in the monospace face, where a
/// narrow letter takes the room of a wide one. A paragraph keeps the face of
/// the document.
#[test]
fn a_code_block_is_laid_out_in_the_monospace_face() {
    let (document, ids) = document_of(&[BlockType::CodeBlock, BlockType::Paragraph]);
    let roots = crate::logic::Roots::watch(&document);
    let defaults = crate::logic::document::read_defaults(&document, &roots);
    let tree = crate::logic::document::blocks(&document);
    let face =
        |id| EffectiveStyle::resolve(&defaults, &tree, id, ambre_core::Weight::Regular).font_family;
    assert_eq!(face(&ids[0]), ambre_core::FontFamily::Mono);
    assert_eq!(face(&ids[1]), defaults.font_family);
}
