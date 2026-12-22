//! The documents a socket watches, the role it writes each under, and the
//! limits on what it sends. The socket loop owns one, and every handler reads it.

use super::*;

/// How long a `Subscribe`-time membership check is trusted before `handle_update`
/// re-consults `document_members` (H8). Membership is authorized once at
/// `Subscribe`; without this bound, a member revoked mid-session keeps writing
/// accepted updates until they disconnect. A short TTL caps that window while
/// keeping the hot write path off the database on every message.
pub(super) const MEMBERSHIP_RECHECK_TTL: Duration = Duration::from_secs(30);

/// Minimum interval between two `RequestMissing` replays for the same document on
/// one connection. A single `RequestMissing{after_seq:0}` triggers a full paged
/// replay of the document history from S3, a concurrent GET fan-out per page. An
/// unthrottled client could spam it and turn a trivial message into an O(n)
/// storage-read amplification. One replay per reconnect is the legitimate need;
/// this cooldown bounds the abuse without touching that path. The value is the
/// protocol's, so the Sync worker's spacing cannot fall under it (`SYNC-191`).
pub(super) const REPLAY_MIN_INTERVAL: Duration =
    ambre_protocol::ws::REPLAY_MIN_INTERVAL.to_duration();

/// What the caller's role on a subscribed document permits: writing, or
/// reading alone. The write gate of `handle_update` reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DocWrite {
    /// An owner or an editor: a delta is sequenced and broadcast.
    Allowed,
    /// A viewer, or a role no document holds: a delta is refused.
    ReadOnly,
}

impl DocWrite {
    /// The permission a role carries on a document.
    pub(super) const fn of(role: ambre_core::Role) -> Self {
        if role.can_write_document() {
            Self::Allowed
        } else {
            Self::ReadOnly
        }
    }
}

/// Per-connection state tracking which documents this client is currently
/// subscribed to.
pub(super) struct WsConnectionState {
    pub(super) user_id: Id<User>,
    /// Ed25519 signing key bound to this session (from the access token's `spk`
    /// claim). Every authored `Update` MUST carry this exact key. It bounds the
    /// per-document clock hash to one entry per member, and stops a member from
    /// authoring under an arbitrary self-generated key (impersonation).
    pub(super) signing_pubkey: FixedBytes<PublicKey>,
    pub(super) doc_subscriptions: HashSet<Id<Document>>,
    /// Last instant membership was verified for each subscribed document. Drives
    /// the [`MEMBERSHIP_RECHECK_TTL`] re-check in `handle_update` (H8).
    pub(super) doc_access_verified_at: HashMap<Id<Document>, Instant>,
    /// Whether the caller's role on each subscribed document permits writing
    /// (`owner`/`editor`, not `viewer`). Captured at `Subscribe` and refreshed on
    /// the H8 membership recheck, so `handle_update` can reject a read-only
    /// member's delta without a per-message DB hit. The REST write paths gate on
    /// the same role set. Without this the hot WS write path would let a `viewer`
    /// author sequenced, persisted, broadcast updates.
    pub(super) doc_write: HashMap<Id<Document>, DocWrite>,
    /// Last instant a `RequestMissing` replay was served per document, enforcing
    /// [`REPLAY_MIN_INTERVAL`] against replay amplification.
    pub(super) last_replay_at: HashMap<Id<Document>, Instant>,
    /// Per-connection inbound-message rate limiter. The WS upgrade is rate-limited
    /// once, but a long-lived socket is otherwise unbounded. Each `Update` drives
    /// a Postgres + Redis + S3 write and a fan-out, so an authorized flooder is a
    /// storage/cost amplification. One token is spent per inbound message; when
    /// the bucket is empty the message is rejected before any handler runs.
    pub(super) msg_bucket: TokenBucket,
    /// The documents whose deltas this socket drops until the author answers
    /// a refused clock (`SRV-169`).
    pub(super) clock_fences: ClockFences,
    /// The channel of each subscribed document that belongs to one, with its
    /// kind there. Read once at `Subscribe`. A socket watching a document of
    /// a channel hears the activity of its threads, and a delta on a thread
    /// signals it (`SRV-161`).
    pub(super) doc_channels: HashMap<Id<Document>, (Id<Channel>, ambre_core::ChannelDocumentKind)>,
    /// The stored bytes of the owner of each document this socket writes, read
    /// once per [`crate::storage_cap::STORED_BYTES_TTL`]. Empty and never read
    /// on an instance with no storage cap (`SRV-384`, `SRV-385`).
    pub(super) stored_counts: crate::storage_cap::StoredCounts,
    /// The push subscription of this socket's device, once the socket named
    /// it. The relay skips that device while the socket is open (`PUSH-008`).
    pub(super) push_device: Option<Id<ambre_core::id::PushSubscription>>,
}

impl WsConnectionState {
    /// The channel `document_id` belongs to, while this socket watches it.
    pub(super) fn channel_of(&self, document_id: &Id<Document>) -> Option<Id<Channel>> {
        self.doc_channels
            .get(document_id)
            .map(|(channel, _)| *channel)
    }

    /// Whether this socket still watches a document of `channel`.
    pub(super) fn watches_channel(&self, channel: &Id<Channel>) -> bool {
        self.doc_channels.values().any(|(held, _)| held == channel)
    }
}
