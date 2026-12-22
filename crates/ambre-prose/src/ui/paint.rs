//! Painting the pages (`features/ambre-spec-prose-page-rendering.md section 2`).
//!
//! The page's content comes from one walk, generic over the drawing surface
//! (`PROSE-UI-018`, `CANVAS-074`). The screen resolves what each page shows
//! and draws the sheets and the selections. It hands the pages to the walk
//! under its camera, then draws the carets and the composition over them. Every colour
//! comes from the palette the host fills from the theme tokens, or from a
//! peer's own colour (`PROSE-UI-014`). A paint reads the layout in force and
//! writes nothing to the document (`PROSE-UI-120`).

use ambre_core::Flag as _;
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Byte, Count};
use ambre_core::{Doc, Px, Surface};
use ambre_draw::{Affine, DocumentWalk, DrawSurface, Point, Rect};

use crate::logic::layout::measure::{EffectiveStyle, shape_draft};
use crate::logic::layout::run::{ParleyRunData, RunChar, ShapedRun, TableShape};
use crate::logic::outcome::{block_id, tree_id};
use crate::message::BlockId;
use crate::ui::cache::RunKey;
use crate::ui::hit::{Fragment, cell_frame};
use crate::ui::state::ProseUiState;
use crate::ui::walk::{
    BlockPaint, CellPaint, CellTint, Highlights, Insertion, PageItem, PagePaint, PageView,
    PageWalk, PicturePaint, Placed, Underlays, fill_cells, fill_marks, tint_cells, to_rect,
};
pub use crate::ui::walk::{DARK_GROUND_SHEET, Ground, PAPER, PagePalette, Paper, ThemeInks};

#[cfg(test)]
pub(crate) use super::paint_margins::margin_ink;
use super::paint_margins::{margin_box, paint_margins};
use super::paint_marks::BreakLine;
use super::paint_sheet::{Outline, Touching, paint_sheet};

/// The width of the local caret and of a remote one.
pub(super) const CARET_WIDTH: Px<Surface> = Px::<Surface>::new(1.5);

/// A block the screen draws around: its selections under the walk, its
/// carets over it.
pub(super) struct ScreenBlock {
    pub(super) id: BlockId,
    pub(super) run: ShapedRun,
    pub(super) placed: Placed,
    /// The top of its page down the column.
    pub(super) top: Px<Surface>,
    /// Whether the local caret and selection show in it.
    pub(super) local: LocalCaret,
    /// Whether the other peers' carets show in it: body text only.
    remote_carets: RemoteCarets,
}

/// Whether a block shows the local caret and selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LocalCaret {
    Hidden,
    Shown,
}

/// Which cells of a table a drawing takes: all, or the header rows alone,
/// drawn again above a fragment that runs on (`PROSE-UI-482`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeadOnly {
    All,
    Head,
}

/// Whether a block shows the other peers' carets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RemoteCarets {
    Hidden,
    Shown,
}

/// The content box of a page, on the surface: where its runs are placed.
#[derive(Clone, Copy, Debug)]
struct ContentBox {
    /// The left edge of the content, from the sheet's.
    left: Px<Surface>,
    /// The top of the body, under the header band.
    body_top: Px<Surface>,
    /// The width the text wraps at.
    width: Px<Surface>,
}

/// The caret of the paragraph a split opens, before the document names its
/// block. The clip and the bar are two rects side by side, so each is named.
#[derive(Clone, Copy)]
struct GhostCaret {
    /// The top of its page.
    top: Px<Surface>,
    /// The fragment it is clipped to.
    clip: Rect,
    /// The caret bar itself.
    bar: Rect,
}

/// What one frame resolves before it paints.
#[derive(Default)]
pub(super) struct Frame {
    pub(super) pages: Vec<PagePaint>,
    pub(super) blocks: Vec<ScreenBlock>,
    /// The caret of the paragraph a split opens, before the document names
    /// its block.
    ghost_carets: Vec<GhostCaret>,
    /// The page breaks the pages show, for their formatting mark
    /// (`PROSE-UI-434`).
    pub(super) breaks: Vec<BreakLine>,
}

/// Where a run is drawn: from the left of the content box, at the top of
/// its fragment, clipped to it.
fn place(content: ContentBox, run: &ShapedRun, piece: Fragment) -> Placed {
    let left = content.left.get();
    let clip_top = content.body_top.get() + f64::from(piece.top.get());
    Placed {
        origin: Point::new(
            left + f64::from(run.data().indent().get()),
            clip_top - f64::from(piece.run_top.get()),
        ),
        clip: Rect::new(
            left,
            clip_top,
            left + content.width.get(),
            clip_top + f64::from(piece.height.get()),
        ),
    }
}

/// Where a picture of the layout sits on its page. The box sits at its
/// offset in the text, the alternative text inside it, the caption under
/// it. A picture is never cut, so its fragment is the whole block
/// (`PROSE-014`).
fn picture_paint(
    content: ContentBox,
    picture: &crate::logic::layout::run::PictureShape,
    piece: Fragment,
) -> PicturePaint {
    let left = content.left.get() + f64::from(picture.x.get());
    let top = content.body_top.get() + f64::from(piece.top.get());
    let frame = Rect::new(
        left,
        top,
        left + f64::from(picture.width.get()),
        top + f64::from(picture.height.get()),
    );
    let text_clip = |y0: f64, y1: f64| {
        Rect::new(
            content.left.get(),
            y0,
            content.left.get() + content.width.get(),
            y1,
        )
    };
    let alt = picture.alt.clone().map(|run| {
        let placed = Placed {
            origin: Point::new(frame.x0, frame.y0),
            clip: frame,
        };
        (run, placed)
    });
    let caption = picture.caption.clone().map(|run| {
        let height = f64::from(run.data().height().get());
        let placed = Placed {
            origin: Point::new(content.left.get(), frame.y1),
            clip: text_clip(frame.y1, frame.y1 + height),
        };
        (run, placed)
    });
    PicturePaint {
        address: picture.address.clone(),
        frame,
        alt,
        caption,
    }
}

/// The code-point range of `block` a selection from `start` to `end` covers,
/// the two ends already in flow order and read on the runs drawn.
pub(super) fn covered(
    ui: &ProseUiState,
    block: BlockId,
    len: Len<RunChar>,
    ends: ((BlockId, Pos<RunChar>), (BlockId, Pos<RunChar>)),
) -> Option<Span<RunChar>> {
    let ((first, from), (last, to)) = ends;
    let len = len.as_end();
    // Within one block, the flow is not asked: a header or a footer holds
    // its own selection and has no place in it.
    if first == last {
        return (first == block && from < to).then_some(Span::<RunChar>::new(from, to.min(len)));
    }
    // Cell blocks sort inside their table, so a selection that enters a
    // table covers the cells it passes in reading order (`PROSE-UI-418`).
    let here = ui.reading_rank(block)?;
    let first_index = ui.reading_rank(first)?;
    let last_index = ui.reading_rank(last)?;
    if here < first_index || here > last_index {
        return None;
    }
    let start = if here == first_index {
        from
    } else {
        Pos::<RunChar>::ZERO
    };
    let end = if here == last_index { to } else { len };
    (start < end).then_some(Span::<RunChar>::new(start, end))
}

impl ProseUiState {
    /// Shape again the paragraphs the draft or a split changes
    /// (`PROSE-UI-201`), and the composition, on the contexts of the thread
    /// that paints.
    ///
    /// A paragraph shaped here is drawn in place of its run until a layout
    /// carries what it shows. Paragraphs already shaped from the same state
    /// are kept.
    pub fn shape_draft(
        &mut self,
        font_cx: &mut parley::FontContext,
        layout_cx: &mut parley::LayoutContext<ambre_draw::ParleyBrush>,
    ) {
        self.shape_provisional(font_cx, layout_cx);
        self.shape_markers(font_cx, layout_cx);
        self.shape_break_label(font_cx, layout_cx);
        // The composition is shaped apart: it sits at the caret, wherever the
        // draft is (`PROSE-UI-142`).
        let compose = self
            .cursor
            .filter(|_| !self.composing.is_empty())
            .map(|cursor| {
                let at = self.to_laid(cursor.block_id, cursor.offset);
                (cursor.block_id, at, self.composing.clone())
            });
        let kept = self.compose_shape.take();
        self.compose_shape = self.reshape(kept, compose, font_cx, layout_cx);
    }

    /// Shape the marker of every list item the layout carries, in the style
    /// of its item and the look of its first character. That look is its
    /// face, its size and its colour, never a line or a highlight. A shape made for the same
    /// text, style and look is kept.
    pub(super) fn shape_markers(
        &mut self,
        font_cx: &mut parley::FontContext,
        layout_cx: &mut parley::LayoutContext<ambre_draw::ParleyBrush>,
    ) {
        let mut kept = std::mem::take(&mut self.marker_shapes);
        let mut shapes = std::collections::HashMap::with_capacity(self.shaped.markers.len());
        for (id, (text, at)) in &self.shaped.markers {
            let Some(run) = self.shaped.blocks.get(id) else {
                continue;
            };
            let data = run.data();
            let Some(style) = data.style().cloned() else {
                continue;
            };
            let first = if data.len().is_zero() {
                Pos::<RunChar>::ZERO
            } else {
                Pos::<RunChar>::from_usize(1)
            };
            let marks = [crate::logic::layout::measure::MarkedSpan {
                start: Pos::<Byte>::ZERO,
                end: Len::<Byte>::of(text.len()).as_end(),
                underline: ambre_core::Underline::default(),
                strike: ambre_core::Strikethrough::default(),
                highlight: None,
                ..data.marks_before(first)
            }];
            // A shape is kept while its item keeps its own: an item shaped
            // again, as a face that arrives shapes it, takes its marker along.
            if let Some(old) = kept.remove(id)
                && old.text == *text
                && old.source.is_same(run)
                && old.run.data().style() == Some(&style)
                && old.run.data().marks() == marks
            {
                shapes.insert(*id, super::state::MarkerShape { at: *at, ..old });
                continue;
            }
            let layout = shape_draft(font_cx, layout_cx, (text, &marks), &style);
            let shaped = ShapedRun::marked(text, layout, &style, &marks);
            shapes.insert(
                *id,
                super::state::MarkerShape {
                    text: text.clone(),
                    run: shaped,
                    at: *at,
                    source: run.clone(),
                },
            );
        }
        self.marker_shapes = shapes;
    }

    /// Shape a text typed at `at` in the style of its block and the marks
    /// before `at`. A shape already made for the same text is kept.
    fn reshape(
        &self,
        kept: Option<(String, ShapedRun)>,
        wanted: Option<(BlockId, Pos<RunChar>, String)>,
        font_cx: &mut parley::FontContext,
        layout_cx: &mut parley::LayoutContext<ambre_draw::ParleyBrush>,
    ) -> Option<(String, ShapedRun)> {
        let (block, at, text) = wanted?;
        let run = self.run_of(block);
        let style = run
            .and_then(ParleyRunData::style)
            .cloned()
            .unwrap_or_else(|| {
                EffectiveStyle::from_parts(
                    &crate::logic::document::DocDefaults::default(),
                    &crate::message::ParagraphStyle::default(),
                    ambre_core::Weight::Regular,
                )
            });
        // Typed after a marked span, the text lands in it (`PROSE-UI-208`).
        let marks = [crate::logic::layout::measure::MarkedSpan {
            start: Pos::<Byte>::ZERO,
            end: Len::<Byte>::of(text.len()).as_end(),
            ..run.map(|run| run.marks_before(at)).unwrap_or_default()
        }];
        // A shape is kept only in the style and the marks it was made in: the
        // same text typed elsewhere is shaped again (`PROSE-UI-200`).
        if let Some(kept) = kept
            && kept.0 == text
            && kept.1.data().style() == Some(&style)
            && kept.1.data().marks() == marks
        {
            return Some(kept);
        }
        let layout = shape_draft(font_cx, layout_cx, (&text, &marks), &style);
        let run = ShapedRun::marked(&text, layout, &style, &marks);
        Some((text, run))
    }

    /// Paint the pages the canvas shows, and one more on each side
    /// (`PROSE-UI-007`).
    ///
    /// The sheets come first, then the cell fills and the highlight marks,
    /// then the selections under the glyphs. The walk draws each block's
    /// glyphs and inline highlights (`PROSE-UI-117`), then the bands and the
    /// footnotes (`PROSE-UI-115`). The local caret and the
    /// composition follow, and the carets of the other peers come last
    /// (`PROSE-UI-118`).
    pub fn paint<S: DrawSurface>(&mut self, surface: &mut S, palette: &PagePalette) {
        self.caret_drawn = None;
        // A canvas that waits for its flow draws nothing of the pages it
        // will not show (`PROSE-UI-354`).
        if self.shaped.layout.flow.is_none() && self.wanted_flow().is_some() {
            return;
        }
        let Some(pages) = self.column.built_pages(&self.viewport) else {
            return;
        };
        let camera = self.camera();
        let width = Px::<Surface>::new(f64::from(self.shaped.layout.page_width.get()));
        let height = Px::<Surface>::new(f64::from(self.shaped.layout.page_height.get()));
        let mut frame = Frame::default();
        for page in pages {
            let top = Px::<Surface>::new(f64::from(self.column.page_top_y(page).get()));
            self.resolve_page(&mut frame, page, top);
        }

        surface.push_transform(camera);
        let margins = margin_box(&self.shaped.layout);
        let flow = self.shaped.layout.flow.is_some();
        let outlined = self.ruler_shown == ambre_client_core::RulerShown::Shown;
        // Hidden page breaks and a flow leave no gutter: the sheets touch
        // and read as one (`PROSE-UI-426`).
        let touching = if self.column.gutter > Px::<Doc>::ZERO {
            Touching::Apart
        } else {
            Touching::Touch
        };
        // One pixel of the canvas, whatever the zoom (`PROSE-UI-425`).
        let hair = Px::<Surface>::new(1.0 / f64::from(self.viewport.scale()));
        for (index, page) in pages.into_iter().zip(&frame.pages) {
            let outline = Outline::of(index, self.column.page_count, touching);
            paint_sheet(surface, palette, (page.top, width, height), outline, hair);
            if !flow && outlined {
                paint_margins(surface, palette, page.top, margins);
            }
        }
        // The cell fills go under the selections, so an opaque fill never
        // hides them (`PROSE-UI-283`).
        for page in &frame.pages {
            surface.push_transform(Affine::translate((0.0, page.top.get())));
            fill_cells(surface, page);
            tint_cells(surface, page, palette.accent.multiply_alpha(0.2));
            surface.pop_transform();
        }
        let cells = self.cell_range();
        for block in &frame.blocks {
            surface.push_transform(Affine::translate((0.0, block.top.get())));
            surface.push_clip(block.placed.clip);
            fill_marks(surface, &block.run, &block.placed);
            self.paint_selections(surface, palette, block, cells.as_ref());
            surface.pop_clip();
            surface.pop_transform();
        }

        let region = self.walk_region(camera, &frame);
        let view = PageView {
            palette,
            width,
            height,
            pages: &frame.pages,
            pictures: &self.pictures,
            underlays: Underlays::Underlaid,
        };
        let mut walk = PageWalk {
            runs: Some(&mut self.runs),
            highlights_walked: Count::<Highlights>::ZERO,
        };
        walk.walk(&view, region, surface);
        self.highlights_walked = self.highlights_walked.plus(walk.highlights_walked);
        // Over the glyphs and under the carets, so a caret is never hidden
        // under a mark.
        if self.formatting_marks == ambre_client_core::FormattingMarks::Shown {
            self.paint_formatting_marks(surface, palette, &frame);
        }

        for block in &frame.blocks {
            self.page_frame = camera * Affine::translate((0.0, block.top.get()));
            surface.push_transform(Affine::translate((0.0, block.top.get())));
            surface.push_clip(block.placed.clip);
            self.paint_caret(surface, palette, block);
            surface.pop_clip();
            surface.pop_transform();
        }
        for &GhostCaret { top, clip, bar } in &frame.ghost_carets {
            surface.push_transform(Affine::translate((0.0, top.get())));
            surface.push_clip(clip);
            surface.fill_rect(bar, palette.accent);
            surface.pop_clip();
            surface.pop_transform();
            self.caret_drawn =
                Some((camera * Affine::translate((0.0, top.get()))).transform_rect_bbox(bar));
        }
        self.paint_picture_handles(surface, palette);
        self.paint_table_handle(surface, palette);
        // Last, so a collaborator's caret never hides the text under it.
        for block in frame
            .blocks
            .iter()
            .filter(|block| block.remote_carets == RemoteCarets::Shown)
        {
            surface.push_transform(Affine::translate((0.0, block.top.get())));
            self.paint_carets(surface, block.id, block.run.data(), &block.placed);
            surface.pop_transform();
        }
        surface.pop_transform();
    }

    /// The camera from column coordinates to the canvas: the column's left
    /// edge, the zoom, then the scroll.
    fn camera(&self) -> Affine {
        Affine::translate((f64::from(self.column.left(&self.viewport).get()), 0.0))
            * Affine::scale(f64::from(self.viewport.scale()))
            * Affine::translate((0.0, -f64::from(self.viewport.scroll_y.get())))
    }

    /// The region the walk covers: the canvas, and the pages built on each
    /// side of it. Their runs are then ready when a scroll reaches them.
    fn walk_region(&self, camera: Affine, frame: &Frame) -> Rect {
        let width = f64::from(self.shaped.layout.page_width.get());
        let height = f64::from(self.shaped.layout.page_height.get());
        let canvas = Rect::new(
            0.0,
            0.0,
            f64::from(self.viewport.width.get()),
            f64::from(self.viewport.height.get()),
        );
        frame.pages.iter().fold(
            camera.inverse().transform_rect_bbox(canvas),
            |region, page| {
                region.union(Rect::new(
                    0.0,
                    page.top.get(),
                    width,
                    page.top.get() + height,
                ))
            },
        )
    }

    /// Resolve what `page` shows into the items the walk draws, and the
    /// blocks the screen draws around.
    pub(super) fn resolve_page(
        &self,
        frame: &mut Frame,
        page: Pos<crate::message::Page>,
        top: Px<Surface>,
    ) {
        let layout = std::sync::Arc::clone(&self.shaped.layout);
        let content = ContentBox {
            left: Px::<Surface>::new(f64::from(layout.margin_left.get())),
            body_top: Px::<Surface>::new(f64::from(layout.body_top().get())),
            width: Px::<Surface>::new(f64::from(layout.content_width.get())),
        };
        let (left, body_top, content_width) = (
            content.left.get(),
            content.body_top.get(),
            content.width.get(),
        );
        let right = left + content_width;
        let mut items = Vec::new();
        let (pieces, ghost_at) = self.pieces(page);
        for piece in pieces {
            let Some(block) = self.shaped.block(piece.index) else {
                continue;
            };
            let fragment = piece.fragment;
            if let Some(table) = piece.table {
                let clip_top = body_top + f64::from(fragment.top.get());
                // A table may be wider than the text: it grows to the right
                // rather than squeezing its columns.
                let table_right = table
                    .cells
                    .iter()
                    .map(|cell| f64::from((cell.x + cell.width).get()))
                    .fold(content_width, f64::max);
                // A hairline stands half outside its cell. So the clip reaches
                // a pixel past each side, and the top and the left show whole
                // as the right and the bottom do (`PROSE-UI-411`).
                let clip = Rect::new(
                    left - 1.0,
                    clip_top - 1.0,
                    left + table_right + 1.0,
                    clip_top + f64::from(fragment.height.get()) + 1.0,
                );
                let origin = Point::new(left, clip_top - f64::from(fragment.run_top.get()));
                let range = self
                    .cell_range()
                    .filter(|range| tree_id(range.table) == block.block_id)
                    .map(|range| range.rect);
                // A fragment that runs on under the header draws it again
                // first, then its body below it (`PROSE-UI-482`).
                let head = f64::from(fragment.head.get());
                if head > 0.0 {
                    let head_clip = Rect::new(clip.x0, clip.y0, clip.x1, clip_top + head);
                    let cells = self.table_cells(
                        frame,
                        (&table, range, HeadOnly::Head),
                        Point::new(left, clip_top),
                        head_clip,
                        top,
                    );
                    items.push(PageItem::Table {
                        clip: head_clip,
                        cells,
                    });
                }
                let body_clip = Rect::new(clip.x0, clip.y0 + head, clip.x1, clip.y1);
                let cells = self.table_cells(
                    frame,
                    (&table, range, HeadOnly::All),
                    origin,
                    body_clip,
                    top,
                );
                items.push(PageItem::Table {
                    clip: body_clip,
                    cells,
                });
                continue;
            }
            if let Some(picture) = piece.picture {
                items.push(PageItem::Picture(picture_paint(
                    content, &picture, fragment,
                )));
                continue;
            }
            // A page break holds no text: its mark is a line across the
            // column where it stands (`PROSE-UI-434`).
            if block.block_type == crate::message::BlockType::PageBreak {
                frame.breaks.push(BreakLine {
                    top,
                    x0: left,
                    x1: right,
                    y: body_top + f64::from(fragment.top.get()),
                });
                continue;
            }
            let Some(run) = piece.run else {
                continue;
            };
            let id = block_id(block.block_id);
            let placed = place(content, &run, fragment);
            // A list item draws its marker in the step before its text, on
            // its first line alone.
            if fragment.run_top.get() <= 0.0
                && let Some(marker) = self.marker_shapes.get(&block.block_id)
            {
                let step = -f64::from(marker.at.get());
                items.push(PageItem::Block(BlockPaint {
                    key: RunKey::Marker(block.block_id),
                    run: marker.run.clone(),
                    placed: Placed {
                        origin: Point::new(placed.origin.x - step, placed.origin.y),
                        clip: placed.clip,
                    },
                    insertion: None,
                    highlights: Vec::new(),
                }));
            }
            items.push(PageItem::Block(self.block_paint(
                frame,
                id,
                run,
                placed,
                top,
                (LocalCaret::Shown, RemoteCarets::Shown),
            )));
        }
        // The paragraph a split opens, below the block it parts
        // (`PROSE-UI-203`).
        if let (Some(at), Some(ghost)) = (ghost_at, self.ghost().cloned()) {
            let placed = place(content, &ghost.run, at);
            match self.splitting.and_then(|split| split.new_block) {
                Some(new_block) => items.push(PageItem::Block(self.block_paint(
                    frame,
                    new_block,
                    ghost.run,
                    placed,
                    top,
                    (LocalCaret::Shown, RemoteCarets::Hidden),
                ))),
                None => {
                    if let Some(caret) = ghost.caret {
                        let rect = to_rect(&placed, &ghost.run.data().caret_box(caret));
                        let bar = Rect::new(rect.x0, rect.y0, rect.x0 + CARET_WIDTH.get(), rect.y1);
                        frame.ghost_carets.push(GhostCaret {
                            top,
                            clip: placed.clip,
                            bar,
                        });
                    }
                    items.push(PageItem::Shape {
                        run: ghost.run,
                        placed,
                    });
                }
            }
        }
        // The header and the footer, from their own runs. They draw like body
        // text: the local caret and selection show on the page the caret was
        // placed on (`PROSE-UI-033`).
        let local = if self.band_page == Some(page) {
            LocalCaret::Shown
        } else {
            LocalCaret::Hidden
        };
        for slot in self.band_slots(page) {
            // A band that holds a field draws its text as this page resolves
            // it (`PROSE-UI-047`).
            let page_run = self.shaped.band_pages.get(&(slot.block, page));
            let Some(run) = page_run.or_else(|| self.drawn_of(slot.block)).cloned() else {
                continue;
            };
            let (from, to) = (f64::from(slot.top.get()), f64::from(slot.bottom.get()));
            let placed = Placed {
                origin: Point::new(left + f64::from(run.data().indent().get()), from),
                clip: Rect::new(left, from, right, to),
            };
            let id = block_id(slot.block);
            items.push(PageItem::Block(self.block_paint(
                frame,
                id,
                run,
                placed,
                top,
                (local, RemoteCarets::Hidden),
            )));
        }
        // The footnotes: a separator, then each note by ordinal, its number
        // then its text (`PROSE-UI-187`). A page stacks them at the foot of
        // its body. A flow draws them under the block that calls them, each
        // clipped to its slice (`PROSE-UI-362`).
        let sheet_bottom = f64::from(layout.page_height.get());
        for slot in self.note_slots(page) {
            if let Some(rule) = slot.rule {
                items.push(PageItem::Rule {
                    x0: Px::<Surface>::new(left),
                    x1: Px::<Surface>::new(left + content_width / 3.0),
                    y: Px::<Surface>::new(f64::from(rule.get())),
                });
            }
            let (from, to) = (f64::from(slot.top.get()), f64::from(slot.bottom.get()));
            if from >= sheet_bottom {
                // The rule closes this slice, and the note opens the next.
                continue;
            }
            let clip = Rect::new(left, from.max(0.0), right, to.min(sheet_bottom));
            if let Some(number) = self.shaped.notes.get(&slot.footnote_id).cloned() {
                items.push(PageItem::Block(BlockPaint {
                    key: RunKey::Note(slot.footnote_id),
                    run: number.clone(),
                    placed: Placed {
                        // The number opens the note's first line
                        // (`PROSE-166`).
                        origin: Point::new(left + f64::from(number.data().indent().get()), from),
                        clip,
                    },
                    insertion: None,
                    highlights: Vec::new(),
                }));
            }
            if let Some(text) = self.drawn_of(slot.block).cloned() {
                let placed = Placed {
                    origin: Point::new(left + f64::from(text.data().indent().get()), from),
                    clip,
                };
                let id = block_id(slot.block);
                items.push(PageItem::Block(self.block_paint(
                    frame,
                    id,
                    text,
                    placed,
                    top,
                    (LocalCaret::Shown, RemoteCarets::Hidden),
                )));
            }
        }
        frame.pages.push(PagePaint { top, items });
    }

    /// The cells of a table, each with its fill, its border and its blocks.
    /// A merged region is one cell and is drawn once; a covered cell is not
    /// in the shape, so nothing is drawn for it (`PROSE-UI-147`). The text
    /// sits inside the padding, at the cell's vertical alignment
    /// (`PROSE-UI-180`).
    fn table_cells(
        &self,
        frame: &mut Frame,
        (table, range, rows): (
            &TableShape,
            Option<ambre_bus::app::grid::CellRect>,
            HeadOnly,
        ),
        origin: Point,
        clip: Rect,
        page_top: Px<Surface>,
    ) -> Vec<CellPaint> {
        let mut cells = Vec::with_capacity(table.cells.len().to_usize());
        let head_end = table.header_rows.as_end();
        for cell in &table.cells {
            if rows == HeadOnly::Head && cell.rows.end > head_end {
                continue;
            }
            let Some(cell_box) = cell_frame(table, cell) else {
                continue;
            };
            let (left, top_y) = (origin.x, origin.y);
            let bounds = Rect::new(
                left + f64::from(cell_box.x0.get()),
                top_y + f64::from(cell_box.y0.get()),
                left + f64::from(cell_box.x1.get()),
                top_y + f64::from(cell_box.y1.get()),
            );
            let mut blocks = Vec::with_capacity(cell.blocks.len().to_usize());
            for (block, y, run) in &cell.blocks {
                let placed = Placed {
                    origin: Point::new(
                        left + f64::from((cell_box.text_x + run.data().indent()).get()),
                        top_y + f64::from((cell_box.text_y + *y).get()),
                    ),
                    clip: bounds.intersect(clip),
                };
                let id = block_id(*block);
                blocks.push(self.block_paint(
                    frame,
                    id,
                    run.clone(),
                    placed,
                    page_top,
                    (LocalCaret::Shown, RemoteCarets::Hidden),
                ));
            }
            let at = ambre_bus::app::grid::CellPos::new(cell.rows.start, cell.cols.start);
            cells.push(CellPaint {
                style: cell.style,
                bounds,
                blocks,
                // A range holds each region it touches whole, so its first
                // cell says whether the region is in (`PROSE-FEAT-434`).
                tint: CellTint::from_bool(range.is_some_and(|rect| rect.contains(at))),
            });
        }
        cells
    }

    /// The walk's record of one block, and the screen's beside it. `shows`
    /// says whether the local caret and selection show in it, and whether
    /// the other peers' carets do.
    fn block_paint(
        &self,
        frame: &mut Frame,
        id: BlockId,
        run: ShapedRun,
        placed: Placed,
        top: Px<Surface>,
        (local, remote_carets): (LocalCaret, RemoteCarets),
    ) -> BlockPaint {
        // The composition, placed before the run is drawn: the text after it
        // moves right by its width (`PROSE-UI-199`).
        let insertion = self
            .local_caret(id, run.data(), local)
            .zip(self.composition())
            .map(|((line, caret), (width, _))| Insertion {
                line,
                x: Px::<Surface>::new(caret.x0),
                width,
            });
        frame.blocks.push(ScreenBlock {
            id,
            run: run.clone(),
            placed,
            top,
            local,
            remote_carets,
        });
        BlockPaint {
            key: RunKey::Block(crate::logic::outcome::tree_id(id)),
            run,
            placed,
            insertion,
            highlights: self.highlights.get(&id).cloned().unwrap_or_default(),
        }
    }
}

/// The paint tests: what a frame draws.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "paint_tests.rs"]
mod tests;
