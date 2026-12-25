//! The shape of a workbook, its frozen copies and its walk.

use crate::logic::TrameState;
use crate::logic::cond_formats::{CondFormatRecord, StoredCondRule};
use crate::logic::document::Uid;
use crate::logic::document::schema::{
    FilterKey, FilterRecord, FilterViewRecord, FrozenKey, PageSetupKey, Root, SCHEMA_VERSION,
    SheetContainer, SheetRoot, default_sheet,
};
use crate::logic::styles::StyleRecord;
use crate::logic::validations::{StoredEnds, StoredOnInvalid, StoredRule, ValidationRecord};
use crate::message::{
    BorderLine, BorderPen, Borders, CellFormat, CellHAlign, CellStyle, CellVAlign, FilterKind,
    FilterOp, SelectionKind, StylePatch, TrameCommand,
};
use crate::{Col, Row};
use ambre_core::Rgb;
use ambre_core::crdt::CrdtName;
use ambre_core::index::Pos;
use loro::{LoroDoc, LoroValue};
use std::collections::BTreeSet;

/// The frozen shapes, one section per `SCHEMA_VERSION`.
const FROZEN: &str = include_str!("../../../../schema/shapes.txt");

/// The frozen scaffolding identities, one section per `SCHEMA_VERSION`.
const SCAFFOLD: &str = include_str!("../../../../schema/scaffold.txt");

/// What each migration step writes, one section per `SCHEMA_VERSION`.
pub(super) const STEPS: &str = include_str!("../../../../schema/migrations.txt");

/// The source the key declarations are read from, so the coverage assertion
/// cannot drift from the module it guards.
const SCHEMA_SOURCE: &str = include_str!("../schema.rs");

/// The segment a sheet id or a stable id pair collapses to.
pub(in crate::logic::document) const ANY: &str = "*";

/// The declared `&str` constants that name something other than a schema key,
/// and so carry no line of their own. `CommitOrigin::Materialize` is a Loro commit
/// origin, read back from a subscription rather than written into a register.
const NOT_SCHEMA_KEYS: [&str; 1] = ["mat"];

/// The roots whose keys are schema words rather than data. Every other map is
/// a dictionary keyed by an id, a sheet name or a user-chosen name, so its
/// keys collapse to [`ANY`].
pub(in crate::logic::document) fn keys_are_schema_words(root: &str) -> bool {
    Root::parse(root) == Some(Root::Meta)
        || SheetContainer::parse(root).is_some_and(|(family, _)| {
            matches!(
                family,
                SheetRoot::Filters | SheetRoot::PageSetup | SheetRoot::Frozen
            )
        })
}

/// The type a value holds, named in the one spelling the freeze uses.
///
/// Not the Rust type and not Loro's. The number shapes Loro stores stay apart
/// here, because an `i64` key turning into an `f64` one is the drift this belt
/// exists to catch.
fn type_name(value: &LoroValue) -> &'static str {
    match value {
        LoroValue::Null => "null",
        LoroValue::Bool(_) => "bool",
        LoroValue::Double(_) => "f64",
        LoroValue::I64(_) => "i64",
        LoroValue::Binary(_) => "binary",
        LoroValue::String(_) => "string",
        LoroValue::List(_) => "list",
        LoroValue::Map(_) => "map",
        LoroValue::Container(_) => "container",
    }
}

/// A workbook's shape: the lines the freeze holds, plus the key segments the
/// coverage assertion answers from.
#[derive(Default)]
struct Shape {
    lines: BTreeSet<String>,
    keys: BTreeSet<String>,
}

impl Shape {
    /// Record one path and the type under it.
    fn record(&mut self, path: &str, value: &LoroValue) {
        self.lines.insert(format!("{path}: {}", type_name(value)));
    }
}

/// Every per-sheet family the schema declares, as the prefix `x_` of its
/// containers.
///
/// Walking [`SheetRoot::ALL`] rather than listing them is what makes a new
/// per-sheet container fail the coverage assertion instead of passing unseen.
pub(in crate::logic::document) fn declared_sheet_prefixes() -> Vec<String> {
    SheetRoot::ALL
        .iter()
        .map(|root| format!("{}_", root.as_str()))
        .collect()
}

/// Every fixed root and map key the schema declares. The enums are walked
/// through their `ALL`, and the default sheet id is read from the source.
pub(in crate::logic::document) fn declared_keys() -> Vec<String> {
    let mut found: Vec<String> = Root::ALL
        .iter()
        .map(|root| root.as_str().to_owned())
        .collect();
    found.extend(FilterKey::ALL.iter().map(|key| key.as_str().to_owned()));
    found.extend(PageSetupKey::ALL.iter().map(|key| key.as_str().to_owned()));
    found.extend(FrozenKey::ALL.iter().map(|key| key.as_str().to_owned()));
    found.extend(
        super::super::schema::ThreadKey::ALL
            .iter()
            .map(|key| key.as_str().to_owned()),
    );
    found.extend(
        super::super::schema::ReplyKey::ALL
            .iter()
            .map(|key| key.as_str().to_owned()),
    );
    found.extend(declared_string_consts(SCHEMA_SOURCE));
    found
}

/// The name a root is frozen under: a per-sheet container loses its sheet id.
pub(in crate::logic::document) fn canonical_root(name: &str) -> String {
    match SheetContainer::parse(name) {
        Some((root, _)) => format!("{}_{ANY}", root.as_str()),
        None => name.to_owned(),
    }
}

/// Walk a map, recording every key and descending into the nested maps.
///
/// `schema_words` says whether this level's keys are the schema's own. Below a
/// dictionary level the keys are schema words again: an id names an entry, and
/// the entry's fields are the schema's.
fn walk_map(prefix: &str, value: &LoroValue, schema_words: bool, shape: &mut Shape) {
    let LoroValue::Map(entries) = value else {
        return;
    };
    for (key, child) in entries.iter() {
        shape.keys.insert(key.clone());
        let segment = if schema_words { key.as_str() } else { ANY };
        let path = format!("{prefix}/{segment}");
        shape.record(&path, child);
        walk_map(&path, child, true, shape);
        // A list below a map holds entries, as a root list does, and each map
        // entry carries schema words: the replies of a thread
        // (`trame-cell-comments`).
        if let LoroValue::List(items) = child {
            let entries = format!("{path}/{ANY}");
            for item in items.iter() {
                shape.record(&entries, item);
                walk_map(&entries, item, true, shape);
            }
        }
    }
}

/// The shape of a workbook: every root register, the entries under it, and the
/// `postcard` layouts its binary registers carry.
fn shape_of(doc: &LoroDoc) -> Shape {
    let mut shape = Shape::default();
    let LoroValue::Map(roots) = doc.get_deep_value() else {
        return shape;
    };

    for (name, value) in roots.iter() {
        let root = canonical_root(name);
        shape.keys.insert(name.clone());
        shape.keys.insert(root.clone());
        shape.record(&root, value);
        match value {
            LoroValue::Map(_) => walk_map(&root, value, keys_are_schema_words(&root), &mut shape),
            LoroValue::List(items) => {
                // A list holds entries, never keys: one line for the element
                // type, whatever the length the scenario happened to reach.
                for item in items.iter() {
                    shape.record(&format!("{root}/{ANY}"), item);
                }
            }
            _ => {}
        }
    }

    for (path, hex) in postcard_layouts() {
        shape.lines.insert(format!("postcard/{path}: {hex}"));
    }
    shape
}

/// The `postcard` layout of each binary register, as the encoding of one
/// canonical value.
///
/// Every field is set, and to a value of its own. A reordering of two
/// same-typed fields then moves the bytes like any other layout change. Nothing
/// here is spelled with `..Default::default()`: a field added to one of these
/// records must fail to compile rather than encode silently.
fn postcard_layouts() -> Vec<(String, String)> {
    let style = StyleRecord {
        bold: ambre_core::Weight::Bold,
        italic: ambre_core::Slant::Italic,
        style: CellStyle {
            underline: ambre_core::Underline::Underlined,
            strikethrough: ambre_core::Strikethrough::Struck,
            h_align: CellHAlign::Right,
            v_align: CellVAlign::Bottom,
            wrap: ambre_core::Wrapping::Clip,
            fg: Some(Rgb::from_bits(0x01_02_03)),
            bg: Some(Rgb::from_bits(0x04_05_06)),
            font: Some(ambre_core::FontFamily::Other("f".to_owned())),
            size: Some(ambre_core::FontSize::from_whole_points(7)),
            format: CellFormat::Time,
            decimals: ambre_core::Bounded::new(8),
            borders: Borders {
                top: Some(BorderPen {
                    line: BorderLine::Double,
                    colour: Some(Rgb::from_bits(0x0a_0b_0c)),
                }),
                right: None,
                bottom: Some(BorderPen {
                    line: BorderLine::Dotted,
                    colour: None,
                }),
                left: None,
            },
            grouping: Some(ambre_core::Grouping::Grouped),
            currency: ambre_core::Validated::parse("CHF").ok(),
        },
    };
    // A fixed uid, so the layout holds the column's key part bytes.
    let col = Uid {
        peer: ambre_core::PeerId::new(1),
        counter: ambre_core::IdCounter::new(1),
    };
    let condition = FilterRecord {
        col,
        kind: FilterKind::Condition {
            op: FilterOp::Ne,
            value: "v".to_owned(),
        },
    };
    let values = FilterRecord {
        col,
        kind: FilterKind::Values(vec!["v".to_owned()]),
    };
    let rule = |rule| ValidationRecord {
        rows: ambre_core::index::Len::new(2),
        cols: ambre_core::index::Len::new(3),
        rule,
        on_invalid: StoredOnInvalid::Warn,
        message: "m".to_owned(),
    };
    let limit = |n: f64| ambre_core::Bounded::new(n).unwrap_or(ambre_core::Bounded::MIN);
    let length = |n: usize| Some(ambre_core::index::Len::<ambre_core::Char>::of(n));
    let validations = [
        ("list", rule(StoredRule::List(vec!["v".to_owned()]))),
        (
            "decimal",
            rule(StoredRule::Decimal {
                min: limit(1.5),
                max: limit(2.5),
                ends: StoredEnds::Inclusive,
            }),
        ),
        (
            "whole",
            rule(StoredRule::Whole {
                min: limit(3.0),
                max: limit(4.0),
                ends: StoredEnds::Exclusive,
            }),
        ),
        (
            "length",
            rule(StoredRule::TextLength {
                min: length(5),
                max: length(6),
            }),
        ),
        (
            "date",
            rule(StoredRule::Date {
                min: Some(ambre_core::Instant::new(46_000.0)),
                max: None,
            }),
        ),
        (
            "list_range",
            rule(StoredRule::ListRange {
                source: "=#s0!A1:A2".to_owned(),
            }),
        ),
    ];
    let mut layouts = vec![
        (format!("cellstyle_{ANY}/{ANY}"), hex_of(&style)),
        (
            format!("filters_{ANY}/active#condition"),
            hex_of(&condition),
        ),
        (format!("filters_{ANY}/active#values"), hex_of(&values)),
        (
            format!("filter_views_{ANY}/{ANY}"),
            hex_of(&FilterViewRecord {
                name: "n".to_owned(),
                col,
                kind: FilterKind::Values(vec!["v".to_owned()]),
            }),
        ),
    ];
    let cond = |rule| CondFormatRecord {
        top_left: "k".to_owned(),
        rows: ambre_core::index::Len::new(2),
        cols: ambre_core::index::Len::new(3),
        priority: -4,
        rule,
        style: crate::message::CondStyle {
            fg: Some(Rgb::from_bits(0x01_02_03)),
            bg: Some(Rgb::from_bits(0x04_05_06)),
            bold: ambre_core::Weight::Bold,
        },
    };
    let conditions = [
        ("greater", cond(StoredCondRule::GreaterThan("g".to_owned()))),
        ("less", cond(StoredCondRule::LessThan("l".to_owned()))),
        (
            "between",
            cond(StoredCondRule::Between {
                low: "a".to_owned(),
                high: "b".to_owned(),
            }),
        ),
        ("equal", cond(StoredCondRule::Equal("e".to_owned()))),
        ("contains", cond(StoredCondRule::Contains("c".to_owned()))),
        ("starts", cond(StoredCondRule::StartsWith("s".to_owned()))),
        ("formula", cond(StoredCondRule::Formula("=f".to_owned()))),
        ("empty", cond(StoredCondRule::IsEmpty)),
        ("filled", cond(StoredCondRule::IsNotEmpty)),
        ("error", cond(StoredCondRule::IsError)),
    ];
    layouts.extend(
        conditions
            .iter()
            .map(|(name, record)| (format!("cond_formats_{ANY}/{ANY}#{name}"), hex_of(record))),
    );
    layouts.extend(
        validations
            .iter()
            .map(|(name, record)| (format!("validations_{ANY}/{ANY}#{name}"), hex_of(record))),
    );
    layouts
}

/// One record's `postcard` encoding, as lower-case hex.
fn hex_of<T: serde::Serialize>(record: &T) -> String {
    let bytes = postcard::to_allocvec(record).unwrap_or_default();
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Render a shape as the freeze holds it: one line per path, sorted.
fn render(shape: &Shape) -> String {
    let mut out = String::new();
    for line in &shape.lines {
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// The section of the freeze that names this version, or `None` when the freeze
/// carries no such section.
fn frozen_section(version: ambre_core::Version<ambre_core::schema::Schema>) -> Option<String> {
    section_of(FROZEN, version)
}

/// The section of a frozen text that names this version.
pub(in crate::logic::document) fn section_of(
    frozen: &str,
    version: ambre_core::Version<ambre_core::schema::Schema>,
) -> Option<String> {
    let header = format!("== v{version}");
    let mut taken = String::new();
    let mut inside = false;
    for line in frozen.lines() {
        if line.starts_with("== ") {
            if inside {
                break;
            }
            inside = line.trim_end() == header;
            continue;
        }
        if inside && !line.is_empty() {
            taken.push_str(line);
            taken.push('\n');
        }
    }
    inside.then_some(taken)
}

/// Every `const NAME: &str = "literal";` a source declares.
///
/// The declarations are the schema's key vocabulary, and reading them here is
/// what makes a new key fail the coverage assertion rather than pass unseen.
pub(in crate::logic::document) fn declared_string_consts(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in source.lines() {
        let bare = line.trim_start();
        // The declaration's visibility is not part of the key it names.
        let bare = bare
            .split_once("const ")
            .filter(|(before, _)| before.is_empty() || before.starts_with("pub"))
            .map(|(_, rest)| rest);
        let Some(rest) = bare else {
            continue;
        };
        let Some((_, tail)) = rest.split_once(": &str = ") else {
            continue;
        };
        let Some(literal) = tail.strip_prefix('"').and_then(|t| t.split('"').next()) else {
            continue;
        };
        if !literal.is_empty() && !NOT_SCHEMA_KEYS.contains(&literal) {
            found.push(literal.to_owned());
        }
    }
    found
}

/// A workbook that reaches every key the schema declares.
///
/// Every per-sheet container written, a second sheet, a named range, a filter
/// and a styled cell. It is deliberately not a realistic workbook: its job is
/// width, and the coverage assertion fails when it stops having it.
pub(in crate::logic::document) fn workbook_of_every_key() -> TrameState {
    let mut state = TrameState::with_peer(ambre_core::PeerId::new(1));
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(0),
        text: "hello".to_owned(),
    });
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(1),
        col: Pos::<Col>::new(0),
        // An anchored reference, so the reading belt freezes how a build
        // reads one (`TRAME-370`).
        text: "=$A$1&1+1".to_owned(),
    });
    // A text behind its quote prefix reads as the text, never as a formula
    // (`TRAME-IO-110`).
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(2),
        col: Pos::<Col>::new(0),
        text: "'=1+1".to_owned(),
    });
    state.handle_command(TrameCommand::SetActiveCell {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(0),
        corner_row: Pos::<Row>::new(0),
        corner_col: Pos::<Col>::new(0),
        extra: Vec::new(),
        kind: SelectionKind::Cells,
    });
    state.handle_command(TrameCommand::SetCellStyle {
        // A size and a colour beside the bold, so the reading belt has a
        // measure and a colour to resolve (`SCHEMA-017`). A grouped currency,
        // so it reads the grouping and the kept code too (`TRAME-334`,
        // `TRAME-338`).
        patch: StylePatch {
            bold: Some(ambre_core::Weight::Bold),
            format: Some(CellFormat::Currency),
            grouping: Some(ambre_core::Grouping::Grouped),
            size: Some(Some(ambre_core::FontSize::from_whole_points(14))),
            fg: Some(Some(Rgb::from_bits(0x33_66_99))),
            ..Default::default()
        },
    });
    state.handle_command(TrameCommand::ResizeCol {
        version: ambre_core::Seq::ZERO,
        sheet_id: default_sheet(),
        col: Pos::<Col>::new(0),
        width: ambre_core::Px::<ambre_core::Doc>::new(120.0),
    });
    state.handle_command(TrameCommand::ResizeRow {
        version: ambre_core::Seq::ZERO,
        sheet_id: default_sheet(),
        row: Pos::<Row>::new(0),
        height: ambre_core::Px::<ambre_core::Doc>::new(33.0),
    });
    state.handle_command(TrameCommand::MergeCells {
        rect: crate::CellRect::spanning(
            crate::CellPos::new(Pos::<Row>::new(3), Pos::<Col>::new(0)),
            crate::CellPos::new(Pos::<Row>::new(4), Pos::<Col>::new(1)),
        ),
    });
    // A list rule over C1:C4, which rejects a value it does not hold
    // (`TRAME-FEAT-020`).
    state.handle_command(TrameCommand::AddValidation {
        sheet_id: default_sheet(),
        range: crate::CellRect::spanning(
            crate::CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(2)),
            crate::CellPos::new(Pos::<Row>::new(3), Pos::<Col>::new(2)),
        ),
        kind: crate::message::ValidationKind::List(vec!["a".to_owned(), "b".to_owned()]),
        on_invalid: crate::message::ValidationOnInvalid::Reject,
        message: "a or b".to_owned(),
    });
    // A rule that fills D1:D3 where the cell reads past 5 (`TRAME-FEAT-018`).
    state.handle_command(TrameCommand::AddCondFormat {
        sheet_id: default_sheet(),
        range: crate::CellRect::spanning(
            crate::CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(3)),
            crate::CellPos::new(Pos::<Row>::new(2), Pos::<Col>::new(3)),
        ),
        rule: crate::message::CondFormatKind::GreaterThan("5".to_owned()),
        style: crate::message::CondStyle {
            fg: Some(Rgb::from_bits(0x11_22_33)),
            bg: Some(Rgb::from_bits(0xff_ee_dd)),
            bold: ambre_core::Weight::Bold,
        },
        priority: ambre_core::Rank::new(2),
    });
    state.handle_command(TrameCommand::DefineName {
        name: crate::logic::test_support::name("N"),
        reference: "A1".to_owned(),
    });
    state.handle_command(TrameCommand::ApplyFilter {
        sheet_id: default_sheet(),
        col: Pos::<Col>::new(0),
        kind: FilterKind::Condition {
            op: FilterOp::Eq,
            value: "hello".to_owned(),
        },
    });
    // The shared filter, saved as a view of the workbook (`TRAME-FEAT-090`).
    state.handle_command(TrameCommand::SaveFilterView {
        name: "greetings".to_owned(),
        sheet_id: default_sheet(),
        criterion: None,
    });
    state.handle_command(TrameCommand::CreateSheet {
        name: crate::logic::test_support::sheet("Two"),
    });
    // No command hides a sheet: an Excel import does (`TRAME-IO-015`). The
    // scenario writes the flag as the import writes it.
    if let Some(two) = state
        .sheet_order_ids()
        .into_iter()
        .find(|id| *id != default_sheet())
    {
        let _ = state
            .doc
            .get_map(super::super::schema::Root::HiddenSheets.as_str())
            .insert(two.as_str(), true);
        state.doc.commit();
    }
    state.handle_command(TrameCommand::SetDocumentLocale {
        locale: ambre_client_core::DocumentLocale::parse("fr").expect("a well-formed tag"),
    });
    // No command writes the defaults: the step to version 9 does
    // (`TRAME-328`). The scenario writes the middle as the step writes it.
    let _ = state
        .doc
        .get_map(super::super::schema::Root::Defaults.as_str())
        .insert(super::super::schema::DefaultsKey::VAlign.as_str(), 1_i64);
    state.doc.commit();
    // A block delete hides its two rows under one register (`TRAME-302`).
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(7),
        col: Pos::<Col>::new(0),
        text: "hidden".to_owned(),
    });
    state.handle_command(TrameCommand::SetActiveCell {
        row: Pos::<Row>::new(7),
        col: Pos::<Col>::new(0),
        corner_row: Pos::<Row>::new(6),
        corner_col: Pos::<Col>::new(0),
        extra: Vec::new(),
        kind: SelectionKind::Cells,
    });
    state.handle_command(TrameCommand::DeleteSelectedRows);
    // Every field of the page setup, each margin of its own width, so a
    // reading that swaps two edges moves a line (`TRAME-IO-022`).
    state.handle_command(TrameCommand::SetPageSetup {
        sheet_id: None,
        patch: crate::message::PageSetupPatch {
            paper: Some(crate::message::PaperSize::Letter),
            orientation: Some(crate::message::PageOrientation::Landscape),
            margins: Some(crate::message::PageMargins {
                top: ambre_core::PrintLength::new(10.0),
                right: ambre_core::PrintLength::new(11.0),
                bottom: ambre_core::PrintLength::new(12.0),
                left: ambre_core::PrintLength::new(13.0),
            }),
        },
    });
    // A frozen pane of two rows and one column, each count its own, so a
    // reading that swaps the axes moves a line (`TRAME-UI-029`).
    state.handle_command(TrameCommand::SetActiveCell {
        row: Pos::new(1),
        col: Pos::new(0),
        corner_row: Pos::new(1),
        corner_col: Pos::new(0),
        extra: vec![],
        kind: SelectionKind::Cells,
    });
    state.handle_command(TrameCommand::Freeze(
        crate::message::FreezeIntent::RowsThroughActive,
    ));
    state.handle_command(TrameCommand::Freeze(
        crate::message::FreezeIntent::ColsThroughActive,
    ));
    // A thread on the active cell, with its first reply (`TRAME-FEAT-058`).
    state.set_user_id(ambre_core::id::Id::<ambre_core::id::User>::from_bytes(
        [1; 16],
    ));
    state.set_display_name(
        ambre_core::Validated::<ambre_core::DisplayName>::try_from("Ada".to_owned())
            .expect("a name"),
    );
    state.handle_command(TrameCommand::AddComment {
        text: "why?".to_owned(),
        now: ambre_core::Instant::<ambre_core::Authored>::new(1_000),
    });
    // A link on the active cell, apart from its text (`TRAME-FEAT-076`).
    state.handle_command(TrameCommand::SetCellLink {
        link: Some(ambre_core::LinkUrl::from("https://example.com")),
    });
    state
}

#[test]
fn the_shape_a_build_writes_is_the_shape_frozen_for_its_version() {
    let state = workbook_of_every_key();
    let written = render(&shape_of(&state.doc));
    let Some(frozen) = frozen_section(SCHEMA_VERSION) else {
        panic!(
            "`schema/shapes.txt` carries no `== v{SCHEMA_VERSION}` section. \
             The version rose without a freeze; add the section below:\n{written}"
        );
    };
    assert_eq!(
        written, frozen,
        "the shape this build writes is not the shape frozen for \
         SCHEMA_VERSION {SCHEMA_VERSION}. A key, a value type or a `postcard` \
         layout moved, so raise SCHEMA_VERSION and freeze the new shape as its \
         own section (`SCHEMA-018`)."
    );
}

/// Every build of one version writes the same scaffolding (`AUTHOR-024`).
/// The identity hashes the scaffolding's bytes, so it moves with any of them.
#[test]
fn the_scaffold_a_build_writes_is_the_scaffold_frozen_for_its_version() {
    let written = format!("{:016x}\n", super::super::super::scaffold_identity());
    assert_eq!(
        section_of(SCAFFOLD, SCHEMA_VERSION).as_deref(),
        Some(written.as_str()),
        "the scaffolding this build writes is not the one frozen for \
         SCHEMA_VERSION {SCHEMA_VERSION} in `schema/scaffold.txt`. Another \
         build of that version writes it under another identity, and a delta \
         that waits on it never applies. Raise SCHEMA_VERSION and append a section."
    );
}

#[test]
fn every_declared_key_appears_in_the_shape() {
    let state = workbook_of_every_key();
    let shape = shape_of(&state.doc);
    for key in declared_keys() {
        assert!(
            shape.keys.contains(&key),
            "`{key}` is declared as a schema key and no line of the shape \
             carries it. Either the scenario stopped reaching it, or the key is \
             new and the scenario has to write it before the freeze can hold it."
        );
    }
    for prefix in declared_sheet_prefixes() {
        let root = format!("{prefix}{ANY}");
        assert!(
            shape.keys.contains(&root),
            "`{prefix}{{sheet}}` is declared as a per-sheet container and the \
             scenario never writes one. The freeze cannot hold what no command \
             reaches."
        );
    }
}

#[test]
fn a_value_changing_leaves_the_shape_alone() {
    let first = workbook_of_every_key();
    let mut second = workbook_of_every_key();
    second.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(0),
        text: "a different cell entirely".to_owned(),
    });
    assert_eq!(
        render(&shape_of(&first.doc)),
        render(&shape_of(&second.doc)),
        "the shape reads the types and not the values"
    );
}

#[test]
fn a_key_appearing_moves_the_shape() {
    let state = workbook_of_every_key();
    let before = render(&shape_of(&state.doc));
    state
        .doc
        .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert("a_key_no_build_writes", 1_i64)
        .expect("the register takes a key");
    assert_ne!(
        before,
        render(&shape_of(&state.doc)),
        "a key appearing has to move the shape, or the freeze holds nothing"
    );
}

#[test]
fn a_value_type_changing_moves_the_shape() {
    let state = workbook_of_every_key();
    let before = render(&shape_of(&state.doc));
    // A cell is stored as its raw text; the same key under a number is the
    // drift a reviewer cannot be asked to spot.
    let LoroValue::Map(roots) = state.doc.get_deep_value() else {
        panic!("the document is a map of roots");
    };
    let cells = roots
        .keys()
        .find(|name| SheetContainer::parse(name).is_some_and(|(root, _)| root == SheetRoot::Cells))
        .expect("the scenario writes a cell");
    let map = state.doc.get_map(cells.as_str());
    let key = match map.get_value() {
        LoroValue::Map(entries) => entries.keys().next().cloned(),
        _ => panic!("a cell register is a map"),
    };
    let (map, key) = match key {
        Some(key) => (map, key),
        // The first cell map read may belong to an empty sheet: take one that
        // holds a cell.
        None => roots
            .keys()
            .filter(|name| {
                SheetContainer::parse(name).is_some_and(|(root, _)| root == SheetRoot::Cells)
            })
            .find_map(|name| {
                let map = state.doc.get_map(name.as_str());
                match map.get_value() {
                    LoroValue::Map(entries) => {
                        entries.keys().next().cloned().map(|key| (map.clone(), key))
                    }
                    _ => None,
                }
            })
            .expect("a cell is written"),
    };
    map.insert(&key, 1_i64).expect("the register takes a key");
    assert_ne!(
        before,
        render(&shape_of(&state.doc)),
        "a value type changing has to move the shape"
    );
}
