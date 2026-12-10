use super::{DEFAULT_EMBED_SIZE, EmbedTarget, PlacedEmbed, placement};
use crate::message::{ElementKind, InitContent, ToileCommand};
use crate::ui::viewport::ViewportTransform;
use ambre_bus::DocType;
use ambre_core::id::{Document, Id};
use ambre_draw::{Point, Size};

fn created(cmd: ToileCommand) -> (ElementKind, Point, Size, InitContent) {
    match cmd {
        ToileCommand::CreateElement {
            kind,
            at,
            size,
            content,
            ..
        } => (kind, at, size, content),
        other => panic!("expected one element written, got {other:?}"),
    }
}

/// `TOILE-086`: a picked document lands as a reference to it, centred on
/// what the viewer is looking at. The board stores the id, never the
/// content.
#[test]
fn a_picked_document_lands_as_a_reference_in_the_middle_of_the_view() {
    let cam = ViewportTransform::new(ambre_draw::Size::new(800.0, 600.0));
    let document_id = Id::<Document>::mint();
    let target = EmbedTarget::Document {
        document_id,
        doc_type: DocType::Trame,
    };
    let (kind, at, size, content) = created(placement(PlacedEmbed { target, at: None }, &cam));
    assert_eq!(kind, ElementKind::DocEmbed);
    assert_eq!(size, DEFAULT_EMBED_SIZE);
    let centre = cam.screen_to_world() * Point::new(400.0, 300.0);
    assert_eq!(at, centre - (size.to_vec2() / 2.0));
    assert!(matches!(
        content,
        InitContent::DocEmbed { document_id: d, doc_type: DocType::Trame } if d == document_id
    ));
}

/// `TOILE-087`: an address lands as a web embed, centred under the point
/// it was dropped on.
#[test]
fn a_web_address_lands_centred_under_its_drop_point() {
    let cam = ViewportTransform::new(ambre_draw::Size::new(800.0, 600.0));
    let url = ambre_core::Validated::<super::WebAddress>::parse("https://example.com")
        .expect("a safe address");
    let placed = PlacedEmbed {
        target: EmbedTarget::Web(url.clone()),
        at: Some(Point::new(100.0, 50.0)),
    };
    let (kind, at, size, content) = created(placement(placed, &cam));
    assert_eq!(kind, ElementKind::Embed);
    let centre = cam.screen_to_world() * Point::new(100.0, 50.0);
    assert_eq!(at, centre - (size.to_vec2() / 2.0));
    assert!(matches!(content, InitContent::Embed(u) if u == url));
}
