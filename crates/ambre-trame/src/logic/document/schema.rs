// ambre-trame/src/logic/document/schema.rs
// CRDT container naming, the packed style bit-layout constants, and the
// workbook's persisted schema version. Pure (free) data and functions with no
// `TrameState` dependency; re-exported by the parent so the impl submodules
// reach it through their `use super::*`. The module is public for the version
// half alone: the container names stay `pub(crate)`.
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
use ambre_bus::{CellPos, CellRect, Col, Row};
use ambre_core::schema::{
    SCHEMA_VERSION_ABSENT, Schema, SchemaError, SchemaMigration, SchemaVerdict, migrate_schema,
    migration_peer, verdict,
};

use crate::logic::document::{AxisOrder, Uid};
use crate::logic::formula::identity::{AxisEdit, LineEdit};
use ambre_core::crdt::CrdtName as _;

pub(crate) use super::comment_keys::{ReplyKey, ThreadKey};
pub(crate) use super::floating_keys::{FloatingKey, FloatingWord, HIDDEN_SERIES};
pub(crate) use super::pivot_keys::{PartWord, PivotKey};
use super::schema_steps::{
    absolute_references_v17, clip_v8, comments_v13, currency_v11, data_tools_v15,
    document_locale_v3, edited_reply_v20, filter_views_v16, floating_v19, frozen_v7, grouping_v10,
    hidden_lines_v5, hidden_sheets_v4, line_elements_v2, links_v14, middle_base_v9, page_setup_v6,
    pivots_v21, protected_ranges_v18, quote_prefix_v12,
};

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
pub(crate) fn base_v_align(doc: &LoroDoc) -> crate::message::CellVAlign {
    let stored = doc
        .get_map(Root::Defaults.as_str())
        .get(DefaultsKey::VAlign.as_str())
        .and_then(|v| v.into_value().ok());
    match stored {
        Some(LoroValue::I64(0)) => crate::message::CellVAlign::Top,
        Some(LoroValue::I64(1)) => crate::message::CellVAlign::Middle,
        _ => crate::message::CellVAlign::Bottom,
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
        /// The comment threads of the sheet (`trame-cell-comments`): one
        /// map per thread under its minted id, keyed by [`ThreadKey`]. The
        /// anchor is the cell key, so a thread follows its cell through a
        /// sort and a move (`TRAME-FEAT-051`). Absence is no comment.
        Comments = "comments",
        /// The link of each cell (`trame-cell-links`): `{"{row_element}:{col_element}"
        /// -> the address, a String}`. Apart from the cell map, so the text
        /// and the address of a cell change apart. Keyed by the cell key, so
        /// a link follows its cell through a sort. Absence is no link.
        Links = "links",
        /// The data validations of the sheet (`trame-cell-editing`): one
        /// register per rule, keyed by its top-left cell key. The value is
        /// the extent, the predicate, what a failure does and the message,
        /// postcard-encoded whole, so a rule converges as one LWW unit.
        Validations = "validations",
        /// The conditional formats of the sheet (`trame-cell-styles`): one
        /// register per rule, keyed by its minted id. The value holds the
        /// top-left cell key, the extent, the priority, the predicate and the
        /// style. It is postcard-encoded whole: a rule converges as one unit.
        CondFormats = "cond_formats",
        /// The saved filter views of the sheet (`trame-shared-filter`): one
        /// register per view, keyed by its minted id. The value is a
        /// [`FilterViewRecord`], postcard-encoded whole, so a view converges
        /// as one unit. Which view a user has open is never stored
        /// (`TRAME-FEAT-014`).
        FilterViews = "filter_views",
        /// The protections of the sheet (`trame-cell-editing`): one register
        /// per protection, keyed by its minted id. The value is the range,
        /// named by its lines, the author, the users allowed beside them and
        /// the reason. It is postcard-encoded whole, so a protection
        /// converges as one unit.
        Protections = "protections",
        /// The objects that float over the cells, charts and pictures: one
        /// map per object under its minted id, keyed by [`FloatingKey`].
        /// Absence is no object.
        Floating = "floating",
        /// The pivot tables of the sheet: one map per table under its minted
        /// id, keyed by [`PivotKey`]. It holds the settings and no figure.
        /// Absence is no table.
        Pivots = "pivots",
    }
}

/// The root name of one sheet's container of the family `root`, as
/// `cells_{sheet}`. The one place the two halves are joined.
///
/// A sheet id is text a peer writes, and Loro refuses a root name that holds
/// `/` or `\0`. So the name escapes both, and the `%` of the escape, as `%2F`,
/// `%00` and `%25`. A minted id holds none of them, so its name is as before
/// (`TRAME-343`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct SheetContainer(String);

impl SheetContainer {
    /// The container of the family `root` that belongs to `sheet`.
    #[must_use]
    pub(crate) fn of(root: SheetRoot, sheet: &Id<Sheet>) -> Self {
        let mut name = format!("{}_", root.as_str());
        for c in sheet.as_str().chars() {
            match c {
                '%' => name.push_str("%25"),
                '/' => name.push_str("%2F"),
                '\0' => name.push_str("%00"),
                c => name.push(c),
            }
        }
        Self(name)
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
            .map(|(root, sheet)| (root, Id::<Sheet>::from_text(unescape(sheet))))
    }
}

/// The sheet id a root name escapes as [`SheetContainer::of`] does. A `%` that
/// starts no escape stays as it is.
fn unescape(sheet: &str) -> String {
    let mut out = String::with_capacity(sheet.len());
    let mut rest = sheet;
    while let Some(at) = rest.find('%') {
        let (before, from) = rest.split_at(at);
        out.push_str(before);
        let (c, skip) = match from.get(..3) {
            Some("%25") => ('%', 3),
            Some("%2F") => ('/', 3),
            Some("%00") => ('\0', 3),
            _ => ('%', 1),
        };
        out.push(c);
        rest = from.get(skip..).unwrap_or("");
    }
    out.push_str(rest);
    out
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

/// One saved filter view (`trame-shared-filter`), postcard-encoded whole
/// under its id in `filter_views_{sheet}`. Its column is named by identity,
/// so the view follows an insert or a sort, as the shared filter does.
#[derive(Serialize, Deserialize)]
pub(crate) struct FilterViewRecord {
    /// The name its author gave it.
    pub name: String,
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

    /// The lines the grid shows on this axis.
    const GRID: Len<Self>;

    /// The lines one write adds at most (`TRAME-089`, `TRAME-376`).
    const MATERIALIZE: Len<Self>;

    /// The structural edit `edit`, tagged with its axis.
    fn edit(edit: LineEdit<Self>) -> AxisEdit;

    /// The first and the last line `rect` covers on this axis.
    fn bounds(rect: CellRect) -> (Pos<Self>, Pos<Self>);

    /// `rect` from the line `first` through the line `last` on this axis.
    fn over(rect: CellRect, first: Pos<Self>, last: Pos<Self>) -> CellRect;
}

impl SheetLine for Row {
    const AXIS: Axis = Axis::Row;
    const GRID: Len<Self> = crate::TOTAL_ROWS;
    const MATERIALIZE: Len<Self> = MATERIALIZE_ROWS;

    fn edit(edit: LineEdit<Self>) -> AxisEdit {
        AxisEdit::Rows(edit)
    }
    fn bounds(rect: CellRect) -> (Pos<Self>, Pos<Self>) {
        (rect.top_left.row, rect.bottom_right.row)
    }
    fn over(rect: CellRect, first: Pos<Self>, last: Pos<Self>) -> CellRect {
        CellRect::spanning(
            CellPos::new(first, rect.top_left.col),
            CellPos::new(last, rect.bottom_right.col),
        )
    }
}

impl SheetLine for Col {
    const AXIS: Axis = Axis::Col;
    const GRID: Len<Self> = crate::TOTAL_COLS;
    const MATERIALIZE: Len<Self> = MATERIALIZE_COLS;

    fn edit(edit: LineEdit<Self>) -> AxisEdit {
        AxisEdit::Cols(edit)
    }
    fn bounds(rect: CellRect) -> (Pos<Self>, Pos<Self>) {
        (rect.top_left.col, rect.bottom_right.col)
    }
    fn over(rect: CellRect, first: Pos<Self>, last: Pos<Self>) -> CellRect {
        CellRect::spanning(
            CellPos::new(rect.top_left.row, first),
            CellPos::new(rect.bottom_right.row, last),
        )
    }
}

// -----------------------------------------------------------------------------
// The persisted schema version (`ambre-spec-schema-version.md`)
// -----------------------------------------------------------------------------

/// The schema version this build writes into every workbook it creates
/// (`SCHEMA-004`).
///
/// Raising it is not a decision about this constant. It is a layout change to a
/// persisted record, and that obliges a `MIGRATIONS` row which carries an
/// existing workbook across it (`SCHEMA-009`).
pub const SCHEMA_VERSION: Version<Schema> = Version::new(21);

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
    SchemaMigration {
        from: Version::new(10),
        to: Version::new(11),
        apply: currency_v11,
    },
    SchemaMigration {
        from: Version::new(11),
        to: Version::new(12),
        apply: quote_prefix_v12,
    },
    SchemaMigration {
        from: Version::new(12),
        to: Version::new(13),
        apply: comments_v13,
    },
    SchemaMigration {
        from: Version::new(13),
        to: Version::new(14),
        apply: links_v14,
    },
    SchemaMigration {
        from: Version::new(14),
        to: Version::new(15),
        apply: data_tools_v15,
    },
    SchemaMigration {
        from: Version::new(15),
        to: Version::new(16),
        apply: filter_views_v16,
    },
    SchemaMigration {
        from: Version::new(16),
        to: Version::new(17),
        apply: absolute_references_v17,
    },
    SchemaMigration {
        from: Version::new(17),
        to: Version::new(18),
        apply: protected_ranges_v18,
    },
    SchemaMigration {
        from: Version::new(18),
        to: Version::new(19),
        apply: floating_v19,
    },
    SchemaMigration {
        from: Version::new(19),
        to: Version::new(20),
        apply: edited_reply_v20,
    },
    SchemaMigration {
        from: Version::new(20),
        to: Version::new(21),
        apply: pivots_v21,
    },
];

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

/// The unit tests of the schema module.
#[cfg(test)]
#[path = "schema_tests.rs"]
mod tests;
