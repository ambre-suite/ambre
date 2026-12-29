use super::*;
use crate::logic::ProseState;
use crate::logic::document::PageFormat;
use crate::logic::layout::pass::{PageLayout, lay_out};
use crate::logic::layout::run::ShapedLayout;
use crate::logic::outcome::tree_id;
use crate::message::{
    BandState, BlockId, BlockInit, DocChar, FirstPage, HeadingLevel, PageEdit, PageMargin,
    PageStart, ProseCommand, SectionBands, SectionEdit,
};
use ambre_core::index::Len;
use ambre_core::{Bounded, Mm, PeerId, PrintLength};
use proptest::prelude::*;

const WORDS: &str = "the quick brown fox jumps over the lazy dog and runs back home again ";

fn page(at: u32) -> Pos<Page> {
    Pos::<Page>::new(at)
}

fn append(state: &mut ProseState, init: BlockInit, text: &str) -> BlockId {
    let after_id = state.root_blocks().last().copied();
    state.handle_command(ProseCommand::InsertBlock {
        parent_id: None,
        after_id,
        init,
        style_id: None,
    });
    let block_id = *state.root_blocks().last().expect("a block");
    if !text.is_empty() {
        write(state, block_id, text);
    }
    block_id
}

fn write(state: &mut ProseState, block_id: BlockId, text: &str) {
    state.handle_command(ProseCommand::InsertText {
        block_id,
        pos: Pos::<DocChar>::ZERO,
        text: text.to_owned(),
    });
}

fn set(state: &mut ProseState, block_id: BlockId, edit: SectionEdit) {
    state.handle_command(ProseCommand::SetSection { block_id, edit });
}

fn landscape() -> SectionEdit {
    SectionEdit::Page(PageEdit::Sheet {
        width: PrintLength::<Mm>::new(297.0),
        height: PrintLength::<Mm>::new(210.0),
    })
}

fn starting(number: u16) -> SectionEdit {
    SectionEdit::Numbers(PageNumbering::From(
        Bounded::<PageStart>::new(number).expect("a first number"),
    ))
}

/// Three parts of one paragraph each, the one in the middle on its side.
struct Report {
    state: ProseState,
    breaks: [BlockId; 2],
    texts: [BlockId; 3],
}

fn report() -> Report {
    let mut state = ProseState::with_peer(PeerId::new(1)).expect("a document");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let text = WORDS.repeat(6);
    let first = append(&mut state, BlockInit::Paragraph, &text);
    let opened = append(&mut state, BlockInit::SectionBreak, "");
    let second = append(&mut state, BlockInit::Paragraph, &text);
    let closed = append(&mut state, BlockInit::SectionBreak, "");
    let third = append(&mut state, BlockInit::Paragraph, &text);
    set(&mut state, opened, landscape());
    set(
        &mut state,
        closed,
        SectionEdit::Page(PageEdit::Sheet {
            width: PrintLength::<Mm>::new(210.0),
            height: PrintLength::<Mm>::new(297.0),
        }),
    );
    Report {
        state,
        breaks: [opened, closed],
        texts: [first, second, third],
    }
}

fn placed(layout: &PageLayout, block: BlockId) -> &BlockLayout {
    let id = tree_id(block);
    let mut blocks = layout.blocks.iter();
    blocks
        .find(|placed| placed.block_id == id)
        .expect("the block is placed")
}

fn runs(shaped: &ShapedLayout, block: BlockId) -> f64 {
    let run = shaped.blocks.get(&tree_id(block)).expect("a run");
    f64::from(run.data().full_width().get())
}

/// `PROSE-FEAT-545`: a break opens a page, and every page of its part takes
/// the sheet of the part. The pages after it go back to the sheet that the
/// next break names.
#[test]
fn each_part_has_a_sheet_of_its_own() {
    let mut report = report();
    let layout = report.state.paginate(&[]).clone();
    assert_eq!(layout.page_count, Len::<Page>::new(3));
    for (at, text) in report.texts.into_iter().enumerate() {
        assert_eq!(placed(&layout, text).page_start.to_usize(), at);
    }
    let sides = layout.parts().map(|part| {
        let format = part.sheet.format;
        (part.first, format.width.get(), format.height.get())
    });
    assert_eq!(
        sides.collect::<Vec<_>>(),
        [
            (page(0), 210.0, 297.0),
            (page(1), 297.0, 210.0),
            (page(2), 210.0, 297.0)
        ]
    );
    assert_eq!(
        layout.part_on(page(1)).opened_by,
        Some(tree_id(report.breaks[0]))
    );
    assert_eq!(
        layout.part_on(page(9)),
        layout.parts().last().expect("a part"),
        "a page past the last one reads as the last part"
    );
}

/// `PROSE-FEAT-546`: the text of a part breaks at the width of that part, in
/// the text and in a table.
#[test]
fn the_text_of_a_part_fills_its_own_sheet() {
    let mut report = report();
    let shaped = report.state.shaped_layout();
    let layout = &shaped.layout;
    let wide = layout.part_on(page(1)).sheet.content_width;
    let tall = layout.part_on(page(0)).sheet.content_width;
    let [first, second, third] = report.texts;
    let longest = |block| Px::<Doc>::new(runs(&shaped, block) as f32);
    assert!(longest(first) <= tall && longest(third) <= tall);
    assert!(longest(second) > tall && longest(second) <= wide);
    assert!(placed(layout, second).height < placed(layout, first).height);
}

/// `PROSE-FEAT-546`: a page of a part holds what its own height leaves, so a
/// page on its side takes fewer lines than one that stands.
#[test]
fn a_part_breaks_its_pages_at_its_own_height() {
    let mut report = report();
    let [_, second, third] = report.texts;
    for block in [second, third] {
        write(&mut report.state, block, &WORDS.repeat(120));
    }
    let layout = report.state.paginate(&[]).clone();
    for (block, at) in [(second, page(1)), (third, layout.part_on(page(99)).first)] {
        let part = layout.part_on(at);
        let laid = placed(&layout, block);
        assert!(laid.last_page() > laid.page_start, "it breaks");
        assert!(laid.height <= part.body_height());
        assert!(laid.height > part.body_height() * 0.9, "the page is full");
        for height in &laid.continuation_heights {
            assert!(*height <= part.body_height());
        }
    }
}

/// `PROSE-FEAT-547`: a part draws the bands of the part before until it has
/// its own. The first page it treats apart is the first page of the part.
#[test]
fn each_part_draws_its_own_bands() {
    let mut report = report();
    let state = &mut report.state;
    state.handle_command(ProseCommand::SetHeaderEnabled {
        shown: BandState::On,
    });
    let header = state.bands().header.expect("the header");
    write(state, header, "Chapter");
    let layout = state.paginate(&[]).clone();
    let drawn = |layout: &PageLayout, at| layout.bands_on_page(page(at)).0.and_then(|b| b.block);
    for at in 0..3 {
        assert_eq!(drawn(&layout, at), Some(tree_id(header)), "page {at}");
    }
    let [opened, _] = report.breaks;
    set(state, opened, SectionEdit::Bands(SectionBands::Own));
    set(state, opened, SectionEdit::Header(BandState::On));
    set(state, opened, SectionEdit::FirstPage(FirstPage::OwnBands));
    write(state, report.texts[1], &WORDS.repeat(120));
    let layout = state.paginate(&[]).clone();
    let part = *layout.part_on(page(1));
    assert_eq!(drawn(&layout, 0), Some(tree_id(header)));
    assert_eq!(drawn(&layout, 1), part.bands.header_first.block);
    assert_eq!(drawn(&layout, 2), part.bands.header.block);
    assert!(part.draws_first(page(1)) && !part.draws_first(page(2)));
    assert_ne!(part.bands.header.block, Some(tree_id(header)));
}

/// `PROSE-FEAT-548`: a part numbers its pages after the part before, or from
/// the number it names, zero included. A field, a table of contents and a
/// reference show that number.
#[test]
fn a_part_numbers_its_pages() {
    let mut report = report();
    let state = &mut report.state;
    state.handle_command(ProseCommand::InsertToc {
        parent_id: None,
        after_id: state.root_blocks().last().copied(),
        max_level: HeadingLevel::H3,
        numbered: crate::message::TocNumbering::Plain,
    });
    let toc = *state.root_blocks().last().expect("the contents");
    append(
        state,
        BlockInit::Heading {
            level: HeadingLevel::H1,
        },
        "Results",
    );
    let shown = |state: &mut ProseState| {
        let layout = state.paginate(&[]).clone();
        (0..3)
            .map(|at| layout.number_of(page(at)).get())
            .collect::<Vec<_>>()
    };
    assert_eq!(shown(state), [1, 2, 3]);
    let [opened, closed] = report.breaks;
    set(state, opened, starting(0));
    assert_eq!(shown(state), [1, 0, 1], "the last part goes on after it");
    set(state, closed, starting(41));
    assert_eq!(shown(state), [1, 0, 41]);
    let listed = state.table_of_contents(&toc).expect("the contents");
    let pages: Vec<_> = listed.entries.iter().map(|entry| entry.page).collect();
    assert_eq!(pages, [Some(Rank::<Page>::new(41))]);
    set(state, closed, SectionEdit::Numbers(PageNumbering::Continue));
    assert_eq!(shown(state), [1, 0, 1]);
}

/// `PROSE-FEAT-549`: a break at the very end leaves its part an empty page,
/// where the caret goes. Two breaks in a row leave one between them.
#[test]
fn a_part_with_no_text_keeps_a_page() {
    let mut state = ProseState::with_peer(PeerId::new(1)).expect("a document");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    append(&mut state, BlockInit::Paragraph, "text");
    let opened = append(&mut state, BlockInit::SectionBreak, "");
    append(&mut state, BlockInit::SectionBreak, "");
    set(&mut state, opened, landscape());
    let layout = state.paginate(&[]).clone();
    assert_eq!(layout.page_count, Len::<Page>::new(3));
    let firsts: Vec<_> = layout.parts().map(|part| part.first).collect();
    assert_eq!(firsts, [page(0), page(1), page(2)]);
}

/// What one step of [`any_edit`] does to a report.
#[derive(Clone, Debug)]
enum Step {
    Type(usize, usize),
    Side(usize, bool),
    Margin(usize, f32),
    Bands(usize, bool),
    Number(usize, Option<u16>),
    Remove(usize),
    Break(usize),
    Undo,
}

fn any_step() -> impl Strategy<Value = Step> {
    prop_oneof![
        (0usize..3, 1usize..60).prop_map(|(at, words)| Step::Type(at, words)),
        (0usize..2, any::<bool>()).prop_map(|(at, on)| Step::Side(at, on)),
        (0usize..2, 5.0f32..60.0).prop_map(|(at, to)| Step::Margin(at, to)),
        (0usize..2, any::<bool>()).prop_map(|(at, own)| Step::Bands(at, own)),
        (0usize..2, proptest::option::of(0u16..500)).prop_map(|(at, from)| Step::Number(at, from)),
        (0usize..2).prop_map(Step::Remove),
        (0usize..3).prop_map(Step::Break),
        Just(Step::Undo),
    ]
}

fn take(report: &mut Report, step: &Step) {
    let state = &mut report.state;
    let breaks = report.breaks;
    match *step {
        Step::Type(at, words) => write(state, report.texts[at], &WORDS.repeat(words)),
        Step::Side(at, false) => set(state, breaks[at], landscape()),
        Step::Side(at, true) => set(
            state,
            breaks[at],
            SectionEdit::Page(PageEdit::Sheet {
                width: PageFormat::default().width,
                height: PageFormat::default().height,
            }),
        ),
        Step::Margin(at, to) => set(
            state,
            breaks[at],
            SectionEdit::Page(PageEdit::Margin {
                margin: PageMargin::Left,
                to: PrintLength::<Mm>::new(to),
            }),
        ),
        Step::Bands(at, own) => {
            let bands = if own {
                SectionBands::Own
            } else {
                SectionBands::AsBefore
            };
            set(state, breaks[at], SectionEdit::Bands(bands));
            set(state, breaks[at], SectionEdit::Footer(BandState::On));
        }
        Step::Number(at, None) => set(
            state,
            breaks[at],
            SectionEdit::Numbers(PageNumbering::Continue),
        ),
        Step::Number(at, Some(from)) => set(state, breaks[at], starting(from)),
        Step::Remove(at) => {
            state.handle_command(ProseCommand::DeleteBlock {
                block_id: breaks[at],
            });
        }
        Step::Break(at) => {
            state.handle_command(ProseCommand::InsertBlock {
                parent_id: None,
                after_id: Some(report.texts[at]),
                init: BlockInit::SectionBreak,
                style_id: None,
            });
        }
        Step::Undo => {
            state.handle_command(ProseCommand::Undo);
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// `PROSE-FEAT-550`: after any edit, a break set, moved or removed
    /// included, the layout is the one a document opened afresh has.
    #[test]
    fn a_layout_after_an_edit_is_the_layout_of_a_fresh_document(
        steps in proptest::collection::vec(any_step(), 1..8)
    ) {
        let mut report = report();
        let _ = report.state.paginate(&[]);
        for step in &steps {
            take(&mut report, step);
            let kept = report.state.paginate(&[]).clone();
            let mut measurer = crate::logic::layout::measure::shipped_measurer();
            let fresh = lay_out(&mut measurer, report.state.document(), report.state.roots());
            prop_assert_eq!(kept.parts().collect::<Vec<_>>(), fresh.parts().collect::<Vec<_>>());
            prop_assert_eq!(kept.page_count, fresh.page_count);
            prop_assert_eq!(&kept.blocks, &fresh.blocks);
        }
    }
}
