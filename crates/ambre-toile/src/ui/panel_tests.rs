use super::*;

/// The subtitle counts what the selection holds, and reads nothing
/// selected over the board alone (`CHROME-241`).
#[test]
fn the_subtitle_counts_the_selection() {
    assert_eq!(
        PanelKind::Board.subtitle(None, &[], None),
        "nothing selected"
    );
    assert_eq!(
        PanelKind::Shape.subtitle(None, &[], Some(Count::new(1))),
        "1 element"
    );
    assert_eq!(
        PanelKind::Several.subtitle(None, &[], Some(Count::new(4))),
        "4 elements"
    );
    assert_eq!(PanelKind::Shape.subtitle(None, &[], None), "");
    assert_eq!(
        PanelKind::Connector.subtitle(None, &[], None),
        "1 connector"
    );
}

/// `CHROME-333`: the head names the kind of a lone element, over its
/// text in quotes, or over one element when it holds no text.
#[test]
fn the_head_names_a_lone_element_and_quotes_its_text() {
    let rect = Lone {
        kind: ElementKind::Shape(ShapeKind::Rect),
        text: String::new(),
    };
    assert_eq!(PanelKind::Placed.title(Some(&rect), &[], None), "Rectangle");
    assert_eq!(
        PanelKind::Placed.subtitle(Some(&rect), &[], None),
        "1 element"
    );
    let note = Lone {
        kind: ElementKind::Sticky,
        text: "Discovery".to_owned(),
    };
    assert_eq!(PanelKind::Shape.title(Some(&note), &[], None), "Note");
    assert_eq!(
        PanelKind::Shape.subtitle(Some(&note), &[], Some(Count::new(1))),
        "\u{201c}Discovery\u{201d}"
    );
    // A rectangle that holds a label is quoted as the mockup draws it.
    let labelled = Lone {
        kind: ElementKind::Shape(ShapeKind::Rect),
        text: "Discovery".to_owned(),
    };
    assert_eq!(
        PanelKind::Placed.title(Some(&labelled), &[], None),
        "Rectangle"
    );
    assert_eq!(
        PanelKind::Placed.subtitle(Some(&labelled), &[], None),
        "\u{201c}Discovery\u{201d}"
    );
    assert_eq!(PanelKind::Shape.title(None, &[], None), "Selection");
    assert_eq!(PanelKind::Board.title(None, &[], None), "Board");
}

/// `CHROME-435`: the head names the count of a selection of several,
/// over the kind of each of its elements, in the order of the selection.
#[test]
fn the_head_counts_a_selection_of_several_over_its_kinds() {
    let rect = ElementKind::Shape(ShapeKind::Rect);
    let kinds = [rect, rect];
    assert_eq!(PanelKind::Several.title(None, &kinds, None), "2 elements");
    assert_eq!(
        PanelKind::Several.subtitle(None, &kinds, None),
        "Rectangle, Rectangle"
    );
    let mixed = [ElementKind::Sticky, rect, ElementKind::Text];
    assert_eq!(
        PanelKind::Several.title(None, &mixed, Some(Count::new(9))),
        "3 elements",
        "the kinds the panel holds win over a stale count"
    );
    assert_eq!(
        PanelKind::Several.subtitle(None, &mixed, None),
        "Note, Rectangle, Text"
    );
    assert_eq!(
        PanelKind::Several.title(None, &[], Some(Count::new(4))),
        "4 elements",
        "the count stands in before the kinds arrive"
    );
}

/// `CHROME-428`, `CHROME-430`, `CHROME-432`, `TOILE-UI-563`: a lone shape reads
/// Appearance, Link, Reactions, Text, Arrange and Position. Two elements or
/// more read no link and no position.
#[test]
fn the_kind_of_the_selection_orders_the_sections() {
    assert_eq!(
        PanelKind::Placed.sections(),
        &[SHAPE, LINK, REACTIONS, TEXT, ARRANGE, POSITION]
    );
    assert_eq!(
        PanelKind::Several.sections(),
        &[SHAPE, REACTIONS, TEXT, ALIGN, COMBINED, ARRANGE]
    );
    assert_eq!(
        PanelKind::Shape.sections(),
        &[SHAPE, LINK, REACTIONS, TEXT, ARRANGE]
    );
    for kind in PanelKind::ALL {
        let has = |k| kind.sections().contains(&k);
        assert_eq!(has(ALIGN), kind == PanelKind::Several, "{kind:?}");
        if kind == PanelKind::Several {
            assert!(!has(POSITION));
        }
    }
}

/// The model of one element whose lock state is `locks`, or of two elements.
fn elements_model(kinds: &[ElementKind], locks: menu::LockMix) -> StyleModel {
    StyleModel {
        chart: None,
        wire: None,
        base: crate::message::ElementStyle::default(),
        mixed: Default::default(),
        on: crate::ui::style::Styled::Elements(Vec::new()),
        placement: None,
        lone: match kinds {
            &[kind] => Some(Lone {
                kind,
                text: String::new(),
            }),
            _ => None,
        },
        kinds: kinds.to_vec(),
        drawn_size: None,
        text: None,
        marks: Default::default(),
        layout: None,
        combines: Default::default(),
        locks,
    }
}

/// `TOILE-UI-564`, `CHROME-433`: one unlocked element offers its text and its
/// link in the bar. A locked one offers neither and still takes a reaction,
/// and two elements offer neither.
#[test]
fn a_locked_element_offers_neither_its_text_nor_its_link() {
    use crate::ui::menu::LockMix;
    let note = ElementKind::Sticky;
    let offers =
        |model: &StyleModel, reach| PanelKind::bar_of(Some(model), model.locks).contains(&reach);
    let text = Reach::Command(menu::EDIT_TEXT);
    let link = Reach::Command(super::super::menu_bar::LINK_SET);
    for (kinds, locks, opens) in [
        (&[note][..], LockMix::Unlocked, true),
        (&[note][..], LockMix::Locked, false),
        (&[note, note][..], LockMix::Unlocked, false),
    ] {
        let model = elements_model(kinds, locks);
        assert_eq!(PanelKind::opens(Some(&model)), opens, "{model:?}");
        assert_eq!(offers(&model, text), opens, "{model:?}");
        assert_eq!(offers(&model, link), opens, "{model:?}");
        assert!(offers(&model, Reach::Property(REACT)), "{model:?}");
        let locked = locks == LockMix::Locked;
        assert_eq!(offers(&model, Reach::Command(menu::UNLOCK)), locked);
        assert_eq!(offers(&model, Reach::Command(menu::LOCK)), !locked);
        // A lock holds each entry that writes the element (`TOILE-UI-591`).
        for write in [
            Reach::Property(FILL),
            Reach::Property(STROKE),
            Reach::Command(menu::DUPLICATE),
            Reach::Command(menu::BRING_FRONT),
            Reach::Command(menu::DELETE),
        ] {
            assert_eq!(offers(&model, write), !locked, "{write:?}");
        }
    }
}

/// `CHROME-438`, `CHROME-431`: the stacking orders and the three Align
/// bars hold the commands of the mockup, in its order. Each command
/// declares an icon.
#[test]
fn the_arrange_and_align_rows_hold_the_commands_of_the_mockup() {
    assert_eq!(
        ORDER,
        [
            menu::BRING_FRONT,
            menu::FORWARD,
            menu::BACKWARD,
            menu::SEND_BACK
        ]
    );
    assert_eq!(ELEMENT, [menu::LOCK, menu::UNLOCK, menu::DELETE]);
    assert_eq!(ACTIONS, [menu::DUPLICATE, menu::GROUP]);
    assert_eq!(ALIGNED.map(<[_]>::len), [3, 3, 2]);
    for id in ORDER
        .iter()
        .chain(&ELEMENT)
        .chain(&ACTIONS)
        .chain(ALIGNED.iter().copied().flatten())
    {
        let command = ambre_commands::find(super::super::commands::COMMANDS, *id);
        assert!(
            command.is_some_and(|c| c.icon.is_some()),
            "{id:?} is declared with an icon"
        );
    }
}

/// `CHROME-338`, `TOILE-UI-563`: the bar reads the fill, the stroke, the text,
/// the link, the reactions and the vote. Duplicate, bring to front, the lock and delete
/// follow.
#[test]
fn the_bar_reads_the_entries_of_the_mockup() {
    assert_eq!(
        PanelKind::Placed.bar(),
        &[
            Reach::Property(FILL),
            Reach::Property(STROKE),
            Reach::Command(menu::EDIT_TEXT),
            Reach::Command(super::super::menu_bar::LINK_SET),
            Reach::Property(REACT),
            Reach::Command(menu::VOTE),
            Reach::Command(menu::DUPLICATE),
            Reach::Command(menu::BRING_FRONT),
            Reach::Command(menu::LOCK),
            Reach::Command(menu::UNLOCK),
            Reach::Command(menu::DELETE),
        ]
    );
    assert_eq!(PanelKind::Shape.bar(), PanelKind::Placed.bar());
    assert_eq!(BAR_STYLE, 6, "the separator follows the reactions");
    assert_eq!(PanelKind::Placed.bar_style(), BAR_STYLE);
}

/// `CHROME-451`, `TOILE-FEAT-018`: the bar of two elements or more drops the
/// text, the link and the vote. It adds the combinations, and keeps the rest in
/// order.
#[test]
fn the_bar_of_several_drops_the_text() {
    let several = PanelKind::Several.bar();
    let lone = [
        menu::EDIT_TEXT,
        super::super::menu_bar::LINK_SET,
        menu::VOTE,
    ]
    .map(Reach::Command);
    assert!(lone.iter().all(|entry| !several.contains(entry)));
    let rest: Vec<_> = BAR.iter().filter(|r| !lone.contains(r)).collect();
    let combine = Reach::Property(COMBINE);
    let kept: Vec<_> = several.iter().filter(|r| **r != combine).collect();
    assert_eq!(kept, rest);
    let style = PanelKind::Several.bar_style();
    assert_eq!(style, 4, "fill, stroke, reactions and the combinations");
    assert_eq!(several.get(style - 1), Some(&combine));
}

/// `CHROME-341`: the further rows are what the menu reaches beyond the
/// rows of the mockup, in its order, with no clipboard entry.
#[test]
fn further_rows_add_what_the_menu_reaches_and_no_clipboard() {
    use crate::ui::menu::CtxScope;
    assert!(
        further_rows(&CtxScope::default()).is_empty(),
        "the empty board reaches the clipboard alone"
    );
    for scope in super::menu_tests::scopes() {
        let rows = further_rows(&scope);
        let menu: Vec<_> = menu::context_menu_ids(&scope)
            .into_iter()
            .flatten()
            .collect();
        for id in &menu {
            let held = rows.contains(id)
                || shown_on_its_own(id)
                || ambre_commands::shared::BROWSER_SERVICED.contains(id);
            assert!(held, "{id:?} of {scope:?}");
        }
        assert!(
            rows.iter()
                .all(|id| menu.contains(id) && !shown_on_its_own(id))
        );
        let order: Vec<_> = menu.iter().filter(|id| rows.contains(id)).collect();
        assert_eq!(order, rows.iter().collect::<Vec<_>>(), "{scope:?}");
    }
}

#[test]
fn each_bar_reaches_the_panel_and_holds_no_clipboard() {
    for kind in PanelKind::ALL {
        assert_eq!(
            ambre_commands::bar_defects(kind.bar(), super::super::commands::COMMANDS, PROPERTIES),
            vec![],
            "{kind:?}"
        );
    }
}

#[test]
fn no_selection_shows_the_board() {
    assert_eq!(PanelKind::of(None), PanelKind::Board);
    assert_eq!(PanelKind::Board.sections(), &[SLIDES, BOARD, FRAMES]);
}

/// `TOILE-UI-491`: a lone frame shows its speaker notes first, and any other
/// selection shows none.
#[test]
fn a_lone_frame_shows_its_notes_first() {
    let lone = |kind| StyleModel {
        chart: None,
        wire: None,
        base: crate::message::ElementStyle::default(),
        mixed: Default::default(),
        on: crate::ui::style::Styled::Elements(Vec::new()),
        placement: None,
        lone: Some(Lone {
            kind,
            text: String::new(),
        }),
        kinds: vec![kind],
        drawn_size: None,
        text: None,
        marks: Default::default(),
        layout: None,
        combines: Default::default(),
        locks: Default::default(),
    };
    let frame = lone(ElementKind::Frame);
    let sections = PanelKind::sections_for(Some(&frame));
    assert_eq!(sections.first(), Some(&NOTES));
    let held: Vec<_> = PanelKind::of(Some(&frame)).sections().to_vec();
    // It holds no text, so it shows none (`TOILE-UI-590`).
    let held: Vec<_> = held.into_iter().filter(|&key| key != TEXT).collect();
    assert_eq!(sections[1..], held);
    let note = lone(ElementKind::Sticky);
    assert!(!PanelKind::sections_for(Some(&note)).contains(&NOTES));
    assert!(!PanelKind::sections_for(None).contains(&NOTES));
}
