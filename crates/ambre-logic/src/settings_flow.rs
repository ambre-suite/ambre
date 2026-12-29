//! How the settings document rides the Logic thread
//! (`ambre-spec-user-settings.md`).
//!
//! The relay names the document once the session is ready. The device opens
//! the one it kept from an earlier session, or the one the relay names when
//! it kept none (`SETTINGS-031`). The thread opens it like any document and
//! imports what Sync hands it. It writes the changes of the view, keeps a
//! local copy, and hands the view every setting after each change.

use super::*;
use crate::settings::SettingsSession;

/// What the local store answered for the settings document this device kept
/// (`SETTINGS-031`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum KeptSettings {
    /// The store has not answered: a relay answer waits here.
    #[default]
    Reading,
    /// The relay answered first, and waits on the store.
    Named(Id<Document>),
    /// The store answered.
    Read,
}

/// Whether a change of the interface language waits for a local copy that
/// holds it before the page reloads (`SETTINGS-062`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SettingsReload {
    /// No reload waits.
    #[default]
    NotOwed,
    /// The page reloads after the first copy that holds every change.
    Owed,
}

impl LogicState {
    /// The relay named the settings document of the account. It waits until
    /// the store answers which one the device kept (`SETTINGS-031`).
    pub(crate) fn settings_named(&mut self, document_id: Id<Document>) {
        match self.kept_settings {
            KeptSettings::Reading | KeptSettings::Named(_) => {
                self.kept_settings = KeptSettings::Named(document_id);
            }
            KeptSettings::Read => self.settings_found(document_id),
        }
    }

    /// The store answered which settings document the device kept. That one
    /// opens first, so a relay answer naming another is refused
    /// (`SETTINGS-031`, `SETTINGS-040`).
    pub(crate) fn settings_kept(&mut self, kept: Option<Id<Document>>) {
        let named = match self.kept_settings {
            KeptSettings::Read => return,
            KeptSettings::Named(named) => Some(named),
            KeptSettings::Reading => None,
        };
        self.kept_settings = KeptSettings::Read;
        for document_id in kept.into_iter().chain(named) {
            self.settings_found(document_id);
        }
    }

    /// Open the settings document (`SETTINGS-007`). A second name in one
    /// session is refused, and the document opened first stays
    /// (`SETTINGS-040`). The device keeps its name and its local copy.
    fn settings_found(&mut self, document_id: Id<Document>) {
        if let Some(session) = &self.settings {
            if session.document_id() != document_id {
                tracing::warn!("Logic: a second settings document named, refused");
                // The user sees the refusal, not only a log line
                // (`SETTINGS-050`).
                self.send_to_ui(UiEvent::SyncWarning {
                    document_id,
                    code: ambre_bus::sync_warning::SyncWarningCode::SettingsRefused,
                });
            }
            return;
        }
        let now = self.clock.now();
        let mut session = SettingsSession::new(document_id);
        // What the view changed before the name lands first, in its order
        // (`SETTINGS-058`).
        for change in self.held_settings.take() {
            session.change(change, now);
        }
        self.settings = Some(session);
        // Shown for the whole session: the copy never leaves (`SETTINGS-005`).
        self.send_to_persist(document_id, PersistWrite::Shown);
        self.send_to_persist(document_id, PersistWrite::KeepSettings);
        self.send_to_persist(
            document_id,
            PersistWrite::ReadBack {
                doc_type: DocType::Settings,
            },
        );
        self.send_to_sync(SyncCommand::OpenDocument {
            document_id,
            doc_type: DocType::Settings,
            meta: None,
        });
        self.settings_changed();
    }

    /// Whether `document_id` is the settings document.
    pub(crate) fn is_settings(&self, document_id: Id<Document>) -> bool {
        self.settings
            .as_ref()
            .is_some_and(|session| session.document_id() == document_id)
    }

    /// The session identity of the settings document arrived. The store
    /// keeps the session, so what it leaves unsent travels later
    /// (`AUTHOR-028`).
    pub(crate) fn settings_identified(
        &mut self,
        peer: ambre_core::PeerId,
        entry: &ambre_core::PeerEntry,
        nonce: FixedBytes<SessionNonce>,
    ) {
        let now = self.clock.now();
        let Some(session) = self.settings.as_mut() else {
            return;
        };
        session.identified(peer, entry, now);
        let document_id = session.document_id();
        self.send_to_persist(document_id, PersistWrite::Session { peer, nonce });
        self.release_settings(now);
        self.send_settings_unsent();
        self.settings_changed();
    }

    /// The local copy of the settings document landed (`SETTINGS-035`).
    pub(crate) fn settings_restored(
        &mut self,
        snapshot: Option<&ambre_core::Payload<ambre_core::SnapshotBytes>>,
        deltas: &[ambre_core::Payload<ambre_core::DeltaBytes>],
        sessions: Vec<(ambre_core::PeerId, FixedBytes<SessionNonce>)>,
    ) {
        if let Some(session) = self.settings.as_mut() {
            session.restored(snapshot, deltas, sessions);
        }
        self.send_settings_unsent();
        self.settings_changed();
    }

    /// The relay served the whole replay of the settings document.
    pub(crate) fn settings_ready(&mut self) {
        let now = self.clock.now();
        if let Some(session) = self.settings.as_mut() {
            session.replayed(now);
        }
        self.release_settings(now);
        self.send_settings_unsent();
        self.settings_changed();
    }

    /// The socket of the settings document went down or came back. Back
    /// after a fall, what the fall dropped leaves again (`SETTINGS-035`).
    pub(crate) fn settings_link(&mut self, link: ambre_core::LinkState) {
        let now = self.clock.now();
        if let Some(session) = self.settings.as_mut() {
            session.relinked(link, now);
        }
        if link == ambre_core::LinkState::Connected {
            self.release_settings(now);
            self.send_settings_unsent();
        }
    }

    /// Sends what earlier sessions of this device left unsent, each under
    /// its own nonce (`AUTHOR-028`, `SETTINGS-035`).
    fn send_settings_unsent(&mut self) {
        let Some(session) = self.settings.as_mut() else {
            return;
        };
        let document_id = session.document_id();
        let unsent = session.unsent();
        for (payload, nonce) in unsent.sends {
            self.send_to_sync(SyncCommand::SendUnsent {
                document_id,
                payload,
                nonce,
            });
        }
        for peer in unsent.forgotten {
            self.send_to_persist(document_id, PersistWrite::ForgetSession { peer });
        }
    }

    /// Signing out deletes the local copy of the settings document
    /// (`SETTINGS-014`), and drops the changes still held (`SETTINGS-061`).
    /// The name the device kept stays: it holds no setting.
    pub(crate) fn settings_signed_out(&mut self) {
        self.held_settings.clear();
        self.account_inviters = Default::default();
        self.settings_reload = SettingsReload::NotOwed;
        if let Some(session) = self.settings.take() {
            self.send_to_persist(session.document_id(), PersistWrite::Erase);
        }
    }

    /// A snapshot of the settings document.
    pub(crate) fn settings_snapshot(
        &mut self,
        payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
    ) {
        if let Some(session) = self.settings.as_mut()
            && session.doc_mut().import_snapshot(payload).is_err()
        {
            tracing::warn!("Logic: a settings snapshot did not import");
        }
        self.settings_changed();
    }

    /// Deltas of the settings document, each checked before import.
    pub(crate) fn settings_deltas(&mut self, deltas: Vec<SignedDelta>) {
        let Some(me) = self.my_user_id else {
            return;
        };
        if let Some(session) = self.settings.as_mut() {
            for delta in deltas {
                if session
                    .doc_mut()
                    .import_signed(&delta.payload, delta.peer, delta.user, me)
                    .is_err()
                {
                    tracing::warn!("Logic: a settings delta refused");
                }
            }
        }
        self.settings_changed();
    }

    /// One change of the view (`SETTINGS-012`). Before the relay names the
    /// document, the change is held until it opens (`SETTINGS-058`). After a
    /// change of the interface language, the page reloads once the local
    /// copy holds it (`SETTINGS-048`, `SETTINGS-062`).
    pub(crate) fn change_setting(&mut self, change: ambre_client_core::SettingChange) {
        let now = self.clock.now();
        if matches!(
            change,
            ambre_client_core::SettingChange::InterfaceLanguage(_)
        ) {
            self.settings_reload = SettingsReload::Owed;
        }
        // The relay holds a copy of a channel's level, since it alone picks
        // the devices a push wakes. The setting is written first, then the
        // copy of that one channel (`PUSH-025`, `PUSH-026`).
        let copy = match change {
            ambre_client_core::SettingChange::ChannelLevel(channel_id, level) => {
                Some(ambre_bus::RestCommand::SetPushLevel { channel_id, level })
            }
            _ => None,
        };
        match self.settings.as_mut() {
            Some(session) => session.change(change, now),
            None => self.held_settings.push(change),
        }
        self.release_settings(now);
        self.settings_changed();
        if let Some(cmd) = copy {
            self.send_to_sync(SyncCommand::Rest {
                id: ambre_bus::next_request(),
                cmd,
            });
        }
    }

    /// Sends the coalesced writes once their delay ended (`SETTINGS-036`).
    pub(crate) fn release_settings(&mut self, now: Option<Instant<PageLoad>>) {
        let Some(session) = self.settings.as_mut() else {
            return;
        };
        let document_id = session.document_id();
        if let Some(payload) = session.release(now) {
            self.send_to_sync(SyncCommand::SendUpdate {
                document_id,
                payload,
                summary: None,
            });
        }
    }

    /// Hands the view every setting once the document is loaded
    /// (`SETTINGS-012`, `SETTINGS-029`, `SETTINGS-055`), and the local store
    /// the whole document (`SETTINGS-035`). An empty document would hand the
    /// view the defaults, and the view would write them over the boot hint.
    /// An owed reload follows the first copy that holds every change
    /// (`SETTINGS-062`).
    pub(crate) fn settings_changed(&mut self) {
        self.exchange_inviters();
        if let Some(session) = &self.settings {
            let settings = session.loaded_settings();
            let copy = session.copy();
            let document_id = session.document_id();
            let holds_every_change = session.holds_every_change();
            if let Some(settings) = settings {
                self.adopt_dictionary(&settings.dictionary);
                self.adopt_punctuation(settings.prose_punctuation);
                self.send_to_ui(UiEvent::SettingsChanged {
                    settings: Box::new(settings),
                });
            }
            if let Some(snapshot) = copy {
                self.send_to_persist(document_id, PersistWrite::Snapshot(snapshot));
                if self.settings_reload == SettingsReload::Owed && holds_every_change {
                    self.settings_reload = SettingsReload::NotOwed;
                    self.send_to_persist(document_id, PersistWrite::Reload);
                }
            }
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "settings_flow_tests.rs"]
mod tests;
