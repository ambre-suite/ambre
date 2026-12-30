//! Headers and footers (`features/ambre-spec-prose-headers-footers.md`).
//!
//! A band's text is an ordinary paragraph: a root of the block tree marked as
//! a band and kept out of the body flow (`PROSE-006`). The metadata names it
//! and holds nothing of its text (`PROSE-FEAT-281`). The ordinary text commands
//! edit it by naming that block, so no command here carries another
//! (`PROSE-FEAT-160`).
//!
//! A field is one object-replacement character carrying an `f:` mark. It is
//! one code point, so the caret steps over it and a deletion takes it whole
//! (`PROSE-FEAT-163`, `PROSE-FEAT-283`). Its value is resolved when a page is
//! drawn and never stored (`PROSE-FEAT-065`).

use crate::message::DocChar;
use ambre_core::StoredAsI64;
use ambre_core::index::{Len, Pos};
use loro::TreeID;

use crate::logic::document;
use crate::logic::outcome::{ProseOutcome, block_id, tree_id};
use crate::message::{
    Align, BandSet, BandState, BlockId, BlockType, FirstPage, HeaderField, HfTarget, ProseEvent,
    ProseRefusal,
};

use super::ProseState;
use ambre_core::crdt::CrdtName as _;
use ambre_core::{Authored, Instant};

/// The character a field occupies in its block's text.
pub const FIELD_CHAR: char = document::CARRIER;

/// One side of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::logic) enum Side {
    Header,
    Footer,
}

impl Side {
    /// The register of the side's regular band, and of its first-page band.
    fn registers(self) -> (document::MetaKey, document::MetaKey) {
        match self {
            Self::Header => (document::MetaKey::Header, document::MetaKey::HeaderFirst),
            Self::Footer => (document::MetaKey::Footer, document::MetaKey::FooterFirst),
        }
    }
}

/// Write `field` at `at` in `body`, or at its end when `at` lies past it.
fn write_field(
    body: &loro::LoroText,
    field: HeaderField,
    at: Pos<DocChar>,
) -> Result<(), loro::LoroError> {
    let at = at.to_usize().min(body.len_unicode());
    let mark = document::band::FieldMark::of(field);
    let mut buffer = [0_u8; 4];
    body.insert(at, FIELD_CHAR.encode_utf8(&mut buffer))?;
    body.mark(at..at + 1, mark.key(), mark.value())
}

impl ProseState {
    /// The bands as the view needs them.
    #[must_use]
    pub fn bands(&self) -> BandSet {
        let bands = document::read_bands(&self.doc, &self.roots);
        BandSet {
            header: bands.header.block.map(block_id),
            footer: bands.footer.block.map(block_id),
            header_first: bands.header_first.block.map(block_id),
            footer_first: bands.footer_first.block.map(block_id),
            header_shown: bands.header_enabled,
            footer_shown: bands.footer_enabled,
            first_page: bands.different_first_page,
        }
    }

    /// Show or hide one side. The block it names is left alone, so showing it
    /// again brings its text back (`PROSE-FEAT-167`, `PROSE-FEAT-168`).
    pub(super) fn set_side_enabled(&mut self, side: Side, shown: BandState) -> ProseOutcome {
        if shown.is_on()
            && let Err(outcome) = self.ensure_side(side)
        {
            return outcome;
        }
        let (regular, _) = side.registers();
        let written = self
            .register(regular)
            .and_then(|map| map.insert(document::BandKey::Enabled, shown.is_on()).ok());
        if written.is_none() {
            return Self::err_write(document::WriteError::Refused(
                document::RefusalCause::BandSettingRefused,
            ));
        }
        self.commit_bands()
    }

    /// Turn the first page's own bands on or off. It touches neither side's
    /// own setting nor any band block (`PROSE-FEAT-170`).
    pub(super) fn set_different_first_page(&mut self, first_page: FirstPage) -> ProseOutcome {
        let meta = document::meta(&self.doc);
        if let Err(e) = meta.insert(document::MetaKey::DifferentFirstPage, first_page.has_own()) {
            return Self::err_write(e);
        }
        self.commit_bands()
    }

    /// The text of one band of the document, or of the part the break `part`
    /// opens.
    pub(in crate::logic) fn band_text(
        &self,
        side: Side,
        part: Option<BlockId>,
        target: HfTarget,
    ) -> Option<BlockId> {
        let bands = self.bands_in(part).ok()?;
        let blocks = match side {
            Side::Header => (bands.header, bands.header_first),
            Side::Footer => (bands.footer, bands.footer_first),
        };
        target.pick(blocks).block.map(block_id)
    }

    /// The bands of the document, or those the break `part` holds. A block
    /// that opens no part is refused.
    fn bands_in(&self, part: Option<BlockId>) -> Result<document::Bands, ProseRefusal> {
        let Some(part) = part else {
            return Ok(document::read_bands(&self.doc, &self.roots));
        };
        document::section::bands_of_break(&document::blocks(&self.doc), &tree_id(part))
            .ok_or(ProseRefusal::NotASectionBreak(part))
    }

    /// The text a field goes to: the band `target` names, minted on first use
    /// in the document. The bands of a part come with its break.
    fn field_text(
        &mut self,
        side: Side,
        part: Option<BlockId>,
        target: HfTarget,
    ) -> Result<TreeID, ProseOutcome> {
        let bands = self.bands_in(part).map_err(ProseOutcome::refused)?;
        if target == HfTarget::FirstPage && bands.different_first_page == FirstPage::SameAsRest {
            return Err(ProseOutcome::refused(ProseRefusal::FirstPageBandOff));
        }
        match part {
            None => self.ensure_side(side).map(|blocks| target.pick(blocks)),
            Some(part) => self
                .band_text(side, Some(part), target)
                .map(tree_id)
                .ok_or_else(|| Self::err_no_block(&tree_id(part))),
        }
    }

    /// Put a field in a band, in the order section 3 gives: resolve the
    /// target, refuse an inert first-page block, clamp, write
    /// (`PROSE-FEAT-067`, `PROSE-FEAT-068`, `PROSE-FEAT-165`).
    pub(super) fn insert_field(
        &mut self,
        (side, part): (Side, Option<BlockId>),
        field: HeaderField,
        target: HfTarget,
        pos: Pos<DocChar>,
    ) -> ProseOutcome {
        let block = match self.field_text(side, part, target) {
            Ok(block) => block,
            Err(outcome) => return outcome,
        };
        let Some(body) = self.body_of(&block) else {
            return Self::err_no_block(&block);
        };
        if let Err(e) = write_field(&body, field, pos) {
            return Self::err_write(e);
        }
        self.commit_bands()
    }

    /// Put the page number at the end of a footer, shown (`PROSE-FEAT-498`).
    /// An empty footer is centred, and one that holds text keeps its
    /// alignment (`PROSE-FEAT-496`).
    pub(super) fn insert_page_number(
        &mut self,
        part: Option<BlockId>,
        target: HfTarget,
    ) -> ProseOutcome {
        let block = match self.field_text(Side::Footer, part, target) {
            Ok(block) => block,
            Err(outcome) => return outcome,
        };
        let Some(body) = self.body_of(&block) else {
            return Self::err_no_block(&block);
        };
        let refused = document::WriteError::Refused(document::RefusalCause::BandSettingRefused);
        // The regular band of the side says whether it shows.
        let shown = self
            .band_text(Side::Footer, part, HfTarget::Regular)
            .and_then(|regular| self.register_of_band(&tree_id(regular)));
        let (Some(shown), Some(own)) = (shown, self.register_of_band(&block)) else {
            return Self::err_write(refused);
        };
        let end = Len::<DocChar>::of(body.len_unicode()).as_end();
        let centred = if end == Pos::ZERO {
            document::BandAlign::of(Align::Center)
        } else {
            None
        };
        let written = shown
            .insert(document::BandKey::Enabled, true)
            .and_then(|()| match centred {
                Some(align) => own.insert(document::BandKey::Align, align.as_str()),
                None => Ok(()),
            });
        if written.is_err() {
            return Self::err_write(refused);
        }
        if let Err(e) = write_field(&body, HeaderField::PageNumber, end) {
            return Self::err_write(e);
        }
        self.commit_bands()
    }

    /// Align the band whose block is `id` (`PROSE-FEAT-171`). The text and
    /// the other bands are left alone (`PROSE-FEAT-172`).
    pub(super) fn set_band_align(&mut self, id: &TreeID, align: Align) -> ProseOutcome {
        let Some(band_align) = document::BandAlign::of(align) else {
            return ProseOutcome::refused(ProseRefusal::BandJustified);
        };
        let Some(register) = self.register_of_band(id) else {
            return Self::err_no_block(id);
        };
        let written = Some(register).and_then(|map| {
            map.insert(document::BandKey::Align, band_align.as_str())
                .ok()
        });
        if written.is_none() {
            return Self::err_write(document::WriteError::Refused(
                document::RefusalCause::BandAlignRefused,
            ));
        }
        self.commit_bands()
    }

    /// Write the view's clock as the last-modified stamp, when this peer
    /// wrote since the stamp before (`PROSE-FEAT-066`).
    ///
    /// The stamp is the author's clock, read once and stored. Every reader then
    /// resolves the same date, whatever its own clock says. A collaborator's
    /// change is dated by the collaborator, so nothing here stamps it.
    pub(super) fn stamp_modified(&mut self, now: Instant<Authored>) -> ProseOutcome {
        let ours = self.own_counter();
        if ours <= self.stamped_counter {
            return ProseOutcome::nothing();
        }
        // A day already stamped is not stamped again (`PROSE-FEAT-495`).
        let day = |at| document::band::civil_date(at);
        if document::read_updated_at(&self.doc, &self.roots).map(day) == Some(day(now)) {
            return ProseOutcome::nothing();
        }
        let stamp = now.to_i64_saturating();
        if let Err(e) = document::meta(&self.doc).insert(document::MetaKey::UpdatedAt, stamp) {
            return Self::err_write(e);
        }
        self.doc
            .set_next_commit_origin(ambre_core::crdt::CommitOrigin::Stamp.as_str());
        let outcome = self.commit_with(Vec::new());
        self.stamped_counter = self.own_counter();
        outcome
    }

    /// Write `locale` into the `meta` register, and redraw the bands whose
    /// date fields read it (`LOCALE-008`). No block moves (`LOCALE-009`).
    /// The same locale writes nothing.
    pub(super) fn set_document_locale(
        &mut self,
        locale: &ambre_client_core::DocumentLocale,
    ) -> ProseOutcome {
        if document::read_locale(&self.doc, &self.roots).as_ref() == locale.tag() {
            return ProseOutcome::nothing();
        }
        let meta = document::meta(&self.doc);
        let written = match locale.as_str() {
            Some(tag) => meta.insert(document::MetaKey::Locale, tag),
            None => meta.delete(document::MetaKey::Locale),
        };
        if let Err(e) = written {
            return Self::err_write(e);
        }
        self.commit_bands()
    }

    /// Write the locale a new document takes from its creator (`LOCALE-019`).
    /// The write opens the document, so no undo takes it back (`UNDO-032`).
    pub(super) fn seed_document_locale(
        &mut self,
        locale: &ambre_client_core::DocumentLocale,
    ) -> ProseOutcome {
        self.doc
            .set_next_commit_origin(ambre_core::crdt::CommitOrigin::Load.as_str());
        self.set_document_locale(locale)
    }

    /// Write the page format whole: the orientation and the two dimensions
    /// together, then the four margins, in one commit (`PROSE-032`,
    /// `PROSE-144`). The view lays out again on the next read.
    pub(super) fn set_page_format(&mut self, format: document::PageFormat) -> ProseOutcome {
        if document::read_page_format(&self.doc, &self.roots) == format {
            return ProseOutcome::nothing();
        }
        if !document::write_whole_page_format(&self.doc, format) {
            return ProseOutcome::refused(crate::message::ProseRefusal::PageWithoutContent);
        }
        self.commit_with(Vec::new())
    }

    /// The page format the document holds now, in millimetres.
    #[must_use]
    pub fn page_format(&self) -> document::PageFormat {
        document::read_page_format(&self.doc, &self.roots)
    }

    /// The orientation the document stores, `None` for none it can read.
    #[must_use]
    pub fn page_orientation(&self) -> Option<document::Orientation> {
        document::read_orientation(&self.doc, &self.roots)
    }

    /// This session's own operation counter: how far its PeerID has written.
    fn own_counter(&self) -> ambre_core::OpCounter {
        ambre_core::OpCounter::new(
            self.doc
                .oplog_vv()
                .get(&self.peer.get())
                .copied()
                .unwrap_or(0),
        )
    }

    /// The side's two blocks, minted on first use. Each is a root paragraph
    /// marked as a band, so the body flow never meets it.
    ///
    /// Two peers minting one side concurrently each name their own block, and
    /// the register keeps one of the two names. The other block stays in the
    /// tree, out of the flow and named by nothing.
    fn ensure_side(&mut self, side: Side) -> Result<(TreeID, TreeID), ProseOutcome> {
        let (regular, first) = side.registers();
        Ok((self.ensure_band(regular)?, self.ensure_band(first)?))
    }

    fn ensure_band(&mut self, register: document::MetaKey) -> Result<TreeID, ProseOutcome> {
        let bands = document::read_bands(&self.doc, &self.roots);
        let named = match register {
            document::MetaKey::Header => bands.header.block,
            document::MetaKey::Footer => bands.footer.block,
            document::MetaKey::HeaderFirst => bands.header_first.block,
            _ => bands.footer_first.block,
        };
        if let Some(id) = named {
            return Ok(id);
        }
        let Some(id) = document::create_block(&self.doc, None, BlockType::Paragraph) else {
            return Err(Self::err_write(document::WriteError::Refused(
                document::RefusalCause::TreeRefusedBandBlock,
            )));
        };
        if let Err(e) = super::spacing::write_tight(&self.doc, &id, self.tight_space()) {
            return Err(Self::err_write(e));
        }
        let tree = document::blocks(&self.doc);
        let marked = document::node_of(&tree, &id)
            .and_then(|node| node.insert(document::NodeKey::Band, true).ok());
        let named = self
            .register(register)
            .and_then(|map| map.insert(document::BandKey::Block, id.to_string()).ok());
        if marked.is_none() || named.is_none() {
            return Err(Self::err_write(document::WriteError::Refused(
                document::RefusalCause::BandBlockUnnamed,
            )));
        }
        Ok(id)
    }

    /// The register of the band whose text is `id`: one of the document, or
    /// one of a part a section break opens.
    fn register_of_band(&self, id: &TreeID) -> Option<document::Fields<document::BandKey>> {
        match document::read_bands(&self.doc, &self.roots).register_of(id) {
            Some(key) => self.register(key),
            None => document::section::band_register(&document::blocks(&self.doc), id),
        }
    }

    /// The band register a key names, opened once and never replaced.
    fn register(&self, key: document::MetaKey) -> Option<document::Fields<document::BandKey>> {
        document::map_at(&document::meta(&self.doc), key).map(document::Fields::new)
    }

    /// Write the line of a band a file brought, and show its side
    /// (`PROSE-IO-165`). The band's block takes the line in place of its
    /// text; a page field becomes the document's own field.
    pub(in crate::logic) fn write_imported_band(
        &self,
        side: Side,
        band: &ambre_prose_form::IrBand,
    ) -> Result<(), document::WriteError> {
        let refused = |cause| document::WriteError::Refused(cause);
        let (regular, first) = side.registers();
        let block = self
            .band_block(regular)
            .ok_or(refused(document::RefusalCause::BandBlockUnnamed))?;
        self.band_block(first)
            .ok_or(refused(document::RefusalCause::BandBlockUnnamed))?;
        let register = self
            .register(regular)
            .ok_or(refused(document::RefusalCause::BandSettingRefused))?;
        self.write_band_line(&block, &register, band)
    }

    /// Write `band` as the text of `block`, and show it in `register`.
    pub(in crate::logic) fn write_band_line(
        &self,
        block: &TreeID,
        register: &document::Fields<document::BandKey>,
        band: &ambre_prose_form::IrBand,
    ) -> Result<(), document::WriteError> {
        let refused = |cause| document::WriteError::Refused(cause);
        let body = self
            .body_of(block)
            .ok_or(refused(document::RefusalCause::BandBlockUnnamed))?;
        if body.len_unicode() > 0 {
            body.delete(0, body.len_unicode())?;
        }
        let mut buffer = [0_u8; 4];
        for part in &band.parts {
            let at = body.len_unicode();
            match part {
                ambre_prose_form::IrBandPart::Text(text) => body.insert(at, text)?,
                ambre_prose_form::IrBandPart::Field(kind) => {
                    let mark = document::band::FieldMark::of(match kind {
                        ambre_prose_form::FieldKind::Page => HeaderField::PageNumber,
                        ambre_prose_form::FieldKind::Pages => HeaderField::PageCount,
                    });
                    body.insert(at, FIELD_CHAR.encode_utf8(&mut buffer))?;
                    body.mark(at..at + 1, mark.key(), mark.value())?;
                }
            }
        }
        register.insert(document::BandKey::Enabled, true)?;
        let align = match band.align {
            Some(ambre_prose_form::style_model::Alignment::Center) => Align::Center,
            Some(ambre_prose_form::style_model::Alignment::End) => Align::Right,
            _ => Align::Left,
        };
        if let Some(align) = document::BandAlign::of(align) {
            register.insert(document::BandKey::Align, align.as_str())?;
        }
        Ok(())
    }

    /// How tall the line of the band whose block is `id` stands, in points
    /// (`PROSE-IO-166`).
    pub(in crate::logic) fn band_line(
        &self,
        id: &TreeID,
    ) -> ambre_core::PrintLength<ambre_core::Pt> {
        let defaults = document::read_defaults(&self.doc, &self.roots);
        let tree = document::blocks(&self.doc);
        let style = crate::logic::layout::effective::EffectiveStyle::resolve(
            &defaults,
            &tree,
            id,
            ambre_core::Weight::Regular,
        );
        ambre_core::PrintLength::new(style.line_px().get() * 72.0 / 96.0)
    }

    /// The block of a band register, created when it has none.
    fn band_block(&self, register: document::MetaKey) -> Option<TreeID> {
        let bands = document::read_bands(&self.doc, &self.roots);
        let named = match register {
            document::MetaKey::Header => bands.header.block,
            document::MetaKey::Footer => bands.footer.block,
            document::MetaKey::HeaderFirst => bands.header_first.block,
            _ => bands.footer_first.block,
        };
        if named.is_some() {
            return named;
        }
        let id = document::create_block(&self.doc, None, BlockType::Paragraph)?;
        super::spacing::write_tight(&self.doc, &id, self.tight_space()).ok()?;
        let tree = document::blocks(&self.doc);
        document::node_of(&tree, &id)
            .and_then(|node| node.insert(document::NodeKey::Band, true).ok())?;
        self.register(register)
            .and_then(|map| map.insert(document::BandKey::Block, id.to_string()).ok())?;
        Some(id)
    }

    /// Commit a band write and tell the view the bands as they now stand.
    fn commit_bands(&mut self) -> ProseOutcome {
        self.commit_then(|state| ProseEvent::BandsUpdated {
            bands: state.bands(),
        })
    }
}

/// The unit tests of the `bands` module.
#[cfg(test)]
#[path = "bands_tests.rs"]
pub(crate) mod tests;
