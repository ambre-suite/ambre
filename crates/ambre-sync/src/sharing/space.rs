//! A removal from a space signs for the channels of that space too. One read
//! gives the end of each log, and one request carries every entry
//! (`SYNC-403`). It opens no channel: it caps the member in the documents
//! this client has open, and leaves the others uncapped.

use super::revoke::{Applied, standing_of};
use super::*;

/// The documents open on this device, as a removal from a space reads them.
#[derive(Default)]
pub(crate) struct OpenCopies {
    /// Each open document whose replay is done, the document whose log it
    /// walks, and the highest clock of each author there.
    pub documents: Vec<(Id<Document>, Id<Document>, Applied)>,
    /// Where each log this session walked stands.
    pub footings: std::collections::HashMap<Id<Document>, Footing>,
}

/// The member a removal from a space ends.
#[derive(Clone, Copy)]
pub(super) struct Leaver {
    pub user_id: Id<User>,
    pub key: FixedBytes<ambre_core::PublicKey>,
    pub member_keys: FixedBytes<ambre_core::MemberKeysDigest>,
}

impl OpenCopies {
    /// What `leaver` wrote in the open documents of the channel of `meta`:
    /// the cap in the `meta`, then the one in each other document. A document
    /// with no clock of theirs gets none. A cap of zero read from a copy that
    /// lacks their words would erase them.
    fn caps(
        &self,
        meta: Id<Document>,
        leaver: &Leaver,
    ) -> (Option<Seq<DeltaAuthor>>, Vec<ambre_protocol::DocumentCap>) {
        let mut own = None;
        let mut others = Vec::new();
        for (document, log, clocks) in &self.documents {
            let clock = clocks.get(&leaver.key).copied();
            let Some(cap) = clock.filter(|clock| *log == meta && clock.get() > 0) else {
                continue;
            };
            if *document == meta {
                own = Some(cap);
            } else {
                others.push(ambre_protocol::DocumentCap {
                    document: *document,
                    cap,
                });
            }
        }
        (own, others)
    }

    /// Signs the removal of `leaver` in each channel `listed` names, at the
    /// end of its log. `space` is the walked log of the space.
    ///
    /// A member who leaves signs for every channel. An owner who removes
    /// somebody signs for the channels they own, and no number of channels
    /// holds that removal back.
    ///
    /// # Errors
    ///
    /// * [`SyncError::TooManySpaceChannels`] when the author leaves more
    ///   channels than one request signs for. Nothing is signed.
    /// * [`SyncError::LogDiverged`] when a log ends before a head this session
    ///   walked.
    pub(super) fn channel_removals(
        &self,
        listed: Option<&http::DepartureChannels>,
        space: &Log,
        leaver: Leaver,
        author: &Author,
    ) -> Result<Vec<http::ChannelRemovalRequest>, SyncError> {
        let Some(channels) = listed else {
            return Ok(Vec::new());
        };
        let over = channels.total.minus(ambre_protocol::SPACE_REMOVALS_MAX);
        if leaver.user_id == author.user_id && !over.is_zero() {
            return Err(SyncError::TooManySpaceChannels(over));
        }
        let mut removals = Vec::with_capacity(channels.listed.len());
        for channel in &channels.listed {
            let meta = channel.head.meta_id.document_id();
            let next = channel.head.next()?;
            if self
                .footings
                .get(&meta)
                .is_some_and(|footing| footing.misses(next))
            {
                return Err(SyncError::LogDiverged);
            }
            let (cap, document_caps) = self.caps(meta, &leaver);
            let removal = entry_at_channel_capped(
                next,
                Draft {
                    document: meta,
                    member: leaver.user_id,
                    member_key: leaver.key,
                    member_keys: leaver.member_keys,
                    wrap: None,
                    act: MembershipAct::Revoke,
                    role: channel.head.role,
                    key: None,
                },
                Marks {
                    cap,
                    document_caps,
                    elsewhere: ambre_protocol::Elsewhere::Uncapped,
                    // This client walks no log of the channel. A member of
                    // the space is who else can have confirmed there.
                    standing: standing_of(&channel.standing, &leaver.key, space, None),
                },
                author,
            )?;
            removals.extend(removal.entry.map(|entry| http::ChannelRemovalRequest {
                meta_id: channel.head.meta_id,
                entry,
                continued: removal.continued,
            }));
        }
        Ok(removals)
    }
}
