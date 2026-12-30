//! The layout the engine hands the view: the pages it paginates, the window
//! it carries, and the font faces it shapes on
//! (`features/ambre-spec-prose-pagination.md`).

use super::state::{Faces, LayoutBasis, ProseState, Remeasure, Stamp, WINDOW_MARGIN};
use crate::logic::document;
use crate::logic::layout::pass::PageLayout;
use crate::logic::layout::reflow::{Paginator, Sheet};
use crate::logic::layout::run::ShapedLayout;
use crate::logic::outcome::{ProseOutcome, tree_id};
use crate::message::{Page, ProseEvent};
use ambre_client_core::TypedPunctuation;
use ambre_core::Count;
use ambre_core::index::Pos;
use loro::TreeID;

impl ProseState {
    /// Lay the document out, reusing what the last layout measured.
    ///
    /// The one place a page number, a break position or a measured height
    /// comes from. Each is derived on every call, never read back from the
    /// document (`PROSE-033`, `PROSE-064`). Every block written to since the
    /// last layout is re-measured, whoever wrote it (`PROSE-123`). `dirty`
    /// adds to those, and a layout with nothing written re-measures nothing
    /// (`PROSE-083`). The
    /// first call builds the paginator, since loading the faces costs more
    /// than a document that is never laid out should pay. The page count of
    /// the word count is stamped from the layout taken (`PROSE-FEAT-126`).
    ///
    /// While the view reads a flow, the paged layout keeps its edits pending.
    /// They are taken here first: a page number read is never stale
    /// (`PROSE-UI-363`).
    pub fn paginate(&mut self, dirty: &[TreeID]) -> &PageLayout {
        let (dirty, edit) = self.take_dirty(dirty);
        self.paginate_flow(&dirty, edit);
        self.paginate_pages(dirty, edit)
    }

    /// The blocks written since the last layout, `dirty` added, and what
    /// the edit asks a layout to re-measure.
    fn take_dirty(&mut self, dirty: &[TreeID]) -> (Vec<TreeID>, Remeasure) {
        let mut dirty = dirty.to_vec();
        // Loro hands over the events of an import at the next commit, so
        // flush them first. A commit with nothing pending writes nothing.
        self.doc.commit();
        dirty.extend(self.touched.take(&self.doc));
        self.spelling_touched(&dirty);
        let edit = if self.touched.take_structural() {
            Remeasure::Structure
        } else {
            Remeasure::Text
        };
        (dirty, edit)
    }

    /// Lay out what the view draws, and no more (`PROSE-UI-363`).
    ///
    /// While the view reads a flow, the paged layout is not on screen. It
    /// keeps the edits pending. The next reader of a page number lays it out
    /// through [`Self::paginate`]. A keystroke then pays one layout.
    fn paginate_view(&mut self) {
        if self.flow_width.is_none() {
            let _ = self.paginate(&[]);
            return;
        }
        let (dirty, edit) = self.take_dirty(&[]);
        self.paginate_flow(&dirty, edit);
        self.paged_dirty.extend(dirty);
        if edit == Remeasure::Structure {
            self.paged_edit = Remeasure::Structure;
        }
    }

    /// Bring the paged layout up to date with `dirty` and with its pending
    /// edits, then stamp its page count (`PROSE-FEAT-126`).
    fn paginate_pages(&mut self, dirty: Vec<TreeID>, edit: Remeasure) -> &PageLayout {
        self.paged_catch_up(dirty, edit, Stamp::Pages)
    }

    /// Bring the paged layout up to date, and stamp its page count when
    /// `stamp` asks for it.
    fn paged_catch_up(&mut self, dirty: Vec<TreeID>, edit: Remeasure, stamp: Stamp) -> &PageLayout {
        let mut dirty = dirty;
        dirty.extend(self.paged_dirty.drain());
        let structural = edit == Remeasure::Structure
            || std::mem::replace(&mut self.paged_edit, Remeasure::Text) == Remeasure::Structure;
        let faces = &self.faces;
        let window = self.window;
        let paginator = self.paginator.get_or_insert_with(|| {
            let mut paginator = Paginator::new();
            for bytes in faces {
                paginator.register_faces(bytes);
            }
            paginator.aim(window);
            paginator
        });
        let layout = if structural {
            paginator.reflow(&self.doc, &self.roots, &dirty)
        } else {
            paginator.reflow_text(&self.doc, &self.roots, &dirty)
        };
        if stamp == Stamp::Pages {
            self.word_count.pages = layout.page_count;
        }
        layout
    }

    /// Bring the paged layout up to date at a pause, without the stamp of
    /// its page count a recount must not make (`PROSE-FEAT-125`,
    /// `PROSE-UI-363`). Nothing is laid out when nothing is pending.
    pub(super) fn settle_pages(&mut self) {
        if !self.paged_dirty.is_empty() || self.paged_edit == Remeasure::Structure {
            let _ = self.paged_catch_up(Vec::new(), Remeasure::Text, Stamp::Nothing);
        }
    }

    /// Lay the flow the view reads out again, when it reads one
    /// (`PROSE-UI-354`).
    ///
    /// The flow takes the edits the paged layout takes, so the same blocks
    /// are dirty. Its tables of contents list the pages of the paged layout:
    /// a slice of the flow is no page (`PROSE-UI-357`). A new width lays it
    /// out whole (`PROSE-UI-359`).
    fn paginate_flow(&mut self, dirty: &[TreeID], edit: Remeasure) {
        let Some(width) = self.flow_width else {
            self.flow = None;
            return;
        };
        let faces = &self.faces;
        let window = self.window;
        let flow = self.flow.get_or_insert_with(|| {
            let mut flow = Paginator::new();
            for bytes in faces {
                flow.register_faces(bytes);
            }
            flow.aim(window);
            flow
        });
        let sheet = Sheet::Flow(width);
        let edit = if flow.sheet() == sheet {
            edit
        } else {
            Remeasure::Structure
        };
        flow.set_sheet(sheet);
        let mut dirty = dirty.to_vec();
        if let Some(paged) = self.paginator.as_ref() {
            flow.take_toc_pages(paged.toc_pages());
            dirty.extend(flow.take_ref_pages(&self.doc, &self.roots, paged.ref_pages()));
        }
        let dirty = dirty.as_slice();
        let _ = if edit == Remeasure::Structure {
            flow.reflow(&self.doc, &self.roots, dirty)
        } else {
            flow.reflow_text(&self.doc, &self.roots, dirty)
        };
    }

    /// The paginator whose layout the view draws: the flow when the view
    /// asked for one, the pages otherwise.
    fn shown_paginator(&mut self) -> Option<&mut Paginator> {
        if self.flow_width.is_some() {
            self.flow.as_mut()
        } else {
            self.paginator.as_mut()
        }
    }

    /// Lay the view out as a flow `width` wide, or as the pages for `None`,
    /// and carry the pages around `anchor` (`PROSE-UI-354`, `PROSE-UI-359`).
    /// It writes nothing (`PROSE-UI-357`).
    pub(super) fn set_flow_width(
        &mut self,
        width: Option<ambre_core::Px<ambre_core::Doc>>,
        anchor: Option<crate::message::BlockId>,
    ) -> ProseOutcome {
        self.flow_width = width;
        match anchor {
            Some(block) => self.show_block(&tree_id(block)),
            None => {
                self.paginate_view();
                ProseOutcome::nothing()
            }
        }
    }

    /// The layout as it stands, with the shaped runs the view draws on it
    /// (`features/ambre-spec-prose-page-rendering.md section 2`).
    ///
    /// It lays out first, so a caller never hands over a layout older than
    /// the document. Each call carries the paginator's version, and the view
    /// drops one older than what it holds (`PROSE-UI-016`).
    ///
    /// It carries the pages the view last asked for (`PROSE-125`). The runs
    /// of those pages are held first, and a run far from them is dropped
    /// (`PROSE-136`, `PROSE-137`).
    pub fn shaped_layout(&mut self) -> ShapedLayout {
        self.paginate_view();
        let window = self.window;
        let shown = if self.flow_width.is_some() {
            self.flow.as_mut()
        } else {
            self.paginator.as_mut()
        };
        let (document, roots) = (&self.doc, &self.roots);
        let mut layout: ShapedLayout = shown
            .map(|paginator| {
                let _ = paginator.hold((document, roots), window);
                let bands =
                    paginator.band_pages(document, roots, window, self.document_name.as_ref());
                let mut layout = paginator.window(window);
                layout.band_pages = bands;
                layout
            })
            .unwrap_or_default();
        let locale = crate::logic::document::read_locale(&self.doc, &self.roots);
        layout.typography = locale
            .as_ref()
            .filter(|_| self.punctuation == TypedPunctuation::Typographic)
            .and_then(crate::logic::typography::Typography::of_language);
        layout.measure = ambre_client_core::DocumentLocale::from_register(
            locale.as_ref().map(ambre_core::Validated::as_str),
        )
        .measure_system();
        layout
    }

    /// Take what the punctuation the reader types becomes. The next layout tells
    /// the view, which chooses each form (`PROSE-FEAT-473`).
    pub const fn set_typed_punctuation(&mut self, punctuation: TypedPunctuation) {
        self.punctuation = punctuation;
    }

    /// Carry the pages `first` to `last` in the layouts handed from now on.
    pub(super) fn show_pages(&mut self, first: Pos<Page>, last: Pos<Page>) -> ProseOutcome {
        self.window = first.min(last).through(first.max(last));
        ProseOutcome::nothing()
    }

    /// Carry the pages around the one `block` starts on (`PROSE-UI-212`).
    pub(super) fn show_block(&mut self, block: &TreeID) -> ProseOutcome {
        self.paginate_view();
        let page = self.page_showing(block);
        // The view waits for this layout, so the same window is handed over
        // again (`PROSE-UI-696`).
        self.handed = None;
        match page {
            Some(page) => self.show_pages(page - WINDOW_MARGIN, page + WINDOW_MARGIN),
            None => ProseOutcome::nothing(),
        }
    }

    /// The page that shows `block`: its own, that of the table around it, or
    /// that of the note it holds the text of.
    fn page_showing(&mut self, block: &TreeID) -> Option<Pos<Page>> {
        let tree = document::blocks(&self.doc);
        let paginator = self.shown_paginator()?;
        let mut above = Some(*block);
        while let Some(id) = above {
            if let Some(page) = paginator.page_of(&id) {
                return Some(page);
            }
            above = super::lists::parent_of(&tree, &id);
        }
        let mut notes = paginator.layout().blocks.iter().flat_map(|b| &b.notes);
        notes
            .find(|note| note.block_id == *block)
            .map(|note| note.page)
    }

    /// The layout for the view, when the document or its faces changed since
    /// the last one handed over (`PROSE-UI-006`).
    ///
    /// The Logic thread calls it after every command, import and face
    /// delivery. The view receives a layout already computed and shaped, and
    /// never lays text out itself. A caret move writes nothing, so it lays
    /// nothing out and sends nothing.
    pub fn layout_event(&mut self) -> Option<ProseEvent> {
        self.doc.commit();
        let basis = LayoutBasis {
            frontiers: self.doc.state_frontiers(),
            faces: self.face_count(),
            window: self.window,
            flow: self.flow_width,
            punctuation: self.punctuation,
            name: self.document_name.clone(),
        };
        if self.handed.as_ref() == Some(&basis) {
            return None;
        }
        let mut shaped = self.shaped_layout();
        // A picture on a page the view is handed counts as painted, and one
        // nothing holds yet is asked for (`PROSE-FEAT-320`).
        let mut addresses: Vec<_> = shaped
            .pictures
            .values()
            .filter_map(|shape| shape.address.clone())
            .collect();
        addresses.sort_unstable();
        addresses.dedup();
        self.want_pictures_of(addresses);
        self.handed_version = self.handed_version.next();
        shaped.version = self.handed_version;
        self.handed = Some(basis);
        // A layout no one else holds is freed here, on this thread. One the
        // view still holds is kept, so its last handle is this one.
        self.in_view
            .retain(|layout| std::sync::Arc::strong_count(layout) > 1);
        let shaped = std::sync::Arc::new(shaped);
        self.in_view.push(std::sync::Arc::clone(&shaped));
        Some(ProseEvent::LayoutShaped {
            layout: crate::message::SharedLayout::from_arc(shaped),
        })
    }

    /// Go on with the view of `former`, whose document this state now holds
    /// (`AUTHOR-053`).
    ///
    /// The view keeps what it applied and which layout it drew. A count that
    /// began again would drop the next layouts, and move each letter past a
    /// change the view had seen.
    pub fn take_view_of(&mut self, former: &mut Self) {
        self.catchup = std::mem::take(&mut former.catchup);
        self.handed_version = former.handed_version;
        self.in_view = std::mem::take(&mut former.in_view);
        self.window = former.window;
        self.flow_width = former.flow_width;
        self.handed = None;
    }

    /// The view starts over: it holds no layout of this document, and applied
    /// no change of its text. The next layout is handed over whole.
    pub fn view_starts_over(&mut self) {
        self.catchup = super::catchup::CatchUp::default();
        self.handed = None;
    }

    /// The whole layout the paginator holds, beyond the window handed over.
    #[cfg(test)]
    pub(crate) fn full_layout(&self) -> Option<&crate::logic::layout::pass::PageLayout> {
        self.paginator.as_ref().map(Paginator::layout)
    }

    /// How many blocks hold their run in the paginator now (`PROSE-136`).
    #[cfg(test)]
    pub(crate) fn runs_held(&self) -> ambre_core::Count<crate::logic::layout::measure::ShapedRuns> {
        self.paginator.as_ref().map_or(
            ambre_core::Count::<crate::logic::layout::measure::ShapedRuns>::ZERO,
            Paginator::runs_held,
        )
    }

    /// How many runs the paginator has shaped, over its life.
    #[cfg(test)]
    pub(crate) fn shaped_count(
        &self,
    ) -> ambre_core::Count<crate::logic::layout::measure::ShapedRuns> {
        self.paginator.as_ref().map_or(
            ambre_core::Count::<crate::logic::layout::measure::ShapedRuns>::ZERO,
            Paginator::shaped,
        )
    }

    /// Every copy of a face this document reads: its list, then its measuring
    /// context, one handle per copy each (`CANVAS-097`).
    ///
    /// A caller checks each handle against the copy the thread holds, so a
    /// document that cloned a face shows a handle no registry holds.
    pub fn face_copies(&mut self) -> Vec<ambre_draw::FontFace> {
        let mut copies = self.faces.clone();
        if let Some(paginator) = self.paginator.as_mut() {
            copies.extend(paginator.face_copies());
        }
        if let Some(flow) = self.flow.as_mut() {
            copies.extend(flow.face_copies());
        }
        copies
    }

    /// How many faces this document measures on (`PROSE-115`).
    ///
    /// Zero means every run shapes into tofu: the measuring context is sealed
    /// and nothing has been handed to it yet.
    #[must_use]
    pub fn face_count(&self) -> Count<Faces> {
        Count::<Faces>::of(self.faces.len())
    }

    /// Hand the document the faces pagination measures on (`PROSE-114`).
    ///
    /// A measurer holds nothing until this is called, so a layout taken before
    /// it shapes every run into tofu. A face that arrives after a layout was
    /// measured invalidates it, and the next call recomputes in full
    /// (`PROSE-111`).
    pub fn load_faces(&mut self, faces: &[ambre_draw::FontFace]) {
        for bytes in faces {
            if let Some(paginator) = self.paginator.as_mut() {
                paginator.register_faces(bytes);
            }
            if let Some(flow) = self.flow.as_mut() {
                flow.register_faces(bytes);
            }
            self.faces.push(bytes.clone());
        }
    }
}
