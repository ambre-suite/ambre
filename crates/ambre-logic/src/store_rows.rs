//! The rows of a user's local store, whose keys name no identifier
//! (`ambre-spec-residency.md` section 3).
//!
//! Each user keeps a database of its own, named by the tag of the user. Inside
//! it, a row key holds the tag of its document or its contact, never the
//! identifier (`RESID-036`). The Sync worker derives each tag, so the Main
//! thread holds no key (`RESID-035`). A record a boot reads back names its
//! document in its sealed plaintext, since the key no longer does.
//!
//! [`TagQueue`] keeps the writes in the order Logic made them while a tag is
//! on its way. This module reaches no browser API, so every decision here is
//! tested on the host.

use std::collections::{HashMap, HashSet, VecDeque};

use ambre_bus::{Confidential, DraftKey, Plaintext, RecipientKeys, RowLabel};
use ambre_core::id::{Document, Id};
use ambre_core::{FixedBytes, InviterPin, RowTag};

use crate::store_ledger::Meta;

/// The plaintext of a ledger record: the document, then its row
/// (`RESID-008`).
#[must_use]
pub fn ledger_row(document_id: Id<Document>, meta: &Meta) -> Confidential<Plaintext> {
    Confidential::<Plaintext>::new([document_id.as_bytes().as_slice(), &meta.encode()].concat())
}

/// The document and the row a ledger record names. `None` for a plaintext of
/// another shape.
#[must_use]
pub fn read_ledger_row(row: &Confidential<Plaintext>) -> Option<(Id<Document>, Meta)> {
    row.with_plaintext(|bytes| {
        let (id, meta) = bytes.split_first_chunk()?;
        Some((Id::from_bytes(*id), Meta::decode(meta)?))
    })
}

/// The plaintext of an inviter record: the document, then the pin an open of
/// it proved (`SYNC-238`).
#[must_use]
pub fn inviter_row(
    document_id: Id<Document>,
    pin: &FixedBytes<InviterPin>,
) -> Confidential<Plaintext> {
    Confidential::<Plaintext>::new([document_id.as_bytes().as_slice(), pin.as_slice()].concat())
}

/// The document and the pin an inviter record names.
#[must_use]
pub fn read_inviter_row(
    row: &Confidential<Plaintext>,
) -> Option<(Id<Document>, FixedBytes<InviterPin>)> {
    row.with_plaintext(|bytes| {
        let (id, pin) = bytes.split_first_chunk()?;
        Some((Id::from_bytes(*id), FixedBytes::from_slice(pin).ok()?))
    })
}

/// The plaintext of a kept log record: the document, then where its log
/// stood (`SYNC-290`). `None` for a log that does not encode.
#[must_use]
pub fn kept_log_row(
    document_id: Id<Document>,
    kept: &ambre_bus::KeptLog,
) -> Option<Confidential<Plaintext>> {
    let row = kept.to_row().ok()?;
    Some(Confidential::<Plaintext>::new(
        [document_id.as_bytes().as_slice(), row.as_bytes()].concat(),
    ))
}

/// The document and the log a kept log record names.
#[must_use]
pub fn read_kept_log_row(
    row: &Confidential<Plaintext>,
) -> Option<(Id<Document>, ambre_bus::KeptLog)> {
    row.with_plaintext(|bytes| {
        let (id, log) = bytes.split_first_chunk()?;
        let log = ambre_core::Payload::<ambre_bus::KeptLogRow>::new(log.to_vec());
        Some((Id::from_bytes(*id), ambre_bus::KeptLog::from_row(&log)?))
    })
}

/// The plaintext of the settings record: the settings document of the user
/// (`SETTINGS-031`).
#[must_use]
pub fn settings_row(document_id: Id<Document>) -> Confidential<Plaintext> {
    Confidential::<Plaintext>::new(document_id.as_bytes().to_vec())
}

/// The settings document a settings record names.
#[must_use]
pub fn read_settings_row(row: &Confidential<Plaintext>) -> Option<Id<Document>> {
    row.with_plaintext(|bytes| bytes.try_into().ok().map(Id::from_bytes))
}

/// The plaintext of a pin: the exchange key, then the signing key. The tag
/// of the contact keys the row, and the seal binds it (`RESID-038`).
#[must_use]
pub fn pin_row(keys: &RecipientKeys) -> Confidential<Plaintext> {
    Confidential::<Plaintext>::new([keys.exchange.as_slice(), keys.signing.as_slice()].concat())
}

/// The keys a pin holds. `None` for any other length, a pin of the exchange
/// key alone included (`CHROME-141`): its signing key was never shown.
#[must_use]
pub fn read_pin_row(row: &Confidential<Plaintext>) -> Option<RecipientKeys> {
    row.with_plaintext(|bytes| {
        let (exchange, rest) = FixedBytes::<ambre_core::ExchangePublicKey>::split_from(bytes)?;
        let (signing, rest) = FixedBytes::<ambre_core::PublicKey>::split_from(rest)?;
        rest.is_empty()
            .then_some(RecipientKeys { exchange, signing })
    })
}

/// The plaintext of a session row: the PeerID on eight little-endian bytes,
/// then the nonce. The row sits under the tag of its document, and the seal
/// binds it (`RESID-044`).
#[must_use]
pub fn session_row(
    peer: ambre_core::PeerId,
    nonce: &FixedBytes<ambre_core::SessionNonce>,
) -> Confidential<Plaintext> {
    Confidential::<Plaintext>::new([peer.get().to_le_bytes().as_slice(), nonce.as_slice()].concat())
}

/// The PeerID and the nonce a session row holds. `None` for any other
/// length.
#[must_use]
pub fn read_session_row(
    row: &Confidential<Plaintext>,
) -> Option<(ambre_core::PeerId, FixedBytes<ambre_core::SessionNonce>)> {
    row.with_plaintext(|bytes| {
        let (peer, rest) = bytes.split_first_chunk::<{ size_of::<u64>() }>()?;
        let (nonce, rest) = FixedBytes::<ambre_core::SessionNonce>::split_from(rest)?;
        rest.is_empty()
            .then(|| (ambre_core::PeerId::new(u64::from_le_bytes(*peer)), nonce))
    })
}

/// The plaintext of a draft row: the length of the shelf's key on four
/// little-endian bytes, the key, then the draft. The row key is the tag of
/// the shelf's key, so a boot reads the key back from here.
#[must_use]
pub fn draft_row(key: &DraftKey, draft: &Confidential<Plaintext>) -> Confidential<Plaintext> {
    let key = key.as_str().as_bytes();
    let len = u32::try_from(key.len()).unwrap_or(u32::MAX).to_le_bytes();
    draft.with_plaintext(|draft| Confidential::<Plaintext>::new([&len, key, draft].concat()))
}

/// The shelf's key and the draft a draft row holds. `None` for a row of
/// another shape.
#[must_use]
pub fn read_draft_row(
    row: &Confidential<Plaintext>,
) -> Option<(DraftKey, Confidential<Plaintext>)> {
    row.with_plaintext(|bytes| {
        let (len, rest) = bytes.split_first_chunk::<{ size_of::<u32>() }>()?;
        let len = usize::try_from(u32::from_le_bytes(*len)).ok()?;
        let (key, draft) = rest.split_at_checked(len)?;
        let key = DraftKey::new(std::str::from_utf8(key).ok()?.to_owned());
        Some((key, Confidential::<Plaintext>::new(draft.to_vec())))
    })
}

/// The tags the Sync worker answered on this page, by label. A label tags
/// alike for the whole session (`RESID-035`), so an answer is kept.
#[derive(Debug, Default)]
pub struct TagBook {
    known: HashMap<RowLabel, FixedBytes<RowTag>>,
}

impl TagBook {
    /// The tag of `label`, once the worker answered it.
    #[must_use]
    pub fn tag(&self, label: &RowLabel) -> Option<FixedBytes<RowTag>> {
        self.known.get(label).copied()
    }

    /// Keep `tag` as the tag of `label`.
    pub fn learn(&mut self, label: RowLabel, tag: FixedBytes<RowTag>) {
        self.known.insert(label, tag);
    }

    /// Each label of `labels` the book has no tag for, once each, in order.
    #[must_use]
    pub fn missing(&self, labels: &[RowLabel]) -> Vec<RowLabel> {
        let mut seen = HashSet::new();
        labels
            .iter()
            .filter(|label| !self.known.contains_key(label) && seen.insert(*label))
            .cloned()
            .collect()
    }

    /// The tag of each of `labels`, in order, or `None` while one is
    /// missing.
    #[must_use]
    pub fn tags(&self, labels: &[RowLabel]) -> Option<Vec<FixedBytes<RowTag>>> {
        labels.iter().map(|label| self.tag(label)).collect()
    }
}

/// Items in the order they came, each waiting for the tag of its label. An
/// item leaves only once its tag and the tag of every item ahead of it are
/// known. So a write whose tag is known never passes one still on its way.
#[derive(Debug)]
pub struct TagQueue<T> {
    waiting: VecDeque<(RowLabel, T)>,
    /// The labels asked of the worker and not answered yet.
    asked: HashSet<RowLabel>,
}

impl<T> Default for TagQueue<T> {
    fn default() -> Self {
        Self {
            waiting: VecDeque::new(),
            asked: HashSet::new(),
        }
    }
}

impl<T> TagQueue<T> {
    /// Queue `item` behind every item already waiting.
    pub fn push(&mut self, label: RowLabel, item: T) {
        self.waiting.push_back((label, item));
    }

    /// The labels of the waiting items that `book` lacks and no request
    /// asks for yet, once each. They count as asked from here.
    pub fn to_ask(&mut self, book: &TagBook) -> Vec<RowLabel> {
        let labels: Vec<RowLabel> = self
            .waiting
            .iter()
            .map(|(label, _)| label.clone())
            .collect();
        let missing: Vec<RowLabel> = book
            .missing(&labels)
            .into_iter()
            .filter(|label| !self.asked.contains(label))
            .collect();
        self.asked.extend(missing.iter().cloned());
        missing
    }

    /// The worker answered `labels`: `book` keeps their tags. A locked
    /// answer, `None`, leaves them unasked, so the next turn asks again.
    pub fn answered(
        &mut self,
        labels: Vec<RowLabel>,
        tags: Option<Vec<FixedBytes<RowTag>>>,
        book: &mut TagBook,
    ) {
        for label in &labels {
            self.asked.remove(label);
        }
        if let Some(tags) = tags {
            for (label, tag) in labels.into_iter().zip(tags) {
                book.learn(label, tag);
            }
        }
    }

    /// The items whose turn came, each with its tag, in order.
    pub fn ready(&mut self, book: &TagBook) -> Vec<(FixedBytes<RowTag>, T)> {
        let mut ready = Vec::new();
        while let Some(tag) = self.waiting.front().and_then(|(label, _)| book.tag(label)) {
            if let Some((_, item)) = self.waiting.pop_front() {
                ready.push((tag, item));
            }
        }
        ready
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "store_rows_tests.rs"]
mod tests;
