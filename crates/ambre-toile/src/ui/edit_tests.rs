use super::*;
use crate::message::{DisplayGeom, ElementKind, FontSpec};
use ambre_canvas::Theme;
use kurbo::Affine;

fn elem(style: ElementStyle, kind: ElementKind) -> DisplayElement {
    DisplayElement {
        id: Id::<Element>::from_text("a".to_owned()),
        kind,
        transform: Affine::IDENTITY,
        bounds: kurbo::Rect::new(0.0, 0.0, 120.0, 80.0),
        locked: crate::message::LockState::Unlocked,
        style,
        geom: DisplayGeom::Text("hi".into()),
        link: None,
        group: None,
        frame: None,
        laid: None,
        placed_by: Default::default(),
    }
}

fn palette() -> &'static Palette {
    Theme::Light.palette()
}

/// `TOILE-261`: the editor opens on a frame's title, carrying the title it
/// is about to replace. The frame is not an element under edit, because its
/// body is not what is being typed. The content pass skips the band alone.
#[test]
fn the_editor_opens_on_a_frames_title() {
    let id = Id::<Element>::from_text("f".to_owned());
    let editor = InlineEditor::open_frame_title(
        id.clone(),
        "Agenda",
        ambre_core::Px::<ambre_core::Doc>::new(14.0),
        palette(),
    );
    assert_eq!(editor.target().frame_title(), Some(&id));
    assert_eq!(editor.target().element(), None);
    assert_eq!(editor.target().connector(), None);
    assert_eq!(editor.style().base_size.get(), 14.0);
    // Nothing to commit until the user types: an edit that leaves the title
    // as it was writes no rename (`TOILE-250`).
    assert_eq!(editor.committed(), None);
}

/// `TOILE-262`: a frame nobody named opens on an empty title, never on the
/// placeholder the band paints. An edit that types nothing commits nothing,
/// so the placeholder never reaches the document.
#[test]
fn an_untouched_placeholder_commits_nothing() {
    let editor = InlineEditor::open_frame_title(
        Id::<Element>::from_text("f".to_owned()),
        "",
        ambre_core::Px::<ambre_core::Doc>::new(14.0),
        palette(),
    );
    assert_eq!(editor.committed(), None);
}

/// `TOILE-UI-186` / `TOILE-UI-187`: the pinned style carries the committed
/// opacity, underline and strikethrough, so entering edit drops none of them.
#[test]
fn the_pinned_style_carries_opacity_and_decorations() {
    let style = ElementStyle {
        text_color: Some(Rgba::from_bits(0xff00_00ff)),
        opacity: ambre_core::Bounded::<ambre_core::Opacity>::new(0.5).unwrap(),
        font: FontSpec {
            underline: ambre_core::Underline::Underlined,
            strikethrough: ambre_core::Strikethrough::Struck,
            ..Default::default()
        },
        ..ElementStyle::default()
    };
    let e = elem(style, ElementKind::Text);
    let editor = InlineEditor::open(&e, "hi".into(), palette(), TextHost::Text);
    let pinned = editor.style();
    assert_eq!(pinned.underline, ambre_core::Underline::Underlined);
    assert_eq!(pinned.strikethrough, ambre_core::Strikethrough::Struck);
    // Opacity is baked into the ink alpha: opaque red at 0.5 -> alpha 128.
    assert_eq!(pinned.color.to_rgba8().a, 128);
}

/// `TOILE-UI-188`: a text element on an automatic size keeps under edit
/// the size the board draws it at, the default 12 points.
#[test]
fn an_automatic_size_text_keeps_its_drawn_size_under_edit() {
    let style = ElementStyle {
        font: FontSpec {
            size: crate::message::FontSizeChoice::AUTO,
            ..Default::default()
        },
        ..ElementStyle::default()
    };
    let e = elem(style, ElementKind::Text);
    let drawn = super::super::walk::sticky_or_style_font_size(TextHost::Text, &e.style, e.bounds);
    let editor = InlineEditor::open(&e, "hi".into(), palette(), TextHost::Text);
    assert_eq!(editor.style().base_size, drawn);
    assert_eq!(drawn, ambre_core::Px::<ambre_core::Doc>::new(16.0));
}
