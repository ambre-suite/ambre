//! The turn a frame states for a picture. The frame has the size of the file.
//! It turns about its corner, counter-clockwise, then moves to its place.

use std::f64::consts::{FRAC_PI_2, PI};

use ambre_core::{Doc, Orientation, Point, Px, Size};

use super::{length_pt, length_px};
use crate::report::Outcome;

/// The attributes that show a file turned by `turn` in the box of `size` at
/// `at`. The outcome says whether they do it whole: a mirror is not written.
pub(super) fn placed(
    at: Point<Px<Doc>>,
    size: Size<Px<Doc>>,
    turn: Orientation,
) -> (String, Outcome) {
    let (width, height) = (size.width, size.height);
    let (x, y) = (length_pt(at.x), length_pt(at.y));
    let (right, bottom) = (length_pt(at.x + width), length_pt(at.y + height));
    let (by, x, y) = match turn {
        Orientation::Upright | Orientation::FlipHorizontal => {
            let place = format!("svg:x=\"{x}\" svg:y=\"{y}\" {}", sides(size));
            return (place, outcome(turn));
        }
        Orientation::Rotate90 | Orientation::Transverse => (-FRAC_PI_2, right, y),
        Orientation::Rotate180 | Orientation::FlipVertical => (PI, right, bottom),
        Orientation::Rotate270 | Orientation::Transpose => (FRAC_PI_2, x, bottom),
    };
    let place = format!(
        "{} draw:transform=\"rotate ({by}) translate ({x} {y})\"",
        sides(turn.turned(size))
    );
    (place, outcome(turn))
}

fn sides(size: Size<Px<Doc>>) -> String {
    let (width, height) = (length_pt(size.width), length_pt(size.height));
    format!("svg:width=\"{width}\" svg:height=\"{height}\"")
}

const fn outcome(turn: Orientation) -> Outcome {
    match turn {
        Orientation::Upright
        | Orientation::Rotate90
        | Orientation::Rotate180
        | Orientation::Rotate270 => Outcome::Carried,
        Orientation::FlipHorizontal
        | Orientation::FlipVertical
        | Orientation::Transpose
        | Orientation::Transverse => Outcome::Approximated,
    }
}

/// What the transform of a frame says.
pub(super) struct Transform {
    /// `None` for a turn that is none by quarters.
    pub(super) turn: Option<Orientation>,
    /// Where the turned corner stands.
    to: Point<Px<Doc>>,
}

impl Transform {
    /// The transform `text` spells. A step other than a turn and a move, as a
    /// skew, is no turn by quarters.
    pub(super) fn of(text: &str) -> Self {
        let zero = Px::new(0.0);
        let mut read = Self {
            turn: Some(Orientation::Upright),
            to: Point::new(zero, zero),
        };
        for step in text.split(')') {
            let Some((name, values)) = step.split_once('(') else {
                continue;
            };
            let mut values = values.split([' ', ',']).filter(|value| !value.is_empty());
            match name.trim() {
                "rotate" => read.turn = values.next().and_then(by_quarters),
                "translate" => {
                    let mut next = || values.next().and_then(length_px).unwrap_or(zero);
                    let (x, y) = (next(), next());
                    read.to = Point::new(read.to.x + x, read.to.y + y);
                }
                _ => read.turn = None,
            }
        }
        read
    }

    /// The box in which a file of `size` shows.
    pub(super) fn shown(&self, size: Size<Px<Doc>>) -> (Point<Px<Doc>>, Size<Px<Doc>>) {
        let Point { x, y } = self.to;
        let (width, height) = (size.width, size.height);
        let sideways = Size::new(height, width);
        match self.turn.unwrap_or_default() {
            Orientation::Rotate90 => (Point::new(x - height, y), sideways),
            Orientation::Rotate180 => (Point::new(x - width, y - height), size),
            Orientation::Rotate270 => (Point::new(x, y - width), sideways),
            _ => (self.to, size),
        }
    }
}

/// The turn of `angle` radians counter-clockwise, when it is one by quarters.
fn by_quarters(angle: &str) -> Option<Orientation> {
    // LibreOffice rounds the angle to its hundredth of a degree.
    const SLACK: f64 = 1e-3;
    let quarters = angle.parse::<f64>().ok()?.rem_euclid(2.0 * PI) / FRAC_PI_2;
    let near = |to: f64| (quarters - to).abs() < SLACK;
    if near(0.0) || near(4.0) {
        Some(Orientation::Upright)
    } else if near(1.0) {
        Some(Orientation::Rotate270)
    } else if near(2.0) {
        Some(Orientation::Rotate180)
    } else if near(3.0) {
        Some(Orientation::Rotate90)
    } else {
        None
    }
}
