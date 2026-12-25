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

/// `CHROME-428`, `CHROME-430`, `CHROME-432`: a lone shape reads
/// Appearance, Text, Arrange and Position; two elements or more read
/// Appearance, Text, Align and Arrange, and no position.
#[test]
fn the_kind_of_the_selection_orders_the_sections() {
    assert_eq!(
        PanelKind::Placed.sections(),
        &[SHAPE, TEXT, ARRANGE, POSITION]
    );
    assert_eq!(
        PanelKind::Several.sections(),
        &[SHAPE, TEXT, ALIGN, ARRANGE]
    );
    assert_eq!(PanelKind::Shape.sections(), &[SHAPE, TEXT, ARRANGE]);
    for kind in PanelKind::ALL {
        let has = |k| kind.sections().contains(&k);
        assert_eq!(has(ALIGN), kind == PanelKind::Several, "{kind:?}");
        if kind == PanelKind::Several {
            assert!(!has(POSITION));
        }
    }
    assert!(PanelKind::Placed.opens_text() && PanelKind::Shape.opens_text());
    assert!(!PanelKind::Several.opens_text(), "CHROME-433");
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

/// `CHROME-338`: the bar reads the fill, the stroke and the text, then
/// duplicate, bring to front, the lock and delete.
#[test]
fn the_bar_reads_the_entries_of_the_mockup() {
    assert_eq!(
        PanelKind::Placed.bar(),
        &[
            Reach::Property(FILL),
            Reach::Property(STROKE),
            Reach::Command(menu::EDIT_TEXT),
            Reach::Command(menu::DUPLICATE),
            Reach::Command(menu::BRING_FRONT),
            Reach::Command(menu::LOCK),
            Reach::Command(menu::UNLOCK),
            Reach::Command(menu::DELETE),
        ]
    );
    assert_eq!(PanelKind::Shape.bar(), PanelKind::Placed.bar());
    assert_eq!(BAR_STYLE, 3, "the separator follows the text");
    assert_eq!(PanelKind::Placed.bar_style(), BAR_STYLE);
}

/// `CHROME-451`: the bar of two elements or more drops the text, which
/// the panel opens for one element alone, and keeps the rest in order.
#[test]
fn the_bar_of_several_drops_the_text() {
    let several = PanelKind::Several.bar();
    assert!(!several.contains(&Reach::Command(menu::EDIT_TEXT)));
    let rest: Vec<_> = BAR
        .iter()
        .filter(|r| **r != Reach::Command(menu::EDIT_TEXT))
        .collect();
    assert_eq!(several.iter().collect::<Vec<_>>(), rest);
    assert_eq!(PanelKind::Several.bar_style(), 2, "fill and stroke");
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
        base: crate::message::ElementStyle::default(),
        mixed: Default::default(),
        kind: crate::ui::style::Styled::Elements,
        placement: None,
        lone: Some(Lone {
            kind,
            text: String::new(),
        }),
        kinds: vec![kind],
        drawn_size: None,
        text: None,
    };
    let frame = lone(ElementKind::Frame);
    let sections = PanelKind::sections_for(Some(&frame));
    assert_eq!(sections.first(), Some(&NOTES));
    assert_eq!(&sections[1..], PanelKind::of(Some(&frame)).sections());
    let note = lone(ElementKind::Sticky);
    assert!(!PanelKind::sections_for(Some(&note)).contains(&NOTES));
    assert!(!PanelKind::sections_for(None).contains(&NOTES));
}

fn placed() -> Placement {
    Placement {
        id: Id::<Element>::from_text("e".to_owned()),
        frame: kurbo::Rect::new(10.0, 20.0, 110.0, 70.0),
        rotation: Radians::ZERO,
    }
}

/// The box a resize writes, or the angle a rotation writes, of the one
/// command a write sends.
#[derive(Debug, PartialEq)]
enum Sent {
    Resize(kurbo::Rect),
    Rotate(Radians),
}

/// `CHROME-248`: each field of the position section sends one command,
/// which changes that field alone, so one write is one undo step.
#[test]
fn each_place_field_sends_one_command_that_changes_it_alone() {
    let edit = |field| {
        PlaceEdit {
            placement: placed(),
            field,
        }
        .command()
        .map(|c| match c {
            ToileCommand::ResizeElement { id, new } if id == placed().id => Sent::Resize(new),
            ToileCommand::RotateElement { id, radians } if id == placed().id => {
                Sent::Rotate(radians)
            }
            other => panic!("unexpected {other:?}"),
        })
    };
    let resized = |x0, y0, x1, y1| Some(Sent::Resize(kurbo::Rect::new(x0, y0, x1, y1)));
    assert_eq!(
        edit(PlaceField::X(Px::<Board>::new(-5.0))),
        resized(-5.0, 20.0, 95.0, 70.0)
    );
    assert_eq!(
        edit(PlaceField::Y(Px::<Board>::new(0.0))),
        resized(10.0, 0.0, 110.0, 50.0)
    );
    assert_eq!(
        edit(PlaceField::Width(Px::<Board>::new(40.0))),
        resized(10.0, 20.0, 50.0, 70.0)
    );
    assert_eq!(
        edit(PlaceField::Height(Px::<Board>::new(5.0))),
        resized(10.0, 20.0, 110.0, 25.0)
    );
    assert_eq!(
        edit(PlaceField::Width(Px::<Board>::new(0.0))),
        None,
        "no flip"
    );
    let turn = Radians::new(1.0);
    assert_eq!(edit(PlaceField::Rotation(turn)), Some(Sent::Rotate(turn)));
    assert_eq!(edit(PlaceField::Rotation(Radians::new(f64::NAN))), None);
}
