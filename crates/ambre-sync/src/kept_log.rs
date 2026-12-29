//! What this client keeps of each membership log: where it stood, the chain
//! of its key and its writers (`SYNC-290`, `SYNC-302`, `SYNC-335`).

use super::*;

impl SyncState {
    /// Holds `kept`, where the log of `log_document` stood in an earlier
    /// session (`SYNC-290`). Its footing roots every later walk of that log
    /// in the session. A log the relay cut before an entry walked then
    /// installs no key. A footing this session holds already moves on to it
    /// only when it is later.
    ///
    /// The chain it stored is rebuilt, so a listed name opens through it
    /// with no request (`SYNC-308`). A chain the kept log no longer extends
    /// is refused, and so is one of a log this session walked from another
    /// anchor. A chain this session already holds is the later one, and
    /// stays. So do the writers a listed name is checked against
    /// (`SYNC-335`).
    pub(crate) fn hold_kept_log(&mut self, log_document: Id<Document>, kept: ambre_bus::KeptLog) {
        let footing = crate::key_vouch::Footing::kept(log_document, &kept);
        let other_anchor = self
            .log_footings
            .get(&log_document)
            .is_some_and(|held| held.sealed_at(kept.anchor).is_none());
        self.log_walked_to(footing);
        match crate::chain::Chain::kept(log_document, &kept) {
            Some(chain) if !other_anchor => {
                self.kept_chains.entry(log_document).or_insert(chain);
            }
            _ => crate::log::warning!(
                "Sync: the kept chain of {log_document:?} is refused: its log no longer extends it"
            ),
        }
        // A listed name of this log opens under the writers the earlier
        // walk granted, until a walk of this session replaces them. A log
        // this session walked from another anchor keeps its own (`SYNC-335`).
        if !other_anchor && !self.walked_writers.contains_key(&log_document) {
            let writers = kept.writers.iter().copied().collect();
            self.walked_writers.insert(
                log_document,
                crate::membership_log::Writers::granted(writers),
            );
        }
        self.kept_logs.entry(log_document).or_insert(kept);
    }

    /// Records where the log of `document_id` stands now, with the key and
    /// the links of the chain that key walks, within their bound. It hands
    /// that to the local store when it moved (`SYNC-290`, `SYNC-308`,
    /// `SYNC-313`). It is a no-op before a footing or a
    /// key exists.
    ///
    /// A document this client created is walked at its next open alone. Its
    /// kept log grants this client's own key meanwhile, so the names it seals
    /// read in the next session (`SYNC-437`).
    pub(crate) fn keep_log(&mut self, document_id: Id<Document>) {
        let own = self.author_pub_key();
        let (Some(footing), Some((key, links, writers))) = (
            self.footing(document_id),
            self.documents.get(&document_id).map(|doc| {
                (
                    doc.doc_key.id(),
                    doc.chain.kept_links(doc.doc_key.id()),
                    match doc.writers {
                        crate::membership_log::Writers::Unchecked => own.into_iter().collect(),
                        _ => doc.writers.kept_keys(),
                    },
                )
            }),
        ) else {
            return;
        };
        let kept = footing.to_kept(key, links, writers);
        let log_document = footing.document();
        self.keep_chain(document_id);
        if self.kept_logs.get(&log_document) == Some(&kept) {
            return;
        }
        self.kept_logs.insert(log_document, kept.clone());
        self.send_to_logic(LogicEvent::LogKept {
            document_id: log_document,
            kept,
        });
    }

    /// Keeps the links `document_id` holds as the chain of its log, which a
    /// listed name walks with no request (`SYNC-302`). The open kept only
    /// the links a writer of the log signed (`SYNC-121`, `SYNC-204`).
    pub(crate) fn keep_chain(&mut self, document_id: Id<Document>) {
        let log_document = self.log_document(document_id);
        if let Some(doc) = self.documents.get(&document_id) {
            self.kept_chains.insert(log_document, doc.chain.clone());
        }
    }

    /// The chain of links each log kept, by the log's document (`SYNC-302`).
    #[cfg(test)]
    pub(crate) fn kept_chains(&self) -> &HashMap<Id<Document>, crate::chain::Chain> {
        &self.kept_chains
    }

    /// What a listed name opens under, for a listing task that outlives the
    /// borrow. It holds the key each log accepted last (`SYNC-291`) and the
    /// chain each log kept (`SYNC-302`).
    pub(crate) fn kept_names(&self) -> crate::documents::KeptNames {
        crate::documents::KeptNames {
            keys: self.kept_keys(),
            chains: self.kept_chains.clone(),
        }
    }

    /// The key id each log accepted last, by the log's document, for a
    /// listing task that outlives the borrow (`SYNC-291`).
    pub(crate) fn kept_keys(
        &self,
    ) -> HashMap<Id<Document>, ambre_core::FixedBytes<ambre_core::KeyId>> {
        self.kept_logs
            .iter()
            .map(|(document, kept)| (*document, kept.key))
            .collect()
    }
}
