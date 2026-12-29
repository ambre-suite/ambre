//! The status words the relay answers, shared with the client as closed sets.
//!
//! Each set has one parser, which refuses a word no build wrote, so Sync and
//! the relay read the same spelling (`SRV-180`).

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

use crate::refused::{Refused, Refuses};

/// Who vouched for a snapshot (`SRV-126`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapshotStatus {
    /// Nobody yet. Never served, and never moves a trim.
    Pending,
    /// Its own author. Served beside the reference snapshot.
    #[serde(rename = "self")]
    SelfConfirmed,
    /// Another member. Moves the trim.
    Confirmed,
}

impl SnapshotStatus {
    /// The word the relay stores and answers, which the migration checks.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::SelfConfirmed => "self",
            Self::Confirmed => "confirmed",
        }
    }
}

impl fmt::Display for SnapshotStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A word that names no status of its set: the marker of its
/// [`Refused<StatusWord>`], which echoes the word.
pub enum StatusWord {}

impl Refuses for StatusWord {
    type Raw = String;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("StatusError");

    fn message(raw: &Self::Raw, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown status: {raw}")
    }
}

/// Parses a snapshot status from its word, exactly as `as_str` writes it.
impl FromStr for SnapshotStatus {
    type Err = Refused<StatusWord>;

    fn from_str(word: &str) -> Result<Self, Self::Err> {
        match word {
            "pending" => Ok(Self::Pending),
            "self" => Ok(Self::SelfConfirmed),
            "confirmed" => Ok(Self::Confirmed),
            _ => Err(Refused::new(word.to_string())),
        }
    }
}

/// What a key rotation answers. The set holds one word today, typed so that a
/// second one is a compile error on both sides rather than a silent string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RotationStatus {
    /// The new key generation is stored for every member.
    Rotated,
}

/// What a write of the relay answers when its outcome is the whole answer,
/// or rides beside the data it returns (`SRV-181`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WriteStatus {
    /// The session is closed on the relay.
    LoggedOut,
    /// The document holds its new name.
    Renamed,
    /// The document or the organization is gone.
    Deleted,
    /// The member holds the new role.
    RoleUpdated,
    /// The master key material is stored.
    Stored,
    /// The media is recorded against its document.
    Confirmed,
    /// The organization holds the new member.
    Added,
    /// The organization no longer holds the member.
    Removed,
    /// The organization member holds the new role.
    Updated,
    /// The member no longer reads the document.
    Revoked,
    /// The organization's copy of a master key is handed back.
    Recovered,
    /// The document left the trash as it was (`SRV-457`).
    Restored,
}

/// Declares a closed set whose members each have one word. The enum, `as_str`,
/// `ALL`, `FromStr` and serde all come from the one list, so the wire cannot
/// spell a member otherwise than `as_str` does.
macro_rules! closed_words {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $( $(#[$vmeta:meta])* $variant:ident => $word:literal, )+
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        $vis enum $name {
            $( $(#[$vmeta])* $variant, )+
        }

        impl $name {
            /// Every member of the set, in the order it is declared.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            /// The words of the set, in the order of `ALL`.
            const WORDS: &'static [&'static str] = &[$($word),+];

            /// The one word of this member, on the wire and in a message.
            pub const fn as_str(self) -> &'static str {
                match self {
                    $( Self::$variant => $word, )+
                }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }

        /// Parses a member from its word, exactly as `as_str` writes it.
        impl FromStr for $name {
            type Err = Refused<StatusWord>;

            fn from_str(word: &str) -> Result<Self, Self::Err> {
                match word {
                    $( $word => Ok(Self::$variant), )+
                    _ => Err(Refused::new(word.to_string())),
                }
            }
        }

        impl Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                struct Word;

                impl serde::de::Visitor<'_> for Word {
                    type Value = $name;

                    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                        f.write_str(concat!("a word of ", stringify!($name)))
                    }

                    // An unknown word reads as serde's unknown variant, as a
                    // derived enum's does (`SYNC-152`).
                    fn visit_str<E: serde::de::Error>(self, word: &str) -> Result<$name, E> {
                        word.parse()
                            .map_err(|_| E::unknown_variant(word, $name::WORDS))
                    }
                }

                deserializer.deserialize_str(Word)
            }
        }
    };
}

/// What the deletion of an account asks of one document or space its user
/// holds (`SRV-474`). It travels in postcard alone, by its rank, so a new
/// variant goes last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeletionStanding {
    /// The user holds it alone, or already put it in the trash. It goes with
    /// the account.
    Goes,
    /// Another member stays without an owner. The user transfers it or
    /// deletes it first.
    Settle,
    /// It stays with an owner, or needs none. The user leaves it, by a
    /// removal they sign.
    Leave,
    /// A direct message that still asks the user, who declines it.
    Decline,
}

closed_words! {
    /// The code a refusal of the relay names, which Sync matches (`SRV-182`).
    pub enum RefusalCode {
        /// No valid session.
        Unauthorized => "UNAUTHORIZED",
        /// The user ended this session from another one, so no renewal cures
        /// it (`SRV-466`).
        SessionEnded => "SESSION_ENDED",
        /// The account of this session is deleted (`SRV-479`).
        AccountDeleted => "ACCOUNT_DELETED",
        /// The role does not allow the request.
        Forbidden => "FORBIDDEN",
        /// The account still owes its key setup.
        SetupRequired => "SETUP_REQUIRED",
        /// The resource is not there, or not for this caller.
        NotFound => "NOT_FOUND",
        /// The request contradicts what the relay holds.
        Conflict => "CONFLICT",
        /// The writer's clock does not follow the relay's.
        ClockMismatch => "CLOCK_MISMATCH",
        /// The document owes a key rotation.
        RotationOwed => "ROTATION_OWED",
        /// A finalize lease locked the segment against deltas.
        SegmentLocked => "SEGMENT_LOCKED",
        /// A member joined after the rotation read the members.
        MembersChanged => "MEMBERS_CHANGED",
        /// The key an invitation wraps is no longer the document's.
        KeyChanged => "KEY_CHANGED",
        /// Another membership entry took the place this one was signed for.
        LogMoved => "LOG_MOVED",
        /// A signature does not verify.
        InvalidSignature => "INVALID_SIGNATURE",
        /// The document asks for a snapshot first.
        SnapshotRequired => "SNAPSHOT_REQUIRED",
        /// Another writer holds the compaction lock.
        CompactionLockHeld => "COMPACTION_LOCK_HELD",
        /// No identity provider of that name.
        UnknownProvider => "UNKNOWN_PROVIDER",
        /// The request does not read.
        BadRequest => "BAD_REQUEST",
        /// The body exceeds its ceiling.
        PayloadTooLarge => "PAYLOAD_TOO_LARGE",
        /// The write takes the owner of the document past the storage cap of
        /// the instance (`SRV-384`).
        StorageFull => "STORAGE_FULL",
        /// The document waits in the trash of its owner (`SRV-454`).
        InTrash => "IN_TRASH",
        /// The caller sent too many requests in the window.
        RateLimited => "RATE_LIMITED",
        /// The rate limiter cannot be read, so an auth request is refused.
        RateLimiterUnavailable => "RATE_LIMITER_UNAVAILABLE",
        /// The relay failed; the cause stays in its log.
        InternalError => "INTERNAL_ERROR",
    }
}

impl RefusalCode {
    /// The HTTP status a refusal under this code answers. A socket refusal
    /// carries the code alone, and Sync reads its status from here.
    #[must_use]
    pub const fn status(self) -> HttpStatus {
        HttpStatus(match self {
            Self::Unauthorized | Self::SessionEnded | Self::AccountDeleted => 401,
            Self::Forbidden | Self::SetupRequired => 403,
            Self::NotFound => 404,
            Self::Conflict
            | Self::ClockMismatch
            | Self::RotationOwed
            | Self::SegmentLocked
            | Self::MembersChanged
            | Self::KeyChanged
            | Self::LogMoved
            | Self::SnapshotRequired
            | Self::CompactionLockHeld => 409,
            Self::InvalidSignature => 422,
            Self::UnknownProvider | Self::BadRequest => 400,
            Self::PayloadTooLarge => 413,
            // No client reads 423 as an absent document, nor as a lost
            // access: both would drop what the user holds of the document.
            Self::InTrash => 423,
            Self::StorageFull => 507,
            Self::RateLimited => 429,
            Self::InternalError => 500,
            Self::RateLimiterUnavailable => 503,
        })
    }
}

/// An HTTP status the relay answered. Only an answer builds one: a failure
/// with no answer has no status, and [`ApiFailure`] names it apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HttpStatus(u16);

impl HttpStatus {
    /// Wraps a raw value. The constructor checks nothing.
    pub const fn new(value: u16) -> Self {
        Self(value)
    }

    /// Returns the raw value.
    pub const fn get(self) -> u16 {
        self.0
    }

    /// Whether the status is a success, `2xx`.
    #[must_use]
    pub const fn is_success(self) -> bool {
        self.0 >= 200 && self.0 < 300
    }

    /// Whether the status refuses the request itself, `4xx`: the same
    /// request meets the same answer.
    #[must_use]
    pub const fn is_client_error(self) -> bool {
        self.0 >= 400 && self.0 < 500
    }
}

impl fmt::Display for HttpStatus {
    /// The bare number, `409` for a conflict.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// Why an answer of the relay did not read. Variant 0 is the value that was
/// `false`, so the bus frame reads the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum UnreadableCause {
    /// The body is not the shape the request expects.
    #[default]
    Malformed,
    /// The body names a word of a closed set this build does not know, which
    /// only a newer relay writes.
    UnknownWord,
}

/// Why a request the user's action asked for failed. The relay's own answer
/// carries its status and the refusal code its body named. Every other case
/// is named without a status, so no code stands for an answer that never came.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum ApiFailure {
    /// The relay refused the request with `status`. `code` is the refusal
    /// code its body named, when the status may carry one.
    Relay {
        /// The status the relay answered.
        status: HttpStatus,
        /// The code the refusal named, if any.
        code: Option<RefusalCode>,
    },
    /// No answer arrived: the transport failed, or the deadline passed.
    NoAnswer,
    /// The answer did not read, for `cause`.
    Unreadable {
        /// Whether the body was malformed, or named a word this build does not
        /// know.
        cause: UnreadableCause,
    },
    /// The request was refused or failed on this device, not by the relay,
    /// for `cause`.
    Local(LocalFailure),
}

/// Why a step of the Sync worker failed on this device, before or after the
/// relay answered. The worker logs the detail it met. The bus carries the
/// kind alone, and the view makes its words (`BUS-046`).
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LocalFailure {
    /// The session holds no access token or no refresh token: nobody is
    /// signed in.
    NotSignedIn,
    /// The session holds no keys yet, or no longer.
    SessionLocked,
    /// The worker runs with no relay to ask.
    NoRelay,
    /// The document the step needs has no open session here.
    DocumentNotOpen,
    /// The document is open here and not yet on the relay.
    NotOnRelay,
    /// A members answer holds no row for this user's exchange key.
    OwnRowMissing,
    /// Bytes the relay served do not decode as the key, the wrap or the
    /// head they stand for.
    Malformed,
    /// The bytes name a key this client does not hold.
    KeyOutOfReach,
    /// A catalogue entry carries no anchor of its channel's log.
    Unanchored,
    /// An entry this client signed does not encode, so it has no digest.
    NoDigest,
    /// A direct message names more members than its budget (`SYNC-180`).
    TooManyMembers,
    /// A member of a direct message comes with no signing key.
    MemberUnsigned,
    /// The exchange key the relay serves for this user is not the one
    /// pinned.
    PinMismatch(crate::id::Id<crate::id::User>),
    /// The relay created another document than the one this client minted
    /// (`SYNC-136`).
    WrongDocument,
    /// A downloaded blob is not the one its address names (`SYNC-052`).
    BlobMismatch,
    /// The channel names no meta document.
    NoMetaDocument,
    /// An edit of this copy still waits for the relay's answer.
    EditPending,
    /// No user of the relay has the email the request names.
    UserNotFound,
    /// The invitee the relay serves now is not the one the user confirmed.
    InviteeChanged,
    /// The member the request names is no longer in the document.
    MemberGone,
    /// The channel the request needs is not open here.
    ChannelNotOpen,
    /// The invitee is already a member of the channel.
    AlreadyMember,
    /// The notice of a new member did not write, so the invite did not leave.
    NoticeFailed,
    /// The name the user typed was refused.
    NameRefused,
    /// The topic and the category of a channel did not write.
    PlacingRefused,
    /// The relay refused an edit of this copy, so the copy is not the relay's.
    EditRefused,
    /// A wrap, a seal or an open of a key failed.
    Crypto,
    /// A request body, an entry or a link did not encode.
    Encode,
    /// The relay answered a success other than the one the request asked
    /// for, or a body this step does not read.
    UnexpectedAnswer,
    /// The log of the document walks again, or a walk found it rooted
    /// outside its space, so nothing is sealed under its key.
    LogUnsettled,
    /// The log the relay serves does not extend the log this device checked,
    /// so nothing is written on it (audits `P26`, `P27`).
    LogDiverged,
    /// A removal from a channel would cap the member in more documents than
    /// one entry carries, so it leaves no document uncapped and fails
    /// (`SYNC-312`).
    TooManyChannelDocuments,
    /// The user leaves a space with more channels than one departure signs
    /// for. It names how many of them to leave first (`SYNC-404`).
    TooManySpaceChannels(crate::Count<SpaceRemovals>),
    /// The relay listed the documents of a channel without one that its
    /// sealed `meta` names, so a removal would leave that document uncapped
    /// (`SYNC-320`).
    ChannelDocumentHidden,
    /// The relay served keys for a member other than the ones the membership
    /// log last bound to them, present or revoked since. Both keys derive
    /// from the Master Seed and never change, so the relay answered keys of
    /// its own (`SYNC-324`, `SYNC-326`).
    KeyReplaced(crate::id::Id<crate::id::User>),
    /// The relay listed the documents of a channel without a thread that no
    /// link receipt proves, and the owner has not confirmed its erasure. The
    /// removal posts nothing until the owner does (`SYNC-333`).
    ThreadsUnproven,
    /// The account named has not registered its post-quantum keys yet, so no
    /// log entry can name them (`SYNC-369`). Its owner's next unlock
    /// registers them (`SYNC-370`).
    NoPostQuantumKeys,
    /// The file the user chose for their avatar does not decode as a picture.
    PictureUnreadable,
    /// The picture the user chose stays past the bound of an avatar once
    /// encoded at the coarsest quality (`PROFILE-012`).
    PictureTooLarge,
}

/// How many channels of a space one removal from it signs for (`SRV-491`).
pub enum SpaceRemovals {}

impl crate::NarrowCount for SpaceRemovals {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("SpaceRemovals");
}

/// The derived output, written once: a derive is inlined into each
/// `<&LocalFailure as Debug>::fmt`, and the bundle carried one copy per
/// crate that logs a failure.
impl core::fmt::Debug for LocalFailure {
    #[inline(never)]
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NotSignedIn => f.write_str("NotSignedIn"),
            Self::SessionLocked => f.write_str("SessionLocked"),
            Self::NoRelay => f.write_str("NoRelay"),
            Self::DocumentNotOpen => f.write_str("DocumentNotOpen"),
            Self::NotOnRelay => f.write_str("NotOnRelay"),
            Self::OwnRowMissing => f.write_str("OwnRowMissing"),
            Self::Malformed => f.write_str("Malformed"),
            Self::KeyOutOfReach => f.write_str("KeyOutOfReach"),
            Self::Unanchored => f.write_str("Unanchored"),
            Self::NoDigest => f.write_str("NoDigest"),
            Self::TooManyMembers => f.write_str("TooManyMembers"),
            Self::MemberUnsigned => f.write_str("MemberUnsigned"),
            Self::PinMismatch(id) => f.debug_tuple("PinMismatch").field(id).finish(),
            Self::WrongDocument => f.write_str("WrongDocument"),
            Self::BlobMismatch => f.write_str("BlobMismatch"),
            Self::NoMetaDocument => f.write_str("NoMetaDocument"),
            Self::EditPending => f.write_str("EditPending"),
            Self::UserNotFound => f.write_str("UserNotFound"),
            Self::InviteeChanged => f.write_str("InviteeChanged"),
            Self::MemberGone => f.write_str("MemberGone"),
            Self::ChannelNotOpen => f.write_str("ChannelNotOpen"),
            Self::AlreadyMember => f.write_str("AlreadyMember"),
            Self::NoticeFailed => f.write_str("NoticeFailed"),
            Self::NameRefused => f.write_str("NameRefused"),
            Self::PlacingRefused => f.write_str("PlacingRefused"),
            Self::EditRefused => f.write_str("EditRefused"),
            Self::Crypto => f.write_str("Crypto"),
            Self::Encode => f.write_str("Encode"),
            Self::UnexpectedAnswer => f.write_str("UnexpectedAnswer"),
            Self::LogUnsettled => f.write_str("LogUnsettled"),
            Self::LogDiverged => f.write_str("LogDiverged"),
            Self::TooManyChannelDocuments => f.write_str("TooManyChannelDocuments"),
            Self::TooManySpaceChannels(over) => {
                f.debug_tuple("TooManySpaceChannels").field(over).finish()
            }
            Self::ChannelDocumentHidden => f.write_str("ChannelDocumentHidden"),
            Self::KeyReplaced(id) => f.debug_tuple("KeyReplaced").field(id).finish(),
            Self::ThreadsUnproven => f.write_str("ThreadsUnproven"),
            Self::NoPostQuantumKeys => f.write_str("NoPostQuantumKeys"),
            Self::PictureUnreadable => f.write_str("PictureUnreadable"),
            Self::PictureTooLarge => f.write_str("PictureTooLarge"),
        }
    }
}

impl ApiFailure {
    /// The relay's refusal `code` under the status it answers.
    #[must_use]
    pub const fn refused(code: RefusalCode) -> Self {
        Self::Relay {
            status: code.status(),
            code: Some(code),
        }
    }

    /// The status the relay answered, or `None` when no answer came.
    #[must_use]
    pub const fn status(self) -> Option<HttpStatus> {
        match self {
            Self::Relay { status, .. } => Some(status),
            _ => None,
        }
    }

    /// The refusal code the relay named, if any.
    #[must_use]
    pub const fn code(self) -> Option<RefusalCode> {
        match self {
            Self::Relay { code, .. } => code,
            _ => None,
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "status_tests.rs"]
mod tests;
