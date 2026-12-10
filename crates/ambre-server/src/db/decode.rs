//! Each `decode_*` reads a column into its typed value, or refuses it as a
//! decode error. Each `Pg*` wrapper is read with `#[sqlx(try_from = ...)]`,
//! so a row field holds the typed value itself.

use ambre_core::FixedBytes;
use ambre_core::id::{Channel, Document, Entity, Id, Lease, Org, Snapshot, User};

/// A stored role word, as a [`Role`](ambre_core::Role).
///
/// A word no build wrote is a decode error: the column's check constraint
/// admits none, so it can only mean a corrupt row.
pub(super) fn decode_role(word: &str) -> Result<ambre_core::Role, sqlx::Error> {
    word.parse()
        .map_err(|e: ambre_core::error::RoleError| sqlx::Error::Decode(Box::new(e)))
}

/// A stored role column that may hold no row, as a [`Role`](ambre_core::Role).
pub(super) fn decode_role_opt(
    word: Option<String>,
) -> Result<Option<ambre_core::Role>, sqlx::Error> {
    word.as_deref().map(decode_role).transpose()
}

/// A stored document type word, as a [`DocType`](ambre_core::DocType).
///
/// A word no build wrote is a decode error, as for [`decode_role`]
/// (`SRV-180`).
pub(super) fn decode_doc_type(word: &str) -> Result<ambre_core::DocType, sqlx::Error> {
    word.parse()
        .map_err(|e: ambre_core::error::DocTypeError| sqlx::Error::Decode(Box::new(e)))
}

/// A stored display name. One that breaks the rule is a decode error: every
/// write path builds a [`DisplayName`](ambre_core::DisplayName) first
/// (`SRV-234`).
pub(super) fn decode_display_name(
    text: String,
) -> Result<ambre_core::Validated<ambre_core::DisplayName>, sqlx::Error> {
    ambre_core::Validated::<ambre_core::DisplayName>::parse(text)
        .map_err(|e| sqlx::Error::Decode(Box::new(e)))
}

/// A stored list of display names, each read as [`decode_display_name`]
/// reads one.
pub(super) fn decode_display_names(
    texts: Vec<String>,
) -> Result<Vec<ambre_core::Validated<ambre_core::DisplayName>>, sqlx::Error> {
    texts.into_iter().map(decode_display_name).collect()
}

/// A stored member count, checked into 32 bits. A count that does not fit is
/// a decode error, never a truncation (`SRV-238`).
pub(super) fn decode_member_count(
    count: i64,
) -> Result<ambre_core::Count<ambre_core::Members>, sqlx::Error> {
    ambre_core::Count::<ambre_core::Members>::try_from(count)
        .map_err(|e| sqlx::Error::Decode(Box::new(e)))
}

/// A stored sequence number column, as a [`Seq`](ambre_core::Seq). A
/// negative value is a decode error: the relay numbers from zero up.
pub(super) fn decode_seq(value: i64) -> Result<ambre_core::Seq<ambre_core::Relay>, sqlx::Error> {
    ambre_core::Seq::<ambre_core::Relay>::try_from(value)
        .map_err(|e| sqlx::Error::Decode(Box::new(e)))
}

/// A stored clock. A negative one is a decode error, as for [`decode_seq`].
pub(super) fn decode_clock(
    value: i64,
) -> Result<ambre_protocol::messages::Seq<ambre_protocol::messages::DeltaAuthor>, sqlx::Error> {
    ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::try_from(value)
        .map_err(|e| sqlx::Error::Decode(Box::new(e)))
}

/// A stored public key. Any length but 32 bytes is a decode error: the relay
/// never hands a peer a key it could not have registered.
pub(crate) fn decode_key(bytes: Vec<u8>) -> Result<FixedBytes<ambre_core::PublicKey>, sqlx::Error> {
    FixedBytes::from_slice(&bytes).map_err(|e| sqlx::Error::Decode(Box::new(e)))
}

/// A stored document key identifier. Any length but its own is a decode
/// error.
pub(super) fn decode_key_id(bytes: Vec<u8>) -> Result<FixedBytes<ambre_core::KeyId>, sqlx::Error> {
    FixedBytes::<ambre_core::KeyId>::split_from(&bytes)
        .filter(|(_, rest)| rest.is_empty())
        .map(|(key_id, _)| key_id)
        .ok_or_else(|| sqlx::Error::Decode(format!("a key id of {} bytes", bytes.len()).into()))
}

/// A stored sealed value that may be `NULL`, read with
/// `#[sqlx(try_from = "PgOptBytes")]` into its role type.
#[derive(sqlx::Type)]
#[sqlx(transparent)]
pub(crate) struct PgOptBytes(Option<Vec<u8>>);

impl<T: From<Vec<u8>>> From<PgOptBytes> for Option<T> {
    fn from(PgOptBytes(bytes): PgOptBytes) -> Self {
        bytes.map(T::from)
    }
}

/// A stored public key, read with `#[sqlx(try_from = "PgKey")]` into the key
/// itself, refused as [`decode_key`] refuses one.
#[derive(sqlx::Type)]
#[sqlx(transparent)]
pub(crate) struct PgKey(Vec<u8>);

impl TryFrom<PgKey> for FixedBytes<ambre_core::PublicKey> {
    type Error = ambre_core::FixedBytesError;

    fn try_from(PgKey(bytes): PgKey) -> Result<Self, Self::Error> {
        FixedBytes::from_slice(&bytes)
    }
}

impl TryFrom<PgKey> for FixedBytes<ambre_core::ExchangePublicKey> {
    type Error = ambre_core::FixedBytesError;

    fn try_from(PgKey(bytes): PgKey) -> Result<Self, Self::Error> {
        FixedBytes::from_slice(&bytes)
    }
}

/// A stored master-key salt. Any length but [`ambre_core::MASTER_KEY_SALT_LEN`]
/// is a decode error, as for [`decode_key`].
pub(super) fn decode_salt(
    bytes: Vec<u8>,
) -> Result<FixedBytes<ambre_core::MasterKeySalt>, sqlx::Error> {
    FixedBytes::from_slice(&bytes).map_err(|e| sqlx::Error::Decode(Box::new(e)))
}

/// A stored public key that may be `NULL`, as [`decode_key`] reads one.
pub(super) fn decode_opt_key(
    bytes: Option<Vec<u8>>,
) -> Result<Option<FixedBytes<ambre_core::PublicKey>>, sqlx::Error> {
    bytes.map(decode_key).transpose()
}

/// A stored X25519 exchange key. Any length but 32 bytes is a decode error,
/// as for [`decode_key`].
pub(crate) fn decode_exchange_key(
    bytes: Vec<u8>,
) -> Result<FixedBytes<ambre_core::ExchangePublicKey>, sqlx::Error> {
    FixedBytes::from_slice(&bytes).map_err(|e| sqlx::Error::Decode(Box::new(e)))
}

/// A stored exchange key that may be `NULL`, as [`decode_exchange_key`]
/// reads one.
pub(super) fn decode_opt_exchange_key(
    bytes: Option<Vec<u8>>,
) -> Result<Option<FixedBytes<ambre_core::ExchangePublicKey>>, sqlx::Error> {
    bytes.map(decode_exchange_key).transpose()
}

pub(super) fn uuid_to_core(u: uuid::Uuid) -> ambre_core::Uuid {
    ambre_core::Uuid::from_bytes(*u.as_bytes())
}

pub(super) fn uuid_row_to_id<T: From<ambre_core::Uuid>>(u: uuid::Uuid) -> T {
    T::from(uuid_to_core(u))
}

/// A stored identifier column. A row field reads it with
/// `#[sqlx(try_from = "PgId")]`, so the row holds the core identifier itself.
#[derive(sqlx::Type)]
#[sqlx(transparent)]
pub(crate) struct PgId(pub(super) uuid::Uuid);

/// A stored identifier column that may be `NULL`, read with
/// `#[sqlx(try_from = "PgOptId")]`.
#[derive(sqlx::Type)]
#[sqlx(transparent)]
pub(crate) struct PgOptId(Option<uuid::Uuid>);

/// A stored sequence number that may be `NULL`, read with
/// `#[sqlx(try_from = "PgOptSeq")]`. A negative one is a decode error, as
/// [`decode_seq`] refuses one.
#[derive(sqlx::Type)]
#[sqlx(transparent)]
pub(crate) struct PgOptSeq(Option<i64>);

impl TryFrom<PgOptSeq> for Option<ambre_core::Seq<ambre_core::Relay>> {
    type Error = std::num::TryFromIntError;

    fn try_from(PgOptSeq(stored): PgOptSeq) -> Result<Self, Self::Error> {
        stored
            .map(ambre_core::Seq::<ambre_core::Relay>::try_from)
            .transpose()
    }
}

/// The milliseconds left until a deadline the register computed, read with
/// `#[sqlx(try_from = "PgTimeLeft")]`: `None` once the deadline passed, or
/// when the row holds none.
#[derive(sqlx::Type)]
#[sqlx(transparent)]
pub(crate) struct PgTimeLeft(Option<i64>);

impl From<PgTimeLeft> for Option<std::time::Duration> {
    fn from(PgTimeLeft(ms): PgTimeLeft) -> Self {
        ms.filter(|ms| *ms > 0)
            .map(|ms| std::time::Duration::from_millis(ms.unsigned_abs()))
    }
}

/// A stored segment state, `NULL` for a document that is no segment, read
/// with `#[sqlx(try_from = "PgOptState")]`.
#[derive(sqlx::Type)]
#[sqlx(transparent)]
pub(crate) struct PgOptState(Option<String>);

impl TryFrom<PgOptState> for Option<ambre_core::SegmentState> {
    type Error = String;

    fn try_from(PgOptState(stored): PgOptState) -> Result<Self, Self::Error> {
        stored
            .map(|word| {
                ambre_core::SegmentState::parse(&word)
                    .ok_or_else(|| format!("unknown segment state {word:?}"))
            })
            .transpose()
    }
}

/// An entity whose identifier a row of the relay's store holds.
pub(super) trait Stored: Entity<Repr = ambre_core::Uuid> {}

impl Stored for Document {}
impl Stored for User {}
impl Stored for Channel {}
impl Stored for Snapshot {}
impl Stored for Org {}
impl Stored for Lease {}

/// A stored identifier column reads into the identifier of any stored entity.
impl<E: Stored> From<PgId> for Id<E> {
    fn from(PgId(u): PgId) -> Self {
        uuid_row_to_id(u)
    }
}

/// A stored identifier column that may be `NULL` reads into an optional identifier.
impl<E: Stored> From<PgOptId> for Option<Id<E>> {
    fn from(PgOptId(u): PgOptId) -> Self {
        u.map(uuid_row_to_id)
    }
}

pub(crate) fn id_to_uuid<E: Entity<Repr = ambre_core::Uuid>>(id: Id<E>) -> uuid::Uuid {
    uuid::Uuid::from_bytes(*id.uuid().as_bytes())
}
