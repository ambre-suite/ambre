//! The caret in a header or a footer: the way in, the way back, and what the
//! view shows of it (`features/ambre-spec-prose-headers-footers.md section 4`).
//!
//! The text of a band is a block the ordinary commands edit
//! (`PROSE-FEAT-160`). A band is drawn on every page, so the view keeps the
//! page its caret is on. It also keeps the place of the body it goes back to.

use ambre_core::index::Pos;
use ambre_core::{
    Authored, Commands, Doc, Instant, Name, Ordinal, Point, Px, Seq, StaticKey, Validated, View,
};

use crate::logic::document::MetaKey;
use crate::logic::layout::pass::PartLayout;
use crate::logic::layout::run::{BandRun, LayoutVersion, ParleyRunData, RunChar};
use crate::logic::outcome::{block_id, tree_id};
use crate::message::{
    Align, BandState, BlockId, CursorPosition, DocChar, FirstPage, HeaderField, HfTarget, Page,
    Part, ProseCommand, ProseEvent, SectionEdit,
};
use crate::ui::caret::Spot;
use crate::ui::column::DocPos;
use crate::ui::state::{ProseUiState, SendResult, SyncHold};

/// The room of the frame left and right of the text of a band.
const FRAME_SIDE: Px<Doc> = Px::<Doc>::new(12.0);
/// The room of the frame over and under the text of a band.
const FRAME_ROOM: Px<Doc> = Px::<Doc>::new(8.0);

/// The top or the bottom of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BandSide {
    /// The band at the top.
    Header,
    /// The band at the bottom.
    Footer,
}

impl BandSide {
    /// The command that shows or hides this side: the one of the document, or
    /// the one of the section the break `part` opens.
    #[must_use]
    pub fn shown(self, part: Option<BlockId>, enabled: BandState) -> ProseCommand {
        match (self, part) {
            (Self::Header, None) => ProseCommand::SetHeaderEnabled { shown: enabled },
            (Self::Footer, None) => ProseCommand::SetFooterEnabled { shown: enabled },
            (side, Some(block_id)) => ProseCommand::SetSection {
                block_id,
                edit: match side {
                    Self::Header => SectionEdit::Header(enabled),
                    Self::Footer => SectionEdit::Footer(enabled),
                },
            },
        }
    }

    /// The command that puts `field` in this side, at `pos`.
    fn insert(
        self,
        part: Option<BlockId>,
        field: HeaderField,
        target: HfTarget,
        pos: Pos<DocChar>,
    ) -> ProseCommand {
        match self {
            Self::Header => ProseCommand::InsertHeaderField {
                part,
                field,
                target,
                pos,
            },
            Self::Footer => ProseCommand::InsertFooterField {
                part,
                field,
                target,
                pos,
            },
        }
    }

    /// The name of this side, in the interface language.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Header => ambre_commands::tr!("Header"),
            Self::Footer => ambre_commands::tr!("Footer"),
        }
    }
}

ambre_core::define_flag! {
    /// Whether the user can only read the document. The way into a hidden
    /// band writes a setting, so a reader has none (`PROSE-UI-611`).
    pub enum ReadsOnly {
        /// They write it.
        Writes,
        /// They read it.
        Reads,
    }
}

/// The band that holds the caret of a user who writes, as the panel, the
/// creation bar and the phone bar read it (`PROSE-UI-608`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BandFocus {
    /// The side.
    pub side: BandSide,
    /// Every page, or the first page alone.
    pub target: HfTarget,
    /// The alignment of its text.
    pub align: Align,
    /// The section that holds it, in a document of several.
    pub section: Option<Ordinal<Part>>,
}

impl BandFocus {
    /// The label on the frame (`PROSE-UI-605`).
    #[must_use]
    pub fn label(self) -> String {
        let words = match (self.side, self.target) {
            (side, HfTarget::Regular) => side.title(),
            (BandSide::Header, HfTarget::FirstPage) => ambre_commands::tr!("Header, first page"),
            (BandSide::Footer, HfTarget::FirstPage) => ambre_commands::tr!("Footer, first page"),
        };
        match self.section {
            // A change of this band reaches every section that draws it, so
            // the frame names the one that holds it (`PROSE-UI-767`).
            Some(number) => ambre_commands::trf!("{} of section {}", words, number.get()),
            None => words.to_owned(),
        }
    }

    /// What an empty band reads (`PROSE-UI-606`).
    #[must_use]
    pub fn hint(self) -> &'static str {
        match (self.side, self.target) {
            (side, HfTarget::Regular) => side.title(),
            (BandSide::Header, HfTarget::FirstPage) => {
                ambre_commands::tr!("Header of the first page")
            }
            (BandSide::Footer, HfTarget::FirstPage) => {
                ambre_commands::tr!("Footer of the first page")
            }
        }
    }
}

/// What a control of the panel or of the phone bar asks of the bands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandPick {
    /// Show or hide a side.
    Side(BandSide, BandState),
    /// Turn the bands of the first page on or off.
    FirstPage(FirstPage),
    /// A field at the caret.
    Field(HeaderField),
    /// The alignment of the band that holds the caret.
    Align(Align),
    /// Back to the text.
    Leave,
}

/// The frame around the band that holds the caret, in pixels of the view
/// from the corner of the canvas (`PROSE-UI-605`).
#[derive(Clone, Debug, PartialEq)]
pub struct BandFrame {
    /// The band.
    pub focus: BandFocus,
    /// The top left corner of the frame.
    pub at: Point<Px<View>>,
    /// The width and the height of the frame.
    pub size: (Px<View>, Px<View>),
    /// The width and the height of the canvas, which clips the frame.
    pub canvas: (Px<View>, Px<View>),
    /// The hint of an empty band.
    pub hint: Option<crate::ui::note::LineHint>,
    /// The body of each page in view, which a veil makes paler.
    pub bodies: Vec<BodyBox>,
}

/// The body of a page: its top left corner, its width and its height.
pub type BodyBox = (Point<Px<View>>, (Px<View>, Px<View>));

/// The room above a frame that its label takes.
const LABEL_ROOM: Px<Doc> = Px::<Doc>::new(20.0);

/// A caret on its way into a band.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AwaitedBand {
    side: BandSide,
    /// The page of the press. `None` for a command: the page in view.
    page: Option<Pos<Page>>,
    /// The version in force when a command went out. The caret waits for a
    /// newer layout.
    since: Option<Seq<LayoutVersion>>,
}

/// What the view keeps of the header or the footer that holds the caret.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct BandView {
    /// The page that shows the caret of the band (`PROSE-UI-33`).
    pub page: Option<Pos<Page>>,
    /// Where the caret of the body was.
    back: Option<Spot>,
    /// The band the caret waits for.
    awaited: Option<AwaitedBand>,
    /// Whether the user can only read.
    pub access: ReadsOnly,
}

impl ProseUiState {
    /// The run that draws a band with a field on the page the caret is on.
    /// It shows the value of each field, where the document holds one
    /// character (`PROSE-UI-618`).
    pub(crate) fn page_run(&self, block: BlockId) -> Option<&BandRun> {
        self.shaped
            .band_pages
            .get(&(tree_id(block), self.band.page?))
    }

    /// The run of the text as the document stores it, each field one
    /// character.
    pub(super) fn stored_run(&self, block: BlockId) -> Option<&ParleyRunData> {
        match self.page_run(block) {
            Some(_) => self
                .shaped
                .blocks
                .get(&tree_id(block))
                .map(|run| run.data()),
            None => self.run_of(block),
        }
    }

    /// Where a band or a note is drawn: its page, and the top of its text on
    /// that page. A band is on the page of the caret.
    pub(super) fn aside_top(&self, block: BlockId) -> Option<(Pos<Page>, Px<Doc>)> {
        let id = tree_id(block);
        if let Some(page) = self.note_page(block) {
            let mut slots = self.note_slots(page).into_iter();
            return Some((page, slots.find(|slot| slot.block == id)?.top));
        }
        let page = self.band.page?;
        let mut slots = self.band_slots(page).into_iter();
        Some((page, slots.find(|slot| slot.block == id)?.top))
    }

    /// Where the caret is drawn in a band, on the page it was placed on, or
    /// in a note, on the page that carries it.
    pub(super) fn band_caret_span(
        &self,
        block: BlockId,
        laid: Pos<RunChar>,
    ) -> Option<(Px<Doc>, Px<Doc>)> {
        let (page, top) = self.aside_top(block)?;
        let caret = self.run_of(block)?.caret_box_at(laid, self.caret_affinity);
        let base = self.column.page_top_y(page) + top;
        Some((
            base + Px::<Doc>::new(caret.y0 as f32),
            base + Px::<Doc>::new(caret.y1 as f32),
        ))
    }

    /// Whether a selection may run from `anchor` to `focus`: a header or a
    /// footer holds its own text, and no selection crosses its edge.
    pub(crate) fn joins(&self, anchor: Spot, focus: Spot) -> bool {
        anchor.0 == focus.0 || !(self.is_band(anchor.0) || self.is_band(focus.0))
    }

    /// The part that draws the band `id`: the one of the page the caret is
    /// on, else the first that draws it. Two parts may draw one band.
    fn band_part(&self, id: &loro::TreeID) -> Option<&PartLayout> {
        let layout = &self.shaped.layout;
        let on = self.band.page.map(|page| layout.part_on(page));
        on.into_iter()
            .chain(layout.parts())
            .find(|part| part.bands.holds(id))
    }

    /// The band whose text `block` is.
    fn band_named(&self, block: BlockId) -> Option<BandFocus> {
        let id = tree_id(block);
        let bands = self.band_part(&id)?.bands;
        let (side, target) = match bands.register_of(&id)? {
            MetaKey::Header => (BandSide::Header, HfTarget::Regular),
            MetaKey::HeaderFirst => (BandSide::Header, HfTarget::FirstPage),
            MetaKey::Footer => (BandSide::Footer, HfTarget::Regular),
            _ => (BandSide::Footer, HfTarget::FirstPage),
        };
        let align = bands.band_of(&id)?.align;
        let page = self.band.page.unwrap_or(Pos::<Page>::ZERO);
        Some(BandFocus {
            side,
            target,
            align,
            section: self.bands_number_on(page),
        })
    }

    /// The band that holds the caret.
    fn caret_band(&self) -> Option<BandFocus> {
        self.band_named(self.cursor?.block_id)
    }

    /// The band the user writes in, `None` for a reader (`PROSE-UI-611`).
    #[must_use]
    pub fn band_focus(&self) -> Option<BandFocus> {
        self.caret_band()
            .filter(|_| self.band.access == ReadsOnly::Writes)
    }

    /// Take whether the user can only read the document.
    pub fn set_access(&mut self, access: ReadsOnly) {
        self.band.access = access;
    }

    /// Whether the caret is in a band or on its way there. A narrow canvas
    /// then shows the pages, since a flow draws no band (`PROSE-UI-607`).
    pub(crate) fn band_open(&self) -> bool {
        self.band.awaited.is_some() || self.caret_band().is_some()
    }

    /// Whether the caret is on its way into a band. The input waits for it
    /// (`PROSE-UI-603`).
    pub(crate) fn awaits_band(&self) -> bool {
        self.band.awaited.is_some()
    }

    /// Forget the band the caret waits for: a press or Escape came first.
    pub(crate) fn forget_awaited_band(&mut self) {
        self.band.awaited = None;
    }

    /// The block `page` draws on `side`.
    fn band_drawn(&self, side: BandSide, page: Pos<Page>) -> Option<BlockId> {
        let (header, footer) = self.shaped.layout.bands_on_page(page);
        let band = match side {
            BandSide::Header => header,
            BandSide::Footer => footer,
        };
        band?.block.map(block_id)
    }

    /// Which of the two blocks of a side `page` draws.
    fn band_target(&self, page: Option<Pos<Page>>) -> HfTarget {
        if page.is_some_and(|page| self.part(page).draws_first(page)) {
            HfTarget::FirstPage
        } else {
            HfTarget::Regular
        }
    }

    /// Put the caret at the end of the band of `side`, on `page` or on the
    /// page in view. A hidden side shows first (`PROSE-UI-620`,
    /// `PROSE-UI-602`).
    pub(crate) fn enter_band(
        &mut self,
        side: BandSide,
        page: Option<Pos<Page>>,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) {
        if self.band.access == ReadsOnly::Reads || self.shaped.layout.page_count.is_zero() {
            return;
        }
        let on = page.or_else(|| self.page_in_view());
        let on = on.unwrap_or(Pos::<Page>::ZERO);
        let bands = self.part(on).bands;
        let shown = match side {
            BandSide::Header => bands.header_enabled,
            BandSide::Footer => bands.footer_enabled,
        };
        let sent = !shown.is_on();
        if sent && !send(side.shown(self.bands_from_on(on), BandState::On)).accepted() {
            return;
        }
        self.await_band(side, page, sent.then_some(self.layout_version));
    }

    /// Put the page number in the footer of the page in view, and the caret
    /// after it (`PROSE-FEAT-498`, `PROSE-UI-613`).
    pub(crate) fn number_pages(&mut self, send: &mut dyn FnMut(ProseCommand) -> SendResult) {
        let page = self.page_in_view();
        let target = self.band_target(page);
        let part = self.bands_from_on(page.unwrap_or(Pos::<Page>::ZERO));
        if send(ProseCommand::InsertPageNumber { part, target }).accepted() {
            self.await_band(BandSide::Footer, None, Some(self.layout_version));
        }
    }

    fn await_band(
        &mut self,
        side: BandSide,
        page: Option<Pos<Page>>,
        since: Option<Seq<LayoutVersion>>,
    ) {
        self.band.awaited = Some(AwaitedBand {
            side,
            page: page.filter(|_| self.shaped.layout.flow.is_none()),
            since,
        });
        self.settle_awaited_band();
    }

    /// Put the caret in the band it waits for, once a layout of pages that
    /// holds every command sent draws it.
    fn settle_awaited_band(&mut self) {
        let Some(awaited) = self.band.awaited else {
            return;
        };
        if self.shaped.layout.flow.is_some()
            || self.syncs.contains(&SyncHold::Holds)
            || awaited
                .since
                .is_some_and(|since| self.layout_version <= since)
        {
            return;
        }
        // The layout holds the command. One that draws no such band answers
        // a peer who hid the side meanwhile.
        self.band.awaited = None;
        let Some(page) = awaited.page.or_else(|| self.page_in_view()) else {
            return;
        };
        if let Some(block) = self.band_drawn(awaited.side, page) {
            self.place_in_band(block, page);
        }
    }

    /// Put the caret at the end of the band `block`, on `page`.
    fn place_in_band(&mut self, block: BlockId, page: Pos<Page>) {
        let before = self.cursor;
        self.band.page = Some(page);
        self.held = crate::ui::held::HeldStyle::default();
        self.set_caret((block, self.block_len(block).as_end()));
        self.follow_band(before);
        // The left edge of the frame first, then the caret.
        self.viewport.scroll_x = self.column.clamp_scroll_x(
            &self.viewport,
            self.column.page_left(page) + self.part(page).sheet.margin_left - FRAME_SIDE * 2.0,
        );
        self.reveal_caret();
    }

    /// Take the bands of a layout. The caret of a band that `page` draws no
    /// more goes to the band drawn in its place, or back to the body.
    pub(crate) fn settle_bands(&mut self) {
        self.settle_awaited_band();
        if self.shaped.layout.flow.is_some() {
            return;
        }
        let (Some(focus), Some(cursor), Some(page)) =
            (self.caret_band(), self.cursor, self.band.page)
        else {
            return;
        };
        match self.band_drawn(focus.side, page) {
            // The layout holds what was typed: its end may be further on.
            Some(drawn) if drawn == cursor.block_id => self.reveal_band_across(),
            Some(drawn) => self.place_in_band(drawn, page),
            None => self.leave_band(),
        }
    }

    /// Take an event that ends the wait for a band: a refusal, or the answer
    /// to the command that shows it.
    pub(crate) fn settle_bands_on(&mut self, event: &ProseEvent) {
        match event {
            ProseEvent::Error(_) => self.band.awaited = None,
            ProseEvent::Synced { .. } => self.settle_awaited_band(),
            _ => {}
        }
    }

    /// Keep the page of a band and the way back, after the caret moved from
    /// `before`.
    pub(crate) fn follow_band(&mut self, before: Option<CursorPosition>) {
        let was = before.and_then(|cursor| self.band_named(cursor.block_id));
        let Some(focus) = self.caret_band() else {
            if was.is_some() {
                self.band.page = None;
                self.band.back = None;
            }
            return;
        };
        if was.is_none() {
            self.band.back = before.map(|cursor| (cursor.block_id, cursor.offset));
        }
        // An undo names the block and not the page.
        let block = self.cursor.map(|cursor| cursor.block_id);
        let shows = |page: &Pos<Page>| self.band_drawn(focus.side, *page) == block;
        if !self.band.page.as_ref().is_some_and(shows) {
            let first = Pos::<Page>::ZERO;
            let mut pages = self.page_in_view().into_iter().chain([first, first.next()]);
            self.band.page = pages.find(shows);
        }
    }

    /// Put the caret of a band back where it was in the body, or at the start
    /// of the document (`PROSE-UI-604`).
    pub(crate) fn leave_band(&mut self) {
        let before = self.cursor;
        let back = self
            .band
            .back
            .filter(|spot| self.run_of(spot.0).is_some())
            .map(|spot| (spot.0, spot.1.min(self.block_len(spot.0).as_end())))
            .or_else(|| {
                self.text_ends()
                    .map(|(first, ..)| (first, Pos::<DocChar>::ZERO))
            });
        match back {
            Some(spot) => self.set_caret(spot),
            None => self.cursor = None,
        }
        self.follow_band(before);
        self.reveal_caret();
    }

    /// Escape in a band goes back to the body, and answers `true`. Over a
    /// selection, the first Escape dismisses its bar as in the body.
    pub(crate) fn escape_band(&mut self) -> bool {
        let bar = self.selection().is_some() && self.selection() != self.bar_dismissed;
        if bar || self.caret_band().is_none() {
            return false;
        }
        self.leave_band();
        true
    }

    /// The side whose margin holds a point of a page, outside every text of
    /// the page (`PROSE-UI-620`). `None` on a flow, which has no margin.
    pub(crate) fn margin_at(&self, at: Point<Px<View>>) -> Option<(BandSide, Pos<Page>)> {
        if self.shaped.layout.flow.is_some() {
            return None;
        }
        let DocPos::OnPage {
            page, y_in_page, ..
        } = self.column.screen_to_doc(&self.viewport, at)
        else {
            return None;
        };
        let sheet = &self.part(page).sheet;
        if y_in_page < sheet.margin_top {
            Some((BandSide::Header, page))
        } else if y_in_page >= sheet.margin_top + sheet.content_height {
            Some((BandSide::Footer, page))
        } else {
            None
        }
    }

    /// Act on a control of the bands.
    pub(crate) fn pick_band(
        &mut self,
        pick: BandPick,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) {
        let (focus, cursor) = (self.caret_band(), self.cursor);
        match pick {
            BandPick::Side(side, enabled) => {
                let _ = send(side.shown(self.bands_from_here(), enabled));
            }
            BandPick::FirstPage(first_page) => {
                let _ = send(match self.bands_from_here() {
                    None => ProseCommand::SetDifferentFirstPage { first_page },
                    Some(block_id) => ProseCommand::SetSection {
                        block_id,
                        edit: SectionEdit::FirstPage(first_page),
                    },
                });
            }
            BandPick::Field(field) => {
                let (Some(focus), true) = (focus, self.take_selection(send)) else {
                    return;
                };
                let Some(cursor) = self.cursor else { return };
                // The answer moves the caret after the field, as it moves it
                // after any insertion the draft does not hold.
                let part = self.bands_from_on(self.band.page.unwrap_or(Pos::<Page>::ZERO));
                let _ = send(focus.side.insert(part, field, focus.target, cursor.offset));
            }
            BandPick::Align(align) => {
                if let (Some(_), Some(cursor)) = (focus, cursor) {
                    let block_id = cursor.block_id;
                    let _ = send(ProseCommand::SetBandAlign { block_id, align });
                }
            }
            BandPick::Leave if focus.is_some() => self.leave_band(),
            BandPick::Leave => {}
        }
    }

    /// Scroll sideways the least that shows the caret of a band. A page wider
    /// than the canvas shows a part of its width (`PROSE-UI-615`).
    pub(super) fn reveal_band_across(&mut self) {
        let Some(cursor) = self.cursor.filter(|_| self.caret_band().is_some()) else {
            return;
        };
        let laid = self.to_laid(cursor.block_id, cursor.offset);
        let Some(run) = self.run_of(cursor.block_id) else {
            return;
        };
        let caret = run.caret_box_at(laid, self.caret_affinity);
        let page = self.band.page.unwrap_or(Pos::<Page>::ZERO);
        let x = self.text_corner(page).x + run.indent() + Px::<Doc>::new(caret.x0 as f32);
        let (from, to) = (x - FRAME_SIDE * 2.0, x + FRAME_SIDE * 2.0);
        let visible = self.viewport.visible_width();
        let scroll = self.viewport.scroll_x;
        let wanted = if from < scroll {
            from
        } else if to > scroll + visible {
            to - visible
        } else {
            return;
        };
        self.viewport.scroll_x = self.column.clamp_scroll_x(&self.viewport, wanted);
    }

    /// What the window shows of a band the caret enters: the band with its
    /// label, and the margin outside it (`PROSE-UI-605`).
    pub(super) fn band_reveal_span(&self) -> Option<(Px<Doc>, Px<Doc>)> {
        let side = self.caret_band()?.side;
        let block = tree_id(self.cursor?.block_id);
        let page = self.band.page?;
        let slots = self.band_slots(page);
        let slot = slots.into_iter().find(|slot| slot.block == block)?;
        let base = self.column.page_top_y(page);
        Some(match side {
            BandSide::Header => (base, base + slot.bottom),
            BandSide::Footer => (
                base + slot.top - FRAME_ROOM - LABEL_ROOM,
                base + self.part(page).sheet.page_height,
            ),
        })
    }

    /// The command that tells the engine the name of the document
    /// (`PROSE-FEAT-487`).
    #[must_use]
    pub fn naming(&self, name: Option<Validated<Name>>) -> ProseCommand {
        ProseCommand::SetDocumentName { name }
    }

    /// The command that dates the document at `now` (`PROSE-FEAT-495`).
    #[must_use]
    pub fn stamping(&self, now: Instant<Authored>) -> ProseCommand {
        ProseCommand::StampModified { now }
    }

    /// Whether `id` is a row of the menu of the bands, which held the focus
    /// and gives the keys back to the page.
    #[must_use]
    pub fn enters_band(&self, id: StaticKey<Commands>) -> bool {
        crate::ui::commands::BAND_MENU.contains(&id)
    }

    /// The body of `page` from the top of its sheet: what lies between its
    /// header and its footer.
    fn body_of(&self, page: Pos<Page>) -> (Px<Doc>, Px<Doc>) {
        let part = self.part(page);
        let top = part.sheet.margin_top;
        let bottom = top + part.sheet.content_height;
        let (header, footer) = part.bands_on_page(page);
        let slots = self.band_slots(page);
        let slot = |band: Option<crate::logic::document::Band>| {
            let block = band?.block?;
            slots.iter().find(|slot| slot.block == block)
        };
        (
            slot(header).map_or(top, |slot| slot.bottom),
            slot(footer).map_or(bottom, |slot| slot.top),
        )
    }

    /// The frame around the band the user writes in (`PROSE-UI-605`,
    /// `PROSE-UI-606`). `None` on a flow, and for a reader.
    #[must_use]
    pub fn band_frame(&self) -> Option<BandFrame> {
        let focus = self.band_focus()?;
        if self.shaped.layout.flow.is_some() {
            return None;
        }
        let (block, page) = (self.cursor?.block_id, self.band.page?);
        let slot = self
            .band_slots(page)
            .into_iter()
            .find(|slot| slot.block == tree_id(block))?;
        let sheet = self.part(page).sheet;
        let point = |x, y| self.column.doc_to_screen(&self.viewport, page, x, y);
        let left = sheet.margin_left;
        // The body starts where the band ends, so the frame takes its room in
        // the margin alone.
        let (above, below) = match focus.side {
            BandSide::Header => (FRAME_ROOM, Px::<Doc>::ZERO),
            BandSide::Footer => (Px::<Doc>::ZERO, FRAME_ROOM),
        };
        let at = point(left - FRAME_SIDE, slot.top - above);
        let right = left + sheet.content_width + FRAME_SIDE;
        let end = point(right, slot.bottom + below);
        let bodies = self.column.visible_pages(&self.viewport).into_iter();
        let bodies = bodies.flatten().map(|page| {
            let (from, to) = self.body_of(page);
            let at = self
                .column
                .doc_to_screen(&self.viewport, page, Px::<Doc>::ZERO, from);
            let end =
                self.column
                    .doc_to_screen(&self.viewport, page, self.column.page_width(page), to);
            (at, (end.x - at.x, end.y - at.y))
        });
        let empty = self.block_len(block).is_zero() && self.composing.is_empty();
        let hint = empty.then(|| self.run_of(block)).flatten().map(|run| {
            let caret = run.caret_box_at(Pos::<RunChar>::ZERO, self.caret_affinity);
            let x = left + run.indent() + Px::<Doc>::new(caret.x0 as f32);
            let at = point(x, slot.top + Px::<Doc>::new(caret.y0 as f32));
            self.line_hint(run, at)
        });
        Some(BandFrame {
            focus,
            at,
            size: (end.x - at.x, end.y - at.y),
            canvas: (self.viewport.width, self.viewport.height),
            hint,
            bodies: bodies.collect(),
        })
    }
}
