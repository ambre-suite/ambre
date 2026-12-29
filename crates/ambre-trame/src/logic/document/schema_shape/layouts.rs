//! The `postcard` layout of each binary register, as the shape freezes it.

use super::shape::ANY;
use crate::logic::cond_formats::{CondFormatRecord, StoredCondRule};
use crate::logic::document::Uid;
use crate::logic::document::schema::{FilterRecord, FilterViewRecord};
use crate::logic::floating::Corner;
use crate::logic::following::FollowingRange;
use crate::logic::pivot::{FieldRecord, ValueRecord};
use crate::logic::protections::ProtectionRecord;
use crate::logic::styles::StyleRecord;
use crate::logic::validations::{StoredEnds, StoredOnInvalid, StoredRule, ValidationRecord};
use crate::message::{
    BorderLine, BorderPen, Borders, CellFormat, CellHAlign, CellStyle, CellVAlign, FilterKind,
    FilterOp, PivotArea, PivotFigure, PivotShare,
};
use ambre_core::{Doc, Point, Px, Rgb, Size};

/// The `postcard` layout of each binary register, as the encoding of one
/// canonical value.
///
/// Every field is set, and to a value of its own. A reordering of two
/// same-typed fields then moves the bytes like any other layout change. Nothing
/// here is spelled with `..Default::default()`: a field added to one of these
/// records must fail to compile rather than encode silently.
pub(super) fn postcard_layouts() -> Vec<(String, String)> {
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
        range: FollowingRange::read("A1:C2"),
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
                source: FollowingRange::read("#s0!A1:A2"),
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
        range: FollowingRange::read("A1:C2"),
        priority: -4,
        rule,
        style: crate::message::CondStyle {
            fg: Some(Rgb::from_bits(0x01_02_03)),
            bg: Some(Rgb::from_bits(0x04_05_06)),
            bold: ambre_core::Weight::Bold,
        },
    };
    let ranks = ambre_core::Count::<crate::message::Ranks>::new;
    let share = ambre_core::Bounded::<crate::message::Percent>::MAX;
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
        (
            "scale2",
            cond(StoredCondRule::ColorScale2 {
                min_color: Rgb::from_bits(1),
                max_color: Rgb::from_bits(2),
            }),
        ),
        (
            "scale3",
            cond(StoredCondRule::ColorScale3 {
                min_color: Rgb::from_bits(1),
                mid_color: Rgb::from_bits(2),
                max_color: Rgb::from_bits(3),
            }),
        ),
        (
            "bar",
            cond(StoredCondRule::DataBar {
                color: Rgb::from_bits(1),
            }),
        ),
        ("top", cond(StoredCondRule::TopN(ranks(5)))),
        ("bottom", cond(StoredCondRule::BottomN(ranks(6)))),
        ("top_percent", cond(StoredCondRule::TopNPercent(share))),
        (
            "bottom_percent",
            cond(StoredCondRule::BottomNPercent(share)),
        ),
    ];
    let user = |n| ambre_core::Id::<ambre_core::id::User>::from_bytes([n; 16]);
    layouts.push((
        format!("protections_{ANY}/{ANY}"),
        hex_of(&ProtectionRecord {
            range: FollowingRange::read("r"),
            author: user(1),
            allowed: vec![user(2)],
            description: "d".to_owned(),
        }),
    ));
    layouts.push((
        format!("floating_{ANY}/{ANY}/anchor"),
        hex_of(&Corner {
            cell: FollowingRange::read("c"),
            inset: Point::new(Px::<Doc>::new(1.0), Px::<Doc>::new(2.0)),
            at: Point::new(Px::<Doc>::new(3.0), Px::<Doc>::new(4.0)),
        }),
    ));
    layouts.push((
        format!("pivots_{ANY}/{ANY}/corner"),
        hex_of(&crate::logic::pivot::Corner {
            cell: FollowingRange::read("c"),
            at: crate::CellPos::new(
                ambre_core::index::Pos::new(3),
                ambre_core::index::Pos::new(4),
            ),
        }),
    ));
    layouts.push((
        format!("pivots_{ANY}/{ANY}/fields/{ANY}"),
        hex_of(&FieldRecord {
            area: PivotArea::Columns,
            rank: 1.5,
            order: crate::message::SortOrder::Descending,
        }),
    ));
    layouts.push((
        format!("pivots_{ANY}/{ANY}/values/{ANY}"),
        hex_of(&ValueRecord {
            column: col,
            figure: PivotFigure::Largest,
            share: PivotShare::OfTotal,
            rank: 2.5,
        }),
    ));
    layouts.push((
        format!("floating_{ANY}/{ANY}/size"),
        hex_of(&Size::new(Px::<Doc>::new(5.0), Px::<Doc>::new(6.0))),
    ));
    layouts.push((
        format!("floating_{ANY}/{ANY}/solid"),
        hex_of(&ambre_chart::Solid {
            bars: ambre_chart::SolidBar::Cone,
            tilt: ambre_core::Bounded::new(15),
            turn: ambre_core::Bounded::new(20),
            perspective: ambre_core::Bounded::new(30),
            height: ambre_core::Bounded::new(50),
            depth: ambre_core::Bounded::new(100),
            gap: ambre_core::Bounded::new(150),
            angles: ambre_chart::SolidAngles::default(),
        }),
    ));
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
