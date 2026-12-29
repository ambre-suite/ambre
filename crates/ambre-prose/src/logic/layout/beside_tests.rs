//! Where the text beside a picture is laid (`PROSE-FEAT-537` to
//! `PROSE-FEAT-540`), driven by the commands a user sends.

use super::{BesideRoom, NotesPlace, PictureSide, Running, group_at};
use crate::logic::ProseState;
use crate::logic::layout::measure::{Block, EffectiveStyle};
use crate::logic::layout::place::tests::{of_type, text};
use crate::logic::layout::place::{BlockLayout, MeasuredBlock, cursor_after, place, place_tail};
use crate::logic::layout::reflow::shipped_paginator;
use crate::logic::layout::run::{PictureShape, ShapedLayout, TextBeside};
use crate::logic::outcome::tree_id;
use crate::logic::tests::hash_of;
use crate::message::{
    Align, BlockId, BlockInit, DocChar, ImageAlign, ImageWrap, Page, ParagraphStyle, ProseCommand,
};
use crate::message::{BlockType, KeepTogether, KeepWithNext};
use ambre_core::Flag as _;
use ambre_core::index::Pos;
use ambre_core::{Doc, PrintLength, Px, Size, Validated};
use proptest::prelude::*;

/// A document whose first paragraph is empty, with a picture after it, then
/// one paragraph for each of `texts`.
struct Scene {
    state: ProseState,
    picture: BlockId,
    texts: Vec<BlockId>,
}

fn words(count: usize) -> String {
    "The desk opens at nine and a member comes. "
        .chars()
        .cycle()
        .take(count)
        .collect()
}

fn scene(size: (f32, f32), align: ImageAlign, texts: &[String]) -> Scene {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document");
    state.load_faces(&crate::logic::layout::fonts::shipped_faces());
    let first = state.root_blocks()[0];
    let _ = state.insert_picture(
        None,
        Some(first),
        &hash_of('a'),
        &Validated::new("a square"),
        Size::new(Px::new(size.0), Px::new(size.1)),
    );
    let picture = state.root_blocks()[1];
    let mut ids = Vec::new();
    for text in texts {
        state.handle_command(ProseCommand::InsertBlock {
            parent_id: None,
            after_id: ids.last().copied().or(Some(picture)),
            init: BlockInit::Paragraph,
            style_id: None,
        });
        let id = state.root_blocks()[2 + ids.len()];
        state.handle_command(ProseCommand::InsertText {
            block_id: id,
            pos: Pos::<DocChar>::ZERO,
            text: text.clone(),
        });
        ids.push(id);
    }
    state.handle_command(ProseCommand::SetImageAlign {
        block_id: picture,
        align,
    });
    state.handle_command(ProseCommand::SetImageWrap {
        block_id: picture,
        wrap: ImageWrap::Side,
    });
    let _ = state.show_pages(Pos::<Page>::ZERO, Pos::<Page>::MAX);
    Scene {
        state,
        picture,
        texts: ids,
    }
}

/// One line of a text as the page shows it: its left, right, top and bottom,
/// then its page. They count from the corner of the content of the page.
type Line = (f32, f32, f32, f32, u32);

/// The top of a block of a flow, from the top of its column.
fn absolute(layout: &ShapedLayout, entry: &BlockLayout) -> f32 {
    entry.page_start.get() as f32 * layout.layout.first_part.sheet.page_height.get()
        + entry.y_in_page.get()
}

fn lines_of(layout: &ShapedLayout, id: BlockId) -> Vec<Line> {
    let id = tree_id(id);
    let entry = layout
        .layout
        .blocks
        .iter()
        .find(|entry| entry.block_id == id)
        .expect("the text is placed");
    let run = layout.blocks[&id].data();
    // A flow is one column: its lines count from the top of it.
    let flow = layout.layout.flow.map(|_| absolute(layout, entry));
    let tops = run.line_tops();
    run.lines()
        .enumerate()
        // The empty line after a text that ends on a full line holds no glyph.
        .filter(|(_, (line, _))| !line.text_range().is_empty())
        .map(|(n, (line, _))| {
            let (top, bottom) = (tops[n].get(), tops[n + 1].get());
            let cuts = entry.split_points.iter();
            let carried = match flow {
                Some(_) => 0,
                None => cuts.filter(|cut| cut.to_usize() <= n).count(),
            };
            let from = match carried.checked_sub(1) {
                Some(k) => -tops[entry.split_points[k].to_usize()].get(),
                None => flow.unwrap_or(entry.y_in_page.get()),
            };
            let m = line.metrics();
            let left = run.indent().get() + m.inline_min_coord + m.offset;
            (
                left,
                left + m.advance - m.trailing_whitespace,
                from + top,
                from + bottom,
                flow.map_or(entry.page_start.get() + carried as u32, |_| 0),
            )
        })
        .collect()
}

fn shape(layout: &ShapedLayout, picture: BlockId) -> &PictureShape {
    &layout.pictures[&tree_id(picture)]
}

fn picture_box(layout: &ShapedLayout, picture: BlockId) -> Line {
    let id = tree_id(picture);
    let entry = layout.layout.blocks.iter().find(|b| b.block_id == id);
    let entry = entry.expect("the picture is placed");
    let shape = shape(layout, picture);
    let left = shape.x.get();
    let flow = layout.layout.flow.map(|_| absolute(layout, entry));
    let top = flow.unwrap_or(entry.y_in_page.get());
    let height: Px<Doc> = entry.height + entry.continuation_heights.iter().copied().sum();
    (
        left,
        left + shape.width.get(),
        top,
        top + height.get(),
        flow.map_or(entry.page_start.get(), |_| 0),
    )
}

/// `PROSE-FEAT-537`: the text starts at the top of the picture. Each line
/// beside it is shorter by the picture and its distance. A line under it
/// takes the whole width again.
#[test]
fn the_text_runs_beside_the_picture_then_under_it() {
    for align in [ImageAlign::Left, ImageAlign::Right] {
        let mut scene = scene((200.0, 100.0), align, &[words(900)]);
        let layout = scene.state.shaped_layout();
        let content = layout.layout.first_part.sheet.content_width.get();
        let (left, right, top, bottom, _) = picture_box(&layout, scene.picture);
        assert_eq!(shape(&layout, scene.picture).beside, TextBeside::Runs);
        let lines = lines_of(&layout, scene.texts[0]);
        assert!((lines[0].2 - top).abs() < 0.01, "{:?}", lines[0]);
        let distance = PrintLength::<ambre_core::Pt>::new(8.5).to_doc_px().get();
        let (mut beside, mut under) = (0, 0);
        for (n, line) in lines.iter().enumerate() {
            if line.2 < bottom + distance {
                beside += 1;
                match align {
                    ImageAlign::Left => {
                        assert!((line.0 - right - distance).abs() < 0.1, "{n}: {line:?}");
                    }
                    _ => assert!(line.1 <= left - distance + 0.1, "{n}: {line:?}"),
                }
            } else {
                under += 1;
                assert!(line.0.abs() < 0.01, "{n}: {line:?}");
                assert!(
                    n + 1 == lines.len() || line.1 > content * 0.8,
                    "{n}: {line:?}"
                );
            }
        }
        assert!(beside > 3 && under > 3, "{beside} beside, {under} under");
    }
}

/// `PROSE-FEAT-538`: a picture that leaves less than 4 cm stands alone, and
/// the layout says why. A picture in the middle takes no text beside it.
#[test]
fn a_picture_that_leaves_too_little_room_stands_alone() {
    let mut wide = scene((560.0, 100.0), ImageAlign::Left, &[words(300)]);
    let layout = wide.state.shaped_layout();
    let bottom = picture_box(&layout, wide.picture).3;
    assert_eq!(shape(&layout, wide.picture).beside, TextBeside::NoRoom);
    let lines = lines_of(&layout, wide.texts[0]);
    assert!(lines[0].2 >= bottom && lines[0].0 < 0.01, "{:?}", lines[0]);
    // Smaller, it takes the text beside it.
    wide.state.handle_command(ProseCommand::ResizeImage {
        block_id: wide.picture,
        size: Size::new(Px::new(200.0), Px::new(100.0)),
        lock_aspect: crate::message::AspectLock::Free,
    });
    let layout = wide.state.shaped_layout();
    assert_eq!(shape(&layout, wide.picture).beside, TextBeside::Runs);
    wide.state.handle_command(ProseCommand::SetImageAlign {
        block_id: wide.picture,
        align: ImageAlign::Center,
    });
    let layout = wide.state.shaped_layout();
    assert_eq!(shape(&layout, wide.picture).beside, TextBeside::Alone);
}

/// `PROSE-FEAT-540`: beside a text, the caption keeps to the width of the
/// picture, so it stands under it and not under the text.
#[test]
fn the_caption_keeps_to_the_width_of_the_picture() {
    let mut scene = scene((200.0, 60.0), ImageAlign::Right, &[words(900)]);
    scene.state.handle_command(ProseCommand::SetImageCaption {
        block_id: scene.picture,
        caption: Validated::new(words(90)),
    });
    let layout = scene.state.shaped_layout();
    let shape = shape(&layout, scene.picture);
    let caption = shape.caption.as_ref().expect("a caption").data();
    assert_eq!(caption.indent(), shape.x);
    assert!(caption.line_count().to_usize() > 1);
    assert!(caption.full_width() <= shape.width + Px::<Doc>::new(4.0));
}

/// `PROSE-FEAT-541`: a block that is no text starts under the picture.
#[test]
fn a_block_that_is_no_text_starts_under_the_picture() {
    let mut scene = scene((200.0, 300.0), ImageAlign::Left, &[words(20)]);
    for init in [BlockInit::HRule, BlockInit::CodeBlock { lang: None }] {
        scene.state.handle_command(ProseCommand::InsertBlock {
            parent_id: None,
            after_id: scene.texts.last().copied(),
            init,
            style_id: None,
        });
        let layout = scene.state.shaped_layout();
        let bottom = picture_box(&layout, scene.picture).3;
        let next = &layout.layout.blocks[3];
        assert!(next.y_in_page.get() >= bottom, "{next:?}");
        scene.state.handle_command(ProseCommand::Undo);
    }
}

/// The picture and the texts of one drawn scene. Each text is its length, its
/// alignment, its first line, its left indent and the room under it.
#[derive(Clone, Debug)]
struct Plan {
    /// The length of the text before the picture, which sets it down its page.
    before: usize,
    size: (f32, f32),
    align: ImageAlign,
    texts: Vec<(usize, Align, f32, f32, f32)>,
}

impl Plan {
    fn build(&self) -> Scene {
        let written: Vec<String> = self.texts.iter().map(|text| words(text.0)).collect();
        let mut scene = scene(self.size, self.align, &written);
        let block_id = scene.state.root_blocks()[0];
        scene.state.handle_command(ProseCommand::InsertText {
            block_id,
            pos: Pos::<DocChar>::ZERO,
            text: words(self.before),
        });
        for (id, (_, align, first, left, space)) in scene.texts.iter().zip(&self.texts) {
            scene.state.handle_command(ProseCommand::SetParagraphStyle {
                block_id: *id,
                style: ParagraphStyle {
                    align: Some(*align),
                    indent_first: Some(PrintLength::new(*first)),
                    indent_left: Some(PrintLength::new(*left)),
                    space_after: Some(PrintLength::new(*space)),
                    ..ParagraphStyle::default()
                },
            });
        }
        scene
    }
}

fn any_plan() -> impl Strategy<Value = Plan> {
    let align = prop::sample::select(vec![
        Align::Left,
        Align::Center,
        Align::Right,
        Align::Justify,
    ]);
    let text = (
        0usize..900,
        align,
        -30.0f32..60.0,
        0.0f32..60.0,
        0.0f32..40.0,
    );
    let side = prop::sample::select(vec![ImageAlign::Left, ImageAlign::Right]);
    (
        0usize..5000,
        (40.0f32..640.0, 20.0f32..900.0),
        side,
        prop::collection::vec(text, 1..6),
    )
        .prop_map(|(before, size, align, texts)| Plan {
            before,
            size,
            align,
            texts,
        })
}

/// No line of a text stands over the picture.
fn nothing_over(layout: &ShapedLayout, scene: &Scene) -> Result<(), TestCaseError> {
    let (left, right, top, bottom, page) = picture_box(layout, scene.picture);
    for id in &scene.texts {
        for line in lines_of(layout, *id) {
            let over = line.4 == page
                && line.0 < right - 0.1
                && line.1 > left + 0.1
                && line.2 < bottom - 0.1
                && line.3 > top + 0.1;
            prop_assert!(!over, "{line:?} over {left} {right} {top} {bottom}");
        }
    }
    Ok(())
}

fn plain() -> EffectiveStyle {
    EffectiveStyle::from_parts(
        &crate::logic::document::DocDefaults::default(),
        &ParagraphStyle::default(),
        ambre_core::Weight::Regular,
    )
}

/// Measured blocks with the room each picture leaves, as the walk of pass 1
/// gives it. One entry is a picture and its height, or a text and its lines.
fn measured(shapes: &[Shape]) -> Vec<MeasuredBlock> {
    let mut open = None;
    let mut out = Vec::new();
    for (n, shape) in shapes.iter().enumerate() {
        let n = n as i32 + 1;
        let mut block = match shape {
            Shape::Picture(height) => {
                let mut block = of_type(n, BlockType::Image, *height);
                block.beside = Some(BesideRoom {
                    side: PictureSide::Left,
                    taken: Px::new(100.0),
                    until: Px::new(height + 11.0),
                });
                block
            }
            Shape::Text(lines, together, with) => {
                let mut block = text(n, *lines);
                block.keep_together = KeepTogether::from_bool(*together);
                block.keep_with_next = KeepWithNext::from_bool(*with);
                block
            }
            Shape::Rule => of_type(n, BlockType::HRule, 1.0),
        };
        block.space_before = Px::new((n % 3) as f32 * 7.0);
        block.space_after = Px::new((n % 4) as f32 * 5.0);
        if matches!(shape, Shape::Text(..)) {
            block.beside = open.and_then(|open: Running| {
                open.room_for(
                    block.block_type,
                    &EffectiveStyle {
                        space_before: block.space_before,
                        ..plain()
                    },
                    Px::new(600.0),
                )
            });
        }
        open = Running::after(open, &block, NotesPlace::Foot);
        out.push(block);
    }
    out
}

#[derive(Clone, Debug)]
enum Shape {
    Picture(f32),
    Text(u32, bool, bool),
    Rule,
}

fn any_shapes() -> impl Strategy<Value = Vec<Shape>> {
    let shape = prop_oneof![
        2 => (5.0f32..150.0).prop_map(Shape::Picture),
        5 => (1u32..14, any::<bool>(), any::<bool>())
            .prop_map(|(lines, together, with)| Shape::Text(lines, together, with)),
        1 => Just(Shape::Rule),
    ];
    prop::collection::vec(shape, 1..14)
}

proptest! {
    /// `PROSE-FEAT-539`: a line shortened for a picture stands on the page of
    /// that picture, whenever a page can hold the two.
    #[test]
    fn a_shortened_line_stays_on_the_page_of_its_picture(shapes in any_shapes()) {
        // Lines of 20 on a page of 600: every picture fits with its lines,
        // unless the texts kept whole beside it make them taller.
        let body = Px::new(600.0);
        let blocks = measured(&shapes);
        let placement = place(&blocks, body);
        let mut page = None;
        for (at, (block, entry)) in blocks.iter().zip(&placement.blocks).enumerate() {
            if block.opens_beside() {
                let group = group_at(&blocks[at..]).expect("a picture");
                page = (group.height <= body).then_some(entry.page_start);
            }
            let Some((room, page)) = block.beside.filter(|_| block.runs_beside()).zip(page) else {
                continue;
            };
            let tops = &block.metrics.as_ref().expect("a text").line_tops;
            for (line, top) in tops.iter().enumerate().take(tops.len() - 1) {
                let carried = entry.split_points.iter().filter(|cut| cut.to_usize() <= line);
                let stands = entry.page_start.get() + carried.count() as u32;
                prop_assert!(
                    *top >= room.until || stands == page.get(),
                    "line {line} of block {at} stands on page {stands} and not {page:?}"
                );
            }
        }
        // A reflow resumes on the cursor read back from any entry
        // (`PROSE-081`).
        for from in 1..blocks.len() {
            let mut cursor = cursor_after(&placement.blocks[from - 1], &blocks[from - 1], body);
            let mut placed = placement.blocks[..from].to_vec();
            place_tail(&blocks, Pos::<Block>::from_usize(from), &mut cursor, &mut placed);
            prop_assert_eq!(&placed, &placement.blocks);
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// `PROSE-FEAT-537`: whatever the picture and the
    /// texts, no line stands over the picture. A line shortened for it stands
    /// on its page, unless the two together are taller than a page. Then the
    /// same for the one column of a flow.
    #[test]
    fn no_line_stands_over_the_picture(plan in any_plan(), flow in 300.0f32..700.0) {
        let mut scene = plan.build();
        let layout = scene.state.shaped_layout();
        nothing_over(&layout, &scene)?;
        let (.., top, bottom, page) = picture_box(&layout, scene.picture);
        let body = layout.layout.first_part.body_height().get();
        prop_assert!(bottom <= body + 0.1 || top <= 0.0);
        if plan.align == ImageAlign::Left && bottom - top < body - 80.0 {
            for id in &scene.texts {
                let run = layout.blocks[&tree_id(*id)].data();
                let drawn = run.lines().filter(|(line, _)| !line.text_range().is_empty());
                for (line, (at, _)) in lines_of(&layout, *id).iter().zip(drawn) {
                    let shortened = at.metrics().inline_min_coord > 0.0;
                    prop_assert!(!shortened || line.4 == page, "{line:?} left {page}");
                }
            }
        }
        scene.state.handle_command(ProseCommand::FlowWidth {
            width: Some(Px::new(flow)),
            anchor: None,
        });
        let layout = scene.state.shaped_layout();
        prop_assert!(layout.layout.flow.is_some());
        nothing_over(&layout, &scene)?;
    }

    /// `PROSE-FEAT-537`: an edit of the picture, or of a text beside it, lays the
    /// document out as a full recomputation does.
    #[test]
    fn an_edit_lays_out_as_a_full_recomputation(
        plan in any_plan(),
        at in 0usize..6,
        typed in 1usize..200,
        size in (40.0f32..500.0, 20.0f32..500.0),
    ) {
        let mut scene = plan.build();
        scene.state.paginate(&[]);
        let block_id = scene.texts[at % scene.texts.len()];
        scene.state.handle_command(ProseCommand::InsertText {
            block_id,
            pos: Pos::<DocChar>::ZERO,
            text: words(typed),
        });
        let same = |state: &mut ProseState| {
            let kept = state.paginate(&[]).blocks.clone();
            let whole = shipped_paginator().full(state.document(), state.roots()).blocks.clone();
            for (at, (kept, whole)) in kept.iter().zip(&whole).enumerate() {
                prop_assert_eq!(kept, whole, "block {}", at);
            }
            prop_assert_eq!(kept.len(), whole.len());
            Ok(())
        };
        same(&mut scene.state)?;
        scene.state.handle_command(ProseCommand::ResizeImage {
            block_id: scene.picture,
            size: Size::new(Px::new(size.0), Px::new(size.1)),
            lock_aspect: crate::message::AspectLock::Free,
        });
        same(&mut scene.state)?;
    }
}
