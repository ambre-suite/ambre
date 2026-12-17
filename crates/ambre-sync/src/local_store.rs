//! The seal of the local store (`ambre-spec-residency.md` section 3).
//!
//! Two service requests never touch the relay, like the `.ambre` file's.
//! [`RestCommand::SealLocalRow`] seals one row for the browser's database, and
//! [`RestCommand::OpenLocalRows`] opens rows read back from it. The Main thread
//! performs the reads and the writes and moves only sealed bytes.
//!
//! The key is derived from the session's seed for each request and dropped at
//! its end. It is never stored and never leaves this worker (`RESID-025`,
//! `RESID-026`). Without a seed both answer [`RestEvent::LocalStoreLocked`].
use ambre_bus::{DocumentRow, RowLabel, RowPlace, SealedRow};

use super::*;

/// The associated data of a row: where it sits in the store. A document row
/// binds the format of the row and whether it is a snapshot or a delta
/// (`RESID-033`, audit `W434`).
fn place_bytes(place: &RowPlace) -> ambre_core::Aad {
    ambre_core::Aad::new(match place {
        RowPlace::Document(id, row) => {
            let kind: &[u8] = match row {
                DocumentRow::Snapshot => b"doc-v2:snapshot:",
                DocumentRow::Delta => b"doc-v2:delta:",
            };
            [kind, id.as_bytes()].concat()
        }
        RowPlace::Draft(key) => [b"draft:".as_slice(), key.as_str().as_bytes()].concat(),
    })
}

/// The bytes a label is tagged over. Each kind takes its own prefix, so a
/// document and a contact of one identifier tag apart (`RESID-035`).
fn label_bytes(label: &RowLabel) -> Vec<u8> {
    match label {
        RowLabel::User => b"user".to_vec(),
        RowLabel::Document(id) => [b"doc:".as_slice(), id.as_bytes()].concat(),
        RowLabel::Contact(id) => [b"contact:".as_slice(), id.as_bytes()].concat(),
    }
}

/// The associated data a document row took before its seal bound the kind.
/// A row a session sealed before the bump still opens, so an offline edit
/// it holds survives the upgrade (`RESID-034`).
fn legacy_place_bytes(place: &RowPlace) -> Option<ambre_core::Aad> {
    match place {
        RowPlace::Document(id, _) => Some(ambre_core::Aad::new(
            [b"doc:".as_slice(), id.as_bytes()].concat(),
        )),
        RowPlace::Draft(_) => None,
    }
}

impl SyncState {
    /// Seals one row under the store key.
    pub(crate) fn handle_seal_local_row(
        &self,
        id: Seq<Request>,
        place: RowPlace,
        plaintext: Confidential<Plaintext>,
    ) {
        let Some(seed) = self.master_seed.as_ref() else {
            self.reply(id, RestEvent::LocalStoreLocked);
            return;
        };
        let key = seed.derive_store_key();
        match ambre_crypto::aead::seal_row(&plaintext, &place_bytes(&place), &key) {
            Ok(sealed) => self.reply(id, RestEvent::LocalRowSealed { sealed }),
            // Past the AEAD size limit: nothing is stored, as for a seed that
            // is missing.
            Err(_) => {
                crate::log::warning!("Sync: SealLocalRow: seal failed");
                self.reply(id, RestEvent::LocalStoreLocked);
            }
        }
    }

    /// Opens rows under the store key, each at its own place. A row that does
    /// not open answers `None` in its slot (`RESID-027`).
    pub(crate) fn handle_open_local_rows(&self, id: Seq<Request>, rows: Vec<SealedRow>) {
        let Some(seed) = self.master_seed.as_ref() else {
            self.reply(id, RestEvent::LocalStoreLocked);
            return;
        };
        let key = seed.derive_store_key();
        let rows = rows
            .iter()
            .map(|row| {
                ambre_crypto::aead::open_row(&row.sealed, &place_bytes(&row.place), &key)
                    .ok()
                    .or_else(|| {
                        let legacy = legacy_place_bytes(&row.place)?;
                        ambre_crypto::aead::open_row(&row.sealed, &legacy, &key).ok()
                    })
            })
            .collect();
        self.reply(id, RestEvent::LocalRowsOpened { rows });
    }

    /// Tags each label under the tag key, for the row keys of the store
    /// (`RESID-035`). The key is derived here and dropped at the end, as the
    /// seal key is.
    pub(crate) fn handle_tag_local_rows(&self, id: Seq<Request>, labels: &[RowLabel]) {
        let Some(seed) = self.master_seed.as_ref() else {
            self.reply(id, RestEvent::LocalStoreLocked);
            return;
        };
        let key = seed.derive_store_tag_key();
        let tags = labels
            .iter()
            .map(|label| key.tag(&label_bytes(label)))
            .collect();
        self.reply(id, RestEvent::LocalRowsTagged { tags });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A worker whose session holds `seed`, and what it answers.
    fn worker(seed: Option<[u8; 32]>) -> (SyncState, ambre_bus::conduit::Receiver<LogicEvent>) {
        let (sink, rx) = LogicSink::channel();
        let mut state = SyncState::new(
            sink,
            crate::http::Url::<crate::RelayHost>::new(String::new()),
        );
        state.master_seed = seed.map(MasterSeed::from_array);
        (state, rx)
    }

    fn answer(rx: &ambre_bus::conduit::Receiver<LogicEvent>) -> RestEvent {
        match rx.try_iter().last() {
            Some(LogicEvent::Rest { evt, .. }) => evt,
            other => panic!("expected an answer, got {other:?}"),
        }
    }

    fn seal(
        state: &mut SyncState,
        rx: &ambre_bus::conduit::Receiver<LogicEvent>,
        place: RowPlace,
        plain: &[u8],
    ) -> ambre_core::Payload<ambre_core::SealedRowBytes> {
        state.handle_rest(
            Seq::nth(1),
            RestCommand::SealLocalRow {
                place,
                plaintext: Confidential::<Plaintext>::new(plain.to_vec()),
            },
        );
        match answer(rx) {
            RestEvent::LocalRowSealed { sealed } => sealed,
            other => panic!("expected a sealed row, got {other:?}"),
        }
    }

    fn open(
        state: &mut SyncState,
        rx: &ambre_bus::conduit::Receiver<LogicEvent>,
        rows: Vec<SealedRow>,
    ) -> RestEvent {
        state.handle_rest(Seq::nth(2), RestCommand::OpenLocalRows { rows });
        answer(rx)
    }

    /// A row leaves sealed under a key the seed derives, so the stored bytes
    /// carry no plaintext. The same seed opens them on a later session
    /// (`RESID-025`).
    #[test]
    fn a_row_is_sealed_under_the_seed_and_opens_on_a_later_session() {
        let doc = Id::<Document>::mint();
        let (mut state, rx) = worker(Some([9; 32]));
        let sealed = seal(
            &mut state,
            &rx,
            RowPlace::Document(doc, DocumentRow::Snapshot),
            b"the whole document",
        );
        assert!(
            !sealed.as_bytes().windows(5).any(|w| w == b"whole"),
            "plaintext reached the store"
        );

        let (mut later, rx) = worker(Some([9; 32]));
        let row = SealedRow {
            place: RowPlace::Document(doc, DocumentRow::Snapshot),
            sealed,
        };
        let RestEvent::LocalRowsOpened { rows } = open(&mut later, &rx, vec![row]) else {
            panic!("expected opened rows");
        };
        let [Some(plain)] = rows.as_slice() else {
            panic!("the row did not open: {rows:?}");
        };
        assert_eq!(plain.with_plaintext(<[u8]>::to_vec), b"the whole document");
    }

    /// Each row opens on its own. Another user's row, one moved to another
    /// document and one stored in the clear answer `None` in their slot. The
    /// good row beside them still opens (`RESID-027`).
    #[test]
    fn a_row_that_does_not_open_answers_none_in_its_slot() {
        let doc = Id::<Document>::mint();
        let other = Id::<Document>::mint();
        let (mut stranger, rx) = worker(Some([3; 32]));
        let foreign = seal(
            &mut stranger,
            &rx,
            RowPlace::Document(doc, DocumentRow::Snapshot),
            b"theirs",
        );
        let (mut state, rx) = worker(Some([9; 32]));
        let mine = seal(
            &mut state,
            &rx,
            RowPlace::Draft(ambre_bus::DraftKey::new("u|c".into())),
            b"a draft",
        );
        let moved = seal(
            &mut state,
            &rx,
            RowPlace::Document(other, DocumentRow::Snapshot),
            b"elsewhere",
        );
        let rows = vec![
            SealedRow {
                place: RowPlace::Document(doc, DocumentRow::Snapshot),
                sealed: foreign,
            },
            SealedRow {
                place: RowPlace::Document(doc, DocumentRow::Snapshot),
                sealed: moved,
            },
            SealedRow {
                place: RowPlace::Document(doc, DocumentRow::Snapshot),
                sealed: ambre_core::Payload::new(b"in the clear".to_vec()),
            },
            SealedRow {
                place: RowPlace::Draft(ambre_bus::DraftKey::new("u|c".into())),
                sealed: mine,
            },
        ];
        let RestEvent::LocalRowsOpened { rows } = open(&mut state, &rx, rows) else {
            panic!("expected opened rows");
        };
        let opened: Vec<Option<Vec<u8>>> = rows
            .into_iter()
            .map(|r| r.map(Confidential::<Plaintext>::into_plaintext))
            .collect();
        assert_eq!(opened, [None, None, None, Some(b"a draft".to_vec())]);
    }

    /// A snapshot row served as a delta of its document does not open, nor
    /// a delta row served as the snapshot (`RESID-033`). A row sealed before
    /// the seal bound the kind still opens in either place (`RESID-034`).
    #[test]
    fn a_row_opens_as_the_kind_it_was_sealed_as() {
        let doc = Id::<Document>::mint();
        let (mut state, rx) = worker(Some([9; 32]));
        let snapshot = seal(
            &mut state,
            &rx,
            RowPlace::Document(doc, DocumentRow::Snapshot),
            b"snapshot",
        );
        let delta = seal(
            &mut state,
            &rx,
            RowPlace::Document(doc, DocumentRow::Delta),
            b"delta",
        );
        let key = MasterSeed::from_array([9; 32]).derive_store_key();
        let legacy_aad = ambre_core::Aad::new([b"doc:".as_slice(), doc.as_bytes()].concat());
        let legacy = ambre_crypto::aead::seal_row(
            &Confidential::<Plaintext>::new(b"legacy".to_vec()),
            &legacy_aad,
            &key,
        )
        .expect("seal");
        let at = |sealed: &ambre_core::Payload<ambre_core::SealedRowBytes>, row| SealedRow {
            place: RowPlace::Document(doc, row),
            sealed: sealed.clone(),
        };
        let rows = vec![
            at(&snapshot, DocumentRow::Delta),
            at(&delta, DocumentRow::Snapshot),
            at(&snapshot, DocumentRow::Snapshot),
            at(&delta, DocumentRow::Delta),
            at(&legacy, DocumentRow::Snapshot),
            at(&legacy, DocumentRow::Delta),
        ];
        let RestEvent::LocalRowsOpened { rows } = open(&mut state, &rx, rows) else {
            panic!("expected opened rows");
        };
        let opened: Vec<Option<Vec<u8>>> = rows
            .into_iter()
            .map(|r| r.map(Confidential::<Plaintext>::into_plaintext))
            .collect();
        assert_eq!(
            opened,
            [
                None,
                None,
                Some(b"snapshot".to_vec()),
                Some(b"delta".to_vec()),
                Some(b"legacy".to_vec()),
                Some(b"legacy".to_vec()),
            ]
        );
    }

    /// Without a session there is no key: nothing is sealed or opened.
    #[test]
    fn without_a_session_the_store_is_locked() {
        let (mut state, rx) = worker(None);
        state.handle_rest(
            Seq::nth(1),
            RestCommand::SealLocalRow {
                place: RowPlace::Document(Id::<Document>::mint(), DocumentRow::Snapshot),
                plaintext: Confidential::<Plaintext>::new(b"x".to_vec()),
            },
        );
        assert!(matches!(answer(&rx), RestEvent::LocalStoreLocked));
        assert!(matches!(
            open(&mut state, &rx, Vec::new()),
            RestEvent::LocalStoreLocked
        ));
        state.handle_rest(
            Seq::nth(2),
            RestCommand::TagLocalRows {
                labels: vec![RowLabel::User],
            },
        );
        assert!(matches!(answer(&rx), RestEvent::LocalStoreLocked));
    }

    /// The tags each label takes under the session of `seed`.
    fn tags(
        seed: [u8; 32],
        labels: Vec<RowLabel>,
    ) -> Vec<ambre_core::FixedBytes<ambre_core::RowTag>> {
        let (mut state, rx) = worker(Some(seed));
        state.handle_rest(Seq::nth(1), RestCommand::TagLocalRows { labels });
        match answer(&rx) {
            RestEvent::LocalRowsTagged { tags } => tags,
            other => panic!("expected tags, got {other:?}"),
        }
    }

    /// `RESID-035`: a seed tags one label alike at each session. Two seeds
    /// tag it apart, and so do two labels, a document and a contact of one
    /// identifier included.
    #[test]
    fn a_label_tags_alike_under_one_seed_and_apart_under_two() {
        let id = Id::<Document>::mint();
        let contact = Id::<ambre_core::id::User>::parse_str(&id.to_simple()).expect("an id");
        let labels = vec![
            RowLabel::User,
            RowLabel::Document(id),
            RowLabel::Contact(contact),
        ];
        let first = tags([7; 32], labels.clone());
        assert_eq!(first, tags([7; 32], labels.clone()));
        assert_eq!(first.len(), 3);
        let distinct: std::collections::BTreeSet<_> = first.iter().map(|t| t.to_hex()).collect();
        assert_eq!(distinct.len(), 3, "each label tags apart");
        let other = tags([8; 32], labels);
        assert!(
            first.iter().zip(&other).all(|(a, b)| a != b),
            "each seed tags apart"
        );
    }
}
