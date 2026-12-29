use super::*;
use crate::message::{RangeBounds, ValidationEntry, ValidationOnInvalid};
use crate::ui::data_tools::{STYLE_PRESETS, rule_kind};
use ambre_bus::CellPos;
use ambre_core::index::Pos;

fn at(row: u32, col: u32) -> CellPos {
    CellPos::new(Pos::new(row), Pos::new(col))
}

fn sheet() -> Id<Sheet> {
    Id::mint_from(ambre_core::PeerId::new(7), ambre_core::IdCounter::new(0))
}

fn answered() -> SelectionRules {
    let mut rules = SelectionRules::default();
    assert!(rules.absorb(&TrameEvent::DataRules {
        sheet_id: sheet(),
        selection: CellRect::spanning(at(1, 2), at(5, 4)),
        validation: Some(ValidationEntry {
            range: CellRect::spanning(at(1, 6), at(5, 6)),
            kind: ValidationKind::List(vec!["Paid".to_owned(), "Due".to_owned()]),
            on_invalid: ValidationOnInvalid::Reject,
            message: String::new(),
        }),
        cond_formats: vec![],
        protections: Box::default(),
        list_arrow: crate::message::ListArrow::Hidden,
    }));
    rules
}

/// `TRAME-UI-239`: each control of the data sections becomes one command
/// over the selection the Logic thread answered, and none before it.
#[test]
fn each_control_becomes_one_command_over_the_selection() {
    let none = SelectionRules::default();
    assert!(none.remove_validation().is_none());

    let rules = answered();
    assert!(matches!(
        rules.remove_validation(),
        Some(TrameCommand::RemoveValidation { range, .. })
            if range == CellRect::spanning(at(1, 6), at(5, 6))
    ));
}

/// `TRAME-UI-239`: a stored rule fills the form with texts the Logic
/// thread reads back as the same rule.
#[test]
fn a_stored_rule_fills_the_form() {
    let list = ValidationKind::List(vec!["Paid".to_owned(), "Due".to_owned()]);
    assert_eq!(form_texts(&list), ["Paid, Due".to_owned(), String::new()]);
    let limits = crate::message::NumberBounds::new(
        ambre_core::Bounded::<crate::message::CellFloat>::new(0.5).unwrap(),
        ambre_core::Bounded::<crate::message::CellFloat>::new(12.0).unwrap(),
    )
    .unwrap();
    let number = ValidationKind::NumberRange {
        limits,
        bounds: RangeBounds::Inclusive,
    };
    assert_eq!(form_texts(&number), ["0.5".to_owned(), "12".to_owned()]);
    let day = crate::message::DateParts {
        year: ambre_core::Year::new(2027),
        month: ambre_core::Bounded::<ambre_core::Month>::numbered(1).unwrap(),
        day: crate::message::DayOfMonth::new(31),
    }
    .serial();
    let date = ValidationKind::DateRange {
        min: None,
        max: Some(ambre_core::Instant::<ambre_core::SheetDateTime>::new(
            day.get() as f64,
        )),
    };
    assert_eq!(form_texts(&date), [String::new(), "2027-01-31".to_owned()]);
    assert!(rule_kind(&date).is_some());
}

/// `TRAME-UI-240`: a conditional format reads on one line: its condition,
/// its values and its range.
#[test]
fn a_format_reads_on_one_line() {
    let mut entry = CondFormatEntry {
        id: Id::mint_from(ambre_core::PeerId::new(1), ambre_core::IdCounter::new(0)),
        range: CellRect::spanning(at(1, 2), at(5, 4)),
        rule: CondFormatKind::Between {
            low: "1".to_owned(),
            high: "9".to_owned(),
        },
        style: STYLE_PRESETS[0].style,
    };
    let en = ambre_commands::Locale::default();
    assert_eq!(
        format_line(&entry, &en),
        "Between 1 \u{2013} 9 \u{b7} C2:E6"
    );
    assert_eq!(a1(CellRect::cell(at(0, 27))), "AB1");
    assert_eq!(swatch(&entry), "#ffc7ce");
    let (low, high) = (
        ambre_core::Rgb::from_bits(0xF8_69_6B),
        ambre_core::Rgb::from_bits(0x0A),
    );
    for (rule, line, face) in [
        (
            CondFormatKind::ColorScale2 {
                min_color: low,
                max_color: high,
            },
            "Scale of two colours",
            "linear-gradient(to right, #f8696b, #00000a)",
        ),
        (
            CondFormatKind::ColorScale3 {
                min_color: low,
                mid_color: high,
                max_color: low,
            },
            "Scale of three colours",
            "linear-gradient(to right, #f8696b, #00000a, #f8696b)",
        ),
        (CondFormatKind::DataBar { color: high }, "Bars", "#00000a"),
        (
            CondFormatKind::TopN(ambre_core::Count::new(3)),
            "Highest values 3",
            "#ffc7ce",
        ),
    ] {
        entry.rule = rule;
        assert_eq!(format_line(&entry, &en), format!("{line} \u{b7} C2:E6"));
        assert_eq!(swatch(&entry), face);
    }
}

/// `TRAME-UI-241`: the list of views opens a view, leaves the one open,
/// and saves what the sheet shows under a name that is not blank.
#[test]
fn the_view_list_opens_leaves_and_saves() {
    let mut list = ViewList::default();
    assert!(list.save("Mine").is_none(), "no list yet");
    let id: Id<FilterView> =
        Id::mint_from(ambre_core::PeerId::new(1), ambre_core::IdCounter::new(3));
    assert!(list.absorb(&TrameEvent::FilterViews {
        sheet_id: sheet(),
        views: vec![FilterViewEntry {
            id: id.clone(),
            name: "Mine".to_owned(),
            criterion: None,
        }],
        active: None,
        temporary: None,
    }));
    assert_eq!(list.open(), ViewOpen::Closed);
    assert!(matches!(
        list.toggle(&id),
        Some(TrameCommand::ActivateFilterView { .. })
    ));
    list.active = Some(id.clone());
    assert_eq!(list.open(), ViewOpen::Open);
    assert!(matches!(
        list.toggle(&id),
        Some(TrameCommand::LeaveFilterView { .. })
    ));
    assert!(list.save("  ").is_none());
    assert!(matches!(
        list.save(" Team "),
        Some(TrameCommand::SaveFilterView { name, criterion: None, .. }) if name == "Team"
    ));
}

/// `TRAME-UI-244`: the bar names the view open, saved or temporary. Leave
/// sends the sheet back to the shared filter. Its menu deletes a saved view
/// and saves a temporary one under a fresh name. With no view open, the bar
/// shows nothing and sends nothing.
#[test]
fn the_bar_names_the_open_view_and_leaves_it() {
    let id: Id<FilterView> =
        Id::mint_from(ambre_core::PeerId::new(1), ambre_core::IdCounter::new(3));
    let mut list = ViewList::default();
    assert!(list.absorb(&TrameEvent::FilterViews {
        sheet_id: sheet(),
        views: vec![FilterViewEntry {
            id: id.clone(),
            name: "Large items".to_owned(),
            criterion: None,
        }],
        active: None,
        temporary: None,
    }));
    assert_eq!(list.open_view(), None);
    assert!(list.leave().is_none());
    assert_eq!(list.bar_action(), None);

    list.active = Some(id.clone());
    assert_eq!(
        list.open_view(),
        Some(OpenView::Saved {
            id: id.clone(),
            name: "Large items".to_owned()
        })
    );
    assert!(matches!(
        list.leave(),
        Some(TrameCommand::LeaveFilterView { sheet_id }) if sheet_id == sheet()
    ));
    assert_eq!(list.bar_action(), Some(BarAction::Delete));
    assert!(matches!(
        list.bar_command(BarAction::Delete),
        Some(TrameCommand::DeleteFilterView { view_id }) if view_id == id
    ));
    assert!(list.bar_command(BarAction::Save).is_none());

    list.active = None;
    list.temporary = Some(ViewCriterion {
        col: Pos::new(5),
        kind: crate::message::FilterKind::Values(vec!["Paid".to_owned()]),
    });
    assert_eq!(list.open_view(), Some(OpenView::Temporary));
    assert!(list.leave().is_some());
    assert_eq!(list.bar_action(), Some(BarAction::Save));
    assert!(matches!(
        list.bar_command(BarAction::Save),
        Some(TrameCommand::SaveFilterView { name, criterion: None, .. }) if !name.is_empty()
    ));
    assert!(list.bar_command(BarAction::Delete).is_none());
}
