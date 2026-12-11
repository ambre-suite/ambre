//! The frame of an item: its offset, its extent, its flips and its rotation,
//! and the transform a group applies to its children.

use ambre_core::{PrintLength, Pt, Radians};

use super::package::{EMU_PER_PT, length};
use super::xml::{Element, Ns};
use crate::model::{Geometry, PathSegment, Placement, SlidePoint};

/// The box of an item: its corner, its size, its rotation and its flips.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    pub(super) x: PrintLength<Pt>,
    pub(super) y: PrintLength<Pt>,
    pub(super) width: PrintLength<Pt>,
    pub(super) height: PrintLength<Pt>,
    pub(super) rotation: Radians,
    pub(super) flip: Flip,
}

/// Whether an item is mirrored across each axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Flip {
    pub(super) horizontal: Mirror,
    pub(super) vertical: Mirror,
}

/// Whether an item is mirrored across one axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Mirror {
    #[default]
    Kept,
    Mirrored,
}

impl Mirror {
    /// The mirror the flip attribute `name` of `xfrm` names.
    fn of(xfrm: &Element, name: &str) -> Self {
        if xfrm.attr(name) == Some("1") {
            Self::Mirrored
        } else {
            Self::Kept
        }
    }
}

impl Frame {
    /// The box `xfrm`, an `a:xfrm` or a `p:xfrm`, holds.
    pub(super) fn of(xfrm: &Element) -> Option<Self> {
        let off = xfrm.child(Ns::A, "off")?;
        let ext = xfrm.child(Ns::A, "ext")?;
        let rotation = xfrm
            .attr("rot")
            .and_then(|r| r.parse::<f64>().ok())
            .filter(|r| r.is_finite())
            .map_or(Radians::ZERO, |r| Radians::new((r / 60_000.0).to_radians()));
        Some(Self {
            x: length(off, "x")?,
            y: length(off, "y")?,
            width: length(ext, "cx")?.max(PrintLength::<Pt>::ZERO),
            height: length(ext, "cy")?.max(PrintLength::<Pt>::ZERO),
            rotation,
            flip: Flip {
                horizontal: Mirror::of(xfrm, "flipH"),
                vertical: Mirror::of(xfrm, "flipV"),
            },
        })
    }

    pub(super) fn placement(&self) -> Placement {
        Placement {
            origin: SlidePoint {
                x: self.x,
                y: self.y,
            },
            width: self.width,
            height: self.height,
            rotation: self.rotation,
        }
    }

    /// The two ends of a line drawn corner to corner in this box, the
    /// flips applied.
    pub(super) fn ends(&self) -> (SlidePoint, SlidePoint) {
        let (left, right) = (
            self.x,
            PrintLength::<Pt>::new(self.x.get() + self.width.get()),
        );
        let (top, bottom) = (
            self.y,
            PrintLength::<Pt>::new(self.y.get() + self.height.get()),
        );
        let (x0, x1) = match self.flip.horizontal {
            Mirror::Mirrored => (right, left),
            Mirror::Kept => (left, right),
        };
        let (y0, y1) = match self.flip.vertical {
            Mirror::Mirrored => (bottom, top),
            Mirror::Kept => (top, bottom),
        };
        (SlidePoint { x: x0, y: y0 }, SlidePoint { x: x1, y: y1 })
    }

    /// A line across this box. The model's line runs from the top-left
    /// corner; a flipped one is a path of its two ends.
    pub(super) fn line(&self) -> Geometry {
        if self.flip.horizontal == self.flip.vertical {
            return Geometry::Line;
        }
        let (start, end) = self.ends();
        Geometry::Freeform(vec![PathSegment::MoveTo(start), PathSegment::LineTo(end)])
    }
}

/// The map from the coordinates of a group's children onto the slide: a
/// scale and an offset per axis.
#[derive(Clone, Copy, Debug)]
pub(super) struct Transform {
    scale_x: f32,
    scale_y: f32,
    dx: PrintLength<Pt>,
    dy: PrintLength<Pt>,
}

impl Transform {
    pub(super) const IDENTITY: Self = Self {
        scale_x: 1.0,
        scale_y: 1.0,
        dx: PrintLength::<Pt>::ZERO,
        dy: PrintLength::<Pt>::ZERO,
    };

    /// The map a group's `a:xfrm` makes from its child space, `chOff` and
    /// `chExt`, onto its own box, `off` and `ext`.
    pub(super) fn group(xfrm: &Element) -> Self {
        let pair = |name: &str, x: &str, y: &str| {
            let e = xfrm.child(Ns::A, name)?;
            Some((length(e, x)?.get(), length(e, y)?.get()))
        };
        let (Some((ox, oy)), Some((ew, eh)), Some((cx, cy)), Some((cw, ch))) = (
            pair("off", "x", "y"),
            pair("ext", "cx", "cy"),
            pair("chOff", "x", "y"),
            pair("chExt", "cx", "cy"),
        ) else {
            return Self::IDENTITY;
        };
        let ratio = |own: f32, child: f32| if child > 0.0 { own / child } else { 1.0 };
        let (sx, sy) = (ratio(ew, cw), ratio(eh, ch));
        Self {
            scale_x: sx,
            scale_y: sy,
            dx: PrintLength::<Pt>::new(ox - cx * sx),
            dy: PrintLength::<Pt>::new(oy - cy * sy),
        }
    }

    /// This map, after `inner`: a child of a nested group goes through the
    /// inner group first.
    pub(super) fn then(self, inner: Self) -> Self {
        Self {
            scale_x: self.scale_x * inner.scale_x,
            scale_y: self.scale_y * inner.scale_y,
            dx: PrintLength::<Pt>::new(self.dx.get() + self.scale_x * inner.dx.get()),
            dy: PrintLength::<Pt>::new(self.dy.get() + self.scale_y * inner.dy.get()),
        }
    }

    pub(super) fn frame(self, frame: Frame) -> Frame {
        Frame {
            x: PrintLength::<Pt>::new(self.dx.get() + frame.x.get() * self.scale_x),
            y: PrintLength::<Pt>::new(self.dy.get() + frame.y.get() * self.scale_y),
            width: PrintLength::<Pt>::new(frame.width.get() * self.scale_x),
            height: PrintLength::<Pt>::new(frame.height.get() * self.scale_y),
            ..frame
        }
    }
}

/// The path of a custom geometry, in slide coordinates, and whether every
/// step of it is exact. An arc lands as a line to its end.
pub(super) fn custom_path(custom: &Element, frame: &Frame) -> Option<(Vec<PathSegment>, bool)> {
    let mut out = Vec::new();
    let mut exact = true;
    for path in custom
        .child(Ns::A, "pathLst")?
        .elements()
        .filter(|e| e.is(Ns::A, "path"))
    {
        let units = |name: &str, side: PrintLength<Pt>| {
            path.attr(name)
                .and_then(|v| v.parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v > 0.0)
                .map_or(1.0, |v| side.get() / v)
        };
        // A path names its own coordinate space, `w` by `h`; zero maps it
        // in English Metric Units.
        let sx = if path.attr("w").is_some() {
            units("w", frame.width)
        } else {
            1.0 / EMU_PER_PT
        };
        let sy = if path.attr("h").is_some() {
            units("h", frame.height)
        } else {
            1.0 / EMU_PER_PT
        };
        let point = |pt: &Element| -> Option<SlidePoint> {
            let x = pt
                .attr("x")?
                .parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())?;
            let y = pt
                .attr("y")?
                .parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())?;
            Some(SlidePoint {
                x: PrintLength::<Pt>::new(frame.x.get() + x * sx),
                y: PrintLength::<Pt>::new(frame.y.get() + y * sy),
            })
        };
        let points = |step: &Element| -> Vec<SlidePoint> {
            step.elements()
                .filter(|e| e.is(Ns::A, "pt"))
                .filter_map(point)
                .collect()
        };
        for step in path.elements() {
            let pts = points(step);
            match (step.name(), pts.as_slice()) {
                ("moveTo", [p]) => out.push(PathSegment::MoveTo(*p)),
                ("lnTo", [p]) => out.push(PathSegment::LineTo(*p)),
                ("quadBezTo", [control, end]) => out.push(PathSegment::QuadTo {
                    control: *control,
                    end: *end,
                }),
                ("cubicBezTo", [first, second, end]) => out.push(PathSegment::CubicTo {
                    first: *first,
                    second: *second,
                    end: *end,
                }),
                ("close", []) => out.push(PathSegment::Close),
                _ => exact = false,
            }
        }
    }
    (!out.is_empty()).then_some((out, exact))
}
