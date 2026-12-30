//! Fundamental types shared by all Ambre crates.
//!
//! - [`Uuid`]: UUIDv7 wrapper (`[u8; 16]`)
//! - [`Id`]: the strongly-typed identifier, one generic type over an entity
//!   marker of [`id`], such as `Id<Document>` or `Id<Element>`
//! - [`DocType`]: enum of document types (Prose, Trame, Toile, Murmure)
//! - [`PublicKey`], [`ExchangePublicKey`]: `[u8; 32]` wrappers for Ed25519 and X25519
//! - [`Seq`]: a number one issuer hands out going up, such as the relay's
//!   `Seq<Relay>`
//! - [`Version`]: version byte for serialization
//! - [`schema`]: the persisted schema version and its migration walk
//! - [`authorship`]: the session nonce and the peer registry entry
//! - [`crdt`]: the typed root names and map keys of a CRDT document
//! - [`Error`]: core error types
//! - [`container`]: the version space, the salt role and the digest role of
//!   the `.ambre` container. Its reader and writer live in `ambre-client-core`
//! - `fixtures` (feature `fixtures`, host-only): the document-fixture
//!   generator contract and its sidecar manifest

// No hand-written `unsafe` in this crate (constitution pillar). Any future
// `unsafe` block breaks the build rather than silently landing.
#![forbid(unsafe_code)]

/// The serde paths the `define_flag!` macro names.
#[doc(hidden)]
#[path = "serde_paths.rs"]
pub mod __serde;

/// The activity summary an update carries and the counters it moves.
pub mod activity;
/// The binding of a Loro peer to the signing key of its author.
pub mod authorship;
/// Padded base64 in the standard and the URL-safe alphabet.
mod base64;
/// The text of an element: its letters and the looks of its runs and paragraphs.
pub mod body;
/// A number held between two bounds: [`Bounded`].
pub mod bounded;
/// The year and the month of a date.
pub mod calendar;
/// The names of a call's media keys and chunks.
pub mod call;
/// The cell values Prose and Trame share: presets, pens, alignments.
pub mod cell;
/// The kind of a Murmure channel document and the state of a segment.
pub mod channel_kind;
/// Colours typed by their packing: [`Rgba`], [`Rgb`].
pub mod color;
/// The markers of the `.ambre` container this crate names (`ARCH-117`).
pub mod container;
/// Why a conversion produced nothing, as closed sets.
pub mod conversion;
/// A count of things of one kind: [`Count`].
pub mod count;
/// The typed root names and map keys of a CRDT document.
pub mod crdt;
/// The address of an identity provider's sign-in page.
pub mod credential;
/// The `Debug` bodies the generic newtypes share.
mod debug_named;
/// The four document types: [`DocType`].
pub mod doc_type;
/// The versions of a document a member can return to: their kinds and names.
pub mod doc_version;
/// An email address: [`Email`].
pub mod email;
/// Sealed and signed bytes, one generic type over a role marker.
pub mod encoded;
/// The byte newtypes of the encrypted envelope.
pub mod envelope;
/// The core error types: [`Error`].
pub mod error;
/// The readable digest of a public key a user checks out of band.
pub mod fingerprint;
/// Fixed-width byte values, one generic type over a role marker.
pub mod fixed_bytes;
/// The document-fixture generator contract and its sidecar manifest.
#[cfg(feature = "fixtures")]
pub mod fixtures;
/// Two-variant enums for a `bool` that crosses a store, a wire or a public struct.
pub mod flag;
/// A small set of named bits, one generic type over a marker: [`Flags`].
pub mod flags;
/// Font attributes every application shares: [`FontSize`].
pub mod font;
/// The keyed hash tables of every application (`ARCH-089`).
pub mod hash;
/// The strongly-typed identifier: [`Id`].
pub mod id;
/// Index families, one generic type each over an axis marker.
pub mod index;
/// The identifier of a document key: [`KeyId`].
pub mod key_id;
/// A language tag: [`LangTag`].
pub mod lang;
/// The version byte in front of a stored layout.
pub mod layout;
/// The target of a link: [`LinkUrl`].
pub mod link;
/// The values that name and measure a media blob.
pub mod media;
/// How many members a document has.
pub mod member_count;
/// Two-way choices shared across crates: [`StepDirection`], [`HistoryStep`].
pub mod mode;
/// The names a member types and their shared cap.
pub mod name;
/// The key the object store holds a blob under.
pub mod object_key;
/// Text a log never prints, one generic type over a kind marker: [`Opaque`].
pub mod opaque;
/// Shared sorts, one copy per element type.
pub mod order;
/// A one-based ordinal: [`Ordinal`].
pub mod ordinal;
/// How the stored pixels of a picture turn to show.
pub mod orientation;
/// The paragraph values Prose and Toile share: alignments, numberings, bullets.
pub mod paragraph;
/// Bytes that cross the threads, one generic type over a role marker.
pub mod payload;
/// The identity providers a person signs in with.
pub mod provider;
/// The roles of a public key, signing, exchange and post-quantum.
pub mod public_key;
/// The notification level of a channel and the routing header of a push.
pub mod push;
/// A rank in an order a person or a rule sets: [`Rank`].
pub mod rank;
/// Text a log never prints: [`Redacted`].
pub mod redacted;
/// The error of a refused value, which echoes it.
pub mod refused;
/// The documents a client keeps, and the order they leave in.
pub mod residency;
/// The roles of a document, channel or organization membership.
pub mod role;
/// The scale between two pixel spaces.
pub mod scale;
/// The persisted schema version every application shares.
pub mod schema;
/// The texts a message search and a user search carry.
pub mod search;
/// The wrapper under every secret, and the secret newtypes.
pub mod secret;
/// Numbers one issuer hands out going up: [`Seq`].
pub mod seq;
/// Serde adapters for enum serialization as lowercase strings.
pub mod serde_enums;
/// Serde adapters for identifier serialization as hyphenated UUID strings.
pub mod serde_id;
/// The pixel spaces, one marker type each.
pub mod space;
/// Spans and instants of time, one marker per unit and time base.
pub mod span;
/// Keys a `const` table of the code names: [`StaticKey`].
pub mod static_key;
/// The status words the relay answers, as closed sets.
pub mod status;
/// Offsets into a text, one family per unit.
pub mod text_offset;
/// The delay of the trash.
pub mod trash;
/// The units a quantity is counted in.
pub mod unit;
/// The UUIDv7 wrapper: [`Uuid`].
pub mod uuid;
/// A text a rule checked once, at the door: [`Validated`].
pub mod validated;
/// Format and schema versions: [`Version`].
pub mod version;
/// The one zoom engine of the suite.
pub mod zoom;

// Re-export the main types for convenient use.
pub use authorship::{
    IdCounter, OpCounter, PeerEntry, PeerEntryBytes, PeerId, PeerKey, RowTag, SessionNonce,
};
pub use body::{
    Body, BodyLine, BodyParagraph, ListItem, ListKind, ListLevel, ParagraphLook, Run, RunLook,
};
pub use bounded::{
    Bounded, BoundedRepr, Bounds, Defaulted, OutOfRange, Refusal, Saturates, UnitFraction,
};
pub use calendar::{Month, Year};
pub use call::{
    AUDIO_BITRATE, AUDIO_CHUNK_SIZE, AudioSlots, BitsPerSecond, CHUNK_CONFIG_BYTE, CallWorkerNote,
    ChunkCounter, ClearChunk, KeyGeneration, KeyIdentifier, KeyIdentifierBytes, MediaSlot,
    MemberPseudonym, MeterLevel, MicrophoneGain, OWN_SLOT, PHONE_VIDEOS, PSEUDONYM_LEN,
    ParticipantPseudonym, ParticipantVolume, PictureKind, Ratchets, ReceivedVideos, RoomPseudonym,
    SCREEN_MAX_HEIGHT, SCREEN_MAX_WIDTH, SCREEN_SLOT, SENDER_INDEX_LIMIT, SealedChunk, SenderIndex,
    SenderKeyWraps, SignedJoins, SlotSender, SlotSenderBytes, Track, TransformSide,
    VIDEOS_PER_RECEIVER, VP8_DELTA_PREFIX, VP8_KEYFRAME_PREFIX, VideoSlots,
};
pub use cell::{BorderLine, BorderPen, BorderPreset, CellEdges, CellHAlign, CellVAlign};
pub use channel_kind::{ChannelDocumentKind, SegmentState};
pub use color::{Alpha, Opacity, Rgb, Rgba};
pub use container::{Container, FileDigest, FileSalt, SALT_LEN, SEALED_BIT};
pub use conversion::{ConverterRefusal, FileRefusal, StopCause};
pub use count::{
    Cells, Count, CountColumn, CountKind, CountRepr, Divisor, Elements, IndexedAs, NarrowCount,
    Recounts,
};
pub use credential::ProviderUrls;
pub use doc_type::DocType;
pub use doc_version::{
    DOC_VERSION_NAME_MAX_CHARS, DocVersion, DocVersionKind, DocVersionName, FrontierBytes,
    InvalidDocVersionName, cut_doc_version_name_to_fit,
};
pub use email::Email;
pub use encoded::{
    Encoded, EncodedKeyLink, EncodedKind, EncodedLogEntry, EscrowedKey, MASTER_KEY_SALT_LEN,
    MasterKeySalt, SealedDevice, SealedName, SealedShare, WrappedDocKey, WrappedMasterKey,
};
pub use envelope::{
    Aad, ChainHash, Ciphertext, CommitmentTag, EntryDigest, Nonce, ObjectChecksum, Signature,
    SnapshotDigest, Transcript, WrapDigest,
};
pub use error::{DocTypeError, Error, UuidError, VersionError};
pub use fingerprint::{InviterPin, KeyFingerprints};
pub use fixed_bytes::{ByteArray, DebugForm, FixedBytes, FixedBytesError, FixedRole};
#[cfg(feature = "fixtures")]
pub use fixtures::{
    BoardFrames, Connectors, DocBlocks, FIXTURE_IMPORT_PEER, FixtureGen, FixtureManifest,
    FixtureName, FixtureSeed, FixtureShape, Formulas, Generator, Peers, ShapeBody, Sheets,
    fixture_peer_count, seeded_document_id, seeded_id,
};
pub use flag::Flag;
pub use flags::{Flags, FlagsKind, FlagsRepr};
pub use font::{
    Casing, FontFamily, FontPoints, FontSize, FontWeight, MetricFace, Slant, Strikethrough,
    Underline, Weight, WordBreak, Wrapping,
};
pub use id::{DocumentScoped, Entity, Id, IdRepr, TextKeyed, UuidEntity};
pub use key_id::{KEY_ID_LEN, KeyId};
pub use lang::{LangTag, NotALangTag, primary_subtag};
pub use link::LinkUrl;
pub use media::{
    AltText, Caption, ContentHash, ContentHashError, KnownMediaType, MEDIA_ADDRESS_LEN,
    MediaAddress, MediaType, Octets,
};
pub use member_count::Members;
pub use mode::{
    AddressStanding, AfterDrop, Availability, CaseMatch, CellsPart, Creation, DocumentScope, Draft,
    EmailProof, Finality, FinalizeEnd, Grouping, HistoryStep, LinkState, PasteForm, RotationDebt,
    StepDirection, ThreadState, Toggle, Visibility, WordMatch,
};
pub use name::{
    DisplayName, InvalidDisplayName, NAME_MAX_CHARS, NAME_TOO_LONG, Name, NameTooLong,
    attributed_label, cut_display_name_to_fit, cut_name_to_fit, display_handle, name_fits,
    name_is_empty, name_plaintext, trimmed_name,
};
pub use object_key::ObjectKey;
pub use opaque::{Opaque, OpaqueKind, OpaqueLength, SealedAtRest, WireOpaque};
pub use ordinal::{Ordinal, OrdinalKind};
pub use orientation::Orientation;
pub use paragraph::{
    OrderedStyle, OrderedStyleCode, TextAlign, TextAlignCode, TypedMarker, bullet_at,
};
pub use payload::{
    AvatarJpeg, Becomes, ClipboardBytes, ConverterFamily, ConverterModule, DeltaBytes,
    EphemeralBytes, FontBytes, FormatMagic, LoroPayload, LoroPayloadRef, MediaBytes, ModuleDigest,
    Payload, PayloadKind, PickedContainer, PickedFile, PictureFile, PlaintextContainer, RgbaPixels,
    SealedContainer, SealedPreviousKey, SealedRowBytes, SnapshotBytes, ThumbnailPng,
};
pub use provider::OidcProvider;
pub use public_key::{
    ExchangePublicKey, MemberKeysDigest, MlDsaPublicKey, MlDsaSignature, PublicKey,
    XWingCiphertext, XWingPublicKey,
};
pub use push::{
    ChannelMention, MENTIONS_DEFAULT_MEMBERS, NotifyLevel, PushEndpoints, PushKeys, PushRoute,
    ROUTE_NAMED_MAX,
};
pub use rank::{Rank, RankKind, RankRepr};
pub use redacted::Redacted;
pub use refused::{Refused, Refuses};
pub use role::{DocumentRank, OrganizationRank, Role};
pub use scale::Scale;
pub use schema::{
    SCHEMA_VERSION_ABSENT, Schema, SchemaError, SchemaMigration, SchemaRefusal, SchemaVerdict,
    migrate_schema, migration_peer, scaffold_peer, verdict,
};
pub use search::{SearchQuery, UserSearch};
pub use secret::{
    AccessToken, CallAdmission, Confidential, ConfidentialKind, Credential, CredentialKind,
    OidcCode, OidcState, Passphrase, PassphraseWeakness, Plaintext, PresignedUrl,
    RecoveryWordPlaces, RecoveryWords, RecoveryWordsRefusal, RefreshToken, ScrapeToken, Secret,
    TurnPassword, WireConfidential, WireCredential, WordCheck,
};
pub use seq::{
    Before, CountsSince, Deltas, Issuer, LogPlaces, Relay, Seq, SeqColumn, SeqKind, SharedIssuer,
    Wire,
};
pub use space::{
    Board, CanvasCss, Css, Device, Doc, Image, ScalesTo, Space, StoredBoard, Surface, Texel, View,
};
pub use span::{
    Authored, ClockTick, ClockUnit, Day, Failures, FracDay, FracMs, FrameRate, Instant,
    LamportStamp, Months, Ms, Ns, PageLoad, Relayed, Sec, SheetDateTime, SheetDay, StoredAsI64,
    Tick, TimeBase, TimeSpan, TimeUnit, UnixMs, UnixSec,
};
pub use static_key::{
    AssetPaths, Attributes, Canvases, Categories, CommandNames, Commands, CssClasses, DebugNames,
    ElementIds, Icons, KeyKind, LabelValues, MetricNames, PanelSections, Properties, SettingKeys,
    StaticKey, StorageKeys,
};
pub use status::{
    ApiFailure, DeletionStanding, HttpStatus, LocalFailure, RefusalCode, RotationStatus,
    SnapshotStatus, SpaceRemovals, StatusWord, UnreadableCause, WriteStatus,
};
pub use text_offset::{
    Byte, Char, RedactedChars, Utf16, byte_span_to_chars, byte_to_char, char_len,
    char_span_to_bytes, char_to_byte, char_to_utf16, utf16_to_char,
};
pub use unit::{
    Mm, PX_PER_MM, Point, PrintLength, PrintUnit, Pt, Px, Radians, Size, Vector, ViewSpeed,
};
pub use uuid::Uuid;
pub use validated::{Displayed, Free, Rule, Validated};
pub use version::{Current, OpenRange, Version, VersionKind, VersionRepr};
pub use zoom::{Zoom, ZoomRange, ZoomStep, ZoomedAbout, ladder as zoom_ladder};
