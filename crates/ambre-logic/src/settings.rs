//! The settings document of the signed-in user (`ambre-spec-user-settings.md`).
//!
//! One Loro document holds one map per section, and one last-writer-wins
//! entry per setting (`SETTINGS-004`). A sealed marker names the document as
//! the settings (`SETTINGS-018`). A relay that points a client at another
//! document gets no setting written into it (`SETTINGS-030`).

#[cfg(test)]
use ambre_client_core::SettingsSection;
use ambre_client_core::channel_settings::catalogue as channels;
use ambre_client_core::dictionary::{self, DictionaryEntry};
use ambre_client_core::settings::catalogue;
use ambre_client_core::{
    BootHint, ChannelPrefs, ChannelSetting, ChannelValue, Setting, SettingChange, SettingValue,
    SettingWord, UserSettings,
};
use ambre_client_core::{PersonalDictionary, SpellWord};
use ambre_core::Validated;
use ambre_core::authorship::PeerEntry;
use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Channel, Document, Id, User};
use ambre_core::{
    DeltaBytes, FixedBytes, Instant, LinkState, Ms, PageLoad, Payload, PeerId, SessionNonce,
    SnapshotBytes, TimeSpan,
};
use loro::{ExportMode, LoroDoc, LoroValue, VersionVector};

/// The map that holds the kind marker, beside the section maps.
const META: &str = "meta";
/// The key of the kind marker inside [`META`].
const KIND: &str = "kind";
/// The word the marker holds in a settings document.
const SETTINGS_KIND: &str = "settings";

/// The coalescing delay of the user settings (`ambre-spec-budgets.md`
/// section 8, `SETTINGS-036`): every change made within it leaves as one
/// delta.
pub const COALESCING_DELAY: TimeSpan<Ms> = TimeSpan::<Ms>::new(1000);

/// What the open of a settings document found (`SETTINGS-030`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsKind {
    /// The marker names the settings.
    Settings,
    /// The document holds nothing yet: its first delta has not arrived.
    Empty,
    /// The document holds content and no settings marker: it is another
    /// document, and the client writes nothing into it.
    Foreign,
}

/// Why a settings document refused an import or a write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsRefusal {
    /// The bytes are no Loro update this document can import.
    Undecodable,
    /// The document is no settings document (`SETTINGS-030`).
    Foreign,
}

/// Where an import came from. The relay holds what it served. The local
/// store holds what earlier sessions of this device wrote, which the relay may
/// lack (`SETTINGS-035`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Relay,
    Store,
}

/// The settings document, held by the Logic thread while the user is signed
/// in (`SETTINGS-005`).
pub struct SettingsDoc {
    doc: LoroDoc,
    /// What this session handed over or needs not send: its own flushes, and
    /// every import.
    flushed: VersionVector,
    /// What the relay is known to hold: what it served, the echoes of this
    /// session's own deltas included.
    held: VersionVector,
}

impl SettingsDoc {
    /// A new settings document whose first write is its kind marker
    /// (`SETTINGS-008`, `SETTINGS-018`).
    #[must_use]
    pub fn create() -> Self {
        let doc = LoroDoc::new();
        let meta = doc.get_map(META);
        // A fresh map takes any insert; a failure would leave the marker out
        // and the open refuses the document, which is the safe side.
        if meta.insert(KIND, SETTINGS_KIND).is_ok() {
            doc.commit();
        }
        Self {
            doc,
            flushed: VersionVector::default(),
            held: VersionVector::default(),
        }
    }

    /// An empty document a device opens before any delta arrives.
    #[must_use]
    pub fn opened() -> Self {
        Self {
            doc: LoroDoc::new(),
            flushed: VersionVector::default(),
            held: VersionVector::default(),
        }
    }

    /// What this document is (`SETTINGS-030`).
    #[must_use]
    pub fn kind(&self) -> SettingsKind {
        let marker = self.doc.get_map(META).get(KIND);
        match marker.and_then(|value| value.into_value().ok()) {
            Some(LoroValue::String(word)) if word.as_str() == SETTINGS_KIND => {
                SettingsKind::Settings
            }
            _ if self.doc.oplog_vv().is_empty() => SettingsKind::Empty,
            _ => SettingsKind::Foreign,
        }
    }

    /// Imports a delta or a snapshot of the relay.
    ///
    /// # Errors
    /// [`SettingsRefusal::Undecodable`] for bytes that are no update.
    pub fn import(&mut self, bytes: &Payload<DeltaBytes>) -> Result<(), SettingsRefusal> {
        self.take_in(bytes, Source::Relay)
    }

    /// Imports `bytes`, a delta or a snapshot. What arrived needs no second
    /// send under this session's nonce. Only the operations the bytes carry
    /// count, so a write of this session still waiting on its delay leaves.
    fn take_in<K: ambre_core::PayloadKind>(
        &mut self,
        bytes: &Payload<K>,
        source: Source,
    ) -> Result<(), SettingsRefusal> {
        let bytes = bytes.as_bytes();
        let end = LoroDoc::decode_import_blob_meta(bytes, false)
            .map_err(|_| SettingsRefusal::Undecodable)?
            .partial_end_vv;
        self.doc
            .import(bytes)
            .map_err(|_| SettingsRefusal::Undecodable)?;
        self.flushed.merge(&end);
        if source == Source::Relay {
            self.held.merge(&end);
        }
        Ok(())
    }

    /// Imports the local copy of an earlier session (`SETTINGS-035`). Its
    /// operations leave under the nonce of the session that wrote them, never
    /// under this one's. A row that does not import is skipped.
    pub fn restore(
        &mut self,
        snapshot: Option<&Payload<SnapshotBytes>>,
        deltas: &[Payload<DeltaBytes>],
    ) {
        let mut refused = snapshot.is_some_and(|row| self.take_in(row, Source::Store).is_err());
        for row in deltas {
            refused |= self.take_in(row, Source::Store).is_err();
        }
        if refused {
            tracing::warn!("Logic: a row of the settings copy did not import");
        }
    }

    /// The whole document, for the local copy.
    #[must_use]
    pub fn snapshot(&self) -> Option<Payload<SnapshotBytes>> {
        self.doc.commit();
        self.doc.export(ExportMode::Snapshot).ok().map(Payload::new)
    }

    /// Hands again, at the next flush, what `peer` wrote past the echoes of
    /// the relay. A socket that went down dropped those deltas
    /// (`SETTINGS-035`).
    pub fn rewind(&mut self, peer: PeerId) {
        let echoed = self.held.get(&peer.get()).copied().unwrap_or(0);
        self.flushed.set_end(loro::ID::new(peer.get(), echoed));
    }

    /// What `peer` wrote past what the relay holds, as one delta, or `None`
    /// when the relay holds it all (`AUTHOR-028`).
    #[must_use]
    pub fn unsent(&self, peer: PeerId) -> Option<Payload<DeltaBytes>> {
        let end = self.doc.oplog_vv().get(&peer.get()).copied().unwrap_or(0);
        let start = self.held.get(&peer.get()).copied().unwrap_or(0);
        if end <= start {
            return None;
        }
        let span = loro::IdSpan::new(peer.get(), start, end);
        self.doc
            .export(ExportMode::updates_in_range(vec![span]))
            .ok()
            .map(Payload::new)
    }

    /// The value of one setting: its default when the document holds none,
    /// or a word this release does not know (`SETTINGS-010`, `SETTINGS-021`).
    #[must_use]
    pub fn read<V: SettingValue>(&self, setting: Setting<V>) -> V {
        if self.kind() != SettingsKind::Settings {
            return V::default();
        }
        let stored = self
            .doc
            .get_map(setting.section().word())
            .get(setting.key().as_str())
            .and_then(|value| value.into_value().ok())
            .and_then(|value| match value {
                LoroValue::String(word) => Some(SettingWord::new(word.as_str())),
                _ => None,
            });
        setting.read(stored.as_ref())
    }

    /// Writes one setting into its own section alone (`SETTINGS-013`). The
    /// write leaves on the next [`SettingsDoc::flush`] (`SETTINGS-036`).
    ///
    /// # Errors
    /// [`SettingsRefusal::Foreign`] when the document is no settings
    /// document, which then stays unchanged (`SETTINGS-030`).
    pub fn write<V: SettingValue>(
        &mut self,
        setting: Setting<V>,
        value: &V,
    ) -> Result<(), SettingsRefusal> {
        if self.kind() != SettingsKind::Settings {
            return Err(SettingsRefusal::Foreign);
        }
        let section = self.doc.get_map(setting.section().word());
        section
            .insert(setting.key().as_str(), value.to_word().as_str())
            .map_err(|_| SettingsRefusal::Foreign)?;
        Ok(())
    }

    /// Writes the entry of `channel` in one channel family, in its own
    /// section alone (`SETTINGS-013`, `SETTINGS-068`).
    ///
    /// # Errors
    /// [`SettingsRefusal::Foreign`], as [`SettingsDoc::write`].
    pub fn write_channel<V: ChannelValue>(
        &mut self,
        setting: ChannelSetting<V>,
        channel: Id<Channel>,
        value: &V,
    ) -> Result<(), SettingsRefusal> {
        if self.kind() != SettingsKind::Settings {
            return Err(SettingsRefusal::Foreign);
        }
        self.doc
            .get_map(setting.section().word())
            .insert(setting.key(channel).as_str(), value.to_word().as_str())
            .map_err(|_| SettingsRefusal::Foreign)?;
        Ok(())
    }

    /// The entries of one channel family: each channel with a word this
    /// release knows. An unknown word reads as unset, and stays stored
    /// (`SETTINGS-021`, `SETTINGS-038`).
    fn read_channels<V: ChannelValue>(&self, setting: ChannelSetting<V>) -> Vec<(Id<Channel>, V)> {
        let mut entries = Vec::new();
        if self.kind() != SettingsKind::Settings {
            return entries;
        }
        self.doc
            .get_map(setting.section().word())
            .for_each(|key, value| {
                let (Some(channel), loro::ValueOrContainer::Value(LoroValue::String(word))) =
                    (setting.channel_of(key), value)
                else {
                    return;
                };
                if let Some(value) = V::from_word(&SettingWord::new(word.as_str())) {
                    entries.push((channel, value));
                }
            });
        entries
    }

    /// The level and the visibility of every channel the document holds.
    #[must_use]
    pub fn channel_prefs(&self) -> ChannelPrefs {
        let mut prefs = ChannelPrefs::default();
        for (channel, level) in self.read_channels(channels::CHANNEL_LEVEL) {
            prefs.set_level(channel, level);
        }
        for (channel, visibility) in self.read_channels(channels::CHANNEL_VISIBILITY) {
            prefs.set_visibility(channel, visibility);
        }
        prefs
    }

    /// The writes since the last flush, as one delta, or `None` when none
    /// waits. Writes made between two flushes leave together, so a burst of
    /// changes is one delta (`SETTINGS-036`).
    #[must_use]
    pub fn flush(&mut self) -> Option<Payload<DeltaBytes>> {
        self.doc.commit();
        let now = self.doc.oplog_vv();
        if now == self.flushed {
            return None;
        }
        let bytes = self.doc.export(ExportMode::updates(&self.flushed)).ok()?;
        self.flushed = now;
        Some(Payload::new(bytes))
    }

    /// Imports a snapshot of the relay.
    ///
    /// # Errors
    /// [`SettingsRefusal::Undecodable`] for bytes that are no snapshot.
    pub fn import_snapshot(
        &mut self,
        bytes: &Payload<SnapshotBytes>,
    ) -> Result<(), SettingsRefusal> {
        self.take_in(bytes, Source::Relay)
    }

    /// Every setting of the catalogue, read (`SETTINGS-010`).
    #[must_use]
    pub fn settings(&self) -> UserSettings {
        UserSettings {
            theme: self.read(catalogue::THEME),
            panel_side: self.read(catalogue::PANEL_SIDE),
            panel_fold_prose: self.read(catalogue::PANEL_FOLD_PROSE),
            panel_fold_trame: self.read(catalogue::PANEL_FOLD_TRAME),
            panel_fold_toile: self.read(catalogue::PANEL_FOLD_TOILE),
            interface_language: self.read(catalogue::INTERFACE_LANGUAGE),
            reader_locale: self.read(catalogue::READER_LOCALE),
            number_convention: self.read(catalogue::NUMBER_CONVENTION),
            prose_ruler: self.read(catalogue::PROSE_RULER),
            sidebar_fold: self.read(catalogue::SIDEBAR_FOLD),
            dictionary: self.dictionary(),
            murmure_channels: self.channel_prefs(),
        }
    }

    /// Writes the setting one change names (`SETTINGS-012`).
    ///
    /// # Errors
    /// [`SettingsRefusal::Foreign`], as [`SettingsDoc::write`].
    pub fn apply(&mut self, change: &SettingChange) -> Result<(), SettingsRefusal> {
        match change {
            SettingChange::Theme(theme) => self.write(catalogue::THEME, theme),
            SettingChange::PanelSide(side) => self.write(catalogue::PANEL_SIDE, side),
            SettingChange::PanelFold(application, fold) => {
                self.write(catalogue::panel_fold(*application), fold)
            }
            SettingChange::SidebarFold(fold) => self.write(catalogue::SIDEBAR_FOLD, fold),
            SettingChange::InterfaceLanguage(language) => {
                self.write(catalogue::INTERFACE_LANGUAGE, language)
            }
            SettingChange::ReaderLocale(locale) => self.write(catalogue::READER_LOCALE, locale),
            SettingChange::NumberConvention(convention) => {
                self.write(catalogue::NUMBER_CONVENTION, convention)
            }
            SettingChange::ProseRuler(ruler) => self.write(catalogue::PROSE_RULER, ruler),
            SettingChange::DictionaryAdd(word) => {
                // A full dictionary takes no new word (`SETTINGS-070`).
                let dictionary = self.dictionary();
                if !dictionary.contains(word) && !dictionary.has_room() {
                    return Ok(());
                }
                self.write_word(word, DictionaryEntry::Added)
            }
            SettingChange::DictionaryRemove(word) => {
                self.write_word(word, DictionaryEntry::Removed)
            }
            SettingChange::ChannelLevel(channel, level) => {
                self.write_channel(channels::CHANNEL_LEVEL, *channel, level)
            }
            SettingChange::ChannelVisibility(channel, visibility) => {
                self.write_channel(channels::CHANNEL_VISIBILITY, *channel, visibility)
            }
        }
    }

    /// Writes the entry of one word of the personal dictionary, under a key
    /// of its own (`SETTINGS-069`).
    fn write_word(
        &mut self,
        word: &Validated<SpellWord>,
        entry: DictionaryEntry,
    ) -> Result<(), SettingsRefusal> {
        if self.kind() != SettingsKind::Settings {
            return Err(SettingsRefusal::Foreign);
        }
        self.doc
            .get_map(dictionary::DICTIONARY_SECTION.word())
            .insert(&dictionary::key_of(word), entry.to_word().as_str())
            .map_err(|_| SettingsRefusal::Foreign)?;
        Ok(())
    }

    /// The words of the personal dictionary: each key under the prefix whose
    /// entry reads `added` (`SETTINGS-069`).
    #[must_use]
    pub fn dictionary(&self) -> PersonalDictionary {
        let mut words = Vec::new();
        if self.kind() != SettingsKind::Settings {
            return PersonalDictionary::default();
        }
        self.doc
            .get_map(dictionary::DICTIONARY_SECTION.word())
            .for_each(|key, value| {
                let (Some(word), loro::ValueOrContainer::Value(LoroValue::String(stored))) =
                    (dictionary::word_of(key), value)
                else {
                    return;
                };
                if DictionaryEntry::from_word(&SettingWord::new(stored.as_str()))
                    == DictionaryEntry::Added
                {
                    words.push(word);
                }
            });
        words.sort_unstable();
        words.into_iter().collect()
    }

    /// Sets the PeerID this session writes under, and the registry entry its
    /// first delta carries (`AUTHOR-009`).
    ///
    /// # Errors
    /// [`SettingsRefusal::Foreign`] when the marker or the entry does not
    /// write; [`SettingsRefusal::Undecodable`] when Loro refuses the PeerID.
    pub fn adopt_session(
        &mut self,
        peer: PeerId,
        entry: &PeerEntry,
    ) -> Result<(), SettingsRefusal> {
        self.doc
            .set_peer_id(peer.get())
            .map_err(|_| SettingsRefusal::Undecodable)?;
        // A document a first unlock claimed holds nothing yet: its first
        // delta names its kind, under this session's PeerID (`SETTINGS-018`).
        if self.kind() == SettingsKind::Empty {
            self.doc
                .get_map(META)
                .insert(KIND, SETTINGS_KIND)
                .map_err(|_| SettingsRefusal::Foreign)?;
        }
        if self.kind() == SettingsKind::Settings {
            let registry = self
                .doc
                .get_map(ambre_core::crdt::FoundationRoot::Peers.as_str());
            registry
                .insert(ambre_core::PeerKey::of(peer).as_str(), entry.to_bytes())
                .map_err(|_| SettingsRefusal::Foreign)?;
        }
        Ok(())
    }

    /// Imports a delta of the relay once it passed two checks. Every operation
    /// carries the PeerID its signer and nonce derive (`AUTHOR-012`). The
    /// signer is this user, the only member (`SETTINGS-001`).
    ///
    /// # Errors
    /// [`SettingsRefusal::Foreign`] for a delta of another writer, which
    /// changes nothing; [`SettingsRefusal::Undecodable`] for bytes that do
    /// not import.
    pub fn import_signed(
        &mut self,
        payload: &Payload<DeltaBytes>,
        peer: PeerId,
        signer: Option<Id<User>>,
        me: Id<User>,
    ) -> Result<(), SettingsRefusal> {
        let by_peer =
            LoroDoc::decode_import_blob_meta(payload.as_bytes(), false).is_ok_and(|meta| {
                meta.mode == loro::EncodedBlobMode::Updates
                    && meta.partial_end_vv.keys().all(|p| *p == peer.get())
            });
        if !by_peer || signer != Some(me) {
            return Err(SettingsRefusal::Foreign);
        }
        self.import(payload)
    }

    /// The boot hint these settings give the device (`SETTINGS-029`).
    #[must_use]
    pub fn boot_hint(&self) -> BootHint {
        BootHint {
            theme: self.read(catalogue::THEME),
            interface_language: self.read(catalogue::INTERFACE_LANGUAGE),
        }
    }

    /// Whether the section holds an entry under `key`, read or not.
    #[cfg(test)]
    fn holds(&self, section: SettingsSection, key: &str) -> bool {
        self.doc.get_map(section.word()).get(key).is_some()
    }

    /// Writes a raw word, as a later release would.
    #[cfg(test)]
    fn write_raw(&mut self, section: SettingsSection, key: &str, word: &str) {
        let map = self.doc.get_map(section.word());
        assert!(map.insert(key, word).is_ok());
    }

    /// Fixes the peer, so a test orders two writers.
    #[cfg(test)]
    fn with_peer(self, peer: u64) -> Self {
        assert!(self.doc.set_peer_id(peer).is_ok());
        self
    }
}

/// Changes of the view that wait to land in the settings document: before the
/// relay names it, then before the session identity arrives. One entry per
/// setting, the later change replacing the earlier, in the order of the last
/// change of each (`SETTINGS-058`, `SETTINGS-059`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeldChanges(Vec<SettingChange>);

impl HeldChanges {
    /// Holds `change`. A change of a setting already held replaces it and
    /// moves to the end, so the queue holds one entry per setting
    /// (`SETTINGS-059`).
    pub fn push(&mut self, change: SettingChange) {
        self.0.retain(|held| !same_setting(held, &change));
        self.0.push(change);
    }

    /// The held changes, in order.
    pub fn iter(&self) -> impl Iterator<Item = &SettingChange> {
        self.0.iter()
    }

    /// Whether no change waits.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Hands every held change over, in order, and holds none.
    pub fn take(&mut self) -> impl Iterator<Item = SettingChange> {
        std::mem::take(&mut self.0).into_iter()
    }

    /// Drops every held change (`SETTINGS-061`).
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// Whether `a` and `b` change the same entry of the settings document.
fn same_setting(a: &SettingChange, b: &SettingChange) -> bool {
    match (a, b) {
        (SettingChange::PanelFold(left, _), SettingChange::PanelFold(right, _)) => left == right,
        // One entry per word: an add and a removal of one word change it.
        (
            SettingChange::DictionaryAdd(left) | SettingChange::DictionaryRemove(left),
            SettingChange::DictionaryAdd(right) | SettingChange::DictionaryRemove(right),
        ) => left == right,
        (SettingChange::ChannelLevel(left, _), SettingChange::ChannelLevel(right, _))
        | (SettingChange::ChannelVisibility(left, _), SettingChange::ChannelVisibility(right, _)) => {
            left == right
        }
        _ => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}

/// Whether the session identity of the settings document arrived.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Identity {
    /// Not yet: a change waits.
    Awaited,
    /// The session writes under this PeerID.
    Known(PeerId),
}

/// Whether a step the earlier sessions wait on is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Awaited,
    Done,
}

/// What an earlier session of this device left unsent, and what the relay
/// holds whole (`AUTHOR-028`).
#[derive(Default)]
pub struct Unsent {
    /// Each delta, with the nonce of the session that wrote it.
    pub sends: Vec<(Payload<DeltaBytes>, FixedBytes<SessionNonce>)>,
    /// The sessions the relay holds whole: their rows can go.
    pub forgotten: Vec<PeerId>,
}

/// The settings document of this session, with what a write waits on: the
/// PeerID of the session, and the end of the coalescing delay.
pub struct SettingsSession {
    document_id: Id<Document>,
    doc: SettingsDoc,
    /// Whether the session identity arrived. No write lands before it
    /// (`AUTHOR-009`): the changes wait in `pending`.
    identity: Identity,
    pending: HeldChanges,
    /// The instant the coalesced writes leave (`SETTINGS-036`).
    due: Option<Instant<PageLoad>>,
    /// The earlier sessions the local copy names (`SETTINGS-035`).
    earlier: Vec<(PeerId, FixedBytes<SessionNonce>)>,
    /// Whether the local copy landed. No copy is written over it before.
    copy: Step,
    /// Whether the relay served its whole replay, so `held` is worth reading.
    replay: Step,
    /// The session identity of a document that held nothing when it
    /// arrived. It is adopted once the replay is in: only then does an empty
    /// document read as one this user claims (`SETTINGS-066`).
    claim: Option<(PeerId, PeerEntry)>,
    /// The socket as the Sync worker last reported it.
    link: LinkState,
}

impl SettingsSession {
    /// The session of the settings document the relay named, opened empty.
    #[must_use]
    pub fn new(document_id: Id<Document>) -> Self {
        Self {
            document_id,
            doc: SettingsDoc::opened(),
            identity: Identity::Awaited,
            pending: HeldChanges::default(),
            due: None,
            earlier: Vec::new(),
            copy: Step::Awaited,
            replay: Step::Awaited,
            claim: None,
            link: LinkState::Connected,
        }
    }

    /// The settings document's id.
    #[must_use]
    pub const fn document_id(&self) -> Id<Document> {
        self.document_id
    }

    /// The document itself.
    #[must_use]
    pub const fn doc(&self) -> &SettingsDoc {
        &self.doc
    }

    /// The document, to import into.
    pub const fn doc_mut(&mut self) -> &mut SettingsDoc {
        &mut self.doc
    }

    /// The settings as the view sees them: the stored ones, with the
    /// changes still waiting on the identity laid over.
    #[must_use]
    pub fn settings(&self) -> UserSettings {
        let mut settings = self.doc.settings();
        for change in self.pending.iter() {
            lay_over(&mut settings, change);
        }
        settings
    }

    /// Whether every change of the view landed in the document, so its local
    /// copy holds them (`SETTINGS-062`).
    #[must_use]
    pub const fn holds_every_change(&self) -> bool {
        self.pending.is_empty()
    }

    /// The session identity arrived: an empty document a first unlock just
    /// claimed takes its marker, then the waiting changes land.
    pub fn identified(&mut self, peer: PeerId, entry: &PeerEntry, now: Option<Instant<PageLoad>>) {
        // The Sync worker names the session before it fetches. A document
        // that holds nothing yet may be one the relay named falsely, so the
        // marker waits for the replay (`SETTINGS-066`, audit `W429`).
        if self.doc.kind() == SettingsKind::Empty && self.replay == Step::Awaited {
            self.claim = Some((peer, entry.clone()));
            return;
        }
        if self.doc.adopt_session(peer, entry).is_err() {
            return;
        }
        self.identity = Identity::Known(peer);
        for change in self.pending.take() {
            let _ = self.doc.apply(&change);
        }
        self.arm(now);
    }

    /// One change of the view. It lands now, or once the identity arrives,
    /// and leaves at the end of the coalescing delay (`SETTINGS-036`).
    pub fn change(&mut self, change: SettingChange, now: Option<Instant<PageLoad>>) {
        if matches!(self.identity, Identity::Known(_)) {
            if self.doc.apply(&change).is_err() {
                return;
            }
            self.arm(now);
        } else {
            self.pending.push(change);
        }
    }

    /// The local copy landed, with the earlier sessions it names.
    pub fn restored(
        &mut self,
        snapshot: Option<&Payload<SnapshotBytes>>,
        deltas: &[Payload<DeltaBytes>],
        sessions: Vec<(PeerId, FixedBytes<SessionNonce>)>,
    ) {
        self.doc.restore(snapshot, deltas);
        for (peer, nonce) in sessions {
            if !self.earlier.iter().any(|(known, _)| *known == peer) {
                self.earlier.push((peer, nonce));
            }
        }
        self.copy = Step::Done;
    }

    /// The settings the view may show, once the document holds what the
    /// device knows of it. That is the local copy, or a delta or the identity
    /// written into it. Before, the view keeps the boot hint
    /// (`SETTINGS-055`).
    #[must_use]
    pub fn loaded_settings(&self) -> Option<UserSettings> {
        (self.copy == Step::Done || self.doc.kind() != SettingsKind::Empty).then(|| self.settings())
    }

    /// The relay served its whole replay.
    pub fn replayed(&mut self, now: Option<Instant<PageLoad>>) {
        self.replay = Step::Done;
        if let Some((peer, entry)) = self.claim.take() {
            self.identified(peer, &entry, now);
        }
    }

    /// The whole document for the local copy, once the copy it replaces
    /// landed.
    #[must_use]
    pub fn copy(&self) -> Option<Payload<SnapshotBytes>> {
        match self.copy {
            Step::Done => self.doc.snapshot(),
            Step::Awaited => None,
        }
    }

    /// The socket went down or came back. Back after a fall, what this
    /// session wrote past the echoes leaves again at once: the fall dropped
    /// it (`SETTINGS-035`).
    pub fn relinked(&mut self, link: LinkState, now: Option<Instant<PageLoad>>) {
        let fell = self.link == LinkState::Disconnected;
        self.link = link;
        if link == LinkState::Connected
            && fell
            && let Identity::Known(peer) = self.identity
        {
            self.doc.rewind(peer);
            self.due = Some(now.unwrap_or_else(|| Instant::<PageLoad>::new(0.0)));
        }
    }

    /// What the earlier sessions left unsent, once the copy landed, the
    /// replay ended and the identity arrived. Empty before (`AUTHOR-028`).
    pub fn unsent(&mut self) -> Unsent {
        let mut unsent = Unsent::default();
        let Identity::Known(me) = self.identity else {
            return unsent;
        };
        if self.copy == Step::Awaited || self.replay == Step::Awaited {
            return unsent;
        }
        let doc = &self.doc;
        self.earlier.retain(|(peer, nonce)| {
            if *peer == me {
                return false;
            }
            match doc.unsent(*peer) {
                Some(delta) => {
                    unsent.sends.push((delta, *nonce));
                    true
                }
                None => {
                    unsent.forgotten.push(*peer);
                    false
                }
            }
        });
        unsent
    }

    /// Opens the coalescing delay, unless one runs.
    fn arm(&mut self, now: Option<Instant<PageLoad>>) {
        if self.due.is_none() {
            self.due = Some(now.map_or_else(
                || Instant::<PageLoad>::new(0.0),
                |now| now.after(COALESCING_DELAY.to_fractional()),
            ));
        }
    }

    /// The instant the coalesced writes leave.
    #[must_use]
    pub const fn due(&self) -> Option<Instant<PageLoad>> {
        self.due
    }

    /// The delta that leaves at `now`, once the delay ended. With no clock
    /// the delay ends at once, since nothing would end it.
    pub fn release(&mut self, now: Option<Instant<PageLoad>>) -> Option<Payload<DeltaBytes>> {
        let due = self.due?;
        if now.is_some_and(|now| now < due) {
            return None;
        }
        self.due = None;
        self.doc.flush()
    }
}

/// `settings` with `change` laid over.
fn lay_over(settings: &mut UserSettings, change: &SettingChange) {
    match change {
        SettingChange::Theme(theme) => settings.theme = *theme,
        SettingChange::PanelSide(side) => settings.panel_side = *side,
        SettingChange::PanelFold(application, fold) => match application {
            ambre_client_core::PanelApplication::Prose => settings.panel_fold_prose = *fold,
            ambre_client_core::PanelApplication::Trame => settings.panel_fold_trame = *fold,
            ambre_client_core::PanelApplication::Toile => settings.panel_fold_toile = *fold,
        },
        SettingChange::SidebarFold(fold) => settings.sidebar_fold = *fold,
        SettingChange::InterfaceLanguage(language) => {
            settings.interface_language = language.clone();
        }
        SettingChange::ReaderLocale(locale) => settings.reader_locale = locale.clone(),
        SettingChange::NumberConvention(convention) => settings.number_convention = *convention,
        SettingChange::ProseRuler(ruler) => settings.prose_ruler = *ruler,
        SettingChange::DictionaryAdd(word) => {
            let _ = settings.dictionary.insert(word.clone());
        }
        SettingChange::DictionaryRemove(word) => settings.dictionary.remove(word),
        SettingChange::ChannelLevel(channel, level) => {
            settings.murmure_channels.set_level(*channel, *level);
        }
        SettingChange::ChannelVisibility(channel, visibility) => {
            settings
                .murmure_channels
                .set_visibility(*channel, *visibility);
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
