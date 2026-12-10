//! The flow a narrow canvas reads
//! (`features/ambre-spec-prose-page-rendering.md section 3`).
//!
//! A canvas too narrow for the page at its printed size reads one continuous
//! sheet, its lines broken to its width (`PROSE-UI-354`). The Logic thread
//! lays the flow out. The view decides when to ask for it, from the size it
//! is given and never from a device class (`CHROME-034`). It keeps the line
//! at the top of the canvas when the width changes (`PROSE-UI-359`). Nothing
//! here writes to the document.

use ambre_core::{Doc, Px, View};

use crate::events::{BlockId, block_id, tree_id};
use crate::message::ProseCommand;
use crate::ui::ProseUiState;
use crate::view::column::FIT_GROUND;

/// The ground on each side of the sheet of a flow, in screen pixels, as the
/// phone of the chrome mockup draws it (`PROSE-UI-354`).
pub const FLOW_GROUND: Px<View> = Px::<View>::new(20.0);

/// The block at the top of the canvas, and where in it the top of the
/// canvas sits (`PROSE-UI-359`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FlowAnchor {
    pub block: BlockId,
    pub place: AnchorPlace,
}

/// Where the top of the canvas sits on the block of a [`FlowAnchor`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum AnchorPlace {
    /// The canvas showed the top of the column: it shows it again, the
    /// ground and the paper above the first line included.
    ColumnTop,
    /// `into` down a block `whole` tall. The same share of the block laid
    /// out at the new width goes back to the top.
    Within { into: Px<Doc>, whole: Px<Doc> },
}

impl ProseUiState {
    /// The width of the flow this canvas reads, in document pixels, or
    /// `None` for the pages (`PROSE-UI-354`, `PROSE-UI-356`).
    ///
    /// The canvas reads the flow when the page at its printed size does not
    /// fit it, less the ground of Fit to window. The flow fills
    /// the canvas less [`FLOW_GROUND`] on each side, at the zoom in force
    /// (`PROSE-UI-360`), and is never wider than the page. `None` before a
    /// layout has said how wide the page is.
    #[must_use]
    pub fn wanted_flow(&self) -> Option<Px<Doc>> {
        let sheet = self.shaped.layout.sheet_width().get();
        let canvas = self.viewport.width.get();
        if sheet <= 0.0 || canvas <= 0.0 {
            return None;
        }
        if sheet <= canvas - FIT_GROUND.get() * 2.0 {
            return None;
        }
        let room = (canvas - FLOW_GROUND.get() * 2.0) / self.viewport.scale();
        // Whole pixels: a width that moves by a fraction asks for nothing.
        Some(Px::<Doc>::new(room.min(sheet).floor().max(1.0)))
    }

    /// The width of the flow the layout in force shows, `None` for pages.
    #[must_use]
    pub fn shown_flow(&self) -> Option<Px<Doc>> {
        self.shaped
            .layout
            .flow
            .map(|_| self.shaped.layout.page_width)
    }

    /// What to ask the Logic thread when the canvas wants another flow than
    /// the one shown, or the pages back (`PROSE-UI-354`, `PROSE-UI-359`).
    /// `None` when the layout in force is the one wanted, or was asked for.
    pub(crate) fn flow_request(&mut self) -> Option<ProseCommand> {
        if self.shaped.layout.page_count.is_zero() {
            return None;
        }
        let wanted = self.wanted_flow();
        if wanted == self.shown_flow() || self.asked_flow == Some(wanted) {
            return None;
        }
        self.asked_flow = Some(wanted);
        self.flow_anchor = self.top_anchor();
        Some(ProseCommand::FlowWidth {
            width: wanted,
            anchor: self.flow_anchor.map(|anchor| anchor.block),
        })
    }

    /// The block under the top of the canvas, and how far down it.
    fn top_anchor(&self) -> Option<FlowAnchor> {
        let (page, y) = self.column.doc_y_to_page(self.viewport.scroll_y)?;
        let y = y - self.shaped.layout.body_top();
        let mut chosen = None;
        for index in self.blocks_on(page) {
            let Some(block) = self.shaped.block(*index) else {
                continue;
            };
            let tops = self
                .shaped
                .blocks
                .get(&block.block_id)
                .map(|run| run.data().line_tops())
                .unwrap_or_default();
            let Some(piece) = crate::view::hit::fragment(block, page, &tops) else {
                continue;
            };
            let whole: Px<Doc> = block.height + block.continuation_heights.iter().copied().sum();
            let into = (piece.run_top + (y - piece.top).max(Px::<Doc>::ZERO)).min(whole);
            let place = if self.viewport.scroll_y <= Px::<Doc>::ZERO {
                AnchorPlace::ColumnTop
            } else {
                AnchorPlace::Within { into, whole }
            };
            chosen = Some(FlowAnchor {
                block: block_id(block.block_id),
                place,
            });
            if piece.top + piece.height > y {
                break;
            }
        }
        chosen
    }

    /// Bring the anchor taken when the width was asked back to the top of
    /// the canvas, once a layout at that width carries it (`PROSE-UI-359`).
    pub(crate) fn settle_flow_anchor(&mut self) {
        let Some(anchor) = self.flow_anchor else {
            return;
        };
        let Some(index) = self.shaped.index_of(&tree_id(anchor.block)) else {
            self.flow_anchor = None;
            self.awaited_reveal = Some(anchor.block);
            return;
        };
        self.flow_anchor = None;
        let AnchorPlace::Within {
            into,
            whole: before,
        } = anchor.place
        else {
            self.viewport.scroll_y = Px::<Doc>::ZERO;
            return;
        };
        let Some(block) = self.shaped.block(index) else {
            return;
        };
        let whole: Px<Doc> = block.height + block.continuation_heights.iter().copied().sum();
        let down = if before > Px::<Doc>::ZERO {
            whole * (into / before)
        } else {
            Px::<Doc>::ZERO
        };
        let top = self.column.page_top_y(block.page_start)
            + self.shaped.layout.body_top()
            + block.y_in_page
            + down;
        self.viewport.scroll_y = self.column.clamp_scroll(&self.viewport, top);
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod tests {
    use ambre_core::index::Pos;
    use ambre_core::{Doc, Point, Px, Scale, View};
    use ambre_draw::testing::{DrawOp, RecordingSurface};
    use ambre_draw::{Color, HitTest};

    use crate::events::{Page, ProseCommand};
    use crate::logic::ProseState;
    use crate::ui::ProseUiState;
    use crate::view::cache::RunKey;
    use crate::view::tests::{follow, laid_out};

    /// A view `width` wide on a document of `paragraphs` paragraphs of
    /// `words` words, every request answered.
    fn view(width: f32, paragraphs: usize, words: usize) -> (ProseState, ProseUiState) {
        let (mut state, _) = laid_out(paragraphs, words);
        let mut ui = ProseUiState::default();
        ui.resize(Px::<View>::new(width), Px::<View>::new(700.0));
        // The host hands every layout through the event, as here.
        ui.apply_event(&state.layout_event().expect("a first layout"));
        follow(&mut ui, &mut state);
        (state, ui)
    }

    /// The share of its block above the top of the canvas.
    fn share(anchor: super::FlowAnchor) -> f32 {
        match anchor.place {
            super::AnchorPlace::Within { into, whole } => into / whole,
            super::AnchorPlace::ColumnTop => 0.0,
        }
    }

    /// The height of the first line of the first block that holds one.
    fn first_line(ui: &ProseUiState) -> Px<Doc> {
        let block = ui.shaped.layout.blocks.first().expect("a block");
        let run = ui.shaped.blocks.get(&block.block_id).expect("its run");
        let tops = run.data().line_tops();
        tops.get(1).copied().unwrap_or(run.data().height())
    }

    /// `PROSE-UI-354`, `PROSE-UI-358`, `PROSE-UI-299`: a canvas narrower
    /// than the page at its printed size reads one flow at a hundred per
    /// cent. The flow is as wide as the canvas less its ground, with no band
    /// and no outlined margin. Its lines are the size the page prints them
    /// at.
    #[test]
    fn a_narrow_canvas_reads_the_text_reflowed_at_its_printed_size() {
        let (_, paged) = view(1200.0, 4, 60);
        let (_, phone) = view(370.0, 4, 60);
        assert_eq!(phone.viewport.zoom, Scale::<Doc, View>::ONE, "no fit");
        let layout = &phone.shaped.layout;
        let flow = layout.flow.expect("a flow");
        assert_eq!(flow.sheet_width, paged.shaped.layout.page_width);
        assert_eq!(layout.page_width, Px::<Doc>::new(330.0));
        assert_eq!(layout.content_width, Px::<Doc>::new(270.0));
        assert_eq!(phone.column.gutter, Px::<Doc>::ZERO, "no page break");
        assert_eq!(layout.header_height, Px::<Doc>::ZERO);
        assert_eq!(layout.footer_height, Px::<Doc>::ZERO);
        // The column is centred: 20 pixels of ground on each side.
        assert_eq!(phone.column.left(&phone.viewport), Px::<View>::new(20.0));
        assert_eq!(first_line(&phone), first_line(&paged), "same type size");
        // More lines, since each holds fewer words. The last block holds
        // the words; the first is the empty paragraph of a new document.
        let lines = |ui: &ProseUiState| {
            let block = ui.shaped.layout.blocks.last().expect("a block");
            ui.shaped
                .blocks
                .get(&block.block_id)
                .expect("its run")
                .data()
                .line_tops()
                .len()
        };
        assert!(lines(&phone) > lines(&paged) * 2);
        let mut ui = phone;
        let palette = palette();
        let mut surface = RecordingSurface::new();
        ui.paint(&mut surface, &palette);
        let margin = crate::view::paint::margin_ink(&palette);
        let outlined = surface.count(|op| op_has_colour(op, margin));
        assert_eq!(outlined.get(), 0, "no outlined margin");
        let sheet = palette.sheet;
        let slices =
            surface.count(|op| matches!(op, DrawOp::FillRect { color, .. } if *color == sheet));
        let built = ui.column.built_pages(&ui.viewport).expect("a slice");
        assert_eq!(
            slices.get() as usize,
            built.into_iter().count(),
            "one fill a slice"
        );
    }

    /// The colours a test paints with.
    fn palette() -> crate::view::paint::PagePalette {
        crate::view::paint::PagePalette {
            sheet: Color::from_rgba8(255, 253, 249, 255),
            sheet_border: Color::from_rgba8(200, 200, 200, 255),
            shadow: Color::from_rgba8(0, 0, 0, 40),
            text: Color::from_rgba8(20, 20, 20, 255),
            accent: Color::from_rgba8(0, 90, 200, 255),
            warning: Color::from_rgba8(230, 160, 0, 255),
            success: Color::from_rgba8(0, 160, 60, 255),
            error: Color::from_rgba8(200, 30, 30, 255),
        }
    }

    /// `PROSE-UI-362`: a flow shows a footnote under the block that calls
    /// it, below a separator, and the next block under the note. The note
    /// draws its number and its text, and a press on it lands in its text.
    #[test]
    fn a_flow_shows_each_footnote_after_the_block_that_calls_it() {
        let (mut state, _) = laid_out(3, 60);
        let calling = state.root_blocks()[1];
        let _ = state.handle_command(ProseCommand::InsertFootnote {
            block_id: calling,
            pos: Pos::<crate::message::DocChar>::new(4),
            note_text: "A note read on a phone.".to_owned(),
        });
        let mut ui = ProseUiState::default();
        ui.resize(Px::<View>::new(370.0), Px::<View>::new(700.0));
        ui.apply_event(&state.layout_event().expect("a first layout"));
        follow(&mut ui, &mut state);
        let layout = std::sync::Arc::clone(&ui.shaped.layout);
        assert!(layout.flow.is_some(), "a phone reads the flow");
        let index = layout
            .blocks
            .iter()
            .position(|block| block.block_id == crate::events::tree_id(calling))
            .expect("the calling block");
        let block = &layout.blocks[index];
        let note = block.notes.first().expect("the flow carries the note");
        // From the top of the column, where the slices touch.
        let column = |page: Pos<Page>, y: Px<Doc>| ui.column.page_top_y(page) + y;
        let text = ui.shaped.blocks[&block.block_id].data().height();
        let text_bottom = column(block.page_start, block.y_in_page) + text;
        let slot = ui
            .note_slots(note.page)
            .into_iter()
            .find(|slot| slot.footnote_id == note.footnote_id)
            .expect("the slice shows the note");
        let separator = crate::layout::place::NOTE_SEPARATOR;
        let note_top = column(note.page, slot.top);
        assert!(
            (note_top - (text_bottom + separator)).abs() < Px::<Doc>::new(0.01),
            "{note_top:?} against {text_bottom:?}"
        );
        let next = &layout.blocks[index + 1];
        assert!(column(next.page_start, next.y_in_page) >= note_top + note.height);
        let surface = {
            let mut surface = RecordingSurface::new();
            ui.paint(&mut surface, &palette());
            surface
        };
        let number = &ui.shaped.notes[&note.footnote_id];
        assert!(ui.runs.holds(RunKey::Note(note.footnote_id), number));
        let body = &ui.shaped.blocks[&note.block_id];
        assert!(ui.runs.holds(RunKey::Block(note.block_id), body));
        let rule = palette().sheet_border;
        let rules =
            surface.count(|op| matches!(op, DrawOp::StrokeLine { color, .. } if *color == rule));
        assert_eq!(rules.get(), 1, "one separator above the note");
        // A press in the middle of the note lands in its text.
        let y = (note_top + note.height / 2.0 - ui.viewport.scroll_y) * ui.viewport.scale();
        let x = ui.column.left(&ui.viewport).get() + 60.0;
        let hit = ui
            .hit_test(Point::new(Px::<View>::new(x), Px::<View>::new(y.get())))
            .expect("a hit");
        assert_eq!(hit.0, crate::events::block_id(note.block_id));
    }

    /// Whether a draw op lays `colour`.
    fn op_has_colour(op: &DrawOp, colour: Color) -> bool {
        format!("{op:?}").contains(&format!("{colour:?}"))
    }

    /// `PROSE-UI-356`: a canvas that holds the page at its printed size
    /// reads the pages, at any zoom, and asks for no flow.
    #[test]
    fn a_wide_canvas_reads_the_pages_at_any_zoom() {
        let (mut state, mut ui) = view(1200.0, 4, 60);
        assert_eq!(ui.shaped.layout.flow, None);
        assert_eq!(ui.column.gutter, crate::view::column::GUTTER);
        let _ = ui.zoom_to(Scale::<Doc, View>::positive(3.0));
        assert!(!matches!(
            ui.window_request(),
            Some(ProseCommand::FlowWidth { .. })
        ));
        follow(&mut ui, &mut state);
        assert_eq!(ui.shaped.layout.flow, None);
    }

    /// `PROSE-UI-357`: the flow writes nothing, and the paged layout every
    /// page number comes from is the one a view of the pages gets.
    #[test]
    fn a_flow_writes_nothing_and_leaves_the_pages_as_they_were() {
        let (paged, _) = view(1200.0, 60, 80);
        let (mut state, ui) = view(370.0, 60, 80);
        assert!(ui.shaped.layout.flow.is_some());
        let pages = paged.full_layout().expect("a layout").clone();
        let before = state.export_snapshot();
        let held = state.full_layout().expect("a layout").clone();
        assert_eq!(held.flow, None);
        assert_eq!(held.page_count, pages.page_count);
        assert_eq!(held.blocks, pages.blocks);
        assert_eq!(state.word_count().pages, pages.page_count);
        let command = ProseCommand::FlowWidth {
            width: Some(Px::<Doc>::new(250.0)),
            anchor: None,
        };
        assert!(!command.is_mutating());
        let _ = state.handle_command(command);
        let _ = state.layout_event();
        assert_eq!(state.export_snapshot(), before);
        assert_eq!(state.full_layout().expect("a layout").blocks, pages.blocks);
    }

    /// `PROSE-UI-359`: a canvas that changes width lays the flow out again
    /// at the new width, and the line at its top stays there.
    #[test]
    fn a_new_width_lays_the_flow_out_again_and_keeps_the_top_line() {
        let (mut state, mut ui) = view(370.0, 200, 80);
        let target = ui.column.page_top_y(Pos::<Page>::new(30));
        ui.scroll_by(crate::view::tests::down(target.get()));
        follow(&mut ui, &mut state);
        let anchor = ui.top_anchor().expect("a block at the top");
        ui.resize(Px::<View>::new(780.0), Px::<View>::new(360.0));
        let Some(ProseCommand::FlowWidth {
            width,
            anchor: sent,
        }) = ui.window_request()
        else {
            panic!("the new width is asked for");
        };
        assert_eq!(width, Some(Px::<Doc>::new(740.0)));
        assert_eq!(sent, Some(anchor.block));
        let _ = state.handle_command(ProseCommand::FlowWidth {
            width,
            anchor: sent,
        });
        ui.apply_event(&state.layout_event().expect("a layout"));
        assert_eq!(ui.shown_flow(), width);
        let after = ui.top_anchor().expect("a block at the top");
        assert_eq!(after.block, anchor.block);
        assert!(
            (share(after) - share(anchor)).abs() < 0.05,
            "{after:?} {anchor:?}"
        );
        assert_eq!(ui.window_request(), None, "nothing more to ask");
    }

    /// `PROSE-UI-360`: a zoom in a flow scales the text and breaks its lines
    /// again at the width the canvas shows.
    #[test]
    fn a_zoom_in_a_flow_breaks_the_lines_at_the_width_shown() {
        let (mut state, mut ui) = view(370.0, 8, 60);
        let _ = ui.zoom_to(Scale::<Doc, View>::positive(1.5));
        follow(&mut ui, &mut state);
        assert_eq!(ui.viewport.zoom.get(), 1.5);
        assert_eq!(ui.shown_flow(), Some(Px::<Doc>::new(220.0)));
        assert_eq!(ui.column.left(&ui.viewport), Px::<View>::new(20.0));
    }

    /// `PROSE-UI-361`: a point on a line the edge of a slice cuts resolves
    /// to the same character from either side of the edge.
    #[test]
    fn a_line_cut_by_a_slice_edge_resolves_from_either_side() {
        let (_, mut ui) = view(370.0, 40, 80);
        assert_eq!(
            ui.viewport.scroll_y,
            Px::<Doc>::ZERO,
            "the top of the column"
        );
        let block = ui
            .shaped
            .layout
            .blocks
            .iter()
            .find(|block| {
                block.run_cuts.first().is_some_and(|cut| {
                    let run = ui.shaped.blocks.get(&block.block_id);
                    run.is_some_and(|run| {
                        run.data()
                            .line_tops()
                            .iter()
                            .all(|top| (*top - *cut).abs() > Px::<Doc>::new(4.0))
                    })
                })
            })
            .cloned()
            .expect("a block cut inside a line");
        let edge = ui.column.page_top_y(block.page_start.next());
        ui.viewport.scroll_y = ui
            .column
            .clamp_scroll(&ui.viewport, edge - Px::<Doc>::new(300.0));
        let x = ui.column.left(&ui.viewport).get() + 60.0;
        let at = |dy: f32| {
            let y = (edge.get() - ui.viewport.scroll_y.get()) * ui.viewport.scale() + dy;
            Point::new(Px::<View>::new(x), Px::<View>::new(y))
        };
        let above = ui.hit_test(at(-1.5)).expect("a hit above the edge");
        let below = ui.hit_test(at(1.5)).expect("a hit below the edge");
        assert_eq!(above, below);
        assert_eq!(above.0, crate::events::block_id(block.block_id));
    }

    /// `PROSE-UI-363`: while a flow is shown, an edit lays out the flow
    /// alone. A recount catches the pages up without restamping the page
    /// count, and a reader of a page number gets the pages of the edit.
    #[test]
    fn an_edit_in_a_flow_lays_out_the_pages_only_when_they_are_read() {
        let (mut state, mut ui) = view(370.0, 30, 80);
        let pages_before = state.word_count().pages;
        let shaped_before = state.shaped_count();
        let last = *state.root_blocks().last().expect("a block");
        let long = vec!["word"; 4000].join(" ");
        let _ = state.handle_command(ProseCommand::InsertText {
            block_id: last,
            pos: Pos::<crate::message::DocChar>::ZERO,
            text: long,
        });
        ui.apply_event(&state.layout_event().expect("a layout"));
        assert!(ui.shaped.layout.flow.is_some());
        assert_eq!(state.shaped_count(), shaped_before, "the pages wait");
        let _ = state.handle_command(ProseCommand::CountWords);
        assert!(
            state.shaped_count() > shaped_before,
            "the pause lays them out"
        );
        assert_eq!(state.word_count().pages, pages_before, "no restamp");
        let pages = state.paginate(&[]).page_count;
        assert!(pages > pages_before, "{pages:?} against {pages_before:?}");
        assert_eq!(state.word_count().pages, pages);
    }
}
