//! Strongly-typed identifiers.
//!
//! Every identifier is one generic type, [`Id<E>`], over an entity marker `E`.
//! The compiler refuses an `Id<User>` where an `Id<Document>` is expected. An
//! untyped `Uuid` everywhere cannot catch that class of bug.
//!
//! The marker carries what differs between two identifiers:
//! * [`Entity::Repr`], the value the identifier holds: a [`Uuid`], or the text a
//!   peer mints for a board node (the Toile schema);
//! * [`Entity::NAME`], the name `Debug` prints, so a log still reads
//!   `DocumentId(...)`.
//!
//! The wire form is the one of the representation. `Id<E>` is
//! `#[serde(transparent)]`, so an `Id<Document>` serializes byte-for-byte like
//! its `Uuid`, and an `Id<Element>` like its `String`.
//!
//! A `Uuid` identifier has no `Default`: only [`Id::mint`] creates a fresh one.
//! It converts from a `Uuid`, and goes back through [`Id::uuid`] alone, so the
//! conversion runs one way.
//!
//! The compiler refuses an identifier of one kind where another kind belongs:
//!
//! ```compile_fail
//! use ambre_core::id::{Document, Id, User};
//! let user: Id<User> = Id::mint();
//! let document: Id<Document> = user;
//! ```
//!
//! It refuses a random identifier from `Default`, and a silent way back to the
//! `Uuid`:
//!
//! ```compile_fail
//! use ambre_core::id::{Document, Id};
//! let document: Id<Document> = Default::default();
//! ```
//!
//! ```compile_fail
//! use ambre_core::id::{Document, Id};
//! let uuid: ambre_core::Uuid = Id::<Document>::mint().into();
//! ```
//!
//! A frame becomes its element for free, but no conversion turns an element
//! into a frame. The board checks that way, and a decode of stored text is
//! checked again where the id lands:
//!
//! ```compile_fail
//! use ambre_core::id::{Element, Frame, Id};
//! let frame: Id<Frame> = Id::<Element>::from_text("e1".to_owned()).into();
//! ```
//!
//! The allowed forms compile, so each refusal above comes from the kind alone:
//!
//! ```
//! use ambre_core::id::{Document, Element, Frame, Id};
//! let document: Id<Document> = Id::mint();
//! let same: Id<Document> = document;
//! let _uuid: ambre_core::Uuid = same.uuid();
//! let _element: Id<Element> = Id::<Frame>::from_text("f1".to_owned()).into();
//! ```

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

use crate::authorship::{IdCounter, PeerId};
use crate::error::UuidError;
use crate::uuid::Uuid;

mod sealed {
    /// Closes [`super::Entity`] and [`super::IdRepr`]: every identifier and
    /// every representation is declared in this module.
    pub trait Sealed {}
}

/// The value an identifier holds. Sealed: a [`Uuid`], or the minted text of a
/// board node.
pub trait IdRepr:
    sealed::Sealed + Clone + Eq + Hash + fmt::Display + Serialize + DeserializeOwned + 'static
{
    /// Writes the value inside the `Debug` form of its identifier.
    ///
    /// # Errors
    ///
    /// Whatever `f` refuses.
    fn fmt_debug(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result;
}

impl sealed::Sealed for Uuid {}
impl IdRepr for Uuid {
    fn fmt_debug(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl sealed::Sealed for String {}
impl IdRepr for String {
    fn fmt_debug(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

/// A kind of entity an [`Id`] names. Sealed: every entity kind lives in this
/// module, as every identifier did before.
pub trait Entity: sealed::Sealed + 'static {
    /// The name `Debug` prints, for example `"DocumentId"`.
    const NAME: crate::StaticKey<crate::DebugNames>;
    /// The value the identifier holds.
    type Repr: IdRepr;
}

/// An entity whose identifier is a UUID, as every entity but the elements
/// of a board. It names itself, and this module gives it its `Repr` once.
pub trait UuidEntity: sealed::Sealed + 'static {
    /// The name `Debug` prints, for example `"DocumentId"`.
    const NAME: crate::StaticKey<crate::DebugNames>;
}

impl<E: UuidEntity> Entity for E {
    const NAME: crate::StaticKey<crate::DebugNames> = <E as UuidEntity>::NAME;
    type Repr = Uuid;
}

/// An entity whose identifier is the identifier of its document: a space, a
/// channel `meta` and a segment are each one document.
pub trait DocumentScoped: Entity<Repr = Uuid> {}

/// The identifier of one entity of kind `E`.
#[derive(Serialize, Deserialize)]
#[serde(transparent, bound = "")]
pub struct Id<E: Entity> {
    raw: E::Repr,
    #[serde(skip)]
    kind: PhantomData<fn() -> E>,
}

impl<E: Entity> Id<E> {
    const fn from_raw(raw: E::Repr) -> Self {
        Self {
            raw,
            kind: PhantomData,
        }
    }
}

impl<E: Entity> Clone for Id<E> {
    fn clone(&self) -> Self {
        Self::from_raw(self.raw.clone())
    }
}

impl<E: Entity> Copy for Id<E> where E::Repr: Copy {}

impl<E: Entity> PartialEq for Id<E> {
    fn eq(&self, other: &Self) -> bool {
        self.raw == other.raw
    }
}

impl<E: Entity> Eq for Id<E> {}

impl<E: Entity> Hash for Id<E> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.raw.hash(state);
    }
}

/// An identifier is ordered when its representation is. A board keeps its
/// nodes in a sorted map, while a `Uuid` has no order to offer.
impl<E: Entity> PartialOrd for Id<E>
where
    E::Repr: Ord,
{
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<E: Entity> Ord for Id<E>
where
    E::Repr: Ord,
{
    fn cmp(&self, other: &Self) -> Ordering {
        self.raw.cmp(&other.raw)
    }
}

impl<E: Entity> fmt::Debug for Id<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt_debug_named(E::NAME, &self.raw, f)
    }
}

/// The body of `Id::fmt` for every entity of one representation. A body per
/// entity weighed about 150 bytes of the Main wasm each, forty times over.
fn fmt_debug_named<R: IdRepr>(
    name: crate::StaticKey<crate::DebugNames>,
    raw: &R,
    f: &mut fmt::Formatter<'_>,
) -> fmt::Result {
    write!(f, "{}(", name.as_str())?;
    raw.fmt_debug(f)?;
    f.write_str(")")
}

impl<E: Entity> fmt::Display for Id<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.raw, f)
    }
}

impl<E: Entity<Repr = Uuid>> Id<E> {
    /// Mints a new identifier backed by a fresh UUID v7. The one way to create
    /// an identifier that names nothing yet.
    pub fn mint() -> Self {
        Self::from_raw(Uuid::new())
    }

    /// Wraps an existing [`Uuid`].
    pub const fn from_uuid(uuid: Uuid) -> Self {
        Self::from_raw(uuid)
    }

    /// Builds an identifier from a raw 16-byte array.
    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self::from_raw(Uuid::from_bytes(bytes))
    }

    /// The [`Uuid`] the identifier holds. The one way back to the `Uuid`.
    pub const fn uuid(&self) -> Uuid {
        self.raw
    }

    /// The 16 bytes of the identifier.
    pub const fn as_bytes(&self) -> &[u8; 16] {
        self.raw.as_bytes()
    }

    /// The hyphenated lowercase form, as a key in a CRDT map names it.
    pub fn to_hyphenated(&self) -> String {
        self.raw.to_hyphenated()
    }

    /// The 32 lowercase hex digits, without hyphens, as an IndexedDB row key
    /// names it.
    pub fn to_simple(&self) -> String {
        self.raw.to_simple()
    }

    /// Parses an identifier from its text, hyphenated or not.
    ///
    /// # Errors
    ///
    /// [`UuidError::InvalidString`] when `s` is not a UUID in either form.
    pub fn parse_str(s: &str) -> Result<Self, UuidError> {
        Ok(Self::from_raw(Uuid::parse_str(s)?))
    }
}

impl<E: Entity<Repr = Uuid>> From<Uuid> for Id<E> {
    fn from(uuid: Uuid) -> Self {
        Self::from_raw(uuid)
    }
}

impl<E: DocumentScoped> Id<E> {
    /// The document this entity is.
    pub const fn document_id(&self) -> Id<Document> {
        Id::from_raw(self.raw)
    }

    /// The entity a document is, for a caller that knows its kind.
    pub const fn from_document(document_id: Id<Document>) -> Self {
        Self::from_raw(document_id.raw)
    }
}

impl<E: Entity<Repr = String>> Id<E> {
    /// Mints the identifier `"{peer:016x}_{counter:08x}"` from the document
    /// `PeerID` and a per-session monotonic counter. Two peers never mint the
    /// same text, so two concurrent creations both survive.
    pub fn mint_from(peer: PeerId, counter: IdCounter) -> Self {
        Self::from_raw(format!("{peer:016x}_{:08x}", counter.get()))
    }

    /// Wraps a text read back from the document, which minted it earlier.
    /// The kind is not checked here: the engine checks it where the id lands.
    pub fn from_text(text: String) -> Self {
        Self::from_raw(text)
    }

    /// The minted text, as the document stores it.
    pub fn as_str(&self) -> &str {
        &self.raw
    }
}

/// A text entity whose map answers a lookup by the bare text, opt in per
/// kind. A sheet map is read by the text a formula or a container name
/// holds. A board node keeps its kind at every lookup, so an untyped text
/// never finds a frame:
///
/// ```compile_fail
/// use ambre_core::id::{Frame, Id};
/// let mut frames = std::collections::HashMap::new();
/// frames.insert(Id::<Frame>::from_text("f1".to_owned()), 1);
/// let _ = frames.get("f1");
/// ```
///
/// The same lookup on a sheet map compiles:
///
/// ```
/// use ambre_core::id::{Id, Sheet};
/// let mut sheets = std::collections::HashMap::new();
/// sheets.insert(Id::<Sheet>::from_text("s1".to_owned()), 1);
/// assert_eq!(sheets.get("s1"), Some(&1));
/// ```
pub trait TextKeyed: Entity<Repr = String> {}

/// A map keyed by a text identifier answers a lookup by the bare text. The
/// identifier and its text hash and compare as the same bytes.
impl<E: TextKeyed> std::borrow::Borrow<str> for Id<E> {
    fn borrow(&self) -> &str {
        &self.raw
    }
}

// The markers. Each one is an uninhabited `enum` that states its `Debug` name
// and its representation, and nothing else.

/// A document (Prose, Trame, Toile, ...), across the whole system.
pub enum Document {}
impl sealed::Sealed for Document {}
impl UuidEntity for Document {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("DocumentId");
}

/// A user account.
pub enum User {}
impl sealed::Sealed for User {}
impl UuidEntity for User {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("UserId");
}

/// A Murmure channel.
pub enum Channel {}
impl sealed::Sealed for Channel {}
impl UuidEntity for Channel {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("ChannelId");
}

/// The push subscription of one device, as the relay stores it
/// (`PUSH-003`).
pub enum PushSubscription {}
impl sealed::Sealed for PushSubscription {}
impl UuidEntity for PushSubscription {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("PushSubscriptionId");
}

/// One sign-in of an account on one device. It outlives each renewal of its
/// token pair, and a user ends it from any other (`SRV-465`).
pub enum Session {}
impl sealed::Sealed for Session {}
impl UuidEntity for Session {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("SessionId");
}

/// A Murmure space. A space is a document, so its identifier is the identifier
/// of that document (the Murmure spaces spec).
pub enum Space {}
impl sealed::Sealed for Space {}
impl UuidEntity for Space {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("SpaceId");
}
impl DocumentScoped for Space {}

/// The `meta` document of a Murmure channel. A distinct kind, so a segment never
/// takes its place: access to a channel resolves through the member rows of
/// this one document.
pub enum Meta {}
impl sealed::Sealed for Meta {}
impl UuidEntity for Meta {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("MetaId");
}
impl DocumentScoped for Meta {}

/// A segment of a Murmure channel: one document of its message log. A distinct
/// kind, so a segment never takes the place of `meta`.
pub enum Segment {}
impl sealed::Sealed for Segment {}
impl UuidEntity for Segment {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("SegmentId");
}
impl DocumentScoped for Segment {}

/// A category of a Murmure space, minted by the admin's client.
pub enum Category {}
impl sealed::Sealed for Category {}
impl UuidEntity for Category {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("CategoryId");
}

/// A Murmure message, minted by the peer that creates it (the Murmure schema).
/// A position in a list moves with every concurrent append, so a pin or a reply
/// names the message by its identifier instead.
pub enum Message {}
impl sealed::Sealed for Message {}
impl UuidEntity for Message {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("MessageId");
}

/// A Prose footnote, minted by the peer that inserts it. A distinct kind, so a
/// comment or a suggestion never takes its place.
pub enum Footnote {}
impl sealed::Sealed for Footnote {}
impl UuidEntity for Footnote {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("FootnoteId");
}

/// A Prose comment thread, minted by the peer that opens it.
pub enum Comment {}
impl sealed::Sealed for Comment {}
impl UuidEntity for Comment {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("CommentId");
}

/// A version of a document, minted by the peer that marks it
/// (`ambre-spec-versions.md`).
pub enum DocVersion {}
impl sealed::Sealed for DocVersion {}
impl UuidEntity for DocVersion {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("DocVersionId");
}

/// One reply inside a Prose comment thread.
pub enum Reply {}
impl sealed::Sealed for Reply {}
impl UuidEntity for Reply {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("ReplyId");
}

/// A Prose suggestion, minted by the peer that proposes it.
pub enum Suggestion {}
impl sealed::Sealed for Suggestion {}
impl UuidEntity for Suggestion {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("SuggestionId");
}

/// A call started from a Murmure channel, minted by the client that starts it
/// (`ambre-spec-call-media.md`). The relay keeps its roster under it; the SFU never sees it.
pub enum Call {}
impl sealed::Sealed for Call {}
impl UuidEntity for Call {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("CallId");
}

/// A CRDT snapshot of a document.
pub enum Snapshot {}
impl sealed::Sealed for Snapshot {}
impl UuidEntity for Snapshot {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("SnapshotId");
}

/// One picture a user set as their avatar. The relay mints a fresh id with
/// each upload link. A client caches a picture by its id, so no cache serves
/// an old picture (`ambre-spec-profile.md section 3`).
pub enum Avatar {}
impl sealed::Sealed for Avatar {}
impl UuidEntity for Avatar {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("AvatarId");
}

/// An organization, minted by the relay when one is created.
pub enum Org {}
impl sealed::Sealed for Org {}
impl UuidEntity for Org {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("OrgId");
}

/// One boot of a relay instance. The rate limiter mixes its random id into
/// each sorted-set member, so two instances never write the same member.
pub enum RelayInstance {}
impl sealed::Sealed for RelayInstance {}
impl UuidEntity for RelayInstance {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("InstanceId");
}

/// A finalize lease of a segment, minted by the relay when it grants one. A
/// commit names it.
pub enum Lease {}
impl sealed::Sealed for Lease {}
impl UuidEntity for Lease {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("LeaseId");
}

/// A node of a Toile board: an element, a frame or a group. [`Id::mint_from`]
/// mints it once, and no node reuses it. A Loro op id changes on a reorder, so
/// a reference names the node by this value.
pub enum Element {}
impl sealed::Sealed for Element {}
impl Entity for Element {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("ElementId");
    type Repr = String;
}

/// A Toile connector. Minted as an element is, and a distinct kind, so the
/// compiler refuses one wherever an element belongs.
pub enum Connector {}
impl sealed::Sealed for Connector {}
impl Entity for Connector {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("ConnectorId");
    type Repr = String;
}

/// A Toile frame: an element of type `frame`, as a presentation sequence names
/// it. An `Id<Frame>` becomes an `Id<Element>` for free. No conversion goes
/// back: the board answers the frame of an element only when it is one.
pub enum Frame {}
impl sealed::Sealed for Frame {}
impl Entity for Frame {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("FrameId");
    type Repr = String;
}

/// A comment thread of Toile or Trame, minted as an element is. A distinct
/// kind: a thread is its own entry, never a board node or a sheet cell.
pub enum Thread {}
impl sealed::Sealed for Thread {}
impl Entity for Thread {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("ThreadId");
    type Repr = String;
}

/// A Trame sheet, minted by the peer that adds it. A rename leaves the
/// identifier unchanged (`trame-sheets`).
pub enum Sheet {}
impl sealed::Sealed for Sheet {}
impl Entity for Sheet {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("SheetId");
    type Repr = String;
}
impl TextKeyed for Sheet {}

/// A personal filter view of a Trame sheet, minted where the view is saved
/// and never shared (`trame-shared-filter`).
pub enum FilterView {}
impl sealed::Sealed for FilterView {}
impl Entity for FilterView {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("FilterViewId");
    type Repr = String;
}

/// One conditional-formatting rule of a Trame sheet, which an update or a
/// removal names (`trame-cell-styles`).
pub enum CondFormat {}
impl sealed::Sealed for CondFormat {}
impl Entity for CondFormat {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("CondFormatId");
    type Repr = String;
}

/// One data validation of a Trame sheet, the key of its register
/// (`trame-cell-editing`).
pub enum Validation {}
impl sealed::Sealed for Validation {}
impl Entity for Validation {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("ValidationId");
    type Repr = String;
}

/// One protection of a range of a Trame sheet, which an update or a removal
/// names (`trame-cell-editing`).
pub enum Protection {}
impl sealed::Sealed for Protection {}
impl Entity for Protection {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("ProtectionId");
    type Repr = String;
}

/// One object that floats over the cells of a Trame sheet, a chart or a
/// picture (`trame-schema`).
pub enum Floating {}
impl sealed::Sealed for Floating {}
impl Entity for Floating {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("FloatingId");
    type Repr = String;
}

/// A chart, named by the object of a sheet or the element of a board that
/// holds it.
pub enum Chart {}
impl sealed::Sealed for Chart {}
impl Entity for Chart {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("ChartId");
    type Repr = String;
}

impl From<&Id<Floating>> for Id<Chart> {
    fn from(object: &Id<Floating>) -> Self {
        Self::from_text(object.as_str().to_owned())
    }
}

impl From<&Id<Element>> for Id<Chart> {
    fn from(element: &Id<Element>) -> Self {
        Self::from_text(element.as_str().to_owned())
    }
}

/// One pivot table of a Trame sheet (`trame-schema`).
pub enum Pivot {}
impl sealed::Sealed for Pivot {}
impl Entity for Pivot {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("PivotId");
    type Repr = String;
}

/// One column of the source of a pivot table, named by its line
/// (`trame-schema`).
pub enum PivotColumn {}
impl sealed::Sealed for PivotColumn {}
impl Entity for PivotColumn {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("PivotColumnId");
    type Repr = String;
}

/// One figure of a pivot table (`trame-schema`).
pub enum PivotValue {}
impl sealed::Sealed for PivotValue {}
impl Entity for PivotValue {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("PivotValueId");
    type Repr = String;
}

/// One series of a chart, named by the line of the sheet it reads
/// (`trame-schema`).
pub enum ChartLine {}
impl sealed::Sealed for ChartLine {}
impl Entity for ChartLine {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("ChartLineId");
    type Repr = String;
}

impl From<Id<Frame>> for Id<Element> {
    fn from(frame: Id<Frame>) -> Self {
        Self::from_raw(frame.raw)
    }
}

impl Id<Snapshot> {
    /// The genesis snapshot of a document: a deterministic id every client agrees
    /// on without a server round-trip, reusing the document's own bytes.
    ///
    /// A brand-new document has no uploaded snapshot, yet its first deltas must
    /// reference SOME parent. If a client invented a random base id, a peer (or
    /// the same client after a refresh) opening the document would never
    /// recognise that parent. It would quarantine those deltas forever. Anchoring
    /// the pre-first-snapshot base to `genesis(document_id)` makes the parent
    /// universally known, so the earliest deltas are always releasable. Once a
    /// real snapshot is uploaded, that snapshot's id supersedes the genesis.
    pub const fn genesis(document_id: Id<Document>) -> Self {
        Self::from_raw(document_id.raw)
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "id_tests.rs"]
mod tests;
