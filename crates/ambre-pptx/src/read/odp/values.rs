//! The attribute values of the format: ids, lengths, colours, numbers and the
//! placement of a shape.

use ambre_core::{PrintLength, Pt, Radians, Rgba};

use crate::model::{Site, SlidePoint};
use crate::read::frame::{Flip, Frame, Mirror};
use crate::read::package::EMU_PER_PT;
use crate::read::xml::{Element, Ns};

/// The id a connector names an item by: `draw:id`, or the `xml:id` of a
/// newer writer.
pub(super) fn item_id(item: &Element) -> Option<&str> {
    item.attr_in(Ns::Draw, "id")
        .or_else(|| item.attr_in(Ns::Xml, "id"))
}

/// The site of `placement` whose edge middle lies nearest `at`: where a
/// connector holds on when the file names no glue point.
pub(super) fn nearest_site(placement: &crate::model::Placement, at: SlidePoint) -> Site {
    let (x, y) = (placement.origin.x.get(), placement.origin.y.get());
    let (w, h) = (placement.width.get(), placement.height.get());
    let sites = [
        (Site::Top, x + w / 2.0, y),
        (Site::Right, x + w, y + h / 2.0),
        (Site::Bottom, x + w / 2.0, y + h),
        (Site::Left, x, y + h / 2.0),
    ];
    let distance = |sx: f32, sy: f32| (sx - at.x.get()).powi(2) + (sy - at.y.get()).powi(2);
    sites
        .iter()
        .min_by(|a, b| distance(a.1, a.2).total_cmp(&distance(b.1, b.2)))
        .map_or(Site::Top, |s| s.0)
}

/// Every element under `root`, at any depth.
pub(super) fn descendants(root: &Element) -> impl Iterator<Item = &Element> {
    let mut stack: Vec<&Element> = root.elements().collect();
    std::iter::from_fn(move || {
        let next = stack.pop()?;
        stack.extend(next.elements());
        Some(next)
    })
}

/// A length ODF spells, a number and its unit, on the grid of English
/// Metric Units. A PowerPoint part spells every length on that grid, so
/// the same file saved as `.pptx` reads the same.
pub(super) fn length(spelled: &str) -> Option<PrintLength<Pt>> {
    let spelled = spelled.trim();
    let split = spelled
        .find(|c: char| c.is_ascii_alphabetic() || c == '%')
        .unwrap_or(spelled.len());
    let (number, unit) = spelled.split_at(split);
    let value = number
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())?;
    let factor = match unit.trim() {
        "pt" => 1.0,
        "cm" => 72.0 / 2.54,
        "mm" => 72.0 / 25.4,
        "in" | "inch" => 72.0,
        "pc" => 12.0,
        "px" => 0.75,
        _ => return None,
    };
    let emu = (value * factor * f64::from(EMU_PER_PT)).round();
    Some(PrintLength::<Pt>::new((emu / f64::from(EMU_PER_PT)) as f32))
}

/// A colour ODF spells, `#rrggbb`, opaque.
pub(super) fn colour(spelled: &str) -> Option<Rgba> {
    let hex = spelled.trim().strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    u32::from_str_radix(hex, 16)
        .ok()
        .map(|rgb| Rgba::from_bits((rgb << 8) | 0xFF))
}

/// The numbers of a list ODF spells, split on white space and commas.
pub(super) fn numbers(spelled: &str) -> Vec<f32> {
    spelled
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .collect()
}

/// The box `item` fills on the page, unrotated, and its turn about its
/// centre, clockwise. A line and a connector give their two ends, and the
/// box between them carries the flips that order them.
///
/// `draw:transform` applies its steps in the order it lists them: LibreOffice
/// writes a turn about the corner, then the place of that corner. The box
/// keeps its centre, and the turn lands on the grid of a 60 000th of a
/// degree, as a PowerPoint part spells it.
pub(super) fn placed(item: &Element) -> Option<Frame> {
    let points = |spelled: &str| length(spelled).map(|l| f64::from(l.get()));
    // A point the map moved, back on the grid of English Metric Units.
    let on_grid = |points: f64| {
        let emu = (points * f64::from(EMU_PER_PT)).round();
        PrintLength::<Pt>::new((emu / f64::from(EMU_PER_PT)) as f32)
    };
    // The affine map of `draw:transform`: x' = a x + c y + e, y' = b x + d y + f.
    let mut m = [1.0_f64, 0.0, 0.0, 1.0, 0.0, 0.0];
    if let Some(spelled) = item.attr_in(Ns::Draw, "transform") {
        let mut rest = spelled;
        while let Some(open) = rest.find('(') {
            let name = rest[..open].trim().trim_start_matches(',').trim();
            let close = rest[open..].find(')')? + open;
            let args: Vec<&str> = rest[open + 1..close]
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|s| !s.is_empty())
                .collect();
            let number = |i: usize| args.get(i).and_then(|v| v.parse::<f64>().ok());
            let len = |i: usize| {
                args.get(i)
                    .and_then(|v| points(v).or_else(|| v.parse::<f64>().ok()))
            };
            let step = match name {
                "rotate" => {
                    let angle = number(0)?;
                    let (sin, cos) = angle.sin_cos();
                    [cos, -sin, sin, cos, 0.0, 0.0]
                }
                "translate" => [1.0, 0.0, 0.0, 1.0, len(0)?, len(1).unwrap_or(0.0)],
                "scale" => {
                    let sx = number(0)?;
                    [sx, 0.0, 0.0, number(1).unwrap_or(sx), 0.0, 0.0]
                }
                "skewX" => [1.0, 0.0, number(0)?.tan(), 1.0, 0.0, 0.0],
                "skewY" => [1.0, number(0)?.tan(), 0.0, 1.0, 0.0, 0.0],
                "matrix" => [
                    number(0)?,
                    number(1)?,
                    number(2)?,
                    number(3)?,
                    len(4)?,
                    len(5)?,
                ],
                _ => return None,
            };
            // The step applies after the steps before it.
            m = [
                step[0] * m[0] + step[2] * m[1],
                step[1] * m[0] + step[3] * m[1],
                step[0] * m[2] + step[2] * m[3],
                step[1] * m[2] + step[3] * m[3],
                step[0] * m[4] + step[2] * m[5] + step[4],
                step[1] * m[4] + step[3] * m[5] + step[5],
            ];
            rest = &rest[close + 1..];
        }
    }
    if m.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let apply = |x: f64, y: f64| (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]);
    let attr = |ns: Ns, name: &str| item.attr_in(ns, name).and_then(points);
    if let (Some(x1), Some(y1), Some(x2), Some(y2)) = (
        attr(Ns::Svg, "x1"),
        attr(Ns::Svg, "y1"),
        attr(Ns::Svg, "x2"),
        attr(Ns::Svg, "y2"),
    ) {
        let (x1, y1) = apply(x1, y1);
        let (x2, y2) = apply(x2, y2);
        let (x1, y1, x2, y2) = (on_grid(x1), on_grid(y1), on_grid(x2), on_grid(y2));
        let mirror = |flipped: bool| {
            if flipped {
                Mirror::Mirrored
            } else {
                Mirror::Kept
            }
        };
        return Some(Frame {
            x: x1.min(x2),
            y: y1.min(y2),
            width: PrintLength::<Pt>::new((x2.get() - x1.get()).abs()),
            height: PrintLength::<Pt>::new((y2.get() - y1.get()).abs()),
            rotation: Radians::ZERO,
            flip: Flip {
                horizontal: mirror(x2 < x1),
                vertical: mirror(y2 < y1),
            },
        });
    }
    let (width, height) = match (attr(Ns::Svg, "width"), attr(Ns::Svg, "height")) {
        (Some(w), Some(h)) => (w.max(0.0), h.max(0.0)),
        _ => {
            // A circle names its centre and its radius.
            let r = attr(Ns::Svg, "r")?;
            let (cx, cy) = (attr(Ns::Svg, "cx")?, attr(Ns::Svg, "cy")?);
            return Some(Frame {
                x: on_grid(cx - r),
                y: on_grid(cy - r),
                width: on_grid(2.0 * r),
                height: on_grid(2.0 * r),
                rotation: Radians::ZERO,
                flip: Flip::default(),
            });
        }
    };
    let x = attr(Ns::Svg, "x").unwrap_or(0.0);
    let y = attr(Ns::Svg, "y").unwrap_or(0.0);
    let (cx, cy) = apply(x + width / 2.0, y + height / 2.0);
    // A scale stretches the box; a turn of the map is the turn of the item,
    // counterclockwise in ODF and clockwise in the deck.
    let width = width * m[0].hypot(m[1]);
    let height = height * m[2].hypot(m[3]);
    let degrees = m[1].atan2(m[0]).to_degrees().rem_euclid(360.0);
    let sixtieths = (degrees * 60_000.0).round() % 21_600_000.0;
    let rotation = if sixtieths == 0.0 {
        Radians::ZERO
    } else {
        Radians::new((sixtieths / 60_000.0).to_radians())
    };
    let mirror = |name: &str| {
        let flipped = item
            .child(Ns::Draw, "enhanced-geometry")
            .and_then(|g| g.attr_in(Ns::Draw, name))
            == Some("true");
        if flipped {
            Mirror::Mirrored
        } else {
            Mirror::Kept
        }
    };
    let width_on_grid = on_grid(width);
    let height_on_grid = on_grid(height);
    Some(Frame {
        x: on_grid(cx - width / 2.0),
        y: on_grid(cy - height / 2.0),
        width: width_on_grid,
        height: height_on_grid,
        rotation,
        flip: Flip {
            horizontal: mirror("mirror-horizontal"),
            vertical: mirror("mirror-vertical"),
        },
    })
}
