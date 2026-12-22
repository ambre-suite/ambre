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
use ambre_bus::{CellRect, Col, Row};
use ambre_core::schema::{
    SCHEMA_VERSION_ABSENT, Schema, SchemaError, SchemaMigration, SchemaVerdict, migrate_schema,
    migration_peer, verdict,
};

use crate::logic::document::{AxisOrder, Uid};
use crate::logic::formula::identity::{AxisEdit, LineEdit};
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
        /// The comment threads of the sheet (`trame-cell-comments`): one
        /// map per thread under its minted id, keyed by [`ThreadKey`]. The
        /// anchor is the cell key, so a thread follows its cell through a
        /// sort and a move (`TRAME-FEAT-075`). Absence is no comment.
        Comments = "comments",
        /// The link of each cell (`trame-cell-links`): `{"{row_element}:{col_element}"
        /// -> the address, a String}`. Apart from the cell map, so the text
        /// and the address of a cell change apart. Keyed by the cell key, so
        /// a link follows its cell through a sort. Absence is no link.
        Links = "links",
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
    /// The keys of one thread map of `comments_{sheet}`
    /// (`trame-cell-comments`).
    pub(crate) enum ThreadKey: FieldKey {
        /// The cell key the thread sits on, a String.
        Anchor = "anchor",
        /// Whether the thread is resolved, a `bool`.
        Resolved = "resolved",
        /// The replies, a list of maps keyed by [`ReplyKey`].
        Replies = "replies",
    }
}

ambre_core::crdt_names! {
    /// The keys of one reply map, the four fields a Prose reply holds
    /// beside its id (`TRAME-FEAT-077`).
    pub(crate) enum ReplyKey: FieldKey {
        /// The display name of the writer, or the name an imported file
        /// gave. Shown, and never trusted.
        Author = "author",
        /// The `Id<User>` of the writer, read only where every write binds
        /// to it (`TRAME-FEAT-078`).
        User = "user_id",
        /// The writer's clock, an `i64`.
        Created = "created_at",
        /// The body, a text container.
        Text = "text",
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
/// persisted record, and that obliges a `MIGRATIONS` row which carries an
/// existing workbook across it (`SCHEMA-009`).
pub const SCHEMA_VERSION: Version<Schema> = Version::new(14);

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
];

/// Version 13 to 14: each sheet may hold the links of its cells in
/// `links_{sheet}` (`ambre-spec-trame-schema.md section 7`).
///
/// The step rewrites nothing but the register. No version-13 workbook holds a
/// stored link, and an absent map holds none (`TRAME-374`). A peer of version
/// 13 would drop each link on its next export: the raised version keeps such
/// a peer from opening the workbook (`TRAME-375`).
fn links_v14(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 12 to 13: each sheet may hold comment threads in
/// `comments_{sheet}` (`ambre-spec-trame-schema.md section 7`).
///
/// The step rewrites nothing but the register. No version-12 workbook holds a
/// comment, and an absent map holds none (`TRAME-370`). A peer of version 12
/// would drop each thread on its next export: the raised version keeps such a
/// peer from opening the workbook (`TRAME-371`).
fn comments_v13(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 11 to 12: a plain text that opens with the quote prefix reads as
/// the text after it (`TRAME-IO-110`).
///
/// A version-11 text that opened with an apostrophe showed it. The step writes
/// a second one before it, so each cell shows what it showed. A formula, a
/// verbatim Excel formula and every other text keep their bytes. A peer of
/// version 11 would show the prefix: the raised version keeps such a peer from
/// opening the workbook.
fn quote_prefix_v12(doc: &LoroDoc) -> Result<(), String> {
    let LoroValue::Map(sheets) = doc.get_map(Root::Sheets.as_str()).get_value() else {
        return Err("the sheets root is no map".to_owned());
    };
    for sheet in sheets.keys() {
        let cells = doc.get_map(
            SheetContainer::of(SheetRoot::Cells, &Id::<Sheet>::from_text(sheet.clone())).as_str(),
        );
        let LoroValue::Map(held) = cells.get_value() else {
            continue;
        };
        for (key, value) in held.iter() {
            if let LoroValue::String(text) = value
                && text.starts_with(ambre_xlsx::book::QUOTE_PREFIX)
            {
                cells
                    .insert(
                        key,
                        format!("{}{}", ambre_xlsx::book::QUOTE_PREFIX, text.as_str()),
                    )
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 10 to 11: a cell style may keep the code of its currency, its
/// last field (`TRAME-338`).
///
/// The step rewrites nothing but the register. A version-10 record reads
/// with no code, and shows the currency of the workbook's locale
/// (`TRAME-339`). A peer of version 10 would show that currency on every
/// cell. The raised version keeps such a peer from opening the workbook
/// (`TRAME-340`).
fn currency_v11(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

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

/// The unit tests of the schema module.
#[cfg(test)]
#[path = "schema_tests.rs"]
mod tests;
