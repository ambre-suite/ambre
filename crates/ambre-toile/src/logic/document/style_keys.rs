//! The style of an element or of an arrow, one key per field (`TOILE-018`).
//!
//! The keys lie in the map of the element itself. A field that reads as the
//! base of its map holds no key, so a fresh element stores none.
//!
//! **The base.** It is the default look of the kind, frozen here
//! (`TOILE-372`). A board older than version 5 holds the whole style in one
//! register instead. That register stays where it is and is the base of its
//! map (`TOILE-UI-071`). So the step to version 5 rewrites no style. An edit
//! that a peer made offline at version 4 still arrives in the register that
//! every peer reads.

use ambre_core::cell::CellVAlign;
use ambre_core::crdt::{CrdtName as _, FieldKey};
use ambre_core::{
    Bounded, Flag as _, FontFamily, FontWeight, Px, Rgba, Slant, StoredBoard, Strikethrough,
    TextAlign, Underline,
};
use ambre_crdt::Fields;
use loro::{LoroValue, ValueOrContainer};

use crate::message::{ConnectorKey, ElementKey, ElementStyle, FontSizeChoice, FontSpec};

ambre_core::crdt_names! {
    /// The keys of the style, in the map of an element or of an arrow.
    pub(crate) enum StyleKey: FieldKey {
        /// The fill, as its RGBA bits, or [`NO_PAINT`].
        Fill = "fill",
        /// The colour of the border, as the fill.
        Stroke = "stroke",
        /// The width of the border.
        StrokeWidth = "stroke_w",
        /// The opacity, from zero to one.
        Opacity = "opacity",
        /// The corner radius.
        Corner = "corner",
        /// The label of the family of the text.
        Family = "family",
        /// The size of the text, in points. Zero is automatic.
        Size = "size",
        /// The weight of the text.
        Weight = "weight",
        /// Whether the text draws in the italic face.
        Italic = "italic",
        /// Whether a line runs under the text.
        Underline = "underline",
        /// Whether a line runs through the text.
        Strike = "strike",
        /// The drop shadow, whole.
        Shadow = "shadow",
        /// The colour of the text, as the fill.
        Ink = "ink",
        /// The code of the alignment of the text.
        Align = "align",
        /// The code of the place of the text in the height.
        Place = "place",
    }
}

/// The stored colour that paints nothing. No RGBA value is negative.
const NO_PAINT: i64 = -1;

/// The stored code of an alignment or a place that follows the kind. No code
/// of either is negative.
const OF_THE_KIND: i64 = -1;

/// Whether each stored field of a style was read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StyleReading {
    /// Every field was read.
    Whole,
    /// A stored value that this build does not read shows as the base. The
    /// user is owed a word about it (`SCHEMA-003`).
    Partial,
}

/// A map that holds the keys of a style.
pub(crate) trait Styled: FieldKey + PartialEq {
    /// The key of the register that holds the whole style of a board older
    /// than version 5.
    const REGISTER: Self;

    /// The default look the format gives a map that names `kind` and `shape`
    /// (`TOILE-372`).
    fn default_look(kind: Option<&str>, shape: Option<&str>) -> ElementStyle;
}

/// The look every default look starts from. Its values are part of the
/// format: a change here changes each stored board (`TOILE-372`).
const fn plain_look() -> ElementStyle {
    ElementStyle {
        fill: Some(Rgba::from_bits(0xFFFF_FFFF)),
        stroke: Some(Rgba::from_bits(0x3333_33FF)),
        stroke_w: Px::<StoredBoard>::new(1.0),
        opacity: Bounded::<ambre_core::Opacity>::OPAQUE,
        corner: Px::<StoredBoard>::ZERO,
        font: FontSpec {
            family: None,
            size: FontSizeChoice::DEFAULT,
            weight: Bounded::<FontWeight>::REGULAR,
            italic: Slant::Upright,
            underline: Underline::Plain,
            strikethrough: Strikethrough::Plain,
        },
        shadow: None,
        text_color: None,
        align: None,
        place: None,
    }
}

impl Styled for ElementKey {
    const REGISTER: Self = Self::Style;

    /// A later build may add a shape or a kind that this one cannot read. A
    /// shape then has the look of an ellipse, and a kind the plain look. So
    /// a build that adds one gives it that look here.
    fn default_look(kind: Option<&str>, shape: Option<&str>) -> ElementStyle {
        let mut look = plain_look();
        match (kind, shape) {
            (Some("sticky"), _) => {
                look.fill = Some(Rgba::from_bits(0xFEF0_8AFF));
                look.stroke = None;
                look.stroke_w = Px::<StoredBoard>::ZERO;
                look.font.size = FontSizeChoice::AUTO;
            }
            (Some("shape"), Some("line" | "path")) => {}
            (Some("shape"), shape) => {
                if shape == Some("rect") {
                    look.corner = Px::<StoredBoard>::new(10.0);
                }
                look.font.size = FontSizeChoice::AUTO;
            }
            _ => {}
        }
        look
    }
}

impl Styled for ConnectorKey {
    const REGISTER: Self = Self::Style;

    /// An arrow names no colour: each screen paints it in the ink of the
    /// ground it shows (`TOILE-UI-452`).
    fn default_look(_: Option<&str>, _: Option<&str>) -> ElementStyle {
        ElementStyle {
            stroke: None,
            ..plain_look()
        }
    }
}

/// A style as its map holds it.
struct Held {
    /// What a field with no key reads as.
    base: ElementStyle,
    /// The base under the stored fields.
    style: ElementStyle,
    /// Whether each stored value was read.
    reading: StyleReading,
}

/// The style the map holds, read in one pass over its keys.
fn held<K: Styled>(map: &Fields<K>) -> Held {
    let (mut kind, mut shape, mut register) = (None, None, None);
    let mut stored = Vec::new();
    map.map().for_each(|key, value| {
        let ValueOrContainer::Value(value) = value else {
            return;
        };
        if let Some(key) = StyleKey::parse(key) {
            stored.push((key, value));
        } else if key == K::REGISTER.as_str() {
            register = Some(value);
        } else if key == ElementKey::Type.as_str() {
            kind = Some(value);
        } else if key == ElementKey::Shape.as_str() {
            shape = Some(value);
        }
    });
    let word = |value: &Option<LoroValue>| match value {
        Some(LoroValue::String(word)) => Some(word.to_string()),
        _ => None,
    };
    let mut reading = StyleReading::Whole;
    let base = match register {
        // An empty register is an element with no style.
        Some(LoroValue::Binary(bytes)) if !bytes.is_empty() => ElementStyle::try_from_bytes(&bytes),
        Some(LoroValue::Binary(_)) | None => Some(K::default_look(
            word(&kind).as_deref(),
            word(&shape).as_deref(),
        )),
        Some(_) => None,
    };
    let base = base.unwrap_or_else(|| {
        reading = StyleReading::Partial;
        K::default_look(word(&kind).as_deref(), word(&shape).as_deref())
    });
    let mut style = base.clone();
    for (key, value) in &stored {
        if take(&mut style, *key, value).is_none() {
            reading = StyleReading::Partial;
        }
    }
    Held {
        base,
        style: style.held(),
        reading,
    }
}

/// The style the map of an element or of an arrow holds.
pub(crate) fn read<K: Styled>(map: &Fields<K>) -> (ElementStyle, StyleReading) {
    let held = held(map);
    (held.style, held.reading)
}

/// Write the fields of `new` that differ from what the map reads as, and no
/// other (`TOILE-UI-067`). A field that goes back to the base loses its key
/// (`TOILE-373`).
pub(crate) fn write<K: Styled>(map: &Fields<K>, new: &ElementStyle) -> loro::LoroResult<()> {
    let new = new.clone().held();
    let held = held(map);
    for &key in StyleKey::ALL {
        let wanted = value_of(&new, key);
        if wanted == value_of(&held.style, key) {
            continue;
        }
        if wanted == value_of(&held.base, key) {
            map.map().delete(key.as_str())?;
        } else {
            map.map().insert(key.as_str(), wanted)?;
        }
    }
    Ok(())
}

/// The value the document holds for field `key` of `style`.
fn value_of(style: &ElementStyle, key: StyleKey) -> LoroValue {
    let paint = |colour: Option<Rgba>| colour.map_or(NO_PAINT, |c| i64::from(c.bits())).into();
    let length = |v: Px<StoredBoard>| f64::from(v.get()).into();
    match key {
        StyleKey::Fill => paint(style.fill),
        StyleKey::Stroke => paint(style.stroke),
        StyleKey::StrokeWidth => length(style.stroke_w),
        StyleKey::Opacity => f64::from(style.opacity.get()).into(),
        StyleKey::Corner => length(style.corner),
        StyleKey::Family => style
            .font
            .family
            .as_ref()
            .map_or("", FontFamily::label)
            .into(),
        StyleKey::Size => f64::from(f32::from(style.font.size)).into(),
        StyleKey::Weight => i64::from(style.font.weight.get()).into(),
        StyleKey::Italic => style.font.italic.as_bool().into(),
        StyleKey::Underline => style.font.underline.as_bool().into(),
        StyleKey::Strike => style.font.strikethrough.as_bool().into(),
        StyleKey::Shadow => LoroValue::Binary(
            postcard::to_allocvec(&style.shadow)
                .unwrap_or_default()
                .into(),
        ),
        StyleKey::Ink => paint(style.text_color),
        StyleKey::Align => style
            .align
            .map_or(OF_THE_KIND, |a| i64::from(a.code()))
            .into(),
        StyleKey::Place => match style.place {
            None => OF_THE_KIND,
            Some(CellVAlign::Top) => 0,
            Some(CellVAlign::Middle) => 1,
            Some(CellVAlign::Bottom) => 2,
        }
        .into(),
    }
}

/// Lay one stored value over `style`, or answer `None` for a value this build
/// does not read, which changes nothing. A peer writes the value.
fn take(style: &mut ElementStyle, key: StyleKey, value: &LoroValue) -> Option<()> {
    match (key, value) {
        (StyleKey::Fill, LoroValue::I64(bits)) => style.fill = paint_of(*bits)?,
        (StyleKey::Stroke, LoroValue::I64(bits)) => style.stroke = paint_of(*bits)?,
        (StyleKey::Ink, LoroValue::I64(bits)) => style.text_color = paint_of(*bits)?,
        (StyleKey::StrokeWidth, LoroValue::Double(v)) => style.stroke_w = Px::new(*v as f32),
        (StyleKey::Corner, LoroValue::Double(v)) => style.corner = Px::new(*v as f32),
        (StyleKey::Opacity, LoroValue::Double(v)) => {
            style.opacity = Bounded::<ambre_core::Opacity>::new(*v as f32)?;
        }
        (StyleKey::Family, LoroValue::String(label)) => {
            style.font.family = (!label.is_empty()).then(|| FontFamily::from_label(label));
        }
        (StyleKey::Size, LoroValue::Double(points)) => {
            style.font.size = FontSizeChoice::try_from(*points as f32).ok()?;
        }
        (StyleKey::Weight, LoroValue::I64(weight)) => {
            style.font.weight = Bounded::<FontWeight>::new(u16::try_from(*weight).ok()?)?;
        }
        (StyleKey::Italic, LoroValue::Bool(on)) => style.font.italic = Slant::from_bool(*on),
        (StyleKey::Underline, LoroValue::Bool(on)) => {
            style.font.underline = Underline::from_bool(*on);
        }
        (StyleKey::Strike, LoroValue::Bool(on)) => {
            style.font.strikethrough = Strikethrough::from_bool(*on);
        }
        (StyleKey::Shadow, LoroValue::Binary(bytes)) => {
            style.shadow = postcard::from_bytes(bytes).ok()?;
        }
        (StyleKey::Align, LoroValue::I64(OF_THE_KIND)) => style.align = None,
        (StyleKey::Align, LoroValue::I64(code)) => {
            style.align = Some(TextAlign::from_code(u8::try_from(*code).ok()?)?);
        }
        (StyleKey::Place, LoroValue::I64(code)) => {
            style.place = match code {
                0 => Some(CellVAlign::Top),
                1 => Some(CellVAlign::Middle),
                2 => Some(CellVAlign::Bottom),
                &OF_THE_KIND => None,
                _ => return None,
            };
        }
        _ => return None,
    }
    Some(())
}

/// The paint a stored colour names, `None` for a number that is no colour.
fn paint_of(bits: i64) -> Option<Option<Rgba>> {
    if bits == NO_PAINT {
        return Some(None);
    }
    u32::try_from(bits)
        .ok()
        .map(|bits| Some(Rgba::from_bits(bits)))
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "style_keys_tests.rs"]
mod tests;
