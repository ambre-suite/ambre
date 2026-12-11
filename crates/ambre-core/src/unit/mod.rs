//! Lengths and angles, one type per unit and per pixel space.
//!
//! A layout measures a page in points and millimetres, lays it out in
//! document pixels, and draws it in pixels of the zoomed view. A bare float
//! lets a value of one reach a place that expects another. Each such slip
//! draws at the wrong size, and the compiler sees none of them. One type per
//! unit keeps them apart:
//!
//! | Type | Unit | Example |
//! | :--- | :--- | :--- |
//! | [`Px`] | a pixel of the space its parameter names (`crate::space`) | a column width, a pointer, a board padding |
//! | [`PrintLength`] | a point or a millimetre, as its parameter names | an indent, a page size |
//! | [`Radians`] | an angle | a rotated element |
//! | [`ViewSpeed`] | view pixels per millisecond | a flick, a glide |
//!
//! A board world unit is a pixel space, so a board length is `Px<Board>`,
//! and the `f32` an element stores is `Px<StoredBoard>`.
//!
//! No type converts into another through `From`. Each conversion is a named
//! method, or a [`Scale`] between two pixel spaces. [`Px::zoomed`] takes the
//! zoom, and [`PrintLength::to_doc_px`] applies the fixed ratio of the two
//! units. The density is the drawing surface's concern, so `ambre-canvas`
//! reads and keeps it (`CANVAS-031`).

use std::marker::PhantomData;
use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::font::PX_PER_PT;
use crate::scale::Scale;
use crate::space::{
    Board, CanvasCss, Css, Doc, Float, Rescale, Scalar, ScalesTo, Space, StoredBoard, Surface, View,
};
use crate::span::{FracMs, TimeSpan};

/// A point, a displacement and a size of one space.
mod geometry;
/// Print lengths: [`PrintLength`] over [`Pt`] and [`Mm`].
mod print;
/// A length in one pixel space, and a speed on the view: [`Px`], [`ViewSpeed`].
mod px;
/// An angle: [`Radians`].
mod radians;

pub use print::{Mm, PrintLength, PrintUnit, Pt};

pub use geometry::{Point, Size, Vector};
pub use px::{PX_PER_MM, Px, ViewSpeed};
pub use radians::Radians;

/// The unit tests of this module.
#[cfg(test)]
#[path = "unit_tests.rs"]
mod tests;
