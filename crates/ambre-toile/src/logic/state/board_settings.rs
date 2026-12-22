//! The settings of a board: its locale, its grid snap and its ground.

use ambre_core::crdt::CrdtName as _;
use loro::LoroValue;

use super::ToileState;
use super::codec::bool_of;
use super::names::{BoardKey, board};
use crate::logic::command::ToileOutcome;

impl ToileState {
    /// The board's locale, [`DocumentLocale::NONE`] when the register is
    /// absent or holds no well-formed tag.
    ///
    /// [`DocumentLocale::NONE`]: ambre_client_core::DocumentLocale::NONE
    #[must_use]
    pub fn document_locale(&self) -> ambre_client_core::DocumentLocale {
        let value = self
            .doc
            .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
            .get(ambre_core::schema::MetaKey::Locale.as_str())
            .and_then(|value| value.into_value().ok());
        match value {
            Some(loro::LoroValue::String(text)) => {
                ambre_client_core::DocumentLocale::from_register(Some(text.as_str()))
            }
            _ => ambre_client_core::DocumentLocale::NONE,
        }
    }

    /// Write `locale` into the `meta` register: one delta, and no element
    /// moves (`LOCALE-009`). The same locale writes nothing.
    pub(super) fn set_document_locale(
        &mut self,
        locale: &ambre_client_core::DocumentLocale,
    ) -> ToileOutcome {
        if *locale == self.document_locale() {
            return ToileOutcome::display_only(Vec::new());
        }
        let meta = self
            .doc
            .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str());
        let key = ambre_core::schema::MetaKey::Locale.as_str();
        let _ = match locale.as_str() {
            Some(tag) => meta.insert(key, tag),
            None => meta.delete(key),
        };
        self.doc.commit();
        self.emit_with_update(Vec::new())
    }

    /// Write the defaults of a new board: the grid unit of the mockup
    /// (`TOILE-UI-440`). The write is the board's opening, so an undo never
    /// retracts it (`CommitOrigin::Load`). It is an ordinary edit, never the
    /// scaffold, so no schema version moves.
    pub(super) fn seed_new_document(&mut self) -> ToileOutcome {
        let _ = board(&self.doc).insert(BoardKey::GridSize, super::engine::NEW_GRID_UNIT.get());
        self.doc
            .set_next_commit_origin(ambre_core::crdt::CommitOrigin::Load.as_str());
        self.doc.commit();
        // The unit is read off each frame, so the write answers one
        // (`TOILE-UI-463`).
        self.emit_with_update(vec![self.viewport_event()])
    }

    /// Whether the board asks its gestures to land on the grid. A register
    /// a peer wrote as anything but a `bool` reads as free (`TOILE-UI-025`).
    pub(super) fn grid_snap(&self) -> crate::message::GridSnap {
        match bool_of(&board(&self.doc), BoardKey::GridSnap) {
            Some(true) => crate::message::GridSnap::Snapped,
            _ => crate::message::GridSnap::Free,
        }
    }

    /// What the board lies on (`TOILE-UI-430`). The scaffold wrote a dark
    /// grey that no build drew. That grey reads as the ground of the theme,
    /// and so do a clear colour and a register of another kind.
    pub(super) fn board_ground(&self) -> crate::message::BoardGround {
        match board(&self.doc).value(BoardKey::BgColor) {
            Some(LoroValue::I64(bits)) => u32::try_from(bits)
                .ok()
                .filter(|&b| b != 0 && b != super::BOARD_BG.bits())
                .map_or(crate::message::BoardGround::Theme, |b| {
                    crate::message::BoardGround::Tint(ambre_core::Rgba::from_bits(b))
                }),
            _ => crate::message::BoardGround::Theme,
        }
    }

    /// Write one setting of the board, one register of `board`. A setting
    /// already held writes nothing, so it makes no undo item.
    pub(super) fn edit_board(&mut self, edit: crate::message::BoardEdit) -> ToileOutcome {
        use crate::message::{BoardEdit, BoardGround, GridSnap};
        let board = board(&self.doc);
        let _ = match edit {
            BoardEdit::Snap(snap) if snap != self.grid_snap() => {
                board.insert(BoardKey::GridSnap, snap == GridSnap::Snapped)
            }
            // The ground of the theme is stored as the scaffold wrote it, so
            // a board back on it reads as a board never tinted.
            BoardEdit::Ground(ground) if ground != self.board_ground() => {
                let bits = match ground {
                    BoardGround::Theme => super::BOARD_BG,
                    BoardGround::Tint(c) => c,
                };
                board.insert(BoardKey::BgColor, i64::from(bits.bits()))
            }
            _ => return ToileOutcome::display_only(Vec::new()),
        };
        self.doc.commit();
        // The view reads the snap and the ground off each frame. A write
        // that answers none leaves the panel and every gesture on the old
        // value until the next pan or zoom (`TOILE-UI-463`).
        self.emit_with_update(vec![self.viewport_event()])
    }
}
