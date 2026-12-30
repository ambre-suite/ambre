use super::*;
use crate::message::{CondFormatEntry, ValidationOnInvalid};
use crate::ui::commands::SheetFilter;
use ambre_bus::{CellPos, CellRect};
use ambre_core::index::Pos;

fn rect() -> CellRect {
    let at = CellPos::new(Pos::new(1), Pos::new(2));
    CellRect::spanning(at, at)
}

fn validation() -> ValidationEntry {
    ValidationEntry {
        range: rect(),
        kind: ValidationKind::List(vec!["Paid".to_owned()]),
        on_invalid: ValidationOnInvalid::Reject,
        message: String::new(),
    }
}

fn format() -> CondFormatEntry {
    CondFormatEntry {
        id: ambre_core::Id::mint_from(ambre_core::PeerId::new(1), ambre_core::IdCounter::new(0)),
        range: rect(),
        rule: CondFormatKind::IsEmpty,
        style: STYLE_PRESETS[0].style,
    }
}

/// One protection, over the cell of [`rect`].
fn protected() -> SheetProtections {
    SheetProtections {
        entries: vec![crate::message::ProtectionEntry {
            id: ambre_core::Id::from_text("p1".to_owned()),
            range: rect(),
            author: crate::ui::protection_form_state::tests::LEA,
            terms: crate::message::ProtectionTerms {
                allowed: vec![],
                description: String::new(),
            },
            hold: crate::message::ProtectionHold::Edits,
        }],
        ..SheetProtections::default()
    }
}

/// `TRAME-UI-233`: a data section shows only over a rule, or once the "+"
/// row opened it, between Sort and filter and Sheet. The conditional
/// section stays while it lists the whole sheet.
#[test]
fn a_data_section_shows_over_a_rule_or_once_opened() {
    let base = [
        panel::NUMBER,
        panel::CELL,
        panel::ROWS_COLS,
        panel::SORT_FILTER,
        panel::SHEET,
        panel::PRINT,
    ];
    let plain = SelectionRules::default();
    assert_eq!(
        sections(&plain, &NameList::default(), ThreadHere::Absent, &[]),
        base,
        "no rule, the six of the panel"
    );

    let ruled = SelectionRules {
        validation: Some(validation()),
        cond_formats: vec![format()],
        ..SelectionRules::default()
    };
    let both = sections(&ruled, &NameList::default(), ThreadHere::Absent, &[]);
    assert_eq!(
        both,
        [
            panel::NUMBER,
            panel::CELL,
            panel::ROWS_COLS,
            panel::SORT_FILTER,
            VALIDATION,
            COND_FORMATS,
            panel::SHEET,
            panel::PRINT,
        ]
    );
    assert_eq!(
        sections(
            &plain,
            &NameList::default(),
            ThreadHere::Absent,
            &[VALIDATION, COND_FORMATS]
        ),
        both
    );

    let sheet = SelectionRules {
        scope: RuleScope::Sheet,
        ..SelectionRules::default()
    };
    assert!(
        sections(&sheet, &NameList::default(), ThreadHere::Absent, &[]).contains(&COND_FORMATS)
    );
}

/// `TRAME-UI-378`: the "+" row offers a chart of the selection first.
///
/// `TRAME-UI-234`: then it offers each data section the panel hides,
/// and each of its entries opens that section. The cell menu reaches each.
#[test]
fn the_plus_row_offers_the_hidden_data_sections() {
    let plain = sections(
        &SelectionRules::default(),
        &NameList::default(),
        ThreadHere::Absent,
        &[],
    );
    assert_eq!(
        add_offers(&plain),
        [
            cmd::INSERT_CHART,
            cmd::INSERT_PICTURE,
            cmd::DATA_VALIDATION,
            cmd::COND_FORMAT,
            cmd::PROTECT,
            cmd::NAME_CELLS,
            cmd::REMOVE_DUPLICATES,
            cmd::SPLIT_TEXT,
            cmd::COMMENT
        ]
    );
    let opened = sections(
        &SelectionRules::default(),
        &NameList::default(),
        ThreadHere::Absent,
        &[VALIDATION],
    );
    assert_eq!(
        add_offers(&opened),
        [
            cmd::INSERT_CHART,
            cmd::INSERT_PICTURE,
            cmd::COND_FORMAT,
            cmd::PROTECT,
            cmd::NAME_CELLS,
            cmd::REMOVE_DUPLICATES,
            cmd::SPLIT_TEXT,
            cmd::COMMENT
        ]
    );
    for offer in [
        cmd::DATA_VALIDATION,
        cmd::COND_FORMAT,
        cmd::PROTECT,
        cmd::NAME_CELLS,
        cmd::REMOVE_DUPLICATES,
        cmd::SPLIT_TEXT,
    ] {
        let section = section_of(offer).expect("each offer opens a section");
        assert!(
            sections(
                &SelectionRules::default(),
                &NameList::default(),
                ThreadHere::Absent,
                &[section]
            )
            .contains(&section)
        );
    }
    let menu = crate::ui::commands::context_layout(
        crate::ui::grid::CtxScope::Cell,
        SheetFilter::Unfiltered,
        crate::ui::grid::MenuLink::None,
        crate::message::Merge::Single,
    );
    for id in [
        cmd::DATA_VALIDATION,
        cmd::COND_FORMAT,
        cmd::PROTECT,
        cmd::NAME_CELLS,
        cmd::REMOVE_DUPLICATES,
        cmd::SPLIT_TEXT,
        cmd::COMMENT,
    ] {
        assert!(menu.contains(&cmd::MenuRow::Command(id)));
    }
}

/// `TRAME-UI-233`: the protections show over a protected cell, and over no
/// other cell of the sheet.
#[test]
fn the_protections_show_over_a_protected_cell() {
    let over = |selection| {
        let rules = SelectionRules {
            selection: Some(selection),
            protections: protected(),
            ..SelectionRules::default()
        };
        sections(&rules, &NameList::default(), ThreadHere::Absent, &[]).contains(&PROTECTIONS)
    };
    let cell = |col| CellRect::cell(CellPos::new(Pos::new(1), Pos::new(col)));
    assert!(over(cell(2)));
    assert!(!over(cell(3)));
}

/// `CHROME-436`: the comments show over a thread, or once the "+" row or
/// the cell menu opened them, after the data sections and before Sheet.
#[test]
fn the_comments_show_over_a_thread_or_once_opened() {
    let plain = SelectionRules::default();
    let none = sections(&plain, &NameList::default(), ThreadHere::Absent, &[]);
    assert!(!none.contains(&panel::COMMENTS));
    assert!(add_offers(&none).contains(&cmd::COMMENT));
    let held = sections(&plain, &NameList::default(), ThreadHere::Present, &[]);
    assert_eq!(section_of(cmd::COMMENT), Some(panel::COMMENTS));
    assert_eq!(
        sections(
            &plain,
            &NameList::default(),
            ThreadHere::Absent,
            &[panel::COMMENTS]
        ),
        held
    );
    let ruled = SelectionRules {
        validation: Some(validation()),
        cond_formats: vec![format()],
        protections: protected(),
        selection: Some(rect()),
        ..SelectionRules::default()
    };
    let ruled = SelectionRules {
        sheet_id: Some(crate::ui::names::tests::sheet("s0")),
        ..ruled
    };
    assert_eq!(
        sections(
            &ruled,
            &crate::ui::names::tests::listed(),
            ThreadHere::Present,
            &[panel::PIVOT, panel::DUPLICATES, panel::SPLIT]
        ),
        panel::SECTIONS,
        "every section, in the order of the panel"
    );
    assert_eq!(
        add_offers(&panel::SECTIONS),
        [cmd::INSERT_CHART, cmd::INSERT_PICTURE]
    );
}

/// `TRAME-UI-235`: the list offers each kind the store keeps, once, and a
/// stored rule shows its own.
#[test]
fn the_list_of_kinds_covers_every_stored_rule() {
    let kinds: Vec<RuleKind> = RULE_KINDS.iter().map(|(k, _)| *k).collect();
    assert_eq!(kinds.len(), 6);
    let list = ValidationKind::List(vec![]);
    let length = ValidationKind::TextLength {
        min: None,
        max: None,
    };
    let date = ValidationKind::DateRange {
        min: None,
        max: None,
    };
    for (stored, shown) in [
        (list, RuleKind::List),
        (length, RuleKind::TextLength),
        (date, RuleKind::Date),
    ] {
        assert_eq!(rule_kind(&stored), Some(shown));
        assert!(kinds.contains(&shown));
    }
}

/// `TRAME-UI-236`: each condition the list offers builds the rule it shows,
/// from as many values as it reads, and refuses a missing one. `TRAME-UI-345`:
/// a scale and a bar take the colours of the form.
#[test]
fn each_condition_builds_the_rule_it_shows() {
    let values = ["10".to_owned(), "20".to_owned()];
    let mut colours = Colours::default();
    for stop in [Stop::Lowest, Stop::Middle, Stop::Highest, Stop::Bar] {
        colours.set(stop, Rgb::from_bits(7));
    }
    for (offered, _) in CONDITIONS {
        let typed = values.get(..offered.operands()).unwrap_or_default();
        let rule = build_condition(offered, typed, &colours).expect("the values are there");
        assert_eq!(condition(&rule), offered);
        for stop in offered.stops() {
            assert_eq!(Colours::of(&rule).at(*stop), Rgb::from_bits(7), "{stop:?}");
        }
        if offered.operands() > 0 {
            assert!(
                build_condition(offered, &[], &colours).is_none(),
                "a value is missing"
            );
            let blank = [" ".to_owned(), " ".to_owned()];
            assert!(build_condition(offered, &blank, &colours).is_none());
        }
    }
}

/// `TRAME-UI-237`: each preset is distinct and found again from its style;
/// any other style is custom.
#[test]
fn a_preset_is_found_again_from_its_style() {
    for (at, preset) in STYLE_PRESETS.iter().enumerate() {
        assert_eq!(preset_of(preset.style), Some(at));
    }
    let custom = CondStyle {
        fg: None,
        bg: Some(Rgb::from_bits(0x12_34_56)),
        bold: Weight::Bold,
    };
    assert_eq!(preset_of(custom), None);
    let labels: Vec<_> = STYLE_PRESETS
        .iter()
        .map(|p| (p.label.en, p.label.fr))
        .collect();
    assert_eq!(
        labels,
        [
            ("Red fill, red text", "Fond rouge, texte rouge"),
            ("Yellow fill, yellow text", "Fond jaune, texte jaune"),
            ("Green fill, green text", "Fond vert, texte vert"),
            ("Red text", "Texte rouge"),
            ("Bold", "Gras"),
        ],
        "labels that name no shade, which a dark theme would contradict"
    );
}

/// `TRAME-UI-242`: the style list ends with Custom, which writes the fill,
/// the text colour and the weight its controls hold.
#[test]
fn custom_writes_the_style_its_controls_hold() {
    let rows = StyleChoice::all().collect::<Vec<_>>();
    assert_eq!(rows.len(), STYLE_PRESETS.len() + 1);
    assert_eq!(rows.last(), Some(&StyleChoice::Custom));
    for (row, preset) in rows.iter().zip(STYLE_PRESETS.iter()) {
        assert_eq!(*row, StyleChoice::Preset(*preset));
        assert_eq!(
            row.style(CondStyle {
                fg: None,
                bg: None,
                bold: Weight::Bold
            }),
            Some(preset.style)
        );
    }
    let picked = [
        CondStyle {
            fg: None,
            bg: Some(Rgb::from_bits(0xDB_E9_F7)),
            bold: Weight::Regular,
        },
        CondStyle {
            fg: Some(Rgb::from_bits(0x1F_6B_35)),
            bg: None,
            bold: Weight::Regular,
        },
        CondStyle {
            fg: None,
            bg: None,
            bold: Weight::Bold,
        },
        CondStyle {
            fg: Some(Rgb::from_bits(0x1F_6B_35)),
            bg: Some(Rgb::from_bits(0xDB_E9_F7)),
            bold: Weight::Bold,
        },
    ];
    for style in picked {
        assert_eq!(StyleChoice::Custom.style(style), Some(style));
    }
}

/// `TRAME-UI-243`: a custom style that sets nothing gives no style, so the
/// form writes no rule.
#[test]
fn an_empty_custom_style_writes_no_rule() {
    let nothing = CondStyle {
        fg: None,
        bg: None,
        bold: Weight::Regular,
    };
    assert_eq!(StyleChoice::Custom.style(nothing), None);
}

/// `TRAME-UI-238`: a shared filter offers to be saved as a view, and an
/// open view offers to be closed.
#[test]
fn the_filter_views_offer_to_save_and_to_close() {
    use SheetFilter::{Filtered, Unfiltered};
    assert!(filter_view_commands(Unfiltered, ViewOpen::Closed).is_empty());
    assert_eq!(
        filter_view_commands(Filtered, ViewOpen::Closed),
        [cmd::FILTER_VIEW_SAVE]
    );
    assert_eq!(
        filter_view_commands(Unfiltered, ViewOpen::Open),
        [cmd::FILTER_VIEW_LEAVE]
    );
}
