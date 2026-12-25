//! The marks of a run: those its tags set and those its style declarations
//! set, and the values they read.

use ambre_core::{FontSize, Rgb, Rgba};
use ambre_prose_form::clip::{safe_family, safe_link};

use crate::engine::prose::html_read::mark_root::{MarkRoot, MarkValue};
use crate::engine::prose::html_read::state::Flow;
use crate::engine::prose::html_read::values::{canonical_color, parse_hex, pasted_size};
use crate::markup::{HtmlAttr, attr};

/// The largest font size a Prose document carries: 1638 points, the cap of
/// the word-processing formats (`CANVAS-088`).
pub(super) const FONT_SIZE_MAX: FontSize = FontSize::from_whole_points(1638);

/// The style properties a paste reads. Any other is kept as `Other` and
/// read by nothing.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CssProperty {
    Display,
    MsoList,
    FontWeight,
    FontStyle,
    /// `text-decoration` or `text-decoration-line`.
    TextDecoration,
    VerticalAlign,
    Color,
    /// `background-color` or `background`.
    Background,
    FontSize,
    FontFamily,
    Width,
    Height,
    Other,
}

impl CssProperty {
    /// The property a declaration names, its case ignored.
    fn of(name: &str) -> Self {
        match name.trim().to_ascii_lowercase().as_str() {
            "display" => Self::Display,
            "mso-list" => Self::MsoList,
            "font-weight" => Self::FontWeight,
            "font-style" => Self::FontStyle,
            "text-decoration" | "text-decoration-line" => Self::TextDecoration,
            "vertical-align" => Self::VerticalAlign,
            "color" => Self::Color,
            "background-color" | "background" => Self::Background,
            "font-size" => Self::FontSize,
            "font-family" => Self::FontFamily,
            "width" => Self::Width,
            "height" => Self::Height,
            _ => Self::Other,
        }
    }
}

/// The declarations of an element's style attribute, parsed once: each
/// property with its value, `!important` and the spaces around it dropped.
pub(super) struct Declarations<'a>(Vec<(CssProperty, &'a str)>);

impl<'a> Declarations<'a> {
    /// The declarations `style` holds, in their order.
    pub(super) fn of(style: &'a str) -> Self {
        Self(
            style
                .split(';')
                .filter_map(|declaration| {
                    let (name, value) = declaration.split_once(':')?;
                    let value = value.trim();
                    let value = value.strip_suffix("!important").unwrap_or(value).trim();
                    Some((CssProperty::of(name), value))
                })
                .collect(),
        )
    }

    /// Whether the style hides the element: `display: none`, or Word's
    /// `mso-list: Ignore` on a list marker it draws as text.
    pub(super) fn hidden(&self) -> bool {
        self.0.iter().any(|(property, value)| {
            let value = value.to_ascii_lowercase();
            (*property == CssProperty::Display && value == "none")
                || (*property == CssProperty::MsoList && value == "ignore")
        })
    }

    /// Whether the style names `property` at all.
    pub(super) fn names(&self, property: CssProperty) -> bool {
        self.0.iter().any(|(named, _)| *named == property)
    }

    /// The value the style gives `property`, the last one where it names two.
    pub(super) fn value(&self, property: CssProperty) -> Option<&'a str> {
        let mut named = self.0.iter().rev();
        named.find_map(|(name, value)| (*name == property).then_some(*value))
    }
}

/// What an element or a declaration does to one mark.
pub(super) enum Change {
    /// Set the mark to a value the paste keeps.
    Set(MarkRoot, MarkValue),
    /// Clear the mark.
    Clear(MarkRoot),
}

/// The change that sets `key` to `raw`, or `None` for a value the paste
/// does not keep (`PROSE-UI-220`). The walk spells a colour and a size
/// itself, in the one spelling the document stores. So only a flag, a link
/// and a family name are checked here, by the rules Prose's paste applies.
fn set(key: MarkRoot, raw: &str) -> Option<Change> {
    let kept = match key {
        MarkRoot::Link => safe_link(raw),
        MarkRoot::FontFamily => safe_family(raw),
        MarkRoot::Bold
        | MarkRoot::Italic
        | MarkRoot::Underline
        | MarkRoot::Strike
        | MarkRoot::Superscript
        | MarkRoot::Subscript
        | MarkRoot::Code => raw.is_empty(),
        MarkRoot::Ink | MarkRoot::Highlight | MarkRoot::FontSize => true,
    };
    kept.then(|| Change::Set(key, raw.to_owned()))
}

/// The change that turns on the mark whose presence is the formatting.
fn on(key: MarkRoot) -> Option<Change> {
    set(key, "")
}

/// The marks an element's name stands for.
pub(super) fn tag_marks(tag: &str, attrs: &[HtmlAttr], flow: Flow) -> Vec<Change> {
    let change = match tag {
        "b" | "strong" => on(MarkRoot::Bold),
        "i" | "em" | "cite" | "dfn" | "var" => on(MarkRoot::Italic),
        "u" | "ins" => on(MarkRoot::Underline),
        "s" | "strike" | "del" => on(MarkRoot::Strike),
        "sup" => on(MarkRoot::Superscript),
        "sub" => on(MarkRoot::Subscript),
        "code" | "kbd" | "samp" | "tt" if flow == Flow::Normal => on(MarkRoot::Code),
        "a" => attr(attrs, "href")
            .map(str::trim)
            .and_then(|href| set(MarkRoot::Link, href)),
        _ => None,
    };
    change.into_iter().collect()
}

/// The marks a style attribute's declarations stand for. Black ink and a
/// white or transparent background are the page's defaults. The author did
/// not choose them, so they clear the mark rather than set it.
pub(super) fn style_marks(style: &Declarations<'_>) -> Vec<Change> {
    let mut changes = Vec::new();
    for &(property, value) in &style.0 {
        let lower = value.to_ascii_lowercase();
        match property {
            CssProperty::FontWeight => {
                let bold = match lower.as_str() {
                    "bold" | "bolder" => Some(true),
                    "normal" | "lighter" => Some(false),
                    weight => weight.parse::<u16>().ok().map(|w| w >= 600),
                };
                if let Some(bold) = bold {
                    changes.extend(if bold {
                        on(MarkRoot::Bold)
                    } else {
                        Some(Change::Clear(MarkRoot::Bold))
                    });
                }
            }
            CssProperty::FontStyle => match lower.as_str() {
                "italic" | "oblique" => changes.extend(on(MarkRoot::Italic)),
                "normal" => changes.push(Change::Clear(MarkRoot::Italic)),
                _ => {}
            },
            CssProperty::TextDecoration => {
                if lower.contains("none") {
                    changes.extend([
                        Change::Clear(MarkRoot::Underline),
                        Change::Clear(MarkRoot::Strike),
                    ]);
                }
                if lower.contains("underline") {
                    changes.extend(on(MarkRoot::Underline));
                }
                if lower.contains("line-through") {
                    changes.extend(on(MarkRoot::Strike));
                }
            }
            CssProperty::VerticalAlign => match lower.as_str() {
                "super" => changes.extend(on(MarkRoot::Superscript)),
                "sub" => changes.extend(on(MarkRoot::Subscript)),
                "baseline" => changes.extend([
                    Change::Clear(MarkRoot::Superscript),
                    Change::Clear(MarkRoot::Subscript),
                ]),
                _ => {}
            },
            CssProperty::Color => {
                if let Some(color) = css_color(&lower) {
                    changes.extend(if ink(color) {
                        Some(Change::Clear(MarkRoot::Ink))
                    } else {
                        set(MarkRoot::Ink, &canonical_color(color))
                    });
                }
            }
            CssProperty::Background => {
                if lower == "transparent" {
                    changes.push(Change::Clear(MarkRoot::Highlight));
                } else if let Some(color) = css_color(&lower) {
                    let white = color == Rgba::from_bits(0xffff_ffff);
                    changes.extend(if white {
                        Some(Change::Clear(MarkRoot::Highlight))
                    } else {
                        set(MarkRoot::Highlight, &canonical_color(color))
                    });
                }
            }
            CssProperty::FontSize => {
                if let Some(points) = font_size(&lower).and_then(pasted_size) {
                    changes.extend(set(MarkRoot::FontSize, &points));
                }
            }
            CssProperty::FontFamily => {
                if let Some(family) = font_family(value) {
                    changes.push(Change::Set(MarkRoot::FontFamily, family));
                }
            }
            CssProperty::Display
            | CssProperty::MsoList
            | CssProperty::Width
            | CssProperty::Height
            | CssProperty::Other => {}
        }
    }
    changes
}

/// Whether a colour reads as the page's body ink: black, or a grey too dark
/// to tell from it. Sites set `#202122` or `#333` as their text colour.
fn ink(color: Rgba) -> bool {
    let [r, g, b, _] = color.channels();
    let (low, high) = (r.min(g).min(b), r.max(g).max(b));
    high <= 0x40 && high - low <= 0x10
}

/// A size in points, from points or pixels. A relative size depends on a
/// page the paste does not carry.
fn font_size(value: &str) -> Option<FontSize> {
    let points = if let Some(pt) = value.strip_suffix("pt") {
        pt.trim().parse::<f32>().ok()?
    } else {
        ambre_core::Px::<ambre_core::Doc>::new(
            value.strip_suffix("px")?.trim().parse::<f32>().ok()?,
        )
        .to_pt()
        .get()
    };
    FontSize::new((points * 2.0).round() / 2.0)
}

/// The first family a font stack names, when it names one rather than a
/// generic family or a platform alias.
fn font_family(value: &str) -> Option<MarkValue> {
    let first = value
        .split(',')
        .next()?
        .trim()
        .trim_matches(['"', '\''])
        .trim();
    let generic = [
        "serif",
        "sans-serif",
        "monospace",
        "cursive",
        "fantasy",
        "system-ui",
        "inherit",
        "initial",
        "unset",
    ];
    let usable = !first.starts_with('-') && !generic.contains(&first.to_ascii_lowercase().as_str());
    if !usable {
        return None;
    }
    safe_family(first).then(|| first.to_owned())
}

/// A colour read from hexadecimal, `rgb()`, `rgba()`, or one of the sixteen
/// basic names.
fn css_color(value: &str) -> Option<Rgba> {
    if let Some(hex) = value.strip_prefix('#') {
        let long = match hex.len() {
            3 => hex.chars().flat_map(|c| [c, c]).collect(),
            6 | 8 => hex.to_owned(),
            _ => return None,
        };
        return parse_hex(&long);
    }
    if let Some(args) = value
        .strip_prefix("rgba(")
        .or_else(|| value.strip_prefix("rgb("))
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let parts: Vec<&str> = args
            .split([',', ' ', '/'])
            .filter(|part| !part.is_empty())
            .collect();
        let channel = |part: &str| -> Option<u8> {
            let value = match part.strip_suffix('%') {
                Some(percent) => percent.parse::<f32>().ok()? * 2.55,
                None => part.parse::<f32>().ok()?,
            };
            Some(value.round().clamp(0.0, 255.0) as u8)
        };
        let alpha = |part: &str| -> Option<u8> {
            let value = match part.strip_suffix('%') {
                Some(percent) => percent.parse::<f32>().ok()? / 100.0,
                None => part.parse::<f32>().ok()?,
            };
            Some((value.clamp(0.0, 1.0) * 255.0).round() as u8)
        };
        let [r, g, b] = [parts.first()?, parts.get(1)?, parts.get(2)?].map(|p| channel(p));
        let a = parts.get(3).map_or(Some(255), |p| alpha(p))?;
        let rgba = Rgba::from_channels(r?, g?, b?, a);
        if a == 0 {
            return None;
        }
        return Some(rgba);
    }
    let named = match value {
        "black" => 0x00_0000,
        "white" => 0xff_ffff,
        "red" => 0xff_0000,
        "green" => 0x00_8000,
        "blue" => 0x00_00ff,
        "yellow" => 0xff_ff00,
        "gray" | "grey" => 0x80_8080,
        "silver" => 0xc0_c0c0,
        "maroon" => 0x80_0000,
        "olive" => 0x80_8000,
        "lime" => 0x00_ff00,
        "aqua" | "cyan" => 0x00_ffff,
        "teal" => 0x00_8080,
        "navy" => 0x00_0080,
        "fuchsia" | "magenta" => 0xff_00ff,
        "purple" => 0x80_0080,
        "orange" => 0xff_a500,
        _ => return None,
    };
    Some(Rgb::from_bits(named).to_rgba(ambre_core::Alpha::OPAQUE))
}
