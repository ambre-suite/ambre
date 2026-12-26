//! The style of an element, one key per field.

use loro::{LoroDoc, LoroMap, LoroValue};

use ambre_core::crdt::CrdtName as _;
use ambre_core::{Bounded, FontFamily, Px, Rgba, StoredBoard};
use ambre_crdt::Fields;

use super::{StyleKey, StyleReading, Styled, read, write};
use crate::message::{
    ConnectorKey, ElementKey, ElementKind, ElementStyle, FlowShape, FontSizeChoice, FontSpec,
    Shadow, ShapeKind,
};

/// A map of a board, under a type and a shape tag.
fn element(kind: &str, shape: Option<&str>) -> Fields<ElementKey> {
    let doc = LoroDoc::new();
    let map = doc
        .get_map("elements")
        .insert_container("e", LoroMap::new())
        .expect("an element map");
    let em = Fields::new(map);
    em.insert(ElementKey::Type, kind).expect("a type");
    if let Some(shape) = shape {
        em.insert(ElementKey::Shape, shape).expect("a shape");
    }
    em
}

/// An arrow of a board.
fn arrow() -> Fields<ConnectorKey> {
    let doc = LoroDoc::new();
    let map = doc.get_map("connectors");
    Fields::new(map.insert_container("c", LoroMap::new()).expect("a map"))
}

/// The style keys a map holds.
fn keys_of<K: Styled>(map: &Fields<K>) -> Vec<&'static str> {
    StyleKey::ALL
        .iter()
        .map(|key| key.as_str())
        .filter(|key| map.map().get(key).is_some())
        .collect()
}

/// A style that differs from every default look in each of its fields.
fn every_field() -> ElementStyle {
    ElementStyle {
        fill: None,
        stroke: Some(Rgba::from_bits(0x0102_0304)),
        stroke_w: Px::<StoredBoard>::new(2.5),
        opacity: Bounded::<ambre_core::Opacity>::new(0.1).expect("an opacity"),
        corner: Px::<StoredBoard>::new(3.5),
        font: FontSpec {
            family: Some(FontFamily::Other("Comic Sans MS".to_owned())),
            size: FontSizeChoice::try_from(7.3).expect("a size"),
            weight: Bounded::<ambre_core::FontWeight>::BOLD,
            italic: ambre_core::Slant::Italic,
            underline: ambre_core::Underline::Underlined,
            strikethrough: ambre_core::Strikethrough::Struck,
        },
        shadow: Some(Shadow {
            color: Rgba::from_bits(0x0506_0708),
            dx: Px::<StoredBoard>::new(-1.0),
            dy: Px::<StoredBoard>::new(2.0),
            blur: Px::<StoredBoard>::new(4.0),
        }),
        text_color: Some(Rgba::from_bits(0xFFFF_FFFF)),
        align: Some(ambre_core::TextAlign::Left),
        place: Some(ambre_core::cell::CellVAlign::Top),
    }
}

/// Every kind and shape an element is born as.
fn kinds() -> Vec<ElementKind> {
    let mut kinds = vec![
        ElementKind::Sticky,
        ElementKind::Text,
        ElementKind::Image,
        ElementKind::Frame,
        ElementKind::Group,
        ElementKind::Drawing,
        ElementKind::Embed,
        ElementKind::DocEmbed,
    ];
    kinds.extend(
        [
            ShapeKind::Rect,
            ShapeKind::Ellipse,
            ShapeKind::Triangle,
            ShapeKind::Line,
            ShapeKind::Path,
            ShapeKind::Flow(FlowShape::Diamond),
            ShapeKind::Flow(FlowShape::Parallelogram),
            ShapeKind::Flow(FlowShape::Cylinder),
            ShapeKind::Flow(FlowShape::Hexagon),
        ]
        .map(ElementKind::Shape),
    );
    kinds
}

/// The map of a fresh element of `kind`.
fn born(kind: ElementKind) -> Fields<ElementKey> {
    let shape = match kind {
        ElementKind::Shape(shape) => Some(shape.tag()),
        _ => None,
    };
    element(kind.type_tag(), shape)
}

/// `TOILE-018`: each field has a key of its own, reads back as it was
/// written, and moves no other. The families, the paints and the sizes keep
/// their value to the bit.
#[test]
fn each_field_has_a_key_of_its_own() {
    let style = every_field();
    for map in [element("shape", Some("rect")), element("sticky", None)] {
        write(&map, &style).expect("the style lands");
        assert_eq!(read(&map), (style.clone(), StyleReading::Whole));
        assert_eq!(keys_of(&map).len(), StyleKey::ALL.len());
        assert!(map.get(ElementKey::Style).is_none(), "no whole register");
    }
    let cm = arrow();
    write(&cm, &style).expect("the style lands");
    assert_eq!(read(&cm), (style.clone(), StyleReading::Whole));

    let one = ElementStyle {
        corner: Px::<StoredBoard>::new(1.0),
        ..read(&element("text", None)).0
    };
    let map = element("text", None);
    write(&map, &one).expect("the style lands");
    assert_eq!(keys_of(&map), ["corner"], "one field, one key");
}

/// `TOILE-372`: the look each kind has with no key is part of the format. A
/// red line here changes stored boards: it needs a schema step.
#[test]
fn the_default_look_of_each_kind_is_frozen() {
    let plain = "0201ffffffff0f01ffe7cc99030000803f0000803f000000000000004041900300000000000000";
    let shape = "0201ffffffff0f01ffe7cc99030000803f0000803f000000000000000000900300000000000000";
    let rect = "0201ffffffff0f01ffe7cc99030000803f0000803f000020410000000000900300000000000000";
    let note = "0201ff95c2f70f00000000000000803f000000000000000000900300000000000000";
    let hex = |style: ElementStyle| -> String {
        style
            .to_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    };
    for (kind, tag, frozen) in [
        ("sticky", None, note),
        ("shape", Some("rect"), rect),
        ("shape", Some("ellipse"), shape),
        ("shape", Some("triangle"), shape),
        ("shape", Some("diamond"), shape),
        ("shape", Some("parallelogram"), shape),
        ("shape", Some("cylinder"), shape),
        ("shape", Some("hexagon"), shape),
        ("shape", Some("a shape of a later build"), shape),
        ("shape", Some("line"), plain),
        ("shape", Some("path"), plain),
        ("text", None, plain),
        ("image", None, plain),
        ("frame", None, plain),
        ("group", None, plain),
        ("drawing", None, plain),
        ("embed", None, plain),
        ("doc_embed", None, plain),
        ("a kind of a later build", None, plain),
    ] {
        assert_eq!(hex(read(&element(kind, tag)).0), frozen, "{kind} {tag:?}");
    }
    let ink = "0201ffffffff0f000000803f0000803f000000000000004041900300000000000000";
    assert_eq!(hex(read(&arrow()).0), ink, "an arrow");
}

/// `TOILE-372`: a fresh element looks as its kind is born, and stores no key.
#[test]
fn a_fresh_element_stores_no_key() {
    for kind in kinds() {
        let map = born(kind);
        write(&map, &ElementStyle::for_kind(kind)).expect("the birth look");
        assert_eq!(keys_of(&map), Vec::<&str>::new(), "{kind:?}");
        assert_eq!(read(&map).0, ElementStyle::for_kind(kind), "{kind:?}");
    }
}

/// `TOILE-373`: a field that goes back to the default loses its key, and one
/// already there writes nothing.
#[test]
fn a_field_back_at_the_default_loses_its_key() {
    let map = element("shape", Some("ellipse"));
    let default = read(&map).0;
    write(&map, &every_field()).expect("the style lands");
    write(&map, &default).expect("the default lands");
    assert_eq!(keys_of(&map), Vec::<&str>::new());
    assert_eq!(read(&map).0, default);
}

/// `TOILE-UI-071`: a board older than version 5 holds the whole style in one
/// register. It reads as it was, and an edit lies over it field by field. A
/// field put back at the default of the kind keeps its key, since the
/// register says otherwise.
#[test]
fn an_older_register_is_the_base_of_its_fields() {
    let old = every_field();
    let map = element("shape", Some("rect"));
    let register = LoroValue::Binary(old.to_bytes().into());
    map.insert(ElementKey::Style, register.clone())
        .expect("the older register");
    assert_eq!(read(&map), (old.clone(), StyleReading::Whole));

    let default = ElementStyle::for_kind(ElementKind::Shape(ShapeKind::Rect));
    write(&map, &default).expect("the default lands");
    assert_eq!(read(&map), (default, StyleReading::Whole));
    write(&map, &old).expect("the older look lands");
    assert_eq!(keys_of(&map), Vec::<&str>::new());
    assert_eq!(map.value(ElementKey::Style), Some(register));
}

/// `SCHEMA-003`: a value no build writes changes its own field alone, and the
/// reading says so. A length past the bound is held (`TOILE-319`).
#[test]
fn a_value_no_build_writes_is_reported_and_moves_no_other_field() {
    for (key, value) in [
        (StyleKey::Fill, LoroValue::I64(1 << 40)),
        (StyleKey::Stroke, LoroValue::I64(-2)),
        (StyleKey::Ink, LoroValue::Bool(true)),
        (StyleKey::StrokeWidth, "wide".into()),
        (StyleKey::Opacity, 7.0.into()),
        (StyleKey::Corner, LoroValue::Null),
        (StyleKey::Family, 3_i64.into()),
        (StyleKey::Size, f64::NAN.into()),
        (StyleKey::Weight, (-4_i64).into()),
        (StyleKey::Italic, 1_i64.into()),
        (StyleKey::Underline, 1_i64.into()),
        (StyleKey::Strike, 1_i64.into()),
        (StyleKey::Shadow, LoroValue::Binary(vec![9; 3].into())),
        (StyleKey::Align, 9_i64.into()),
        (StyleKey::Place, 9_i64.into()),
    ] {
        let map = element("text", None);
        let default = read(&map).0;
        map.map().insert(key.as_str(), value).expect("the value");
        assert_eq!(read(&map), (default, StyleReading::Partial), "{key:?}");
    }
    let map = element("text", None);
    map.insert(ElementKey::Style, LoroValue::Binary(vec![0xFF; 8].into()))
        .expect("a register of no layout");
    assert_eq!(read(&map).1, StyleReading::Partial);

    let map = element("text", None);
    for (key, value) in [(StyleKey::StrokeWidth, 1e30), (StyleKey::Corner, f64::NAN)] {
        map.map().insert(key.as_str(), value).expect("a length");
    }
    let style = read(&map).0;
    assert_eq!(style.stroke_w, crate::message::STYLE_MAX_LENGTH);
    assert_eq!(style.corner, Px::<StoredBoard>::ZERO);
}
