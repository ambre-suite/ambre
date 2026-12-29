//! The clipboard payload: free of ids, indexed by slot, portable across
//! boards.

use ambre_core::crdt::CrdtName;
use ambre_core::index::{Axis, Pos};
use kurbo::Rect;
use serde::{Deserialize, Serialize};

use super::Body;

/// One captured CRDT scalar field value. It covers the four `LoroValue` leaf
/// kinds an element / connector map stores (`ambre-spec-toile-schema.md`). A
/// container field, such as a group's `children` list, never travels here: the
/// capture maps membership onto slots instead. A text field holds board
/// content, such as a sticky body or a frame name, so `Debug` prints its
/// length alone.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub enum ClipValue {
    F64(f64),
    Bool(bool),
    Str(String),
    Bin(ambre_core::Payload<ClipBytes>),
    /// A body that sets looks (`TOILE-UI-505`). A plain one stays a `Str`, so
    /// a payload with no look reads in an older client too.
    Body(Body),
}

impl std::fmt::Debug for ClipValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::F64(value) => f.debug_tuple("F64").field(value).finish(),
            Self::Bool(value) => f.debug_tuple("Bool").field(value).finish(),
            Self::Str(text) => f
                .debug_tuple("Str")
                .field(&ambre_core::RedactedChars::of(text))
                .finish(),
            Self::Bin(bytes) => f.debug_tuple("Bin").field(bytes).finish(),
            Self::Body(body) => f.debug_tuple("Body").field(body).finish(),
        }
    }
}

/// The role of the bytes of one captured binary field, such as a style
/// blob: `Payload<ClipBytes>`. They travel as the bare bytes a `Vec<u8>`
/// serializes to, so a payload already on the clipboard reads back the same.
/// They may hold board content, so `Debug` prints the length alone.
pub enum ClipBytes {}

impl ambre_core::PayloadKind for ClipBytes {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ClipBytes");
}

ambre_core::crdt_names! {
    /// The fields of one element map. Each kind writes a part of the set.
    pub enum ElementKey: FieldKey {
        /// The element type tag, as `ElementKind::type_tag` spells it.
        Type = "type",
        /// The world AABB, top-left, before the rotation.
        X = "x",
        Y = "y",
        W = "w",
        H = "h",
        /// The rotation in radians, about the AABB centre.
        Rot = "rot",
        /// The advisory lock.
        Locked = "locked",
        /// The whole style: what a copy carries, and what a board older than
        /// version 5 holds. A board of today holds a key per field
        /// (`TOILE-018`).
        Style = "style",
        /// The link target. An absent key means no link.
        Link = "link",
        /// The frame title.
        Name = "name",
        /// The body of a sticky or a text element, a text container
        /// (`TOILE-030`).
        Body = "text",
        /// The list of a body with no letter, which no mark can hold
        /// (`TOILE-390`).
        List = "list",
        /// The shape kind tag of a shape.
        Shape = "shape",
        /// The SVG path data of a vector node.
        Path = "path",
        /// The raw stroke samples of a drawing.
        Points = "points",
        /// The key of an image in `media`.
        Hash = "hash",
        /// The address of an embed.
        Url = "url",
        /// The reference of a nested document.
        DocId = "doc_id",
        DocType = "doc_type",
        /// The whole layout rule of a frame, which a copy alone carries. A board
        /// holds a key per field (`TOILE-FEAT-009`).
        Autolayout = "autolayout",
        /// The member list of a group or a frame.
        Children = "children",
        /// The speaker notes of a frame, a text container.
        Notes = "notes",
        /// The ids of the rows and of the columns of a table, each a list
        /// (`TOILE-389`).
        GridRows = "grid_rows",
        GridCols = "grid_cols",
        /// The cells of a table, a map under the ids of their lines
        /// (`TOILE-386`).
        GridCells = "grid_cells",
        /// The settings of each series of a chart, a map.
        Series = "series",
        /// Whether the rows of a chart are its series. Absent is its columns.
        SeriesIn = "series_in",
        /// The settings of a 3D chart, which draws flat (`CHART-033`).
        Solid = "solid",
        /// What a screen reader hears of a chart.
        Description = "description",
    }
}

ambre_core::crdt_names! {
    /// The fields of one connector map.
    pub enum ConnectorKey: FieldKey {
        /// The endpoint element ids.
        From = "from",
        To = "to",
        /// The endpoint anchors.
        FromAnch = "from_anch",
        ToAnch = "to_anch",
        PathType = "path_type",
        /// The two end caps.
        ArrowStart = "arrow_start",
        ArrowEnd = "arrow_end",
        /// The edge caption, a text container seeded at birth (`TOILE-047`).
        Label = "label",
        /// The whole style, as for an element.
        Style = "style",
    }
}

/// A schema of map fields a copied element or connector carries. A paste
/// reads only the keys the schema names.
trait ClipKey: Sized {
    fn parse_key(word: &str) -> Option<Self>;
}

macro_rules! clip_key {
    ($($name:ident),+) => {$(
        impl ClipKey for $name {
            fn parse_key(word: &str) -> Option<Self> {
                Self::parse(word)
            }
        }

        /// A key travels as the word the board stores, as the `String` it
        /// replaced did, so a payload already on the clipboard reads the same.
        impl Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }
    )+};
}

clip_key!(ElementKey, ConnectorKey);

/// Reads captured fields, skipping each one whose key the schema `K` does not
/// name. A payload a newer board wrote still pastes what this one reads.
fn known_fields<'de, D, K>(deserializer: D) -> Result<Vec<(K, ClipValue)>, D::Error>
where
    D: serde::Deserializer<'de>,
    K: ClipKey,
{
    let fields: Vec<(String, ClipValue)> = Deserialize::deserialize(deserializer)?;
    Ok(fields
        .into_iter()
        .filter_map(|(key, value)| Some((K::parse_key(&key)?, value)))
        .collect())
}

/// An element captured id-free: the full scalar field set of its map (type,
/// geometry, style blob, per-type payload). Referenced elsewhere in the payload
/// by its **slot** (index in [`ClipboardPayload::elements`]), never by id, so an
/// old id can never leak into the paste. `Debug` prints the length of the
/// notes, and none of their text.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipElement {
    #[serde(deserialize_with = "known_fields")]
    pub fields: Vec<(ElementKey, ClipValue)>,
    /// A frame's speaker notes, captured as their text (`TOILE-137`). They are
    /// a shared text container on the board, not a scalar field. So they travel
    /// beside the fields, and are written back into a container of their own.
    /// `None` for every other kind.
    pub notes: Option<String>,
    /// The settings and the values of a chart, free of the ids of its lines.
    /// `None` for every other kind.
    pub chart: Option<Box<super::ChartContent>>,
}

impl std::fmt::Debug for ClipElement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClipElement")
            .field("fields", &self.fields)
            .field(
                "notes",
                &self.notes.as_deref().map(ambre_core::RedactedChars::of),
            )
            .field("chart", &self.chart)
            .finish()
    }
}

/// A message's place in its comment thread, 0 for the opening message. It
/// means nothing outside that thread.
#[derive(PartialEq, Eq)]
pub enum ThreadMessage {}

impl Axis for ThreadMessage {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ThreadMessage");
}

/// The rank of an element in one clipboard payload: its place in
/// [`ClipboardPayload::elements`]. It means nothing outside that payload.
#[derive(PartialEq, Eq)]
pub enum ClipSlot {}

impl Axis for ClipSlot {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ClipSlot");
}

/// A connector captured with both endpoints remapped to element slot indices.
/// A connector whose partner was not copied is never captured (it would dangle),
/// so both slots always resolve.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClipConnector {
    /// The slot of the first copied element painted above it, or the slot past
    /// the last when it paints above them all. A paste puts it back there
    /// (`TOILE-331`).
    pub under: Pos<ClipSlot>,
    pub from_slot: Pos<ClipSlot>,
    pub to_slot: Pos<ClipSlot>,
    /// Non-endpoint scalar fields (anchors, path type, arrows).
    #[serde(deserialize_with = "known_fields")]
    pub fields: Vec<(ConnectorKey, ClipValue)>,
}

/// Group / frame membership remapped from ids to element slot indices.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClipMembership {
    pub parent_slot: Pos<ClipSlot>,
    pub child_slots: Vec<Pos<ClipSlot>>,
}

/// One copied picture: its media entry, as the board stores it (`TOILE-332`),
/// and its file once fetched (`TOILE-334`). The address is keyed by its board,
/// so another one cannot read what it names. It stores the file as its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipPicture {
    pub hash: ambre_core::Validated<ambre_core::ContentHash>,
    pub size: ambre_core::Size<ambre_core::Px<ambre_core::Image>>,
    pub mime: ambre_core::MediaType,
    pub thumb: ambre_core::Payload<ambre_core::ThumbnailPng>,
    pub file: ClipFile,
}

/// The file of a copied picture, and why it is missing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClipFile {
    /// Not fetched yet, or the fetch failed.
    Waiting,
    Whole(ambre_core::Payload<ambre_core::MediaBytes>),
    /// Past the copied files bound, so no copy carries it (`TOILE-335`).
    TooLarge,
}

/// Self-contained, id-free snapshot of a selection produced by `CopyElements`
/// (`toile-clipboard`). Portable across boards and sessions (postcard
/// round-trips for the OS clipboard). The payload names media by content
/// hash, and carries the pictures beside (`toile-media`). A `doc_embed` copies
/// the same `document_id`, that is a second reference to the one nested
/// document, not a clone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClipboardPayload {
    pub elements: Vec<ClipElement>,
    pub connectors: Vec<ClipConnector>,
    pub membership: Vec<ClipMembership>,
    /// Source union bounds, for the paste-at-cursor offset.
    pub origin: Rect,
    /// The entry of each picture the elements name, each once.
    pub pictures: Vec<ClipPicture>,
}
