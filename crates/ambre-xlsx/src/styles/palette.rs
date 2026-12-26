//! The default font, the theme colours, the indexed palette and the tint a
//! colour reference resolves through.

use ambre_chart_codec::ThemeColour;

use super::*;

/// The font a workbook names first, which every cell without a font of its
/// own draws with. Trame reads it as its own default.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DefaultFont {
    pub(super) name: String,
    pub(super) size: Option<FontSize>,
    pub(super) color: Option<Rgb>,
}

/// The default font of a written workbook: Calibri at 11 points, the font a
/// new Excel workbook names.
pub(super) fn written_default_font() -> DefaultFont {
    DefaultFont {
        name: "Calibri".to_owned(),
        size: FontSize::new(11.0),
        color: None,
    }
}

/// The colours a theme names, in the order a `theme` attribute counts them.
/// The order is light 1, dark 1, light 2, dark 2, the six accents, and the
/// two hyperlink colours.
#[derive(Debug, Clone, Default)]
pub(crate) struct Theme {
    colors: Vec<Rgb>,
}

impl Theme {
    /// The colours of the theme part `root`. A theme that names none leaves
    /// every theme colour to the default.
    pub(crate) fn read(root: &Element) -> Self {
        let Some(scheme) = root
            .child("themeElements")
            .and_then(|e| e.child("clrScheme"))
        else {
            return Self::default();
        };
        let order = [
            "dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5",
            "accent6", "hlink", "folHlink",
        ];
        let read = |name: &str| -> Rgb {
            scheme
                .child(name)
                .and_then(|slot| {
                    slot.all_children().first().and_then(|c| match c.name() {
                        "srgbClr" => c.attr("val").and_then(parse_rgb),
                        "sysClr" => c.attr("lastClr").and_then(parse_rgb),
                        _ => None,
                    })
                })
                .unwrap_or_default()
        };
        let mut colors: Vec<Rgb> = order.iter().map(|n| read(n)).collect();
        // The `theme` attribute counts light before dark: index 0 is lt1.
        colors.swap(0, 1);
        colors.swap(2, 3);
        Self { colors }
    }
}

/// The 64 colours an `indexed` attribute names when the workbook overrides
/// none (ECMA-376 part 1, 18.8.27).
const INDEXED: [u32; 64] = [
    0x000000, 0xFFFFFF, 0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00, 0xFF00FF, 0x00FFFF, 0x000000,
    0xFFFFFF, 0xFF0000, 0x00FF00, 0x0000FF, 0xFFFF00, 0xFF00FF, 0x00FFFF, 0x800000, 0x008000,
    0x000080, 0x808000, 0x800080, 0x008080, 0xC0C0C0, 0x808080, 0x9999FF, 0x993366, 0xFFFFCC,
    0xCCFFFF, 0x660066, 0xFF8080, 0x0066CC, 0xCCCCFF, 0x000080, 0xFF00FF, 0xFFFF00, 0x00FFFF,
    0x800080, 0x800000, 0x008080, 0x0000FF, 0x00CCFF, 0xCCFFFF, 0xCCFFCC, 0xFFFF99, 0x99CCFF,
    0xFF99CC, 0xCC99FF, 0xFFCC99, 0x3366FF, 0x33CCCC, 0x99CC00, 0xFFCC00, 0xFF9900, 0xFF6600,
    0x666699, 0x969696, 0x003366, 0x339966, 0x003300, 0x333300, 0x993300, 0x993366, 0x333399,
    0x333333,
];

/// The colour an `RRGGBB` or `AARRGGBB` text names.
fn parse_rgb(text: &str) -> Option<Rgb> {
    let hex = match text.len() {
        8 => text.get(2..)?,
        6 => text,
        _ => return None,
    };
    u32::from_str_radix(hex, 16).ok().map(Rgb::from_bits)
}

/// What a read needs beside the styles part: the theme and the palette.
pub(crate) struct Palette {
    theme: Theme,
    indexed: Vec<Rgb>,
}

impl Palette {
    pub(crate) fn new(theme: Theme, root: Option<&Element>) -> Self {
        let custom: Vec<Rgb> = root
            .and_then(|r| r.child("colors"))
            .and_then(|c| c.child("indexedColors"))
            .map(|ic| {
                ic.children("rgbColor")
                    .filter_map(|c| c.attr("rgb").and_then(parse_rgb))
                    .collect()
            })
            .unwrap_or_default();
        let indexed = if custom.is_empty() {
            INDEXED.iter().map(|&b| Rgb::from_bits(b)).collect()
        } else {
            custom
        };
        Self { theme, indexed }
    }

    /// The colour a chart names by its place in the theme.
    pub(crate) fn of_chart(&self, colour: ThemeColour) -> Option<Rgb> {
        let at = match colour {
            ThemeColour::Light => 0,
            ThemeColour::Dark => 1,
            // The accents follow the four colours of texts and grounds.
            ThemeColour::Accent(rank) => 3 + usize::from(rank),
        };
        self.theme.colors.get(at).copied()
    }

    /// The colour a colour element names, or `None` for the automatic
    /// colour. A theme colour and a tint resolve to the colour they draw.
    pub(super) fn color(&self, element: &Element) -> Option<Rgb> {
        if element.attr("auto") == Some("1") || element.attr("auto") == Some("true") {
            return None;
        }
        let base = if let Some(rgb) = element.attr("rgb") {
            parse_rgb(rgb)?
        } else if let Some(index) = element.attr("indexed") {
            let index: usize = index.parse().ok()?;
            // 64 and 65 are the system foreground and background.
            *self.indexed.get(index)?
        } else {
            let index: usize = element.attr("theme")?.parse().ok()?;
            *self.theme.colors.get(index)?
        };
        match element.attr("tint").and_then(|t| t.parse::<f64>().ok()) {
            Some(tint) if tint != 0.0 => Some(apply_tint(base, tint)),
            _ => Some(base),
        }
    }
}

/// `color` lightened or darkened by `tint`, through its HLS lightness, as
/// Excel draws a tinted colour (ECMA-376 part 1, 18.8.19).
pub(super) fn apply_tint(color: Rgb, tint: f64) -> Rgb {
    let [r, g, b] = color.channels().map(|c| f64::from(c) / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let mut l = f64::midpoint(max, min);
    let d = max - min;
    let (h, s) = if d == 0.0 {
        (0.0, 0.0)
    } else {
        let s = if l > 0.5 {
            d / (2.0 - max - min)
        } else {
            d / (max + min)
        };
        let h = if max == r {
            ((g - b) / d).rem_euclid(6.0)
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        (h / 6.0, s)
    };
    l = if tint < 0.0 {
        l * (1.0 + tint)
    } else {
        l * (1.0 - tint) + tint
    };
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let channel = |t: f64| -> u8 {
        let t = t.rem_euclid(1.0);
        let v = if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        };
        // The value lies in 0..=1, so the rounded product fits a byte.
        u8::try_from((v.clamp(0.0, 1.0) * 255.0).round() as u32).unwrap_or(u8::MAX)
    };
    Rgb::from_channels(channel(h + 1.0 / 3.0), channel(h), channel(h - 1.0 / 3.0))
}
