//! The workbook scaffolding every peer writes on open, and the identity it is
//! written under (`TRAME-231`).

use super::document::schema::*;
use super::*;
use crate::message::SheetName;
use loro::{ExportMode, LoroDoc};

/// The workbook scaffolding, which every peer writes on open, before any edit.
pub(super) fn write_scaffold(doc: &LoroDoc) {
    // Register the implicit default sheet's name (idempotent map insert, so
    // a peer that also "creates" s0 converges to the same entry).
    let _ = doc
        .get_map(crate::logic::Root::Sheets.as_str())
        .insert(default_sheet().as_str(), SheetName::default().as_str());
    // The schema version is workbook scaffolding too, and it is written in
    // the same commit so a workbook is never persisted without it
    // (`SCHEMA-004`).
    document::schema::stamp(doc);
}

/// The identity the scaffolding is written under: a hash of the scaffolding
/// this build writes (`TRAME-231`). Two builds that scaffold alike share it,
/// and two that differ never write two changes under one identifier.
#[expect(
    clippy::expect_used,
    reason = "a fresh document with no op takes a peer id and exports"
)]
pub(super) fn scaffold_identity() -> ambre_core::PeerId {
    static PEER: std::sync::OnceLock<ambre_core::PeerId> = std::sync::OnceLock::new();
    *PEER.get_or_init(|| {
        let scratch = LoroDoc::new();
        scratch
            .set_peer_id(0)
            .expect("a fresh document takes a peer id");
        write_scaffold(&scratch);
        scratch.commit();
        let bytes = scratch
            .export(ExportMode::all_updates())
            .expect("a fresh document exports");
        ambre_core::schema::scaffold_peer(&bytes)
    })
}
