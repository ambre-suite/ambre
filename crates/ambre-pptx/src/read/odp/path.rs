//! The paths of a shape: an SVG path and an enhanced geometry path, read into
//! the segments of the model.

use ambre_core::{PrintLength, Pt};

use super::values::numbers;
use crate::model::{PathSegment, SlidePoint};
use crate::read::frame::{Frame, Mirror};
use crate::read::xml::{Element, Ns};

/// Whether every step of a path read as the file spells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Exactness {
    Exact,
    /// An arc landed as a line to its end.
    Approximated,
}

/// The steps of a path the reader read, and whether each read exactly.
pub(super) struct ReadPath {
    pub(super) steps: Vec<PathSegment>,
    pub(super) exactness: Exactness,
}

/// The steps of an SVG path, `svg:d`, each point through `map`. An arc
/// lands as a line to its end. A step that breaks the grammar ends the
/// path there.
pub(super) fn svg_path(spelled: &str, map: impl Fn(f32, f32) -> SlidePoint) -> ReadPath {
    let mut out = ReadPath {
        steps: Vec::new(),
        exactness: Exactness::Exact,
    };
    let tokens = path_tokens(spelled);
    let mut rest = tokens.as_slice();
    let (mut x, mut y) = (0.0_f32, 0.0_f32);
    let (mut start_x, mut start_y) = (0.0_f32, 0.0_f32);
    // The control point a smooth curve reflects.
    let mut last_control: Option<(f32, f32)> = None;
    let mut command = 'M';
    while let Some(token) = rest.first() {
        if let PathToken::Command(c) = *token {
            command = c;
            rest = rest.get(1..).unwrap_or_default();
            if c.eq_ignore_ascii_case(&'Z') {
                out.steps.push(PathSegment::Close);
                (x, y) = (start_x, start_y);
                last_control = None;
                continue;
            }
        }
        let arity = match command.to_ascii_uppercase() {
            'M' | 'L' | 'T' => 2,
            'H' | 'V' => 1,
            'C' => 6,
            'S' | 'Q' => 4,
            'A' => 7,
            _ => return out,
        };
        let args: Vec<f32> = rest
            .iter()
            .take(arity)
            .map_while(|t| match t {
                PathToken::Number(n) => Some(*n),
                PathToken::Command(_) => None,
            })
            .collect();
        if args.len() != arity {
            return out;
        }
        rest = rest.get(arity..).unwrap_or_default();
        let relative = command.is_ascii_lowercase();
        let abs = |px: f32, py: f32| {
            if relative { (x + px, y + py) } else { (px, py) }
        };
        let reflected = last_control.map_or((x, y), |(cx, cy)| (2.0 * x - cx, 2.0 * y - cy));
        let cubic = |first: (f32, f32), second: (f32, f32), end: (f32, f32)| PathSegment::CubicTo {
            first: map(first.0, first.1),
            second: map(second.0, second.1),
            end: map(end.0, end.1),
        };
        let quad = |control: (f32, f32), end: (f32, f32)| PathSegment::QuadTo {
            control: map(control.0, control.1),
            end: map(end.0, end.1),
        };
        match (command.to_ascii_uppercase(), args.as_slice()) {
            ('M', [px, py]) => {
                (x, y) = abs(*px, *py);
                (start_x, start_y) = (x, y);
                out.steps.push(PathSegment::MoveTo(map(x, y)));
                // Pairs after a move are lines.
                command = if relative { 'l' } else { 'L' };
                last_control = None;
            }
            ('L', [px, py]) => {
                (x, y) = abs(*px, *py);
                out.steps.push(PathSegment::LineTo(map(x, y)));
                last_control = None;
            }
            ('H', [px]) => {
                x = if relative { x + px } else { *px };
                out.steps.push(PathSegment::LineTo(map(x, y)));
                last_control = None;
            }
            ('V', [py]) => {
                y = if relative { y + py } else { *py };
                out.steps.push(PathSegment::LineTo(map(x, y)));
                last_control = None;
            }
            ('C', [x1, y1, x2, y2, ex, ey]) => {
                let (first, second, end) = (abs(*x1, *y1), abs(*x2, *y2), abs(*ex, *ey));
                out.steps.push(cubic(first, second, end));
                last_control = Some(second);
                (x, y) = end;
            }
            ('S', [x2, y2, ex, ey]) => {
                let (second, end) = (abs(*x2, *y2), abs(*ex, *ey));
                out.steps.push(cubic(reflected, second, end));
                last_control = Some(second);
                (x, y) = end;
            }
            ('Q', [cx, cy, ex, ey]) => {
                let (control, end) = (abs(*cx, *cy), abs(*ex, *ey));
                out.steps.push(quad(control, end));
                last_control = Some(control);
                (x, y) = end;
            }
            ('T', [ex, ey]) => {
                let end = abs(*ex, *ey);
                out.steps.push(quad(reflected, end));
                last_control = Some(reflected);
                (x, y) = end;
            }
            ('A', [.., ex, ey]) => {
                (x, y) = abs(*ex, *ey);
                out.steps.push(PathSegment::LineTo(map(x, y)));
                out.exactness = Exactness::Approximated;
                last_control = None;
            }
            _ => return out,
        }
    }
    out
}

/// One token of an SVG path: a command letter, or a number.
#[derive(Clone, Copy, Debug, PartialEq)]
enum PathToken {
    Command(char),
    Number(f32),
}

/// The tokens of an SVG path. A number ends where a sign, a second point,
/// a letter or a separator starts the next one.
fn path_tokens(spelled: &str) -> Vec<PathToken> {
    let mut out = Vec::new();
    let mut number = String::new();
    let flush = |number: &mut String, out: &mut Vec<PathToken>| {
        if let Ok(v) = number.parse::<f32>()
            && v.is_finite()
        {
            out.push(PathToken::Number(v));
        }
        number.clear();
    };
    for c in spelled.chars() {
        match c {
            '0'..='9' => number.push(c),
            '.' => {
                if number.contains('.') && !number.contains(['e', 'E']) {
                    flush(&mut number, &mut out);
                }
                number.push(c);
            }
            '-' | '+' => {
                if !(number.ends_with('e') || number.ends_with('E')) {
                    flush(&mut number, &mut out);
                }
                number.push(c);
            }
            'e' | 'E' if !number.is_empty() => number.push(c),
            c if c.is_ascii_alphabetic() => {
                flush(&mut number, &mut out);
                out.push(PathToken::Command(c));
            }
            _ => flush(&mut number, &mut out),
        }
    }
    flush(&mut number, &mut out);
    out
}

/// The path of an enhanced geometry, in the view box of the geometry. It
/// reads when every step is a plain point: `M`, `L`, `C`, `Q`, `Z` or `N`.
/// A formula, a modifier or an arc leaves the path unread.
pub(super) fn enhanced_path(geometry: &Element, frame: &Frame) -> Option<Vec<PathSegment>> {
    let view = numbers(geometry.attr_in(Ns::Svg, "viewBox")?);
    let [min_x, min_y, view_w, view_h] = view.as_slice() else {
        return None;
    };
    if *view_w <= 0.0 || *view_h <= 0.0 {
        return None;
    }
    let (sx, sy) = (frame.width.get() / view_w, frame.height.get() / view_h);
    let horizontal = frame.flip.horizontal == Mirror::Mirrored;
    let vertical = frame.flip.vertical == Mirror::Mirrored;
    let map = |x: f32, y: f32| {
        let (mut px, mut py) = ((x - min_x) * sx, (y - min_y) * sy);
        if horizontal {
            px = frame.width.get() - px;
        }
        if vertical {
            py = frame.height.get() - py;
        }
        SlidePoint {
            x: PrintLength::<Pt>::new(frame.x.get() + px),
            y: PrintLength::<Pt>::new(frame.y.get() + py),
        }
    };
    let spelled = geometry.attr_in(Ns::Draw, "enhanced-path")?;
    let mut out = Vec::new();
    let mut command = None;
    let mut pending: Vec<f32> = Vec::new();
    for token in spelled.split_whitespace() {
        if let Ok(v) = token.parse::<f32>() {
            if !v.is_finite() {
                return None;
            }
            pending.push(v);
        } else {
            match token {
                "M" | "L" | "C" | "Q" => command = token.chars().next(),
                "Z" => {
                    out.push(PathSegment::Close);
                    command = None;
                }
                "N" | "F" | "S" => command = None,
                _ => return None,
            }
            continue;
        }
        let arity = match command? {
            'C' => 6,
            'Q' => 4,
            _ => 2,
        };
        if pending.len() < arity {
            continue;
        }
        let p = std::mem::take(&mut pending);
        out.push(match (command?, p.as_slice()) {
            ('M', [x, y]) => PathSegment::MoveTo(map(*x, *y)),
            ('L', [x, y]) => PathSegment::LineTo(map(*x, *y)),
            ('C', [x1, y1, x2, y2, x, y]) => PathSegment::CubicTo {
                first: map(*x1, *y1),
                second: map(*x2, *y2),
                end: map(*x, *y),
            },
            ('Q', [cx, cy, x, y]) => PathSegment::QuadTo {
                control: map(*cx, *cy),
                end: map(*x, *y),
            },
            _ => return None,
        });
        if command == Some('M') {
            command = Some('L');
        }
    }
    (!out.is_empty() && pending.is_empty()).then_some(out)
}
