use super::*;
use crate::message::{DisplayElement, DisplayGeom, ElementKind, ShapeKind, Viewport};
use ambre_core::{Board, Px, Rgba, StoredBoard};
use kurbo::{Affine, Point, Rect, Size};

fn eid(s: &str) -> Id<Element> {
    Id::<Element>::from_text(s.to_owned())
}

/// A displayed element carrying `style`, everything else filler.
fn elem(id: &str, style: ElementStyle) -> DisplayNode {
    DisplayNode::Element(DisplayElement {
        id: eid(id),
        kind: ElementKind::Shape(ShapeKind::Rect),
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
        viewport: Viewport {
            center: Point::ZERO,
            zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(1.0),
            size: Size::new(100.0, 100.0),
        },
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

#[test]
fn empty_selection_has_no_model() {
    let dv = viewport(vec![elem("a", ElementStyle::default())]);
    assert_eq!(style_scope_for(&[], &els(&dv)), None);
}

#[test]
fn unresolved_selection_has_no_model() {
    // A selected id not present in the culled viewport contributes nothing.
    let dv = viewport(vec![elem("a", ElementStyle::default())]);
    assert_eq!(style_scope_for(&[eid("ghost")], &els(&dv)), None);
}

#[test]
fn single_element_shows_its_style_with_no_mixed() {
    let s = ElementStyle {
        fill: Some(Rgba::from_bits(0x00ff_00ff)),
        ..ElementStyle::default()
    };
    let dv = viewport(vec![elem("a", s.clone())]);
    let model = style_scope_for(&[eid("a")], &els(&dv)).expect("model");
    assert_eq!(model.base, s);
    assert_eq!(model.mixed, MixedFlags::default());
    assert!(!model.mixed.any());
}

/// `CHROME-247`: a lone shape the user can move carries its box and its
/// rotation. Two shapes and a locked shape carry none.
#[test]
fn a_lone_movable_shape_carries_its_placement() {
    let dv = viewport(vec![
        elem("a", ElementStyle::default()),
        elem("b", ElementStyle::default()),
    ]);
    let mut selected = els(&dv);
    let lone = style_scope_for(&[eid("a")], &selected).expect("model");
    let placed = lone.placement.expect("a lone shape is placed");
    assert_eq!(placed.frame, Rect::new(0.0, 0.0, 10.0, 10.0));
    assert_eq!(placed.rotation, ambre_core::Radians::ZERO);
    let two = style_scope_for(&[eid("a"), eid("b")], &selected).expect("model");
    assert_eq!(two.placement, None);
    if let Some(a) = selected.first_mut() {
        a.locked = crate::message::LockState::Locked;
    }
    let locked = style_scope_for(&[eid("a")], &selected).expect("model");
    assert_eq!(locked.placement, None);
}

/// The culled viewport holds only `a`; `b` is off-screen but in the
/// selection data Logic sent. Its differing fill must still flag mixed
/// (`TOILE-UI-070`).
#[test]
fn off_screen_selection_contributes_its_style() {
    let a = ElementStyle {
        fill: Some(Rgba::from_bits(0xff00_00ff)),
        ..ElementStyle::default()
    };
    let b = ElementStyle {
        fill: Some(Rgba::from_bits(0x0000_ffff)),
        ..ElementStyle::default()
    };
    let selected: Vec<DisplayElement> = [elem("a", a.clone()), elem("b", b.clone())]
        .into_iter()
        .map(|n| match n {
            DisplayNode::Element(e) => e,
            _ => panic!("the fixture builds elements only"),
        })
        .collect();
    let model = style_scope_for(&[eid("a"), eid("b")], &selected).expect("model");
    assert!(model.mixed.fill.is_mixed(), "off-screen b's fill differs");
}

#[test]
fn differing_fill_flags_only_fill_mixed() {
    let a = ElementStyle {
        fill: Some(Rgba::from_bits(0xff00_00ff)),
        ..ElementStyle::default()
    };
    let b = ElementStyle {
        fill: Some(Rgba::from_bits(0x0000_ffff)),
        ..ElementStyle::default()
    };
    let dv = viewport(vec![elem("a", a.clone()), elem("b", b)]);
    let model = style_scope_for(&[eid("a"), eid("b")], &els(&dv)).expect("model");
    // Base is the first element's style; only fill diverges.
    assert_eq!(model.base, a);
    assert!(model.mixed.fill.is_mixed());
    assert!(!model.mixed.stroke.is_mixed());
    assert!(!model.mixed.stroke_w.is_mixed());
    assert!(!model.mixed.opacity.is_mixed());
    assert!(model.mixed.any());
}

#[test]
fn identical_elements_are_not_mixed() {
    let s = ElementStyle::default();
    let dv = viewport(vec![elem("a", s.clone()), elem("b", s.clone())]);
    let model = style_scope_for(&[eid("a"), eid("b")], &els(&dv)).expect("model");
    assert_eq!(model.mixed, MixedFlags::default());
}

#[test]
fn differing_stroke_width_and_opacity_flag_both() {
    let a = ElementStyle {
        stroke_w: Px::<StoredBoard>::new(1.0),
        opacity: ambre_core::Bounded::<ambre_core::Opacity>::new(1.0).unwrap(),
        ..ElementStyle::default()
    };
    let b = ElementStyle {
        stroke_w: Px::<StoredBoard>::new(3.0),
        opacity: ambre_core::Bounded::<ambre_core::Opacity>::new(0.5).unwrap(),
        ..ElementStyle::default()
    };
    let dv = viewport(vec![elem("a", a), elem("b", b)]);
    let model = style_scope_for(&[eid("a"), eid("b")], &els(&dv)).expect("model");
    assert!(model.mixed.stroke_w.is_mixed());
    assert!(model.mixed.opacity.is_mixed());
    assert!(!model.mixed.fill.is_mixed());
    assert!(!model.mixed.stroke.is_mixed());
}

/// `TOILE-UI-397`: an element that names no family shows the picker's
/// default entry, the face that draws it marked as the default. So does
/// an element the picker reset to it.
#[test]
fn an_element_with_no_family_shows_the_default_entry() {
    let dv = viewport(vec![elem("a", ElementStyle::default())]);
    let model = style_scope_for(&[eid("a")], &els(&dv)).expect("model");
    assert_eq!(model.base.font.picker_label(), Some("Noto Sans (default)"));
    let mut reset = ElementStyle::default();
    crate::ui::floatbar::StyleEdit::Text(crate::message::TextEdit::Family(None))
        .apply_to(&mut reset);
    assert_eq!(reset.font.picker_label(), Some("Noto Sans (default)"));
}

/// `TOILE-UI-397`: an element the picker set to Sans names a family, so
/// it shows "Noto Sans" and never the default entry.
#[test]
fn an_element_set_to_sans_shows_sans() {
    let mut sans = ElementStyle::default();
    let picked = crate::message::FontFamily::from_label("Sans");
    crate::ui::floatbar::StyleEdit::Text(crate::message::TextEdit::Family(Some(picked)))
        .apply_to(&mut sans);
    let dv = viewport(vec![elem("a", sans)]);
    let model = style_scope_for(&[eid("a")], &els(&dv)).expect("model");
    assert_eq!(model.base.font.picker_label(), Some("Noto Sans"));
}

/// `TOILE-UI-161`: an element on the default family and one the picker
/// reset to it agree, so the family does not read as mixed.
#[test]
fn two_elements_on_the_default_family_are_not_mixed() {
    let fresh = ElementStyle::default();
    let mut reset = ElementStyle::default();
    // The picker's "Default" reset names no family, as a fresh element does.
    crate::ui::floatbar::StyleEdit::Text(crate::message::TextEdit::Family(None))
        .apply_to(&mut reset);
    let dv = viewport(vec![elem("a", fresh), elem("b", reset)]);
    let model = style_scope_for(&[eid("a"), eid("b")], &els(&dv)).expect("model");
    assert!(!model.mixed.font_family.is_mixed());
}

#[test]
fn differing_text_decorations_flag_underline_and_strikethrough() {
    let font_with = |underline, strikethrough| crate::message::FontSpec {
        underline,
        strikethrough,
        ..Default::default()
    };
    let a = ElementStyle {
        font: font_with(
            ambre_core::Underline::Plain,
            ambre_core::Strikethrough::Plain,
        ),
        ..ElementStyle::default()
    };
    let b = ElementStyle {
        font: font_with(
            ambre_core::Underline::Underlined,
            ambre_core::Strikethrough::Struck,
        ),
        ..ElementStyle::default()
    };
    let dv = viewport(vec![elem("a", a), elem("b", b)]);
    let model = style_scope_for(&[eid("a"), eid("b")], &els(&dv)).expect("model");
    assert!(model.mixed.underline.is_mixed());
    assert!(model.mixed.strikethrough.is_mixed());
    // The base is the first element; its decorations are off.
    assert_eq!(model.base.font.underline, ambre_core::Underline::Plain);
    assert_eq!(
        model.base.font.strikethrough,
        ambre_core::Strikethrough::Plain
    );
    // Weight / italic agree, so they are not flagged.
    assert!(!model.mixed.bold.is_mixed());
    assert!(!model.mixed.italic.is_mixed());
}

/// A field is mixed across a selection once any pair differs, and a later
/// agreeing pair never clears it.
#[test]
fn a_mixed_field_stays_mixed() {
    assert_eq!(Mix::Uniform | Mix::Uniform, Mix::Uniform);
    let mut field = Mix::Uniform;
    field |= Mix::Mixed;
    field |= Mix::Uniform;
    assert_eq!(field, Mix::Mixed);
}

/// `CHROME-333`: a selection of one element carries its kind and its
/// text, and a selection of two carries neither.
#[test]
fn a_lone_element_carries_its_kind_and_its_text() {
    let mut note = elem("n", ElementStyle::default());
    if let DisplayNode::Element(e) = &mut note {
        e.kind = ElementKind::Sticky;
        e.geom = DisplayGeom::Sticky("  Discovery ".into());
    }
    let dv = viewport(vec![note, elem("r", ElementStyle::default())]);
    let lone = style_scope_for(&[eid("n")], &els(&dv)).and_then(|m| m.lone);
    assert_eq!(
        lone,
        Some(crate::ui::panel::Lone {
            kind: ElementKind::Sticky,
            text: "Discovery".to_owned(),
        })
    );
    let rect = style_scope_for(&[eid("r")], &els(&dv)).and_then(|m| m.lone);
    assert_eq!(
        rect.map(|l| (l.kind, l.text)),
        Some((ElementKind::Shape(ShapeKind::Rect), String::new()))
    );
    // A rectangle that holds a label carries it, trimmed (`TOILE-309`).
    let mut labelled = elem("l", ElementStyle::default());
    if let DisplayNode::Element(e) = &mut labelled {
        e.geom = DisplayGeom::Rect(" Discovery  ".into());
    }
    let dv_l = viewport(vec![labelled]);
    assert_eq!(
        style_scope_for(&[eid("l")], &els(&dv_l)).and_then(|m| m.lone),
        Some(crate::ui::panel::Lone {
            kind: ElementKind::Shape(ShapeKind::Rect),
            text: "Discovery".to_owned(),
        })
    );
    let both = style_scope_for(&[eid("n"), eid("r")], &els(&dv)).expect("a model");
    assert_eq!(both.lone, None);
    // `CHROME-435`: a selection of several carries the kind of each
    // element, in the order of the selection.
    assert_eq!(
        both.kinds,
        vec![ElementKind::Sticky, ElementKind::Shape(ShapeKind::Rect)]
    );
}

/// `TOILE-UI-397`: the font field names the face by its name alone, and the
/// size the selection draws. A rectangle born with an automatic size draws its
/// label at 14 px, which the field reads as 10.5 points. A named size reads as
/// itself, and two elements that draw at different sizes read none.
#[test]
fn the_font_field_reads_the_face_and_the_size_it_draws() {
    use ambre_core::FontSize;
    assert_eq!(crate::message::default_face_name(), "Noto Sans");
    let born = ElementStyle::for_kind(ElementKind::Shape(ShapeKind::Rect));
    let dv = viewport(vec![elem("a", born.clone())]);
    let model = style_scope_for(&[eid("a")], &els(&dv)).expect("model");
    assert_eq!(model.drawn_size, FontSize::new(10.5), "the label size");
    let mut named = born.clone();
    named.font.size = crate::message::FontSizeChoice::from_whole_points(Some(18));
    let dv = viewport(vec![elem("a", born), elem("b", named.clone())]);
    let both = style_scope_for(&[eid("b")], &els(&dv)).expect("model");
    assert_eq!(both.drawn_size, FontSize::new(18.0), "a named size");
    let mixed = style_scope_for(&[eid("a"), eid("b")], &els(&dv)).expect("model");
    assert_eq!(mixed.drawn_size, None, "two sizes read none");
}
