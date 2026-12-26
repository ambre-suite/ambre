use super::*;
use crate::message::{
    DisplayElement, DisplayGeom, DisplayNode, DisplayViewport, ElementStyle, FontFamily,
    FontSizeChoice, FontSpec, ShapeKind, Viewport,
};
use ambre_core::Board;
use ambre_draw::Size;
use kurbo::Affine;

fn page(x: f32, y: f32) -> ambre_core::Point<Px<Css>> {
    ambre_core::Point::new(
        ambre_core::Px::<ambre_core::Css>::new(x),
        ambre_core::Px::<ambre_core::Css>::new(y),
    )
}

fn eid(s: &str) -> Id<Element> {
    Id::<Element>::from_text(s.to_owned())
}

fn elem(
    id: &str,
    kind: ElementKind,
    bounds: Rect,
    locked: crate::message::LockState,
    fill: Option<Rgba>,
) -> DisplayNode {
    DisplayNode::Element(DisplayElement {
        id: eid(id),
        kind,
        transform: Affine::IDENTITY,
        bounds,
        locked,
        style: ElementStyle {
            fill,
            ..ElementStyle::default()
        },
        geom: match kind {
            ElementKind::Group => DisplayGeom::Group,
            _ => DisplayGeom::Rect(String::new().into()),
        },
        link: None,
        group: None,
        frame: None,
    })
}

/// An element carrying a whole `style`, for the mixed-field fold.
fn styled_elem(id: &str, style: ElementStyle) -> DisplayNode {
    DisplayNode::Element(DisplayElement {
        id: eid(id),
        kind: ElementKind::Sticky,
        transform: Affine::IDENTITY,
        bounds: Rect::new(0.0, 0.0, 10.0, 10.0),
        locked: crate::message::LockState::Unlocked,
        style,
        geom: DisplayGeom::Rect(String::new().into()),
        link: None,
        group: None,
        frame: None,
    })
}

fn viewport(nodes: Vec<DisplayNode>) -> DisplayViewport {
    DisplayViewport {
        version: ambre_core::Seq::ZERO,
        grid_unit: Px::<Board>::new(20.0),
        ground: crate::message::BoardGround::Theme,
        pins: Vec::new(),
        slides: Default::default(),
        reactions: Default::default(),
        nodes,
        viewport: Viewport::default(),
    }
}

/// The selection's whole display data, as Logic sends it.
fn els(dv: &DisplayViewport) -> Vec<DisplayElement> {
    dv.nodes
        .iter()
        .filter_map(|n| match n {
            DisplayNode::Element(e) => Some(e.clone()),
            _ => None,
        })
        .collect()
}

/// An identity camera (zoom 1, centered on origin) with a known size, so
/// world->screen is a pure translate by half the size.
fn cam() -> ViewportTransform {
    ViewportTransform {
        center: Point::ZERO,
        zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(1.0),
        size: Size::new(1000.0, 800.0),
    }
}

#[test]
fn empty_selection_hides_bar() {
    let dv = viewport(vec![elem(
        "a",
        ElementKind::Sticky,
        Rect::new(0.0, 0.0, 10.0, 10.0),
        crate::message::LockState::Unlocked,
        None,
    )]);
    assert_eq!(
        build_floatbar(&[], &els(&dv), &cam(), ambre_core::Point::default()),
        None
    );
}

#[test]
fn unresolved_selection_hides_bar() {
    let dv = viewport(vec![elem(
        "a",
        ElementKind::Sticky,
        Rect::new(0.0, 0.0, 10.0, 10.0),
        crate::message::LockState::Unlocked,
        None,
    )]);
    assert_eq!(
        build_floatbar(
            &[eid("ghost")],
            &els(&dv),
            &cam(),
            ambre_core::Point::default()
        ),
        None
    );
}

#[test]
fn anchor_is_top_edge_midpoint_in_screen_space() {
    // A 20-wide rect from (10,20)->(30,60): top-edge midpoint is (20, 20) in
    // world. With zoom 1 centered on origin, screen = world + size/2 =
    // (20+500, 20+400) = (520, 420). No offset.
    let dv = viewport(vec![elem(
        "a",
        ElementKind::Sticky,
        Rect::new(10.0, 20.0, 30.0, 60.0),
        crate::message::LockState::Unlocked,
        Some(Rgba::from_bits(0x00ff_00ff)),
    )]);
    let bar =
        build_floatbar(&[eid("a")], &els(&dv), &cam(), ambre_core::Point::default()).expect("bar");
    assert_eq!(bar.at, page(520.0, 420.0));
    assert!(!bar.multi());
    assert_eq!(bar.fill, Some(Rgba::from_bits(0x00ff_00ff)));
}

#[test]
fn the_canvas_offset_applies_to_the_anchor() {
    // Same rect: the canvas client offset shifts it into viewport coords.
    // Screen = (520, 420); + offset (40, 96) = (560, 516).
    let dv = viewport(vec![elem(
        "a",
        ElementKind::Sticky,
        Rect::new(10.0, 20.0, 30.0, 60.0),
        crate::message::LockState::Unlocked,
        None,
    )]);
    let bar = build_floatbar(&[eid("a")], &els(&dv), &cam(), page(40.0, 96.0)).expect("bar");
    assert_eq!(bar.at, page(560.0, 516.0));
}

#[test]
fn union_bounds_anchor_a_multi_selection() {
    // Two rects; union top edge is the smaller y0 (10), midpoint x is the
    // union center x = (0 + 80)/2 = 40. Screen = (40+500, 10+400).
    let dv = viewport(vec![
        elem(
            "a",
            ElementKind::Sticky,
            Rect::new(0.0, 10.0, 20.0, 30.0),
            crate::message::LockState::Unlocked,
            None,
        ),
        elem(
            "b",
            ElementKind::Sticky,
            Rect::new(60.0, 40.0, 80.0, 70.0),
            crate::message::LockState::Unlocked,
            None,
        ),
    ]);
    let bar = build_floatbar(
        &[eid("a"), eid("b")],
        &els(&dv),
        &cam(),
        ambre_core::Point::default(),
    )
    .expect("bar");
    assert_eq!(bar.at, page(540.0, 410.0));
    assert!(bar.multi());
}

#[test]
fn flags_track_group_and_lock_state() {
    let dv = viewport(vec![
        elem(
            "g",
            ElementKind::Group,
            Rect::new(0.0, 0.0, 10.0, 10.0),
            crate::message::LockState::Unlocked,
            None,
        ),
        elem(
            "l",
            ElementKind::Sticky,
            Rect::new(0.0, 0.0, 5.0, 5.0),
            crate::message::LockState::Locked,
            None,
        ),
    ]);
    let bar = build_floatbar(
        &[eid("g"), eid("l")],
        &els(&dv),
        &cam(),
        ambre_core::Point::default(),
    )
    .expect("bar");
    assert_eq!(bar.groups, GroupHeld::Group);
    assert_eq!(bar.locks, LockMix::Both);
    assert!(bar.multi());
}

#[test]
fn common_fill_is_none_when_mixed() {
    let dv = viewport(vec![
        elem(
            "a",
            ElementKind::Sticky,
            Rect::new(0.0, 0.0, 5.0, 5.0),
            crate::message::LockState::Unlocked,
            Some(Rgba::from_bits(0xff00_00ff)),
        ),
        elem(
            "b",
            ElementKind::Sticky,
            Rect::new(6.0, 0.0, 10.0, 5.0),
            crate::message::LockState::Unlocked,
            Some(Rgba::from_bits(0x0000_ffff)),
        ),
    ]);
    let bar = build_floatbar(
        &[eid("a"), eid("b")],
        &els(&dv),
        &cam(),
        ambre_core::Point::default(),
    )
    .expect("bar");
    assert_eq!(bar.fill, None);
}

#[test]
fn common_fill_survives_when_shared() {
    let dv = viewport(vec![
        elem(
            "a",
            ElementKind::Shape(ShapeKind::Rect),
            Rect::new(0.0, 0.0, 5.0, 5.0),
            crate::message::LockState::Unlocked,
            Some(Rgba::from_bits(0x1122_33ff)),
        ),
        elem(
            "b",
            ElementKind::Shape(ShapeKind::Rect),
            Rect::new(6.0, 0.0, 10.0, 5.0),
            crate::message::LockState::Unlocked,
            Some(Rgba::from_bits(0x1122_33ff)),
        ),
    ]);
    let bar = build_floatbar(
        &[eid("a"), eid("b")],
        &els(&dv),
        &cam(),
        ambre_core::Point::default(),
    )
    .expect("bar");
    assert_eq!(bar.fill, Some(Rgba::from_bits(0x1122_33ff)));
}

// A `StyleEdit` overwrites exactly its own field and nothing else. That is the
// no-clobber property the floating bar relies on: each control emits one field,
// applied on the live common style.
#[test]
fn style_edit_touches_only_its_field() {
    let base = ElementStyle {
        fill: Some(Rgba::from_bits(0x1122_33ff)),
        text_color: Some(Rgba::from_bits(0x4455_66ff)),
        font: crate::message::FontSpec {
            size: FontSizeChoice::from_whole_points(Some(18)),
            weight: ambre_core::Bounded::<ambre_core::FontWeight>::BOLD,
            italic: ambre_core::Slant::Italic,
            underline: ambre_core::Underline::Plain,
            strikethrough: ambre_core::Strikethrough::Struck,
            ..Default::default()
        },
        ..ElementStyle::default()
    };

    // Toggling underline leaves every other attribute (incl. the other three
    // decorations, the fill and the text colour) exactly as it was.
    let mut s = base.clone();
    StyleEdit::Text(TextEdit::Underline(ambre_core::Underline::Underlined)).apply_to(&mut s);
    assert_eq!(s.font.underline, ambre_core::Underline::Underlined);
    assert_eq!(s.fill, base.fill);
    assert_eq!(s.text_color, base.text_color);
    assert_eq!(s.font.weight, base.font.weight);
    assert_eq!(s.font.italic, base.font.italic);
    assert_eq!(s.font.strikethrough, base.font.strikethrough);
    assert_eq!(s.font.size, base.font.size);

    // Fill edit preserves the whole text style.
    let mut s = base.clone();
    StyleEdit::Fill(None).apply_to(&mut s);
    assert_eq!(s.fill, None);
    assert_eq!(s.font, base.font);
    assert_eq!(s.text_color, base.text_color);
}

// Bold / size map onto the underlying representation (weight 700/400, an
// automatic size); the family lands as the picker named it.
#[test]
fn style_edit_field_mappings() {
    let eighteen = FontSizeChoice::from_whole_points(Some(18));
    let mut s = ElementStyle {
        font: FontSpec {
            size: eighteen,
            ..Default::default()
        },
        ..ElementStyle::default()
    };
    StyleEdit::Text(TextEdit::Weight(ambre_core::Weight::Regular)).apply_to(&mut s);
    assert_eq!(
        s.font.weight,
        ambre_core::Bounded::<ambre_core::FontWeight>::REGULAR
    );
    StyleEdit::Text(TextEdit::Weight(ambre_core::Weight::Bold)).apply_to(&mut s);
    assert_eq!(
        s.font.weight,
        ambre_core::Bounded::<ambre_core::FontWeight>::BOLD
    );
    // A negative size is refused, never clamped to automatic: no choice
    // holds one, and a decoded one does not decode.
    assert!(
        FontSizeChoice::try_from(-3.0_f32).is_err(),
        "a negative size is refused"
    );
    assert_eq!(s.font.size, eighteen);
    // Automatic is a meaning the control has.
    StyleEdit::Text(TextEdit::Size(None)).apply_to(&mut s);
    assert_eq!(s.font.size, FontSizeChoice::AUTO, "Auto lands as automatic");
    assert_eq!(FontSizeChoice::try_from(0.0_f32), Ok(FontSizeChoice::AUTO));
    StyleEdit::Text(TextEdit::Family(Some(FontFamily::Serif))).apply_to(&mut s);
    assert_eq!(s.font.family, Some(FontFamily::Serif));
    StyleEdit::Text(TextEdit::Family(None)).apply_to(&mut s);
    assert_eq!(s.font.family, None, "the reset names no family");
    assert_eq!(
        s.font.face(),
        &FontFamily::Sans,
        "and draws the default face"
    );
    StyleEdit::Text(TextEdit::Family(Some(FontFamily::Sans))).apply_to(&mut s);
    assert_eq!(s.font.family, Some(FontFamily::Sans));
}

/// `TOILE-UI-172`: a panel edit writes its own field and keeps every other
/// one as the selection had it. That includes a family the picker cannot
/// name and a weight that is neither bold nor regular.
#[test]
fn a_panel_edit_keeps_every_field_it_did_not_edit() {
    let base = ElementStyle {
        fill: Some(Rgba::from_bits(0x1122_33ff)),
        stroke: Some(Rgba::from_bits(0x4455_66ff)),
        stroke_w: Px::<StoredBoard>::new(3.0),
        opacity: ambre_core::Bounded::<ambre_core::Opacity>::new(0.5).unwrap(),
        corner: Px::<StoredBoard>::new(7.0),
        text_color: Some(Rgba::from_bits(0x7788_99ff)),
        font: FontSpec {
            family: Some(FontFamily::Other("Comic Sans MS".to_owned())),
            size: FontSizeChoice::from_whole_points(Some(18)),
            weight: ambre_core::Bounded::<ambre_core::FontWeight>::new(600).unwrap(),
            italic: ambre_core::Slant::Italic,
            ..Default::default()
        },
        ..ElementStyle::default()
    };
    let edits = [
        (
            StyleEdit::Fill(None),
            ElementStyle {
                fill: None,
                ..base.clone()
            },
        ),
        (
            StyleEdit::Stroke(Some(Rgba::from_bits(0x0000_0100))),
            ElementStyle {
                stroke: Some(Rgba::from_bits(0x0000_0100)),
                ..base.clone()
            },
        ),
        (
            StyleEdit::StrokeWidth(Px::<StoredBoard>::new(-2.0)),
            ElementStyle {
                stroke_w: Px::<StoredBoard>::ZERO,
                ..base.clone()
            },
        ),
        (
            StyleEdit::Opacity(ambre_core::Bounded::<ambre_core::Opacity>::clamped(2.0)),
            ElementStyle {
                opacity: ambre_core::Bounded::<ambre_core::Opacity>::OPAQUE,
                ..base.clone()
            },
        ),
        (
            StyleEdit::Text(TextEdit::Ink(None)),
            ElementStyle {
                text_color: None,
                ..base.clone()
            },
        ),
    ];
    for (edit, expected) in edits {
        let mut s = base.clone();
        edit.clone().apply_to(&mut s);
        assert_eq!(s, expected, "{edit:?} touched another field");
    }
}

/// `TOILE-UI-164`: the bar folds every field it edits. A field that
/// differs across the selection reads as mixed, not as the first
/// member's value.
#[test]
fn bar_reports_every_edited_field_mixed() {
    let a = ElementStyle {
        fill: Some(Rgba::from_bits(0x1122_33ff)),
        text_color: Some(Rgba::from_bits(0x0000_00ff)),
        font: FontSpec {
            family: Some(FontFamily::Sans),
            size: FontSizeChoice::from_whole_points(Some(12)),
            weight: ambre_core::Bounded::<ambre_core::FontWeight>::REGULAR,
            italic: ambre_core::Slant::Upright,
            underline: ambre_core::Underline::Plain,
            strikethrough: ambre_core::Strikethrough::Plain,
        },
        ..ElementStyle::default()
    };
    let b = ElementStyle {
        fill: Some(Rgba::from_bits(0x1122_33ff)),
        text_color: Some(Rgba::from_bits(0xffff_ffff)),
        font: FontSpec {
            family: Some(FontFamily::Serif),
            size: FontSizeChoice::from_whole_points(Some(24)),
            weight: ambre_core::Bounded::<ambre_core::FontWeight>::BOLD,
            italic: ambre_core::Slant::Italic,
            underline: ambre_core::Underline::Underlined,
            strikethrough: ambre_core::Strikethrough::Struck,
        },
        ..ElementStyle::default()
    };
    let shared_fill = a.fill;
    let dv = viewport(vec![styled_elem("a", a), styled_elem("b", b)]);
    let bar = build_floatbar(
        &[eid("a"), eid("b")],
        &els(&dv),
        &cam(),
        ambre_core::Point::default(),
    )
    .expect("bar");
    assert!(bar.mixed.text_color.is_mixed());
    assert!(bar.mixed.font_family.is_mixed());
    assert!(bar.mixed.font_size.is_mixed());
    assert!(bar.mixed.bold.is_mixed());
    assert!(bar.mixed.italic.is_mixed());
    assert!(bar.mixed.underline.is_mixed());
    assert!(bar.mixed.strikethrough.is_mixed());
    // The shared fill is not mixed, and it reaches the swatch.
    assert!(!bar.mixed.fill.is_mixed());
    assert_eq!(bar.fill, shared_fill);
}

/// `CHROME-335`: a corner edit writes the radius alone, floored at zero.
#[test]
fn a_corner_edit_writes_the_radius_alone() {
    let before = ElementStyle::default();
    let mut style = before.clone();
    StyleEdit::Corner(Px::<StoredBoard>::new(10.0)).apply_to(&mut style);
    assert_eq!(style.corner, Px::<StoredBoard>::new(10.0));
    style.corner = before.corner;
    assert_eq!(style, before, "no other field moved");
    StyleEdit::Corner(Px::<StoredBoard>::new(-3.0)).apply_to(&mut style);
    assert_eq!(style.corner, Px::<StoredBoard>::ZERO);
}
