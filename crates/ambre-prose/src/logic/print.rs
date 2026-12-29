//! The PDF export's walk over the pages
//! (`features/ambre-spec-prose-pdf-export.md section 3`).
//!
//! The walk reads the layout the engine already holds, one page at a time,
//! and never places a block again (`PROSE-IO-037`). Each page is drawn by
//! the screen's walk onto a recorded page, and the PDF converter module
//! writes the recorded pages (`PDF-009`). The walk runs in slices, as every
//! Prose export does. The Logic thread serves the other documents and the
//! view between two of them (`PROSE-IO-048`, `ARCH-030`).
//!
//! A page far from the view needs the runs the paginator dropped. A slice
//! shapes some of them, up to [`PRINT_SHAPE_ROOM`], and the job holds them.
//! The slice that finds every run of the page shaped draws the page, and
//! nothing else. So no slice both shapes and draws (`PROSE-IO-103`).
//!
//! A command that writes the document lands the running export first, and
//! a remote delta settles it first (`PROSE-IO-100`, `ARCH-031`). The layout
//! therefore holds the document as it stood when the export began, for the
//! length of the walk (`PROSE-IO-038`).

use std::collections::HashMap;

use ambre_bus::interop::{Direction, FileFormat, InteropError, Outcome, Steps};
use ambre_client_core::DocumentLocale;
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Count, Doc, PrintUnit, Pt, Px};
use ambre_draw::list::{
    ListRecorder, PrintDocument, PrintLink, PrintMeta, PrintPage, PrintTarget, PrintedPages,
    RecorderTables,
};
use ambre_draw::{Affine, DrawSurface, Rect};
use loro::TreeID;

use super::ProseState;
use crate::logic::document;
use crate::logic::layout::geometry::PageBox;
use crate::logic::layout::run::{RunChar, ShapedRun};
use crate::message::Page;
use crate::message::{BlockType, ConversionReport, DocChar, PdfExport, ProseConstruct};
use crate::ui::print::{LinkArea, LinkSource, LinkTo, PrintedBlock, link_areas};
use crate::ui::state::ProseUiState;

/// The characters one slice of a running PDF export shapes again, at most.
/// The first block of a slice is shaped whole, whatever its length. The
/// `print_slice` operation of `benches/instructions.rs` holds every slice of
/// a page to its budget row (`PROSE-IO-103`).
pub(super) const PRINT_SHAPE_ROOM: Len<RunChar> = Len::new(500);

/// How much shaping one step of a print may do.
#[derive(Clone, Copy)]
enum ShapeRoom {
    /// Up to this many characters, then the step ends.
    Chars(Len<RunChar>),
    /// Every run the page needs, then the step draws the page.
    Page,
}

/// What one step of a print did.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    /// It shaped runs of the next page, and drew nothing.
    Shaped,
    /// It drew the next page.
    Drew,
    /// It could do nothing: no paginator, or no page left.
    Stuck,
}

/// A PDF export between two slices: the view it prints from, the pages
/// recorded so far, and where each link leads.
pub(super) struct PrintJob {
    view: Box<ProseUiState>,
    document: PrintDocument,
    tables: RecorderTables,
    /// The spans of each block that lead somewhere, a table of contents
    /// aside.
    sources: HashMap<TreeID, Vec<LinkSource>>,
    /// The headings each table of contents lists, in the order of its lines.
    tocs: HashMap<TreeID, Vec<TreeID>>,
    /// Where each block of the flow starts: its page, and its top on it.
    places: HashMap<TreeID, (Pos<Page>, Px<Doc>)>,
    /// What the file carries and loses, beside the pages.
    report: ConversionReport,
    /// The file of each picture the export fetched, by address, read once
    /// for every page that shows it (`PROSE-IO-107`).
    pictures: HashMap<
        ambre_core::Validated<ambre_core::ContentHash>,
        std::sync::Arc<crate::message::PrintedPicture>,
    >,
    /// The runs shaped again for the next page, each block once. A block
    /// the page breaks keeps its run for the page after (`PROSE-IO-037`).
    /// `None` marks a block that shaped into no run.
    shaped: Vec<(TreeID, Option<ShapedRun>)>,
    /// The next page to draw.
    next: Pos<Page>,
    /// The pages drawn so far, as the progress counts them.
    printed: Count<Steps>,
    /// Every page of the layout, as the progress counts them.
    total: Count<Steps>,
}

impl PrintJob {
    /// The pages drawn so far.
    pub(super) fn printed(&self) -> Count<Steps> {
        self.printed
    }

    /// Every page of the layout.
    pub(super) fn total(&self) -> Count<Steps> {
        self.total
    }

    /// The recorded file and its report, once every page is drawn.
    pub(super) fn finish(self) -> (PrintDocument, ConversionReport) {
        (self.document, self.report)
    }
}

impl ProseState {
    /// Start the walk of a PDF export under `options`.
    ///
    /// # Errors
    ///
    /// [`InteropError::Stopped`] when the layout names a script it had no
    /// face for: its page numbers are not ones to hand out (`PROSE-112`).
    pub(super) fn print_start(
        &mut self,
        options: &PdfExport,
        fetched: HashMap<
            ambre_core::Validated<ambre_core::ContentHash>,
            ambre_core::Payload<ambre_core::MediaBytes>,
        >,
    ) -> Result<PrintJob, InteropError> {
        // The layout the screen shows, brought up to the document. A
        // document already laid out places nothing again.
        let layout = self.paginate(&[]).clone();
        if !layout.missing_scripts.is_empty() {
            return Err(InteropError::Stopped(ambre_core::StopCause::FontsLoading));
        }
        let tree = document::blocks(&self.doc);
        let places = layout
            .blocks
            .iter()
            .map(|block| {
                (
                    block.block_id,
                    (
                        block.page_start,
                        layout.part_on(block.page_start).body_top() + block.y_in_page,
                    ),
                )
            })
            .collect();
        let tocs = layout
            .blocks
            .iter()
            .filter(|block| block.block_type == BlockType::Toc)
            .filter_map(|block| {
                let toc = crate::logic::document::toc::build(
                    &self.doc,
                    &tree,
                    &block.block_id,
                    &HashMap::new(),
                )?;
                let headings = toc
                    .entries
                    .iter()
                    .map(|entry| crate::logic::outcome::tree_id(entry.block_id))
                    .collect();
                Some((block.block_id, headings))
            })
            .collect();
        let mut report = ConversionReport::new(Direction::Export, FileFormat::Pdf);
        // Each picture goes into the file as its stored bytes. One whose
        // bytes did not come back is a placeholder, and the report names it
        // (`PROSE-IO-008`).
        let pictures: HashMap<_, _> = fetched
            .into_iter()
            .filter_map(|(address, bytes)| {
                Some((
                    address,
                    std::sync::Arc::new(crate::logic::document::picture::printed(&bytes)?),
                ))
            })
            .collect();
        let missing = layout
            .blocks
            .iter()
            .filter(|block| block.block_type == BlockType::Image)
            .filter(|block| {
                crate::logic::document::picture::read_image(&tree, &block.block_id)
                    .and_then(|record| record.address)
                    .is_none_or(|address| !pictures.contains_key(&address))
            })
            .count();
        if missing > 0 {
            report.record_count(
                ProseConstruct::Feature(crate::message::UnsupportedFeature::PictureMissing),
                Outcome::Approximated,
                Count::of(missing),
            );
        }
        let stored = document::read_locale(&self.doc, &self.roots);
        let document_locale =
            DocumentLocale::from_register(stored.as_ref().map(ambre_core::Validated::as_str));
        let mut document = PrintDocument::new(sheet_size(&layout.first_part.sheet));
        document.meta = PrintMeta {
            title: self.title(),
            language: ambre_client_core::locale::resolve(Some(&options.language), &document_locale),
        };
        Ok(PrintJob {
            view: Box::new(ProseUiState::printing(&self.suggestions_event())),
            document,
            tables: RecorderTables::default(),
            sources: self.link_sources(),
            tocs,
            places,
            report,
            pictures,
            shaped: Vec::new(),
            next: Pos::<Page>::ZERO,
            printed: Count::ZERO,
            // A PDF export takes one step a page.
            total: Count::of(layout.page_count.to_usize()),
        })
    }

    /// Every span of the document that leads somewhere: each link a reader
    /// may open, and each cross reference.
    fn link_sources(&self) -> HashMap<TreeID, Vec<LinkSource>> {
        let mut sources: HashMap<TreeID, Vec<LinkSource>> = HashMap::new();
        for link in crate::logic::document::link::links(&self.doc, &self.roots) {
            // A target the view would not open is no link in the file
            // either (`PROSE-UI-153`).
            if !crate::logic::document::link::openable(&link.url) {
                continue;
            }
            sources
                .entry(crate::logic::outcome::tree_id(link.block_id))
                .or_default()
                .push(LinkSource {
                    span: crate::ui::answered_span(link.start, link.end),
                    to: LinkTo::Address(link.url),
                });
        }
        for anchor in document::anchors(
            &self.doc,
            &self.roots,
            crate::logic::document::mark::MarkRoot::CrossRef,
            crate::logic::document::xref::decode,
        ) {
            let (target, _) = anchor.value;
            // A note is no block of the body: its reader goes to its call.
            let target = match target {
                crate::message::CrossRefTarget::Block(block) => {
                    crate::logic::outcome::tree_id(block)
                }
                crate::message::CrossRefTarget::Note(_) => {
                    let layout = self.paginator.as_ref().map(|paginator| paginator.layout());
                    match layout.and_then(|l| crate::logic::document::xref::place(l, target)) {
                        Some((block, _)) => block,
                        None => continue,
                    }
                }
            };
            let carrier = anchor.offset + Len::<DocChar>::new(1);
            sources.entry(anchor.block).or_default().push(LinkSource {
                span: crate::ui::answered_span(anchor.offset, carrier),
                to: LinkTo::Block(target),
            });
        }
        sources
    }

    /// Draw up to `room` more pages of `job`, each with every run it needs
    /// shaped first. The run of a block the paginator dropped is shaped for
    /// the print alone (`PROSE-IO-037`).
    pub(super) fn print_pages(&mut self, job: &mut PrintJob, room: Count<Steps>) {
        let stop = job.printed.plus(room).min(job.total);
        while job.printed < stop {
            if self.print_step(job, ShapeRoom::Page) == Step::Stuck {
                break;
            }
        }
    }

    /// Take one slice of `job`: shape up to [`PRINT_SHAPE_ROOM`] of the
    /// runs the next page needs, or draw that page once none is left
    /// (`PROSE-IO-103`).
    pub(super) fn print_slice(&mut self, job: &mut PrintJob) {
        let _ = self.print_step(job, ShapeRoom::Chars(PRINT_SHAPE_ROOM));
    }

    /// Shape what `room` allows of the runs the next page needs. Draw the
    /// page when no run is left to shape, or when `room` takes the page
    /// whole.
    fn print_step(&mut self, job: &mut PrintJob, room: ShapeRoom) -> Step {
        let Some(paginator) = self.paginator.as_mut() else {
            return Step::Stuck;
        };
        if job.printed >= job.total {
            return Step::Stuck;
        }
        let page = job.next;
        let wanted: Vec<(TreeID, Len<RunChar>)> = paginator
            .print_dropped(page.through(page))
            .into_iter()
            .filter(|(id, _)| !job.shaped.iter().any(|(held, _)| held == id))
            .collect();
        if !wanted.is_empty() {
            let ids = match room {
                ShapeRoom::Page => wanted.iter().map(|(id, _)| *id).collect(),
                ShapeRoom::Chars(limit) => within(&wanted, limit),
            };
            let mut runs: HashMap<TreeID, ShapedRun> = paginator
                .print_reshape((&self.doc, &self.roots), &ids)
                .into_iter()
                .collect();
            job.shaped
                .extend(ids.iter().map(|id| (*id, runs.remove(id))));
            if let ShapeRoom::Chars(_) = room {
                return Step::Shaped;
            }
        }
        let shaped = job
            .shaped
            .iter()
            .filter_map(|(id, run)| Some((*id, run.clone()?)))
            .collect();
        job.view
            .take_print_window(paginator.print_window(page.through(page), shaped));
        // The markers of the list items, shaped as the screen shapes them,
        // so the page prints the bullet and the number it shows.
        let (font_cx, layout_cx) = paginator.print_contexts();
        job.view.shape_print_markers(font_cx, layout_cx);
        // The pictures this page shows, each as the file the export fetched.
        job.view.pictures = job
            .view
            .shaped
            .pictures
            .values()
            .filter_map(|shape| {
                let address = shape.address.clone()?;
                let file = job.pictures.get(&address)?;
                Some((
                    address,
                    crate::message::PictureShown::Printed(std::sync::Arc::clone(file)),
                ))
            })
            .collect();
        let scale = Affine::scale(1.0 / f64::from(Pt::DOC_PX));
        let sheet = sheet_size(&job.view.shaped.layout.part_on(page).sheet);
        job.document.resize(sheet);
        let mut recorder = ListRecorder::new(&mut job.document, &mut job.tables);
        recorder.push_transform(scale);
        let printed = job.view.print_page(&mut recorder, page);
        recorder.pop_transform();
        recorder.finish();
        // The sources of the blocks the page drew, not of the document.
        let mut sources: HashMap<TreeID, Vec<LinkSource>> = printed
            .iter()
            .filter_map(|block| Some((block.block, job.sources.get(&block.block)?.clone())))
            .collect();
        for (block, links) in toc_sources(&job.tocs, &printed) {
            sources.entry(block).or_default().extend(links);
        }
        let on = page.as_axis::<PrintedPages>();
        let links = link_areas(&printed, &sources)
            .into_iter()
            .filter_map(|area| print_link(on, area, &job.places))
            .collect::<Vec<_>>();
        job.document.links.extend(links);
        job.next += Len::<Page>::new(1);
        job.printed = job.printed.incremented();
        // A block the page broke shows on the next page too: its run stays.
        let next = job.next;
        let carried = paginator.print_dropped(next.through(next));
        job.shaped
            .retain(|(id, _)| carried.iter().any(|(next, _)| next == id));
        Step::Drew
    }
}

/// The size of the pages of `sheet`, in the points of the file
/// (`PROSE-FEAT-545`).
fn sheet_size(sheet: &PageBox) -> PrintPage {
    PrintPage {
        width: sheet.page_width.to_pt(),
        height: sheet.page_height.to_pt(),
    }
}

/// The first blocks of `wanted` whose characters fit in `limit`, and at
/// least the first one: a block longer than `limit` is shaped alone.
fn within(wanted: &[(TreeID, Len<RunChar>)], limit: Len<RunChar>) -> Vec<TreeID> {
    let mut used = Len::<RunChar>::ZERO;
    wanted
        .iter()
        .enumerate()
        .take_while(|(index, (_, len))| {
            used += *len;
            *index == 0 || used <= limit
        })
        .map(|(_, (id, _))| *id)
        .collect()
}

/// The lines of each table of contents `printed` drew, each leading to the
/// heading it lists. Line `n` of the run is entry `n` (`crate::logic::document::toc::lines`).
fn toc_sources(
    tocs: &HashMap<TreeID, Vec<TreeID>>,
    printed: &[PrintedBlock],
) -> Vec<(TreeID, Vec<LinkSource>)> {
    printed
        .iter()
        .filter_map(|block| {
            let headings = tocs.get(&block.block)?;
            let mut start = Pos::<RunChar>::ZERO;
            let links = block
                .run
                .data()
                .text()
                .split('\n')
                .zip(headings)
                .map(|(line, heading)| {
                    let end = start + ambre_core::char_len(line).as_axis::<RunChar>();
                    let span = Span::<RunChar>::new(start, end);
                    // The line break the entry ends on.
                    start = end + Len::<RunChar>::new(1);
                    LinkSource {
                        span,
                        to: LinkTo::Block(*heading),
                    }
                })
                .collect();
            Some((block.block, links))
        })
        .collect()
}

/// The link of `area` on the page `on`, in points. A link to a block the
/// layout does not place leads nowhere, and writes nothing.
fn print_link(
    on: Pos<PrintedPages>,
    area: LinkArea,
    places: &HashMap<TreeID, (Pos<Page>, Px<Doc>)>,
) -> Option<PrintLink> {
    let target = match area.to {
        LinkTo::Address(url) => PrintTarget::Address(url),
        LinkTo::Block(block) => {
            let (page, top) = places.get(&block)?;
            PrintTarget::Place {
                page: page.as_axis::<PrintedPages>(),
                y: top.to_pt(),
            }
        }
    };
    let points = 1.0 / f64::from(Pt::DOC_PX);
    let rect = area.area;
    Some(PrintLink {
        page: on,
        area: Rect::new(
            rect.x0 * points,
            rect.y0 * points,
            rect.x1 * points,
            rect.y1 * points,
        ),
        target,
    })
}

/// The unit tests of the `print` module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "print_tests.rs"]
mod tests;
