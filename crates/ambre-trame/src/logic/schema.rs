// ambre-trame/src/logic/schema.rs
// CRDT container naming, the packed style bit-layout constants, and the
// workbook's persisted schema version. Pure (free) data and functions with no
// `TrameState` dependency; re-exported by the parent so the impl submodules
// reach it through their `use super::*`.
//
// `ambre_core::schema` holds the version protocol, and every other application
// shares it (`ambre-spec-schema-version.md`). The protocol says where the
// register lives, what an absent one means, what each comparison implies, and
// how a reader walks a registry. What lives here is what only Trame can know:
// which version its containers are at today, and what each past layout has to
// become.
use ambre_core::id::{Id, Sheet};
use ambre_core::index::{Len, Pos};
use std::borrow::Cow;

use ambre_core::{Payload, SnapshotBytes, Version};

use loro::{ExportMode, LoroDoc, LoroValue};
use serde::{Deserialize, Serialize};

use crate::message::FilterKind;
use ambre_bus::{CellRect, Col, Row};
use ambre_core::schema::{
    SCHEMA_VERSION_ABSENT, Schema, SchemaError, SchemaMigration, SchemaVerdict, migrate_schema,
    migration_peer, verdict,
};

use crate::formula::identity::{AxisEdit, LineEdit};
use crate::model::{AxisOrder, Uid};
use ambre_core::crdt::CrdtName as _;

/// Stable id of the implicit default sheet created by [`TrameState::new`].
///
/// A single constant, never a per-instance generated id. The document creator
/// and a peer or reload restoring its snapshot are two fresh `TrameState`s.
/// Both must address the *same* per-sheet containers (`cells_s0`, `rows_s0`)
/// and merge cleanly. Explicit additional sheets (a later step) get unique ids
/// and populate `sheet_order`. With one sheet, `sheet_order` stays empty to
/// avoid a duplicate `push` on merge (see `trame-schema`).
#[must_use]
pub(crate) fn default_sheet() -> Id<Sheet> {
    Id::<Sheet>::from_text("s0".to_owned())
}

pub(crate) use ambre_crdt::{FieldValues, Fields};

ambre_core::crdt_names! {
    /// The root containers a workbook opens by one fixed name.
    pub(crate) enum Root: ContainerName {
        /// The schema version register (`ambre-spec-schema-version.md`).
        Meta = ambre_core::crdt::FoundationRoot::Meta.as_str(),
        /// Sheet metadata: `{sheet_id -> name}`. Step 1 stores the name flat;
        /// the `{name: LoroText, hidden, tab_color}` sub-map of `trame-schema`
        /// lands with the sheet-tabs UI.
        Sheets = "sheets",
        /// The tab-strip order as a `LoroMovableList` of `sheet_id`s
        /// (`trame-schema`, `trame-sheets`). This list *never* carries the
        /// implicit [`default_sheet`] eagerly, because two fresh peers would
        /// each push it and converge to a duplicate.
        /// [`TrameState::sheet_order_ids`] treats it as the implicit first tab
        /// instead. [`TrameCommand::CreateSheet`] appends an explicit sheet.
        SheetOrder = "sheet_order",
        /// Workbook named ranges: `{name -> reference}`, where the reference is
        /// an A1-syntax string, optionally sheet-qualified (`Sheet2!A1:B2`).
        /// LWW: the last writer of a given name wins. Resolved positionally at
        /// reseed time into [`TrameState::named`] (`trame-named-ranges`).
        NamedRanges = "named_ranges",
        /// The hidden sheets: `{sheet_id -> true}` for every sheet whose tab
        /// the strip leaves out (`TRAME-IO-015`). Absence is a shown sheet.
        /// Kept out of `sheets`, whose flat name a sub-map would change, so
        /// a hidden flag races apart from a rename.
        HiddenSheets = "hidden_sheets",
        /// The defaults a workbook keeps for a cell that stores none
        /// (`TRAME-328`). Absence is the defaults of this build. The step to
        /// version 9 writes the defaults an older build drew, so an older
        /// workbook keeps what it showed.
        Defaults = "defaults",
    }
}

ambre_core::crdt_names! {
    /// The keys of the workbook defaults map (`TRAME-328`).
    pub(crate) enum DefaultsKey: FieldKey {
        /// The vertical alignment of a cell with no stored style, the `i64`
        /// byte of its variant. Absent reads Bottom.
        VAlign = "v_align",
    }
}

/// The vertical alignment of a cell with no stored style in this workbook.
/// It is the one the defaults map holds, else the default of this build
/// (`TRAME-326`, `TRAME-328`).
pub(crate) fn base_v_align(doc: &LoroDoc) -> crate::message::VAlign {
    let stored = doc
        .get_map(Root::Defaults.as_str())
        .get(DefaultsKey::VAlign.as_str())
        .and_then(|v| v.into_value().ok());
    match stored {
        Some(LoroValue::I64(0)) => crate::message::VAlign::Top,
        Some(LoroValue::I64(1)) => crate::message::VAlign::Middle,
        _ => crate::message::VAlign::Bottom,
    }
}

ambre_core::crdt_names! {
    /// The per-sheet root containers, one of each per sheet. A sheet's own
    /// container is named by [`SheetContainer::of`], `cells_{sheet}` for
    /// example, so a multi-sheet document keeps each sheet's cells, rows,
    /// columns and formatting isolated (`trame-schema`).
    pub(crate) enum SheetRoot: ContainerFamily {
        /// The cell map, `{"{row_uid}:{col_uid}" -> raw text}`.
        Cells = "cells",
        /// The cell-style map (`trame-cell-styles`): one atomic LWW register
        /// per styled cell. The stable id pair keys it, so the style follows
        /// its cell across structural ops. Absence = the grid default style.
        ///
        /// * The value is the whole visual style of the cell, postcard-encoded
        ///   into the register's binary value. That is bold/italic plus the
        ///   full [`CellStyle`]: alignments, wrap, colours, borders, font,
        ///   number format, decimals, size.
        /// * One register per cell, never one per attribute, is the
        ///   convergence invariant. Two peers that concurrently restyle the
        ///   same cell race exactly once, so the merged style is always one
        ///   writer's. It is never a per-attribute blend across containers
        ///   (`trame-schema`, `TRAME-016`).
        CellStyle = "cellstyle",
        /// The row order, a `LoroMovableList` of `row_uid`s.
        Rows = "rows",
        /// The column order, a `LoroMovableList` of `col_uid`s.
        Cols = "cols",
        /// The generation record of both axes: `{"{uid}:{generation:08x}" ->
        /// true}`, the highest generation of each line a write derived a line
        /// after (`TRAME-271`). A grow-only set the axis module alone writes.
        LineGen = "line_gen",
        /// The hiding registers of both axes (`TRAME-302`):
        /// `{"{axis}:{peer:016x}:{first element}" -> the spelling of each
        /// element the register hides, one per line, as bytes}`. A block
        /// delete writes one, its undo deletes it, and the sweep removes it
        /// with what it hides (`TRAME-305`). The axis module alone writes it.
        LineHidden = "line_hidden",
        /// The merge map: a LWW `LoroMap` keyed by the master (top-left)
        /// cell's stable id pair, with the bottom-right corner's id pair as
        /// value (`trame-cell-merges`). Keyed by stable ids so a merge follows
        /// its cells across inserts and deletes.
        Merges = "merges",
        /// The shared-filter definition map: the active filter held whole as
        /// one register under [`FilterKey::Active`], so it converges as one
        /// LWW unit (`trame-shared-filter`, `TRAME-FEAT-025`). Empty map = no
        /// filter.
        Filters = "filters",
        /// The hidden-row set: `{row_uid -> true}` for every row the active
        /// filter hides. Kept separate from the row list to avoid polluting
        /// the order list. Keyed by stable `row_uid`, so the hidden set follows
        /// the data across a sort or an insert (`trame-shared-filter`).
        FilterHidden = "filter_hidden",
        /// The column-width map: `{col_uid -> width_px}` as an f64, keyed by
        /// the column's stable `Uid` so the width follows its column across
        /// inserts, deletes and reorders (`trame-resize`). Absence = the
        /// uniform default [`COL_WIDTH`]. LWW: concurrent resizes of
        /// the same column converge on the last writer, like any cell.
        ColWidths = "col_widths",
        /// The row-height map: `{row_uid -> height_px}`. Row analogue of
        /// [`SheetRoot::ColWidths`]; absence = [`ROW_HEIGHT`].
        RowHeights = "row_heights",
        /// The page setup of the sheet (`trame-pdf-export`, `TRAME-IO-022`):
        /// one key per field of [`PageSetupKey`]. An absent key reads as the
        /// default of its field. A sheet that stores nothing prints on A4,
        /// portrait, 12.7 mm on each edge (`TRAME-IO-084`). One key per
        /// field, so two peers that change two fields keep both
        /// (`TRAME-IO-086`).
        PageSetup = "page_setup",
        /// The frozen pane of the sheet (`TRAME-UI-029`): one key per axis
        /// of [`FrozenKey`]. Each holds the count of leading lines that stay
        /// on screen while the rest scrolls. An
        /// absent key freezes nothing on its axis. One key per axis, so two
        /// peers that freeze rows and columns at once keep both
        /// (`TRAME-UI-191`).
        Frozen = "frozen",
    }
}

/// The root name of one sheet's container of the family `root`, as
/// `cells_{sheet}`. The one place the two halves are joined.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct SheetContainer(String);

impl SheetContainer {
    /// The container of the family `root` that belongs to `sheet`.
    #[must_use]
    pub(crate) fn of(root: SheetRoot, sheet: &Id<Sheet>) -> Self {
        Self(format!("{}_{sheet}", root.as_str()))
    }

    /// The name, for the Loro call that opens the container.
    #[must_use]
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    /// The family and the sheet a stored root name joins, or `None` for a
    /// root outside every family. The schema belts read stored roots back
    /// through it, and so does the remote apply (`TRAME-282`).
    #[must_use]
    pub(crate) fn parse(name: &str) -> Option<(SheetRoot, Id<Sheet>)> {
        use ambre_core::crdt::CrdtName;

        SheetRoot::ALL
            .iter()
            .filter_map(|root| {
                let sheet = name.strip_prefix(root.as_str())?.strip_prefix('_')?;
                (!sheet.is_empty()).then_some((*root, sheet))
            })
            .max_by_key(|(root, _)| root.as_str().len())
            .map(|(root, sheet)| (root, Id::<Sheet>::from_text(sheet.to_owned())))
    }
}

ambre_core::crdt_names! {
    /// The keys of a sheet's frozen pane map (`TRAME-UI-029`).
    pub(crate) enum FrozenKey: FieldKey {
        /// The rows frozen at the top, an `i64` count from the first row.
        Rows = "rows",
        /// The columns frozen at the left, an `i64` count from the first
        /// column.
        Cols = "cols",
    }
}

ambre_core::crdt_names! {
    /// The keys of a sheet's page setup map (`TRAME-IO-022`).
    pub(crate) enum PageSetupKey: FieldKey {
        /// The paper, as the word of a [`PaperSize`](crate::message::PaperSize).
        Paper = "paper",
        /// The orientation, as the word of a
        /// [`PageOrientation`](crate::message::PageOrientation).
        Orientation = "orientation",
        /// The top margin in millimetres, an `f64`.
        MarginTop = "margin_top_mm",
        /// The right margin in millimetres, an `f64`.
        MarginRight = "margin_right_mm",
        /// The bottom margin in millimetres, an `f64`.
        MarginBottom = "margin_bottom_mm",
        /// The left margin in millimetres, an `f64`.
        MarginLeft = "margin_left_mm",
    }
}

ambre_core::crdt_names! {
    /// The key of a sheet's filter map.
    pub(crate) enum FilterKey: FieldKey {
        /// The single register: the whole filter definition, postcard-encoded
        /// as [`FilterRecord`] (`TRAME-FEAT-025`).
        Active = "active",
    }
}

/// Maximum number of rows a single write may materialize past the current
/// used-range high-water mark. Bounds the pathological "lone value far down
/// the grid" case that would otherwise create ~100k placeholder elements (see
/// `trame-rows-and-columns`). The write path drops anything beyond it.
pub(crate) const MATERIALIZE_ROWS: Len<Row> = Len::<Row>::new(10_000);

/// The same cap on the columns: one limit holds on both axes.
pub(crate) const MATERIALIZE_COLS: Len<Col> = Len::<Col>::new(10_000);

// A row count and a column count are two types, so the build compares the
// two caps: a change to one alone fails to compile.
const _: () = assert!(MATERIALIZE_COLS.get() == MATERIALIZE_ROWS.get());

/// The whole shared-filter definition as one CRDT record
/// (`trame-shared-filter`). postcard-encoded into the single `filters_{sheet}`
/// register under [`FILTER_KEY`], mirroring `cellstyle_{sheet}` (`TRAME-016`).
///
/// Column and kind travel together, so two concurrent filters race exactly once.
/// The winner is one writer's whole definition, never a blend of one peer's
/// column and the other's operator (`TRAME-FEAT-025`).
///
/// A uid serialises as its key part string, so the column keeps the bytes
/// it had when it was stored as text (`schema_shape::postcard_layouts`).
#[derive(Serialize, Deserialize)]
pub(crate) struct FilterRecord {
    /// The filtered column's stable id, stored as its 25-char key part.
    pub col: Uid,
    pub kind: FilterKind,
}

pub(crate) use crate::{
    COL_WIDTH, MAX_COL_WIDTH, MAX_ROW_HEIGHT, MIN_COL_WIDTH, MIN_ROW_HEIGHT, ROW_HEIGHT,
};

/// Which axis a structural op targets. Lets [`TrameState::insert_axis`] /
/// [`delete_axis`](TrameState::delete_axis) share one body across rows/columns.
#[derive(Clone, Copy)]
pub(crate) enum Axis {
    Row,
    Col,
}

/// A line of the active sheet, by its position type: where its list lives and
/// how a structural edit of it is named.
pub(crate) trait SheetLine: AxisOrder {
    /// The axis the position type names.
    const AXIS: Axis;

    /// The structural edit `edit`, tagged with its axis.
    fn edit(edit: LineEdit<Self>) -> AxisEdit;

    /// The first and the last line `rect` covers on this axis.
    fn bounds(rect: CellRect) -> (Pos<Self>, Pos<Self>);
}

impl SheetLine for Row {
    const AXIS: Axis = Axis::Row;

    fn edit(edit: LineEdit<Self>) -> AxisEdit {
        AxisEdit::Rows(edit)
    }
    fn bounds(rect: CellRect) -> (Pos<Self>, Pos<Self>) {
        (rect.top_left.row, rect.bottom_right.row)
    }
}

impl SheetLine for Col {
    const AXIS: Axis = Axis::Col;

    fn edit(edit: LineEdit<Self>) -> AxisEdit {
        AxisEdit::Cols(edit)
    }
    fn bounds(rect: CellRect) -> (Pos<Self>, Pos<Self>) {
        (rect.top_left.col, rect.bottom_right.col)
    }
}

// -----------------------------------------------------------------------------
// The persisted schema version (`ambre-spec-schema-version.md`)
// -----------------------------------------------------------------------------

/// The schema version this build writes into every workbook it creates
/// (`SCHEMA-004`).
///
/// Raising it is not a decision about this constant. It is a layout change to a
/// persisted record, and that obliges a [`MIGRATIONS`] row which carries an
/// existing workbook across it (`SCHEMA-009`).
pub const SCHEMA_VERSION: Version<Schema> = Version::new(10);

/// Write the current version into a workbook's `meta` register.
///
/// Called from workbook construction, inside the scaffolding commit. The number
/// therefore reaches the document before any user edit. It then travels through
/// every persistence path, not through the one that happens to check it.
pub(crate) fn stamp(doc: &LoroDoc) {
    let _ = doc
        .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(
            ambre_core::schema::MetaKey::SchemaVersion.as_str(),
            i64::from(SCHEMA_VERSION.get()),
        );
}

/// The schema version a workbook carries, or the refusal when the register is
/// present and unreadable.
///
/// An **absent** register is [`SCHEMA_VERSION_ABSENT`] (`SCHEMA-005`): a
/// workbook written before the register existed needs no rewriting. A present
/// register holding something other than a `u32` earns a refusal instead
/// (`SchemaError::VersionUnreadable`). Reading it as 0 would send a document
/// this build cannot understand down the migration path, and open it.
///
/// # Errors
/// [`SchemaError::VersionUnreadable`] for a register holding a non-integer, a
/// container, or an integer outside `u32`.
pub fn read_version(doc: &LoroDoc) -> Result<Version<Schema>, SchemaError> {
    let Some(value) = doc
        .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .get(ambre_core::schema::MetaKey::SchemaVersion.as_str())
    else {
        return Ok(SCHEMA_VERSION_ABSENT);
    };
    match value.into_value() {
        Ok(LoroValue::I64(n)) => u32::try_from(n).map(Version::<Schema>::new).map_err(|_| {
            SchemaError::VersionUnreadable {
                found: format!("the integer {n}"),
            }
        }),
        Ok(other) => Err(SchemaError::VersionUnreadable {
            found: format!("{other:?}"),
        }),
        Err(_) => Err(SchemaError::VersionUnreadable {
            found: "a container".to_owned(),
        }),
    }
}

/// Trame's registry: one row per version bump, appended never rewritten.
///
/// Version 1 is the first layout. A workbook with no version reads as 0
/// (`SCHEMA-005`), and the walk finds no step from 0 and refuses it.
pub(crate) const MIGRATIONS: &[SchemaMigration<LoroDoc>] = &[
    SchemaMigration {
        from: Version::new(1),
        to: Version::new(2),
        apply: line_elements_v2,
    },
    SchemaMigration {
        from: Version::new(2),
        to: Version::new(3),
        apply: document_locale_v3,
    },
    SchemaMigration {
        from: Version::new(3),
        to: Version::new(4),
        apply: hidden_sheets_v4,
    },
    SchemaMigration {
        from: Version::new(4),
        to: Version::new(5),
        apply: hidden_lines_v5,
    },
    SchemaMigration {
        from: Version::new(5),
        to: Version::new(6),
        apply: page_setup_v6,
    },
    SchemaMigration {
        from: Version::new(6),
        to: Version::new(7),
        apply: frozen_v7,
    },
    SchemaMigration {
        from: Version::new(7),
        to: Version::new(8),
        apply: clip_v8,
    },
    SchemaMigration {
        from: Version::new(8),
        to: Version::new(9),
        apply: middle_base_v9,
    },
    SchemaMigration {
        from: Version::new(9),
        to: Version::new(10),
        apply: grouping_v10,
    },
];

/// Version 9 to 10: a cell style may hold a grouping, its last field
/// (`TRAME-329`).
///
/// The step rewrites nothing but the register. A version-9 style lacks the
/// last byte, and the reader takes it as no grouping, the family default
/// that version 9 drew (`TRAME-334`). A peer of version 9 would draw a
/// grouped number ungrouped. The raised version keeps such a peer from
/// opening the workbook (`TRAME-335`).
fn grouping_v10(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 8 to 9: a cell with no stored alignment sits at the bottom
/// (`TRAME-326`), where a version-8 build drew it in the middle.
///
/// The step writes the middle into the defaults map, so every cell of an
/// older workbook keeps the place it showed (`TRAME-328`). A cell that
/// stores an alignment keeps its byte. A peer of version 8 would draw a
/// stored bottom as the middle: the raised version keeps such a peer from
/// opening the workbook.
fn middle_base_v9(doc: &LoroDoc) -> Result<(), String> {
    let defaults = doc.get_map(Root::Defaults.as_str());
    if defaults.get(DefaultsKey::VAlign.as_str()).is_none() {
        defaults
            .insert(DefaultsKey::VAlign.as_str(), 1_i64)
            .map_err(|e| e.to_string())?;
    }
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 7 to 8: a cell style may hold a clip, the third wrapping
/// (`ambre-spec-trame-schema.md section 7`).
///
/// The step rewrites nothing but the register. A version-7 style stores
/// overflow or wrap in the byte the wrapping keeps for them, so every cell
/// draws as it did (`TRAME-324`). A peer of version 7 cannot decode a clipped
/// style: the raised version keeps such a peer from opening the workbook
/// (`TRAME-325`).
fn clip_v8(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 6 to 7: each sheet may store its frozen pane in `frozen_{sheet}`
/// (`ambre-spec-trame-schema.md section 7`).
///
/// The step rewrites nothing but the register. No version-6 workbook stores a
/// frozen pane, and an absent map freezes nothing, so every sheet scrolls as
/// it did (`TRAME-311`). A peer of version 6 would scroll the frozen rows away
/// and export them unfrozen. The raised version keeps such a
/// peer from opening the workbook (`TRAME-312`).
fn frozen_v7(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 5 to 6: each sheet may store its page setup in
/// `page_setup_{sheet}` (`ambre-spec-trame-schema.md section 7`).
///
/// The step rewrites nothing but the register. No version-5 workbook stores a
/// page setup, and an absent map reads as the default format, so every sheet
/// prints as it did (`TRAME-309`). A peer of version 5 would print on A4
/// whatever a sheet stores: the raised version keeps such a peer from
/// opening the workbook (`TRAME-310`).
fn page_setup_v6(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 4 to 5: a block delete hides its lines under one register of
/// `line_hidden_{sheet}` (`ambre-spec-trame-schema.md section 7`).
///
/// The step rewrites nothing but the register. No version-4 workbook hides a
/// line, so the map starts empty and every line stays shown. A peer of
/// version 4 would show each line a register hides: the raised version keeps
/// such a peer from opening the workbook (`TRAME-306`).
fn hidden_lines_v5(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 3 to 4: the `hidden_sheets` map joins the roots
/// (`ambre-spec-trame-schema.md section 7`).
///
/// The step rewrites nothing but the register. No version-3 workbook hides a
/// sheet, so the map starts empty and every sheet stays shown. A peer of
/// version 3 would show a sheet a version-4 peer hides: the raised version
/// keeps such a peer from opening the workbook (`TRAME-IO-015`).
fn hidden_sheets_v4(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 1 to 2: a line a write adds takes a derived uid
/// (`ambre-spec-trame-schema.md section 7`).
///
/// The step rewrites nothing but the register. A version-1 element is a bare
/// minted uid, and its element id is that uid. A version-1 reference carries
/// no element id, so it binds to that element, which no derived uid can equal.
/// `line_gen_{sheet}` starts empty: no line of a version-1 workbook was derived
/// (`TRAME-272`).
fn line_elements_v2(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 2 to 3: `meta` carries the workbook's locale
/// (`ambre-spec-locale.md`).
///
/// The step rewrites nothing but the register. A version-2 workbook names no
/// locale, and an absent key reads as none (`LOCALE-013`), so no cell, date or
/// formula moves (`LOCALE-009`).
fn document_locale_v3(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// The full-state read rule, applied before the caller touches a single
/// container (`SCHEMA-006`).
///
/// Returns the bytes the caller should actually import.
///
/// * The payload untouched, when the versions match.
/// * A migrated snapshot, when the workbook is older (`SCHEMA-007`).
/// * An error, when the workbook is newer (`SCHEMA-008`) or the engine refuses
///   the bytes.
///
/// Nothing here writes to the live document, so a refused read leaves the
/// workbook exactly as it was (`SCHEMA-012`).
///
/// **Cost.** [`gate`] imports the payload into a scratch document before it
/// touches the live state, so a full-state read decodes the snapshot twice.
/// `SCHEMA-012` is the reason: reading the version off the live document would
/// merge the refused workbook into the grid the user has open. The only way
/// back out would be to throw their session away, and a scratch document costs
/// nothing to drop.
///
/// # Errors
/// * [`SchemaError::PayloadRejected`] when the CRDT engine will not read the
///   bytes.
/// * [`SchemaError::DocumentTooNew`] when a newer client wrote the workbook.
/// * A migration variant when the chain cannot carry an older workbook.
pub fn gate(
    payload: &Payload<SnapshotBytes>,
) -> Result<Cow<'_, Payload<SnapshotBytes>>, SchemaError> {
    gate_through(MIGRATIONS, SCHEMA_VERSION, payload)
}

/// [`gate`] over the registry `steps`, for a build of the version `binary`.
/// A test hands it a step of its own, so the walk stays proved while
/// [`MIGRATIONS`] holds none. A test hands it an older `binary` too, to read
/// a workbook as an older build reads it (`TRAME-306`).
fn gate_through<'a>(
    steps: &[SchemaMigration<LoroDoc>],
    binary: Version<Schema>,
    payload: &'a Payload<SnapshotBytes>,
) -> Result<Cow<'a, Payload<SnapshotBytes>>, SchemaError> {
    let scratch = LoroDoc::new();
    scratch.import(payload.as_bytes()).map_err(|e| {
        tracing::warn!("[Trame] snapshot rejected by the CRDT engine: {e:?}");
        SchemaError::PayloadRejected
    })?;
    let found = read_version(&scratch)?;
    match verdict(found, binary) {
        SchemaVerdict::Current => Ok(Cow::Borrowed(payload)),
        SchemaVerdict::Newer => Err(SchemaError::DocumentTooNew {
            document: found,
            binary,
        }),
        SchemaVerdict::Older => {
            // Every peer migrating this history writes as one peer, so their
            // steps write the same operations, not rivals (`SCHEMA-020`). The
            // live workbook keeps its own identity: only the scratch takes it.
            let heads = scratch.oplog_frontiers();
            let peer = migration_peer(heads.iter().map(|id| {
                (
                    ambre_core::PeerId::new(id.peer),
                    ambre_core::OpCounter::new(id.counter),
                )
            }));
            scratch
                .set_peer_id(peer.get())
                .map_err(|e| SchemaError::MigrationFailed {
                    from: found,
                    to: binary,
                    reason: format!("taking the migration identity failed: {e:?}"),
                })?;
            migrate_schema(steps, found, binary, &scratch)?;
            let bytes =
                scratch
                    .export(ExportMode::Snapshot)
                    .map_err(|e| SchemaError::MigrationFailed {
                        from: found,
                        to: binary,
                        reason: format!("re-exporting the migrated workbook failed: {e:?}"),
                    })?;
            Ok(Cow::Owned(Payload::new(bytes)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TrameState;

    /// A filter record holds its column as a [`Uid`], and keeps the bytes it
    /// had when the column was the key part string. A column that is no key
    /// part refuses the whole record, which the reader reports undecodable.
    #[test]
    fn a_filter_column_is_a_uid_stored_as_its_key_part() {
        let uid = Uid {
            peer: ambre_core::PeerId::new(1),
            counter: ambre_core::IdCounter::new(1),
        };
        let kind = FilterKind::Values(vec!["v".to_owned()]);
        let typed = postcard::to_allocvec(&FilterRecord {
            col: uid,
            kind: kind.clone(),
        })
        .expect("encodes");
        // The record as it was stored when the column was text.
        #[derive(serde::Serialize)]
        struct TextRecord<'a> {
            col: &'a str,
            kind: FilterKind,
        }
        let key_part = uid.to_key_part();
        let text = postcard::to_allocvec(&TextRecord {
            col: &key_part,
            kind: kind.clone(),
        })
        .expect("encodes");
        assert_eq!(typed, text, "the bytes are the key part's");
        let back: FilterRecord = postcard::from_bytes(&typed).expect("decodes");
        assert_eq!(back.col, uid);
        let stray = postcard::to_allocvec(&TextRecord { col: "c", kind }).expect("encodes");
        assert!(postcard::from_bytes::<FilterRecord>(&stray).is_err());
    }

    /// A snapshot of a workbook carrying `version` in its register. A `None`
    /// version writes no register at all, which is every workbook written
    /// before `ARCH P8`.
    fn snapshot_at(version: Option<Version<Schema>>) -> Payload<SnapshotBytes> {
        let doc = LoroDoc::new();
        doc.get_map(Root::Sheets.as_str())
            .insert(default_sheet().as_str(), "Sheet1")
            .expect("seed");
        if let Some(v) = version {
            doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
                .insert(
                    ambre_core::schema::MetaKey::SchemaVersion.as_str(),
                    i64::from(v.get()),
                )
                .expect("stamp");
        }
        doc.commit();
        Payload::new(doc.export(ExportMode::Snapshot).expect("snapshot"))
    }

    #[test]
    fn a_new_workbook_carries_the_current_version() {
        assert_eq!(TrameState::new().schema_version(), SCHEMA_VERSION);
    }

    #[test]
    fn a_workbook_at_the_current_version_is_handed_back_untouched() {
        let bytes = snapshot_at(Some(SCHEMA_VERSION));
        let gated = gate(&bytes).expect("current");
        assert!(matches!(gated, Cow::Borrowed(_)));
        assert_eq!(&*gated, &bytes);
    }

    /// The `0 -> 1` step a test registry holds: it stamps the number and
    /// changes nothing else.
    fn stamp_step(doc: &LoroDoc) -> Result<(), String> {
        stamp(doc);
        doc.commit();
        Ok(())
    }

    #[test]
    fn a_workbook_written_before_the_register_migrates_to_the_current_version() {
        let steps = [SchemaMigration {
            from: SCHEMA_VERSION_ABSENT,
            to: SCHEMA_VERSION,
            apply: stamp_step,
        }];
        let bytes = snapshot_at(None);
        let gated = gate_through(&steps, SCHEMA_VERSION, &bytes).expect("version 0 migrates");
        let migrated = LoroDoc::new();
        migrated
            .import(gated.as_bytes())
            .expect("the migrated snapshot imports");
        assert_eq!(
            read_version(&migrated).expect("the migrated register reads"),
            SCHEMA_VERSION
        );
        // The migration stamps and does nothing else: the workbook it carried is
        // still there.
        assert!(
            migrated
                .get_map(Root::Sheets.as_str())
                .get(default_sheet().as_str())
                .is_some(),
            "the migration must not drop what it migrates"
        );
    }

    /// No build wrote a workbook before version 1, so the registry holds no
    /// step and a workbook with no register finds no path.
    #[test]
    fn a_workbook_written_before_the_register_finds_no_step() {
        assert_eq!(
            gate(&snapshot_at(None)).expect_err("no step leaves version 0"),
            SchemaError::NoMigrationPath {
                from: SCHEMA_VERSION_ABSENT
            }
        );
    }

    #[test]
    fn a_workbook_from_a_newer_client_is_refused_whole() {
        let bytes = snapshot_at(Some(SCHEMA_VERSION.next()));
        assert_eq!(
            gate(&bytes).expect_err("refused"),
            SchemaError::DocumentTooNew {
                document: SCHEMA_VERSION.next(),
                binary: SCHEMA_VERSION,
            }
        );
    }

    /// `TRAME-306`: a build of version 4 reads no hiding register, so it
    /// would show each line a block delete hid. It refuses the workbook whole,
    /// and the build of version 5 reads the same bytes with the lines hidden.
    #[test]
    fn a_version_4_build_refuses_a_workbook_that_hides_lines() {
        let mut st = TrameState::new();
        for row in 0..4u32 {
            st.handle_command(crate::message::TrameCommand::SetCellText {
                row: Pos::<Row>::new(row),
                col: Pos::<Col>::new(0),
                text: row.to_string(),
            });
        }
        st.handle_command(crate::message::TrameCommand::SetActiveCell {
            row: Pos::<Row>::new(2),
            col: Pos::<Col>::new(0),
            corner_row: Pos::<Row>::new(1),
            corner_col: Pos::<Col>::new(0),
            extra: Vec::new(),
            kind: crate::SelectionKind::Cells,
        });
        st.handle_command(crate::message::TrameCommand::DeleteSelectedRows);
        let bytes = st.export_snapshot();
        let hidden = st
            .doc
            .get_map(SheetContainer::of(SheetRoot::LineHidden, &default_sheet()).as_str());
        assert_eq!(hidden.len(), 1, "the delete wrote one register");
        let version_4 = Version::<Schema>::new(4);
        assert_eq!(
            gate_through(&MIGRATIONS[..3], version_4, &bytes).expect_err("refused"),
            SchemaError::DocumentTooNew {
                document: SCHEMA_VERSION,
                binary: version_4,
            }
        );
        let mut reader = TrameState::new();
        reader.import_snapshot(&bytes).expect("version 5 reads it");
        assert_eq!(reader.index.row_len(), Len::<Row>::new(2));
    }

    /// The cell A1 as the grid receives it.
    fn first_cell(state: &mut TrameState) -> crate::DisplayCell {
        let out = state.handle_command(crate::message::TrameCommand::ScrollViewport {
            version: ambre_core::Seq::nth(1),
            row_start: Pos::<Row>::new(0),
            row_end: Pos::<Row>::new(0),
            col_start: Pos::<Col>::new(0),
            col_end: Pos::<Col>::new(0),
        });
        out.display
            .into_iter()
            .find_map(|e| match e {
                crate::TrameEvent::ViewportData { cells, .. } => cells.into_iter().next(),
                _ => None,
            })
            .expect("A1 is materialized")
    }

    /// `TRAME-325`: a build of version 7, its registry of six steps, cannot
    /// decode a clipped style. It refuses the workbook whole, and the build of
    /// version 8 reads the same bytes with the clip.
    #[test]
    fn a_version_7_build_refuses_a_workbook_that_clips() {
        use crate::message::{StylePatch, TrameCommand, Wrapping};
        let mut st = TrameState::new();
        st.handle_command(TrameCommand::SetCellText {
            row: Pos::<Row>::new(0),
            col: Pos::<Col>::new(0),
            text: "a label".to_owned(),
        });
        st.handle_command(TrameCommand::SetCellStyle {
            patch: StylePatch {
                wrap: Some(Wrapping::Clip),
                ..StylePatch::default()
            },
        });
        let bytes = st.export_snapshot();
        let version_7 = Version::<Schema>::new(7);
        assert_eq!(
            gate_through(&MIGRATIONS[..6], version_7, &bytes).expect_err("refused"),
            SchemaError::DocumentTooNew {
                document: SCHEMA_VERSION,
                binary: version_7,
            }
        );
        let mut reader = TrameState::new();
        reader.import_snapshot(&bytes).expect("version 8 reads it");
        assert_eq!(first_cell(&mut reader).wrap, Wrapping::Clip);
    }

    /// `TRAME-335`: a build of version 9, its registry of eight steps, would
    /// drop the grouping of a style. It refuses the workbook whole, and the
    /// build of version 10 reads the same bytes with the grouping.
    #[test]
    fn a_version_9_build_refuses_a_workbook_that_groups() {
        use crate::message::{CellFormat, Grouping, StylePatch, TrameCommand};
        let mut st = TrameState::new();
        st.handle_command(TrameCommand::SetCellText {
            row: Pos::<Row>::new(0),
            col: Pos::<Col>::new(0),
            text: "1234.5".to_owned(),
        });
        st.handle_command(TrameCommand::SetCellStyle {
            patch: StylePatch {
                format: Some(CellFormat::Number),
                grouping: Some(Grouping::Grouped),
                ..StylePatch::default()
            },
        });
        let bytes = st.export_snapshot();
        let version_9 = Version::<Schema>::new(9);
        assert_eq!(
            gate_through(&MIGRATIONS[..8], version_9, &bytes).expect_err("refused"),
            SchemaError::DocumentTooNew {
                document: SCHEMA_VERSION,
                binary: version_9,
            }
        );
        let mut reader = TrameState::new();
        reader.import_snapshot(&bytes).expect("version 10 reads it");
        let style = reader.styles.values().next().expect("one styled cell");
        assert_eq!(style.grouping, Some(Grouping::Grouped));
    }

    /// `TRAME-334`: a version-9 style record holds no grouping byte. It opens
    /// under version 10 with every field in place and no grouping. A
    /// currency still groups and a number still does not, as version 9 drew
    /// them.
    #[test]
    fn a_version_9_workbook_reads_its_styles_unchanged() {
        use crate::message::{CellFormat, CellStyle, Grouping, TrameCommand};
        let doc = LoroDoc::new();
        doc.set_peer_id(1).expect("a fixed peer");
        let _ = doc
            .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
            .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 9_i64);
        let row = "0000000000000001_00000000";
        let cols = ["0000000000000001_00000001", "0000000000000001_00000002"];
        doc.get_movable_list(SheetContainer::of(SheetRoot::Rows, &default_sheet()).as_str())
            .push(row)
            .expect("a row");
        for (col, family) in cols.iter().zip([CellFormat::Currency, CellFormat::Number]) {
            doc.get_movable_list(SheetContainer::of(SheetRoot::Cols, &default_sheet()).as_str())
                .push(*col)
                .expect("a column");
            doc.get_map(SheetContainer::of(SheetRoot::Cells, &default_sheet()).as_str())
                .insert(&format!("{row}:{col}"), "1234.5")
                .expect("a cell");
            // A version-9 record: the version-10 bytes of a style with no
            // grouping, less the one byte of that absent grouping.
            let mut bytes = postcard::to_allocvec(&super::super::styles::StyleRecord {
                bold: ambre_core::Weight::Bold,
                italic: ambre_core::Slant::Upright,
                style: CellStyle {
                    format: family,
                    decimals: ambre_core::Bounded::new(1),
                    ..CellStyle::default()
                },
            })
            .expect("encodes");
            assert_eq!(bytes.pop(), Some(0));
            doc.get_map(SheetContainer::of(SheetRoot::CellStyle, &default_sheet()).as_str())
                .insert(&format!("{row}:{col}"), bytes)
                .expect("a style");
        }
        doc.commit();
        let mut reader = TrameState::new();
        reader
            .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
                doc.export(ExportMode::Snapshot).expect("a snapshot"),
            ))
            .expect("version 10 migrates a version-9 workbook");
        assert_eq!(read_version(&reader.doc), Ok(SCHEMA_VERSION));
        assert_eq!(reader.styles.len(), 2, "both records decode");
        assert!(reader.styles.values().all(|s| s.grouping.is_none()));
        let shown: Vec<_> = reader
            .styles
            .values()
            .map(|s| (s.format.clone(), s.shown_grouping()))
            .collect();
        assert!(shown.contains(&(CellFormat::Currency, Some(Grouping::Grouped))));
        assert!(shown.contains(&(CellFormat::Number, Some(Grouping::Ungrouped))));
        assert_eq!(reader.bold.len(), 2);
        reader.handle_command(TrameCommand::SetDocumentLocale {
            locale: ambre_client_core::DocumentLocale::parse("en").expect("a tag"),
        });
        assert_eq!(first_cell(&mut reader).text, "\u{20ac}1,234.5");
    }

    /// `TRAME-328`: a cell of a version-8 workbook that stores no style
    /// opens under version 9 in the middle, as version 8 drew it. A cell set
    /// to the bottom there stores its bottom and keeps it across a reload. A
    /// new workbook writes no defaults, so its cell sits at the bottom.
    #[test]
    fn a_version_8_workbook_keeps_its_unstyled_cells_in_the_middle() {
        use crate::message::{StylePatch, TrameCommand, VAlign};
        let doc = LoroDoc::new();
        doc.set_peer_id(1).expect("a fixed peer");
        let _ = doc
            .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
            .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 8_i64);
        let row = "0000000000000001_00000000";
        let col = "0000000000000001_00000001";
        doc.get_movable_list(SheetContainer::of(SheetRoot::Rows, &default_sheet()).as_str())
            .push(row)
            .expect("a row");
        doc.get_movable_list(SheetContainer::of(SheetRoot::Cols, &default_sheet()).as_str())
            .push(col)
            .expect("a column");
        doc.get_map(SheetContainer::of(SheetRoot::Cells, &default_sheet()).as_str())
            .insert(&format!("{row}:{col}"), "a label")
            .expect("a cell");
        doc.commit();
        let mut reader = TrameState::new();
        reader
            .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
                doc.export(ExportMode::Snapshot).expect("a snapshot"),
            ))
            .expect("version 9 migrates a version-8 workbook");
        assert_eq!(read_version(&reader.doc), Ok(SCHEMA_VERSION));
        assert_eq!(first_cell(&mut reader).v_align, VAlign::Middle);
        // The bottom is no default in this workbook, so it is stored.
        reader.handle_command(TrameCommand::SetCellStyle {
            patch: StylePatch {
                v_align: Some(VAlign::Bottom),
                ..StylePatch::default()
            },
        });
        let mut again = TrameState::new();
        again
            .import_snapshot(&reader.export_snapshot())
            .expect("the same version reads it");
        assert_eq!(first_cell(&mut again).v_align, VAlign::Bottom);
        assert_eq!(first_cell(&mut TrameState::new()).v_align, VAlign::Bottom);
    }

    /// `TRAME-324`: a workbook of version 7 stores a wrapped style in the byte
    /// of the two-way word break. It opens under version 8 with the cell
    /// still wrapped, and the migration writes nothing to the style map.
    #[test]
    fn a_version_7_workbook_reads_its_wraps_unchanged() {
        use crate::message::{CellStyle, Wrapping};
        let doc = LoroDoc::new();
        doc.set_peer_id(1).expect("a fixed peer");
        let _ = doc
            .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
            .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 7_i64);
        let row = "0000000000000001_00000000";
        let col = "0000000000000001_00000001";
        doc.get_movable_list(SheetContainer::of(SheetRoot::Rows, &default_sheet()).as_str())
            .push(row)
            .expect("a row");
        doc.get_movable_list(SheetContainer::of(SheetRoot::Cols, &default_sheet()).as_str())
            .push(col)
            .expect("a column");
        doc.get_map(SheetContainer::of(SheetRoot::Cells, &default_sheet()).as_str())
            .insert(&format!("{row}:{col}"), "a label")
            .expect("a cell");
        // A wrapped style as a version-7 build stores it: the wrap keeps the
        // byte of the word break flag (`TRAME-317`).
        let bytes = postcard::to_allocvec(&super::super::styles::StyleRecord {
            bold: ambre_core::Weight::Regular,
            italic: ambre_core::Slant::Upright,
            style: CellStyle {
                wrap: Wrapping::Wrap,
                ..CellStyle::default()
            },
        })
        .expect("encodes");
        let styles =
            doc.get_map(SheetContainer::of(SheetRoot::CellStyle, &default_sheet()).as_str());
        styles
            .insert(&format!("{row}:{col}"), bytes.clone())
            .expect("a style");
        doc.commit();
        let mut reader = TrameState::new();
        reader
            .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
                doc.export(ExportMode::Snapshot).expect("a snapshot"),
            ))
            .expect("version 8 migrates a version-7 workbook");
        assert_eq!(read_version(&reader.doc), Ok(SCHEMA_VERSION));
        assert_eq!(first_cell(&mut reader).wrap, Wrapping::Wrap);
        let stored = reader
            .doc
            .get_map(SheetContainer::of(SheetRoot::CellStyle, &default_sheet()).as_str())
            .get(&format!("{row}:{col}"))
            .and_then(|v| v.into_value().ok());
        assert_eq!(stored, Some(LoroValue::Binary(bytes.into())));
    }

    /// `TRAME-312`: a build of version 6, its registry of five steps, would
    /// scroll the frozen rows of a sheet away. It refuses the workbook whole,
    /// and the build of version 7 reads the same bytes with the pane.
    #[test]
    fn a_version_6_build_refuses_a_workbook_that_freezes_a_pane() {
        use crate::message::{FreezeIntent, FrozenPane, TrameCommand};
        let mut st = TrameState::new();
        st.handle_command(TrameCommand::Freeze(FreezeIntent::RowsThroughActive));
        let bytes = st.export_snapshot();
        let version_6 = Version::<Schema>::new(6);
        assert_eq!(
            gate_through(&MIGRATIONS[..5], version_6, &bytes).expect_err("refused"),
            SchemaError::DocumentTooNew {
                document: SCHEMA_VERSION,
                binary: version_6,
            }
        );
        let mut reader = TrameState::new();
        reader.import_snapshot(&bytes).expect("version 7 reads it");
        assert_eq!(
            reader.frozen_pane(&default_sheet()),
            FrozenPane {
                rows: Len::<Row>::new(1),
                cols: Len::<Col>::ZERO,
            }
        );
    }

    /// `TRAME-311`: a workbook of version 6 stores no frozen pane. It opens
    /// under version 7 with its cell in place and nothing frozen. The
    /// migration writes nothing to the frozen pane map.
    #[test]
    fn a_version_6_workbook_reads_with_nothing_frozen() {
        let doc = LoroDoc::new();
        doc.set_peer_id(1).expect("a fixed peer");
        let _ = doc
            .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
            .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 6_i64);
        doc.get_movable_list(SheetContainer::of(SheetRoot::Rows, &default_sheet()).as_str())
            .push("0000000000000001_00000000")
            .expect("a row");
        doc.get_movable_list(SheetContainer::of(SheetRoot::Cols, &default_sheet()).as_str())
            .push("0000000000000001_00000001")
            .expect("a column");
        doc.get_map(SheetContainer::of(SheetRoot::Cells, &default_sheet()).as_str())
            .insert("0000000000000001_00000000:0000000000000001_00000001", "3.5")
            .expect("a cell");
        doc.commit();
        let mut reader = TrameState::new();
        reader
            .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
                doc.export(ExportMode::Snapshot).expect("a snapshot"),
            ))
            .expect("version 7 migrates a version-6 workbook");
        assert_eq!(read_version(&reader.doc), Ok(SCHEMA_VERSION));
        assert_eq!(
            reader.frozen_pane(&default_sheet()),
            crate::message::FrozenPane::NONE
        );
        assert!(
            reader
                .doc
                .get_map(SheetContainer::of(SheetRoot::Frozen, &default_sheet()).as_str())
                .is_empty()
        );
        assert_eq!(reader.index.row_len(), Len::<Row>::new(1));
    }

    /// `TRAME-310`: a build of version 5, its registry of four steps, would
    /// print a sheet on A4 whatever setup it stores. It refuses the workbook
    /// whole, and the build of version 6 reads the same bytes with the setup.
    #[test]
    fn a_version_5_build_refuses_a_workbook_that_stores_a_page_setup() {
        use crate::message::{PageOrientation, PageSetupPatch, PaperSize, TrameCommand};
        let mut st = TrameState::new();
        st.handle_command(TrameCommand::SetPageSetup {
            sheet_id: None,
            patch: PageSetupPatch {
                paper: Some(PaperSize::A3),
                orientation: Some(PageOrientation::Landscape),
                margins: None,
            },
        });
        let bytes = st.export_snapshot();
        let version_5 = Version::<Schema>::new(5);
        assert_eq!(
            gate_through(&MIGRATIONS[..4], version_5, &bytes).expect_err("refused"),
            SchemaError::DocumentTooNew {
                document: SCHEMA_VERSION,
                binary: version_5,
            }
        );
        let mut reader = TrameState::new();
        reader.import_snapshot(&bytes).expect("version 6 reads it");
        let setup = reader.page_setup(&default_sheet());
        assert_eq!(setup.paper, PaperSize::A3);
        assert_eq!(setup.orientation, PageOrientation::Landscape);
    }

    /// `TRAME-309`: a workbook of version 5 stores no page setup. It opens
    /// under version 6 with its cell in place, on the default format. The
    /// migration writes nothing to the page setup map.
    #[test]
    fn a_version_5_workbook_reads_on_the_default_page_setup() {
        let doc = LoroDoc::new();
        doc.set_peer_id(1).expect("a fixed peer");
        let _ = doc
            .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
            .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), 5_i64);
        doc.get_movable_list(SheetContainer::of(SheetRoot::Rows, &default_sheet()).as_str())
            .push("0000000000000001_00000000")
            .expect("a row");
        doc.get_movable_list(SheetContainer::of(SheetRoot::Cols, &default_sheet()).as_str())
            .push("0000000000000001_00000001")
            .expect("a column");
        doc.get_map(SheetContainer::of(SheetRoot::Cells, &default_sheet()).as_str())
            .insert("0000000000000001_00000000:0000000000000001_00000001", "3.5")
            .expect("a cell");
        doc.commit();
        let mut reader = TrameState::new();
        reader
            .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
                doc.export(ExportMode::Snapshot).expect("a snapshot"),
            ))
            .expect("version 6 migrates a version-5 workbook");
        assert_eq!(read_version(&reader.doc), Ok(SCHEMA_VERSION));
        assert_eq!(
            reader.page_setup(&default_sheet()),
            crate::message::PageSetup::default()
        );
        assert!(
            reader
                .doc
                .get_map(SheetContainer::of(SheetRoot::PageSetup, &default_sheet()).as_str())
                .is_empty()
        );
        assert_eq!(reader.index.row_len(), Len::<Row>::new(1));
    }

    /// `SCHEMA-008` + `SCHEMA-012`: the refusal is the whole document, and the
    /// workbook the user was already looking at survives it intact.
    #[test]
    fn a_workbook_from_a_newer_client_is_refused_and_changes_nothing() {
        let mut st = TrameState::new();
        st.handle_command(crate::message::TrameCommand::SetCellText {
            row: Pos::<Row>::new(0),
            col: Pos::<Col>::new(0),
            text: "kept".to_owned(),
        });
        let before = st.export_snapshot();

        let err = st
            .import_snapshot(&snapshot_at(Some(SCHEMA_VERSION.next())))
            .expect_err("refused");

        assert_eq!(
            err,
            SchemaError::DocumentTooNew {
                document: SCHEMA_VERSION.next(),
                binary: SCHEMA_VERSION,
            }
        );
        assert_eq!(
            st.export_snapshot(),
            before,
            "a refused read must not write the document back"
        );
    }

    /// `SCHEMA-003`: a style register this build cannot decode unavoidably
    /// loses its formatting. The notice reaches the user, who would otherwise
    /// read a workbook that looks intact and is not.
    #[test]
    fn a_register_that_cannot_be_decoded_reaches_the_user() {
        use crate::message::{TrameCommand, TrameEvent};

        // A real styled cell first, so the register sits under the cell key the
        // reseed resolves through its own index. The reseed skips an invented
        // key before it attempts any decode, which would prove nothing.
        let mut source = TrameState::new();
        source.handle_command(TrameCommand::SetActiveCell {
            row: Pos::<Row>::new(0),
            col: Pos::<Col>::new(0),
            corner_row: Pos::<Row>::new(0),
            corner_col: Pos::<Col>::new(0),
            extra: vec![],
            kind: crate::SelectionKind::Cells,
        });
        source.handle_command(TrameCommand::SetCellStyle {
            patch: crate::StylePatch {
                bold: Some(ambre_core::Weight::Bold),
                ..Default::default()
            },
        });

        // Now overwrite that register with a blob no `StyleRecord` layout can
        // produce: a record written by a client this build does not know.
        let styles = source
            .doc
            .get_map(SheetContainer::of(SheetRoot::CellStyle, &default_sheet()).as_str());
        let LoroValue::Map(entries) = styles.get_value() else {
            panic!("the styled cell wrote a register");
        };
        let key = entries
            .keys()
            .next()
            .expect("one styled cell, one register")
            .clone();
        styles
            .insert(&key, LoroValue::Binary(vec![0xFFu8; 8].into()))
            .expect("overwrite the register");
        source.doc.commit();
        let payload = source.export_snapshot();

        let mut st = TrameState::new();
        let events = st
            .import_snapshot(&payload)
            .expect("the workbook still opens");

        assert!(
            events
                .iter()
                .any(|e| matches!(e, TrameEvent::UndecodableRecords)),
            "an unreadable register must be reported, not skipped in silence"
        );
    }

    /// The same workbook, written by this build, says nothing -- otherwise the
    /// notice is noise and the user learns to ignore it.
    #[test]
    fn a_workbook_this_build_wrote_raises_no_notice() {
        let payload = TrameState::new().export_snapshot();
        let mut st = TrameState::new();
        let events = st.import_snapshot(&payload).expect("opens");
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, crate::message::TrameEvent::UndecodableRecords))
        );
    }

    /// `SCHEMA-013`: the gate must not treat a register holding something other
    /// than a version as no register at all, which would read as version 0.
    #[test]
    fn a_register_holding_something_other_than_a_version_is_refused() {
        let doc = LoroDoc::new();
        doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
            .insert(ambre_core::schema::MetaKey::SchemaVersion.as_str(), "two")
            .expect("a register a newer client might have written");
        doc.commit();
        let bytes = Payload::new(doc.export(ExportMode::Snapshot).expect("snapshot"));
        assert!(matches!(
            gate(&bytes).expect_err("refused"),
            SchemaError::VersionUnreadable { .. }
        ));
    }

    /// The engine's refusal comes first, before the register is read. The order
    /// is the rule (`SCHEMA-014`). A payload read after a failed import shows an
    /// absent register, which reads as version 0, which the verdict calls
    /// `Older`. The migration path opens, and bytes the engine just refused are
    /// carried forward and opened. A register that is present and unreadable
    /// opens the same back door, and its own test closes it.
    #[test]
    fn bytes_the_crdt_engine_refuses_never_reach_the_version_check() {
        assert!(matches!(
            gate(&Payload::new(vec![0xFF, 0x00, 0xFF])).expect_err("refused"),
            SchemaError::PayloadRejected
        ));
    }

    #[test]
    fn bytes_the_engine_will_not_read_are_told_apart_from_a_version_refusal() {
        assert_eq!(
            gate(&Payload::new(b"not a loro snapshot".to_vec())).expect_err("rejected"),
            SchemaError::PayloadRejected
        );
    }
}
