//! The keys of a chart and what a document holds under each.

use ambre_core::crdt::CrdtName as _;
use ambre_core::{Bounded, Rgb, Validated};

use super::*;
use crate::{
    AxisFormats, AxisLook, AxisSide, BarOrder, ChartKind, ChartLook, EmptyCells, FileAcross,
    GridLines, LegendPlace, MarkerDots, SeriesLook, SeriesShape, Smoothing, Stacking, ValueLabels,
};

/// Choices that all differ from their default.
fn full() -> ChartChoices {
    let axis = |title: &str, from: f64| AxisLook {
        title: Some(Validated::new(title)),
        lowest: Bounded::new(from),
        highest: Bounded::new(from + 10.5),
        step: Bounded::new(2.5),
        grid: GridLines::Hidden,
    };
    let format = |code: &str| Some(Validated::new(code));
    ChartChoices {
        look: ChartLook {
            kind: ChartKind::Combined,
            stacking: Stacking::Full,
            title: Some(Validated::new("Sales")),
            legend: LegendPlace::Right,
            labels: Some(ValueLabels::Hidden),
            empty: EmptyCells::Joined,
            gap: Bounded::of_u8::<45>(),
            order: BarOrder::FromFoot,
            across: axis("Month", 1.0),
            main: axis("Euros", -4.0),
            second: axis("Share", 0.25),
        },
        formats: AxisFormats {
            across: format("yyyy"),
            main: format("0.0"),
            second: format("0%"),
        },
        places: Some(FileAcross::Dates),
    }
}

/// `CHART-004`: each setting has a key of its own, and reads back from it.
#[test]
fn each_setting_reads_back_from_its_own_key() {
    let choices = full();
    let settings = ChartSetting::all(&choices);
    let keys: Vec<ChartKey> = settings.iter().map(ChartSetting::key).collect();
    assert_eq!(keys, ChartKey::ALL);
    let mut read = ChartChoices::default();
    for setting in settings {
        let stored = setting.stored().expect("it differs from its default");
        ChartSetting::read(setting.key(), &stored)
            .expect("a value this build writes")
            .apply(&mut read);
    }
    assert_eq!(read, choices);

    let look = SeriesLook {
        colour: Some(Rgb::from_bits(0x12_34_56)),
        shape: Some(SeriesShape::Area),
        side: AxisSide::Second,
        markers: MarkerDots::Hidden,
        smoothing: Smoothing::Smooth,
    };
    let settings = SeriesSetting::all(&look);
    assert_eq!(settings.map(SeriesSetting::key), SeriesKey::ALL);
    let mut read = SeriesLook::default();
    for setting in settings {
        let stored = setting.stored().expect("it differs from its default");
        SeriesSetting::read(setting.key(), &stored)
            .expect("a value this build writes")
            .apply(&mut read);
    }
    assert_eq!(read, look);
}

/// A chart with no setting stores no key.
#[test]
fn a_default_stores_nothing() {
    for setting in ChartSetting::all(&ChartChoices::default()) {
        assert_eq!(setting.stored(), None, "{setting:?}");
    }
    for setting in SeriesSetting::all(&SeriesLook::default()) {
        assert_eq!(setting.stored(), None, "{setting:?}");
    }
}

/// A peer writes any value under any key, and none of them reads as a
/// setting it is not.
#[test]
fn a_value_no_build_writes_is_no_setting() {
    let odd = [
        Stored::Text(String::new()),
        Stored::Number(f64::NAN),
        Stored::Number(-1.5),
        Stored::Number(1e300),
    ];
    let holds_any_number = |key: ChartKey| {
        let key = key.as_str();
        ["lowest", "highest", "step"]
            .iter()
            .any(|end| key.ends_with(end))
    };
    for stored in &odd {
        let finite = matches!(stored, Stored::Number(value) if value.is_finite());
        for key in ChartKey::ALL {
            let read = ChartSetting::read(*key, stored);
            assert_eq!(
                read.is_some(),
                finite && holds_any_number(*key),
                "{key:?} {stored:?}"
            );
        }
        for key in SeriesKey::ALL {
            assert_eq!(
                SeriesSetting::read(*key, stored),
                None,
                "{key:?} {stored:?}"
            );
        }
    }
}
