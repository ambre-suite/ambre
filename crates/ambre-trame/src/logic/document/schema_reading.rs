//! The schema reading belt: what each stored value means, frozen per
//! `SCHEMA_VERSION` (`SCHEMA-017`).
//!
//! The shape belt freezes the keys and the types. A width stored in pixels and
//! read in points keeps both, so the shape stays green while every older
//! workbook is read wrong. This belt freezes the other half: one line per
//! stored value, carrying the value as stored and what this build reads it as.
//!
//! **Two columns, two drifts.** A line reads `path = stored => reading`. A
//! second workbook that opened the first one's snapshot takes the reading,
//! through the readers the view uses. A reader that moves its
//! unit moves the reading. A writer and a reader that move together leave the
//! reading alone and move the stored value. Either way the frozen text turns
//! red under an unchanged `SCHEMA_VERSION`.
//!
//! **Absolute units.** A reading names its unit. A width is in px, a font size
//! in pt, a colour is `#rrggbb`, a position a one-based row and column. A
//! position resolves the stable id the key carries, so the line says which
//! cell it is about.
//!
//! **What holds the freeze honest.** A stored value no reader resolves fails
//! [`every_stored_value_has_a_reading`], and a declared key the scenario does
//! not reach fails [`every_declared_key_has_a_reading`]. The scenario is the
//! shape belt's, so the two belts read the same workbook. Its values are frozen
//! here, so a command added to it lands with a raised version, like a new key.

use ambre_core::Rgb;
use ambre_core::crdt::CrdtName;
use ambre_core::id::{Id, Sheet};
use ambre_core::index::Pos;
use std::collections::BTreeSet;

use crate::message::{BorderPen, CellStyle, TrameCommand};
use ambre_core::schema::verdict;
use loro::{ExportMode, LoroValue};

use super::schema_shape::{
    ANY, canonical_root, declared_keys, declared_sheet_prefixes, key_segment,
    keys_are_schema_words, section_of, workbook_of_every_key,
};
use crate::logic::TrameState;
use crate::logic::document::Uid;
use crate::logic::document::schema::{
    FilterKey, FloatingKey, FrozenKey, PageSetupKey, Root, SCHEMA_VERSION, SheetContainer,
    SheetRoot,
};
use crate::logic::formula::types::NameTarget;
use crate::{CellPos, Col};
use ambre_core::Flag as _;

/// The frozen readings, one section per `SCHEMA_VERSION`.
const FROZEN: &str = include_str!("../../../schema/readings.txt");

/// One stored value: the root it sits under, the keys down to it, and the value.
struct Stored {
    root: String,
    keys: Vec<String>,
    value: LoroValue,
}

/// Every stored value of a workbook, maps walked to their leaves and lists
/// read item by item.
fn stored_values(value: &LoroValue) -> Vec<Stored> {
    let mut found = Vec::new();
    let LoroValue::Map(roots) = value else {
        return found;
    };
    for (root, value) in roots.iter() {
        walk(root, Vec::new(), value, &mut found);
    }
    found
}

fn walk(root: &str, keys: Vec<String>, value: &LoroValue, found: &mut Vec<Stored>) {
    match value {
        LoroValue::Map(entries) => {
            for (key, child) in entries.iter() {
                let mut below = keys.clone();
                below.push(key.clone());
                walk(root, below, child, found);
            }
        }
        LoroValue::List(items) => {
            for (at, item) in items.iter().enumerate() {
                let mut below = keys.clone();
                below.push(at.to_string());
                walk(root, below, item, found);
            }
        }
        _ => found.push(Stored {
            root: root.to_owned(),
            keys,
            value: value.clone(),
        }),
    }
}

/// A stored value in the one spelling the freeze uses.
fn stored_text(value: &LoroValue) -> String {
    match value {
        LoroValue::String(text) => format!("{:?}", text.as_str()),
        LoroValue::Binary(bytes) => bytes.iter().map(|b| format!("{b:02x}")).collect(),
        LoroValue::Double(n) => n.to_string(),
        LoroValue::I64(n) => n.to_string(),
        LoroValue::Bool(b) => b.to_string(),
        other => format!("{other:?}"),
    }
}

/// The path a value is frozen under: dictionary keys and list positions
/// collapse to [`ANY`], as in the shape, and the reading names the entry.
fn frozen_path(stored: &Stored) -> String {
    let root = canonical_root(&stored.root);
    let mut path = root.clone();
    let mut schema_words = keys_are_schema_words(&root);
    for key in &stored.keys {
        let segment = if schema_words {
            key_segment(key)
        } else {
            ANY.to_owned()
        };
        path.push('/');
        path.push_str(&segment);
        schema_words = true;
    }
    path
}

/// A one-based cell position, the spelling every reading uses.
fn cell(at: CellPos) -> String {
    format!("R{}C{}", ordinal(at.row.get()), ordinal(at.col.get()))
}

/// The one-based ordinal of the zero-based position `pos`.
fn ordinal(pos: u32) -> u32 {
    pos.saturating_add(1)
}

/// A packed `0xRRGGBB` colour.
fn colour(rgb: Rgb) -> String {
    format!("#{:06x}", rgb.bits())
}

/// A number format, spelled as its derived `Debug` once printed it. The type
/// now prints a custom pattern by its length, and the frozen reading keeps the
/// pattern itself.
fn format_reading(format: &crate::message::CellFormat) -> String {
    match format {
        crate::message::CellFormat::Custom(pattern) => format!("Custom({:?})", pattern.as_str()),
        other => format!("{other:?}"),
    }
}

/// A filter, spelled as its derived `Debug` once printed it, for the reason
/// [`format_reading`] gives.
fn filter_reading(kind: &crate::message::FilterKind) -> String {
    match kind {
        crate::message::FilterKind::Values(values) => format!("Values({values:?})"),
        crate::message::FilterKind::Condition { op, value } => {
            format!("Condition {{ op: {op:?}, value: {:?} }}", value.as_str())
        }
    }
}

/// What a resolved style sets, field by field, each in its unit.
///
/// The record is destructured whole: a field added to it fails to compile here
/// until its reading is written.
fn style_reading(bold: bool, italic: bool, style: &CellStyle) -> String {
    let CellStyle {
        underline,
        strikethrough,
        h_align,
        v_align,
        wrap,
        fg,
        bg,
        font,
        size,
        format,
        decimals,
        borders,
        grouping,
        currency,
    } = style;
    let mut parts = Vec::new();
    for (set, name) in [
        (bold, "bold"),
        (italic, "italic"),
        (underline.as_bool(), "underlined"),
        (strikethrough.as_bool(), "struck"),
        (*wrap == ambre_core::Wrapping::Wrap, "wrapped"),
        (*wrap == ambre_core::Wrapping::Clip, "clipped"),
    ] {
        if set {
            parts.push(name.to_owned());
        }
    }
    parts.push(format!("aligned {h_align:?} {v_align:?}"));
    if let Some(rgb) = fg {
        parts.push(format!("text {}", colour(*rgb)));
    }
    if let Some(rgb) = bg {
        parts.push(format!("fill {}", colour(*rgb)));
    }
    if let Some(font) = font {
        parts.push(format!("font {:?}", font.label()));
    }
    if let Some(size) = size {
        parts.push(format!("{size} pt"));
    }
    parts.push(format!("format {}", format_reading(format)));
    if let Some(decimals) = decimals {
        parts.push(format!("{decimals} decimals"));
    }
    if let Some(grouping) = grouping {
        parts.push(format!("{grouping:?}"));
    }
    if let Some(code) = currency {
        parts.push(format!("currency {}", code.as_str()));
    }
    for (edge, border) in [
        ("top", borders.top),
        ("right", borders.right),
        ("bottom", borders.bottom),
        ("left", borders.left),
    ] {
        if let Some(BorderPen { line, colour: ink }) = border {
            let shade = ink.map_or_else(|| "grid".to_owned(), colour);
            parts.push(format!("{edge} {line:?} {shade}"));
        }
    }
    parts.join(", ")
}

/// A name's target, as the formula engine resolved it.
fn target_reading(target: &NameTarget) -> String {
    match target {
        NameTarget::Cell(at) => format!(
            "sheet {} {}",
            at.sheet.number(),
            cell(CellPos::new(at.row, at.col))
        ),
        NameTarget::Range(range) => format!(
            "sheet {} {}:{}",
            range.sheet.number(),
            cell(CellPos::new(range.row_start, range.col_start)),
            cell(CellPos::new(range.row_end, range.col_end))
        ),
        NameTarget::Broken => "#REF!".to_owned(),
    }
}

/// What `reader` reads a stored value as, or `None` when no reader of this
/// build resolves it.
fn reading(reader: &TrameState, stored: &Stored) -> Option<String> {
    let key = stored.keys.first().map(String::as_str)?;
    if let Some((root, sheet)) = SheetContainer::parse(&stored.root) {
        return sheet_reading(reader, stored, key, root, &sheet);
    }
    match Root::parse(&stored.root)? {
        Root::Meta if key == ambre_core::schema::MetaKey::SchemaVersion.as_str() => {
            let LoroValue::I64(n) = stored.value else {
                return None;
            };
            let version =
                ambre_core::Version::<ambre_core::schema::Schema>::new(u32::try_from(n).ok()?);
            Some(format!(
                "version {version}, {:?}",
                verdict(version, SCHEMA_VERSION)
            ))
        }
        Root::Meta if key == ambre_core::schema::MetaKey::Locale.as_str() => {
            let LoroValue::String(tag) = &stored.value else {
                return None;
            };
            let locale = ambre_client_core::DocumentLocale::from_register(Some(tag.as_str()));
            Some(format!("in {:?}", locale.as_str()?))
        }
        Root::Sheets => {
            let tab = reader
                .sheet_order_ids()
                .iter()
                .position(|id| id.as_str() == key)?;
            let name = reader
                .sheet_names()
                .remove(&Id::<Sheet>::from_text(key.to_owned()))?;
            Some(format!("tab {} named {:?}", tab + 1, name.as_str()))
        }
        Root::SheetOrder => {
            let LoroValue::String(id) = &stored.value else {
                return None;
            };
            let tab = reader
                .sheet_order_ids()
                .iter()
                .position(|at| at.as_str() == id.as_str())?;
            Some(format!("tab {}", tab + 1))
        }
        Root::NamedRanges => Some(format!(
            "{key} names {}",
            target_reading(
                reader
                    .named
                    .get(&ambre_core::Validated::<crate::DefinedName>::parse(key).ok()?)?
            )
        )),
        Root::HiddenSheets => {
            let name = reader
                .sheet_names()
                .remove(&Id::<Sheet>::from_text(key.to_owned()))?;
            Some(format!("sheet {:?} hidden", name.as_str()))
        }
        Root::Defaults if key == super::schema::DefaultsKey::VAlign.as_str() => Some(format!(
            "a cell with no stored alignment aligned {:?}",
            reader.style_base.v_align
        )),
        Root::Meta | Root::Defaults => None,
    }
}

/// The reading of one key of an object that floats over the cells.
fn floating_reading(reader: &TrameState, stored: &Stored, sheet: &Id<Sheet>) -> Option<String> {
    let [id, key, rest @ ..] = stored.keys.as_slice() else {
        return None;
    };
    let (_, record) = reader
        .floating_records(sheet)
        .into_iter()
        .find(|(held, _)| held.as_str() == id)?;
    let chart = record.chart.as_deref()?;
    let value = match &stored.value {
        LoroValue::String(text) => Some(ambre_chart::Stored::Text(text.to_string())),
        LoroValue::Double(number) => Some(ambre_chart::Stored::Number(*number)),
        _ => None,
    };
    if let Some(key) = ambre_chart::ChartKey::parse(key) {
        return Some(format!(
            "{:?}",
            ambre_chart::ChartSetting::read(key, &value?)?
        ));
    }
    Some(match FloatingKey::parse(key)? {
        FloatingKey::Kind => "a chart".to_owned(),
        FloatingKey::Anchor => {
            let corner = record.corner?;
            let at = corner.cell.place(&reader.index)?.top_left;
            let (inset, point) = (corner.inset, corner.at);
            format!(
                "{} and {} x {} px inside, at {} x {} px of the sheet",
                cell(at),
                inset.x.get(),
                inset.y.get(),
                point.x.get(),
                point.y.get()
            )
        }
        FloatingKey::Size => {
            let size = record.size?;
            format!("{} x {} px", size.width.get(), size.height.get())
        }
        FloatingKey::Tie => format!("{:?}", record.tie),
        FloatingKey::Stack => format!("stands at {}", record.stack),
        FloatingKey::Description => format!("described as {:?}", record.description),
        FloatingKey::Range => {
            let range = chart.range.as_ref()?.place(&reader.index)?;
            format!(
                "reads {}:{}",
                cell(range.top_left),
                cell(range.bottom_right)
            )
        }
        FloatingKey::SeriesIn => format!("a series in {:?}", chart.series_in),
        FloatingKey::SeriesNames => format!("the series hold {:?}", chart.heads.series),
        FloatingKey::PlaceNames => format!("the places hold {:?}", chart.heads.places),
        FloatingKey::SeriesOrder => {
            let row = |uid: &Uid| reader.index.row_pos(uid).map(|row| ordinal(row.get()));
            format!(
                "the rows {:?}",
                chart.order.iter().filter_map(row).collect::<Vec<_>>()
            )
        }
        FloatingKey::Solid => format!("{:?}", chart.solid?),
        FloatingKey::Series => {
            let (line, setting) = rest.first()?.split_once('/')?;
            let uid = Uid::parse(line)?;
            let row = ordinal(reader.index.row_pos(&uid)?.get());
            let held = chart.lines.get(&uid)?;
            match ambre_chart::SeriesKey::parse(setting) {
                Some(key) => format!(
                    "row {row} draws {:?}",
                    ambre_chart::SeriesSetting::read(key, &value?)?
                ),
                None => format!("row {row} is {:?}", held.shown),
            }
        }
    })
}

/// The reading of a value under a per-sheet container of the active sheet.
fn sheet_reading(
    reader: &TrameState,
    stored: &Stored,
    key: &str,
    root: SheetRoot,
    sheet: &Id<Sheet>,
) -> Option<String> {
    // The derived caches follow the active sheet only, and the scenario writes
    // nothing per sheet elsewhere. A value on another sheet has no reading,
    // and the coverage test names it.
    if *sheet != reader.active_sheet {
        return None;
    }
    let index = &reader.index;
    let uid = || Uid::parse(key);
    let at = || index.place(key).map(|(at, _)| at);
    // A line element: a bare minted uid, or a derived uid and its element.
    let element_line = || match &stored.value {
        LoroValue::String(value) => crate::logic::document::Element::parse(value).map(|e| e.uid),
        _ => None,
    };
    match root {
        SheetRoot::Cells if at().is_none() && index.conceals(key) => {
            Some("a hidden line holds it".to_owned())
        }
        SheetRoot::Cells => {
            let place = at()?;
            let shown = reader.displayed_text(place, &reader.shown_forms());
            Some(format!("{} shows {shown:?}", cell(place)))
        }
        SheetRoot::CellStyle => {
            let place = at()?;
            let style = reader.styles.get(&place).cloned().unwrap_or_default();
            let read = style_reading(
                reader.bold.contains(&place),
                reader.italic.contains(&place),
                &style,
            );
            Some(format!("{} {read}", cell(place)))
        }
        SheetRoot::ColWidths | SheetRoot::RowHeights | SheetRoot::FilterHidden
            if uid().is_some_and(|uid| {
                index.row_pos(&uid).is_none()
                    && index.col_pos(&uid).is_none()
                    && index.hides_uid(&uid)
            }) =>
        {
            Some("a hidden line".to_owned())
        }
        SheetRoot::ColWidths => {
            let col = index.col_pos(&uid()?)?;
            Some(format!(
                "column {} is {} px wide",
                ordinal(col.get()),
                reader.col_width(col).get()
            ))
        }
        SheetRoot::RowHeights => {
            let row = index.row_pos(&uid()?)?;
            Some(format!(
                "row {} is {} px tall",
                ordinal(row.get()),
                reader.row_height(row).get()
            ))
        }
        SheetRoot::Rows | SheetRoot::Cols
            if element_line().is_some_and(|uid| {
                index.row_pos(&uid).is_none()
                    && index.col_pos(&uid).is_none()
                    && index.hides_uid(&uid)
            }) =>
        {
            Some("a hidden line".to_owned())
        }
        SheetRoot::Cols => Some(format!(
            "column {}",
            ordinal(index.col_pos(&element_line()?)?.get())
        )),
        SheetRoot::Rows => Some(format!(
            "row {}",
            ordinal(index.row_pos(&element_line()?)?.get())
        )),
        SheetRoot::LineHidden => {
            let key = crate::logic::document::HidingKey::parse(key)?;
            let LoroValue::Binary(bytes) = &stored.value else {
                return None;
            };
            let hidden = crate::logic::document::parse_register(bytes)?;
            Some(format!(
                "session {:016x} hides {} lines, none shown",
                key.peer().get(),
                hidden
                    .iter()
                    .filter(|e| index.row_pos(&e.uid).is_none() && index.col_pos(&e.uid).is_none())
                    .count()
            ))
        }
        SheetRoot::LineGen => crate::logic::document::generation_owner(index, key),
        SheetRoot::Links => {
            let place = at()?;
            let link = reader.cell_link(place)?;
            Some(format!("{} links to {:?}", cell(place), link.as_str()))
        }
        SheetRoot::Merges => {
            let master = at()?;
            let end = reader.merges.get(&master)?;
            Some(format!("{}:{} merged", cell(master), cell(*end)))
        }
        SheetRoot::Filters if FilterKey::parse(key) == Some(FilterKey::Active) => {
            let (col, kind) = reader.load_active_filter()?;
            Some(format!(
                "column {} keeps {}",
                ordinal(index.col_pos(&col)?.get()),
                filter_reading(&kind)
            ))
        }
        SheetRoot::FilterHidden => {
            let row = index.row_pos(&uid()?)?;
            let shown = if reader.hidden_rows.contains(&row) {
                "hidden"
            } else {
                "shown"
            };
            Some(format!("row {} {shown}", ordinal(row.get())))
        }
        SheetRoot::PageSetup => {
            let setup = reader.page_setup(sheet);
            let paper = setup.sheet();
            let m = setup.margins;
            match PageSetupKey::parse(key)? {
                PageSetupKey::Paper | PageSetupKey::Orientation => Some(format!(
                    "the page is {} x {} mm",
                    paper.width.get(),
                    paper.height.get()
                )),
                PageSetupKey::MarginTop => Some(format!("top margin {} mm", m.top.get())),
                PageSetupKey::MarginRight => Some(format!("right margin {} mm", m.right.get())),
                PageSetupKey::MarginBottom => Some(format!("bottom margin {} mm", m.bottom.get())),
                PageSetupKey::MarginLeft => Some(format!("left margin {} mm", m.left.get())),
            }
        }
        SheetRoot::Comments => comment_reading(reader, stored, sheet),
        SheetRoot::Validations => {
            let rule = reader.validation_at(sheet, index, key)?;
            let admits = match &rule.kind {
                crate::message::ValidationKind::List(values) => {
                    format!("one of {}", values.join(", "))
                }
                kind => format!("{kind:?}"),
            };
            Some(format!(
                "{}:{} admits {admits}, else {:?}",
                cell(rule.rect.top_left),
                cell(rule.rect.bottom_right),
                rule.on_invalid
            ))
        }
        SheetRoot::CondFormats => {
            let rule = reader
                .cond_formats_of(sheet, index)
                .into_iter()
                .find(|rule| rule.id.as_str() == key)?;
            Some(format!(
                "{}:{} at priority {} draws {:?} on {:?}",
                cell(rule.rect.top_left),
                cell(rule.rect.bottom_right),
                rule.priority.get(),
                rule.style,
                rule.rule
            ))
        }
        SheetRoot::Floating => floating_reading(reader, stored, sheet),
        SheetRoot::Protections => {
            let held = reader
                .protections_of(sheet, index)
                .into_iter()
                .find(|held| held.id.as_str() == key)?;
            Some(format!(
                "{}:{} is held by {:?}, with {:?} beside, for {:?}",
                cell(held.rect.top_left),
                cell(held.rect.bottom_right),
                held.author,
                held.terms.allowed,
                held.terms.description
            ))
        }
        SheetRoot::FilterViews => {
            let (name, col, kind) = reader.saved_view_reading(sheet, key)?;
            Some(format!(
                "view {name:?} keeps column {} where {kind:?}",
                ordinal(col.get())
            ))
        }
        SheetRoot::Frozen => {
            let pane = reader.frozen_pane(sheet);
            match FrozenKey::parse(key)? {
                FrozenKey::Rows => Some(format!("{} rows frozen", pane.rows.get())),
                FrozenKey::Cols => Some(format!("{} columns frozen", pane.cols.get())),
            }
        }
        _ => None,
    }
}

/// The reading of a value of a comment thread, as the thread list the panel
/// shows reads it (`trame-cell-comments`). A reply reads only once it binds to
/// the user it names (`TRAME-FEAT-054`).
fn comment_reading(reader: &TrameState, stored: &Stored, sheet: &Id<Sheet>) -> Option<String> {
    use super::schema::{ReplyKey, ThreadKey};
    use ambre_core::StoredAsI64 as _;
    let (id, below) = stored.keys.split_first()?;
    let thread = reader
        .threads_of(sheet, &reader.index)
        .into_iter()
        .find(|thread| thread.id.as_str() == id.as_str())?;
    match below {
        [field] => match ThreadKey::parse(field)? {
            ThreadKey::Anchor => Some(match thread.at {
                Some(at) => format!("a thread on {}", cell(at)),
                None => "a thread without a cell".to_owned(),
            }),
            ThreadKey::Resolved => Some(format!("the thread is {:?}", thread.state)),
            ThreadKey::Replies => None,
        },
        [list, at, field] if ThreadKey::parse(list)? == ThreadKey::Replies => {
            let at: usize = at.parse().ok()?;
            let reply = thread.replies.get(at)?;
            let n = at.saturating_add(1);
            Some(match ReplyKey::parse(field)? {
                ReplyKey::Author => format!(
                    "reply {n} signed {:?}",
                    reply.author.as_ref().map(|name| name.as_str())?
                ),
                ReplyKey::User => format!("reply {n} by user {}", reply.user),
                ReplyKey::Created => {
                    format!(
                        "reply {n} written at {} ms",
                        reply.created_at.to_i64_saturating()
                    )
                }
                ReplyKey::Text => format!("reply {n} reads {:?}", reply.text),
            })
        }
        _ => None,
    }
}

/// A workbook opened from `state`'s snapshot, through the full-state read
/// every reload takes.
fn reopened(state: &TrameState) -> TrameState {
    let snapshot = state
        .doc
        .export(ExportMode::Snapshot)
        .expect("a workbook exports its snapshot");
    let mut reader = TrameState::with_peer(ambre_core::PeerId::new(2));
    // The scenario writes as peer 1 under one user, whom the Logic thread
    // resolves from the peer registry before the import (`AUTHOR-039`).
    reader.admit_signer(
        ambre_core::PeerId::new(1),
        Some(ambre_core::id::Id::<ambre_core::id::User>::from_bytes(
            [1; 16],
        )),
        ambre_core::FixedBytes::<ambre_core::SessionNonce>::from_array([0; 16]),
    );
    reader
        .import_snapshot(&ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            snapshot.to_vec(),
        ))
        .expect("a workbook this build wrote reopens");
    reader
}

/// A workbook's readings, as one reader reads them.
#[derive(Default)]
struct Readings {
    /// The lines the freeze holds.
    lines: BTreeSet<String>,
    /// The stored values no reader resolved.
    unread: Vec<String>,
    /// The roots and the keys above a resolved value, which the coverage
    /// assertion answers from.
    keys: BTreeSet<String>,
}

/// The readings of a workbook as `reader` reads it.
fn readings_of(state: &TrameState, reader: &TrameState) -> Readings {
    let mut readings = Readings::default();
    for stored in stored_values(&state.doc.get_deep_value()) {
        let path = frozen_path(&stored);
        let value = stored_text(&stored.value);
        match reading(reader, &stored) {
            Some(read) => {
                readings.lines.insert(format!("{path} = {value} => {read}"));
                readings.keys.insert(canonical_root(&stored.root));
                readings.keys.insert(stored.root.clone());
                readings.keys.extend(stored.keys.iter().cloned());
                let settings = stored.keys.iter().filter_map(|key| key.split_once('/'));
                readings
                    .keys
                    .extend(settings.map(|(_, setting)| setting.to_owned()));
            }
            None => readings.unread.push(format!("{path} = {value}")),
        }
    }
    readings
}

fn render(lines: &BTreeSet<String>) -> String {
    lines.iter().map(|line| format!("{line}\n")).collect()
}

#[test]
fn the_reading_a_build_makes_is_the_reading_frozen_for_its_version() {
    let state = workbook_of_every_key();
    let written = render(&readings_of(&state, &reopened(&state)).lines);
    let Some(frozen) = section_of(FROZEN, SCHEMA_VERSION) else {
        panic!(
            "`schema/readings.txt` carries no `== v{SCHEMA_VERSION}` section. \
             The version rose without a freeze; add the section below:\n{written}"
        );
    };
    assert_eq!(
        written, frozen,
        "what this build stores or reads is not what was frozen for \
         SCHEMA_VERSION {SCHEMA_VERSION}. A value moved its unit or its \
         meaning, and every workbook written before reads wrong. Raise \
         SCHEMA_VERSION and freeze the new reading as its own section \
         (`SCHEMA-017`)."
    );
}

#[test]
fn every_stored_value_has_a_reading() {
    let state = workbook_of_every_key();
    let unread = readings_of(&state, &reopened(&state)).unread;
    assert!(
        unread.is_empty(),
        "no reader of this build resolves these stored values, so the freeze \
         holds nothing of what they mean. Write their reading in \
         `schema_reading.rs`:\n{}",
        unread.join("\n")
    );
}

#[test]
fn every_declared_key_has_a_reading() {
    let state = workbook_of_every_key();
    let keys = readings_of(&state, &reopened(&state)).keys;
    for key in declared_keys() {
        assert!(
            keys.contains(&key),
            "`{key}` is declared as a schema key and no reading carries it"
        );
    }
    for prefix in declared_sheet_prefixes() {
        let root = format!("{prefix}{ANY}");
        assert!(
            keys.contains(&root),
            "`{prefix}{{sheet}}` is declared as a per-sheet container and no \
             reading carries it"
        );
    }
}

#[test]
fn a_stored_value_moving_moves_the_reading() {
    let state = workbook_of_every_key();
    let before = readings_of(&state, &reopened(&state)).lines;
    let mut moved = workbook_of_every_key();
    // The same width written in points: the key and the type stay, so only the
    // value column can show it.
    moved.handle_command(TrameCommand::ResizeCol {
        version: ambre_core::Seq::ZERO,
        sheet_id: super::schema::default_sheet(),
        col: Pos::<Col>::new(0),
        width: ambre_core::Px::<ambre_core::Doc>::new(90.0),
    });
    let after = readings_of(&moved, &reopened(&moved)).lines;
    assert_ne!(render(&before), render(&after));
}

#[test]
fn a_reader_moving_moves_the_reading() {
    let state = workbook_of_every_key();
    let before = readings_of(&state, &reopened(&state)).lines;
    // A reader that takes the stored width as points: the stored bytes are
    // the same, only what this build makes of them moved.
    let mut misread = reopened(&state);
    let width = misread.col_width(Pos::<Col>::new(0));
    misread
        .col_widths
        .insert(Pos::<Col>::new(0), width * 96.0 / 72.0);
    let after = readings_of(&state, &misread).lines;
    assert_ne!(
        render(&before),
        render(&after),
        "a reader moving its unit has to move the reading, or the freeze \
         holds only the bytes"
    );
}
