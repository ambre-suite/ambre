use super::*;

/// The subtitle counts what the selection holds, and reads nothing
/// selected over the board alone (`CHROME-241`).
#[test]
fn the_subtitle_counts_the_selection() {
    assert_eq!(PanelKind::Board.subtitle(None, None), "nothing selected");
    assert_eq!(
        PanelKind::Shape.subtitle(None, Some(Count::new(1))),
        "1 element"
    );
    assert_eq!(
        PanelKind::Shape.subtitle(None, Some(Count::new(4))),
        "4 elements"
    );
    assert_eq!(PanelKind::Shape.subtitle(None, None), "");
    assert_eq!(PanelKind::Connector.subtitle(None, None), "1 connector");
}

/// `CHROME-333`: the head names the kind of a lone element, over its
/// text in quotes, or over one element when it holds no text.
#[test]
fn the_head_names_a_lone_element_and_quotes_its_text() {
    let rect = Lone {
        kind: ElementKind::Shape(ShapeKind::Rect),
        text: String::new(),
    };
    assert_eq!(PanelKind::Placed.title(Some(&rect)), "Rectangle");
    assert_eq!(PanelKind::Placed.subtitle(Some(&rect), None), "1 element");
    let note = Lone {
        kind: ElementKind::Sticky,
        text: "Discovery".to_owned(),
    };
    assert_eq!(PanelKind::Shape.title(Some(&note)), "Note");
    assert_eq!(
        PanelKind::Shape.subtitle(Some(&note), Some(Count::new(1))),
        "\u{201c}Discovery\u{201d}"
    );
    assert_eq!(PanelKind::Shape.title(None), "Selection");
    assert_eq!(PanelKind::Board.title(None), "Board");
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
                || ARRANGED.contains(id)
                || ambre_commands::shared::BROWSER_SERVICED.contains(id);
            assert!(held, "{id:?} of {scope:?}");
        }
        assert!(
            rows.iter()
                .all(|id| menu.contains(id) && !ARRANGED.contains(id))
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
    assert_eq!(PanelKind::Board.sections(), &[BOARD, FRAMES]);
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
