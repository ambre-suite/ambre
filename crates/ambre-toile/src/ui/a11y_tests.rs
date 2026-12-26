use super::*;
use crate::message::ElementStyle;
use ambre_draw::{Affine, Rect};

fn element(
    n: u32,
    kind: ElementKind,
    geom: DisplayGeom,
    locked: crate::message::LockState,
) -> DisplayElement {
    DisplayElement {
        id: Id::<Element>::mint_from(
            ambre_core::PeerId::new(1),
            crate::message::IdCounter::new(n),
        ),
        kind,
        transform: Affine::IDENTITY,
        bounds: Rect::new(0.0, 0.0, 10.0, 10.0),
        locked,
        style: ElementStyle::default(),
        geom,
        link: None,
        group: None,
        frame: None,
        laid: None,
        placed_by: Default::default(),
    }
}

/// `SETTINGS-052`: a word of the Toile chrome shows in the interface
/// language of the page: the board announces its selection in French.
#[test]
fn a_board_announces_its_selection_in_the_interface_language() {
    let note = element(
        1,
        ElementKind::Sticky,
        DisplayGeom::Sticky("Lait".into()),
        crate::message::LockState::Locked,
    );
    let a = note.id.clone();
    let data = vec![note];
    ambre_commands::show_locale(ambre_commands::Locale::Fr);
    let french = selection_announcement(std::slice::from_ref(&a), &data);
    let none = selection_announcement(&[], &data);
    let many = selection_announcement(&[a.clone(), a.clone()], &data);
    let address = crate::message::AddressError::NotHttps.message();
    ambre_commands::show_locale(ambre_commands::Locale::En);
    assert_eq!(
        french.as_deref(),
        Some("Note adh\u{e9}sive, Lait, verrouill\u{e9}")
    );
    assert_eq!(none.as_deref(), Some("Aucune s\u{e9}lection"));
    assert_eq!(
        many.as_deref(),
        Some("2 \u{e9}l\u{e9}ments s\u{e9}lectionn\u{e9}s")
    );
    assert!(address.starts_with("Seules"), "{address}");
    assert_eq!(
        selection_announcement(std::slice::from_ref(&a), &data).as_deref(),
        Some("Sticky note, Lait, locked")
    );
}

/// `CHROME-023`: a board announces its selection. One element says its
/// kind and its text, several say their count, and none says so.
#[test]
fn a_board_announces_its_selection() {
    let note = element(
        1,
        ElementKind::Sticky,
        DisplayGeom::Sticky(" Buy milk ".into()),
        crate::message::LockState::Unlocked,
    );
    let shape = element(
        2,
        ElementKind::Shape(ShapeKind::Ellipse),
        DisplayGeom::Ellipse(String::new().into()),
        crate::message::LockState::Locked,
    );
    let (a, b) = (note.id.clone(), shape.id.clone());
    let data = vec![note, shape];

    assert_eq!(
        selection_announcement(std::slice::from_ref(&a), &data).as_deref(),
        Some("Sticky note, Buy milk")
    );
    assert_eq!(
        selection_announcement(std::slice::from_ref(&b), &data).as_deref(),
        Some("Ellipse, locked")
    );
    assert_eq!(
        selection_announcement(&[a, b], &data).as_deref(),
        Some("2 elements selected")
    );
    assert_eq!(
        selection_announcement(&[], &data).as_deref(),
        Some("Nothing selected")
    );
}

/// One element whose data has not arrived is announced when it does, and
/// a long body is cut rather than read whole.
#[test]
fn an_element_is_announced_once_its_data_arrives_and_never_whole() {
    let long = element(
        1,
        ElementKind::Text,
        DisplayGeom::Text("x".repeat(500).into()),
        crate::message::LockState::Unlocked,
    );
    let id = long.id.clone();
    assert_eq!(selection_announcement(std::slice::from_ref(&id), &[]), None);
    let said = selection_announcement(&[id], &[long]).unwrap();
    assert_eq!(said.len(), "Text, ".len() + TEXT_LIMIT.to_usize());
}

/// `TOILE-UI-562`: one selected arrow is read with its caption, and several by
/// their count.
#[test]
fn selected_arrows_are_announced() {
    let id = Id::<Connector>::from_text("c".into());
    let mut display = DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: ambre_core::Px::new(20.0),
        ground: crate::message::BoardGround::Theme,
        viewport: Default::default(),
        reactions: Default::default(),
        pins: Vec::new(),
        slides: Default::default(),
        nodes: Vec::new(),
    };
    let one = std::slice::from_ref(&id);
    assert_eq!(arrows_announcement(one, &display), None, "not on the board");
    let arrow = |label: &str| {
        crate::message::DisplayNode::Connector(crate::message::DisplayConnector {
            id: id.clone(),
            path: Default::default(),
            path_type: Default::default(),
            style: Default::default(),
            arrows: crate::message::EndCaps {
                start: crate::message::Cap::Plain,
                end: crate::message::Cap::Arrow,
            },
            label: label.to_owned(),
        })
    };
    display.nodes = vec![arrow("")];
    assert_eq!(arrows_announcement(one, &display).as_deref(), Some("Arrow"));
    display.nodes = vec![arrow("yes")];
    let heard = arrows_announcement(one, &display);
    assert_eq!(heard.as_deref(), Some("Arrow, yes"));
    let two = [id.clone(), Id::<Connector>::from_text("d".into())];
    let heard = arrows_announcement(&two, &display);
    assert_eq!(heard.as_deref(), Some("2 arrows selected"));
}
