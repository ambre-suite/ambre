//! The read of the styles part: the style each cell format index resolves to.

use super::*;

/// The styles a workbook's cell formats resolve to, by cell format index, and
/// what the read approximated or dropped on the way.
pub(crate) struct ReadStyles {
    pub(crate) by_xf: Vec<CellStyle>,
    /// The differential formats of the conditional formats, by `dxfId`, each
    /// with how faithfully it read: approximated when a part Trame does not
    /// draw was dropped.
    pub(crate) dxfs: Vec<(Highlight, Outcome)>,
}

/// Read the styles part `root` against `palette`.
pub(crate) fn read(root: Option<&Element>, palette: &Palette, report: &mut Report) -> ReadStyles {
    let Some(root) = root else {
        return ReadStyles {
            by_xf: vec![CellStyle::default()],
            dxfs: Vec::new(),
        };
    };
    let custom_codes: BTreeMap<u32, String> = root
        .child("numFmts")
        .map(|n| {
            n.children("numFmt")
                .filter_map(|f| {
                    Some((
                        f.attr("numFmtId")?.parse().ok()?,
                        f.attr("formatCode")?.to_owned(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    let fonts: Vec<&Element> = root
        .child("fonts")
        .map(|f| f.children("font").collect())
        .unwrap_or_default();
    let fills: Vec<&Element> = root
        .child("fills")
        .map(|f| f.children("fill").collect())
        .unwrap_or_default();
    let borders: Vec<&Element> = root
        .child("borders")
        .map(|b| b.children("border").collect())
        .unwrap_or_default();
    let default_font = fonts
        .first()
        .map_or_else(written_default_font, |f| DefaultFont {
            name: f
                .child("name")
                .and_then(|n| n.attr("val"))
                .unwrap_or("Calibri")
                .to_owned(),
            size: f
                .child("sz")
                .and_then(|s| s.attr("val"))
                .and_then(|v| v.parse().ok())
                .and_then(FontSize::new),
            color: f.child("color").and_then(|c| palette.color(c)),
        });
    let by_xf = root
        .child("cellXfs")
        .map(|x| x.children("xf").collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .map(|xf| {
            let index = |name: &str| {
                xf.attr(name)
                    .and_then(|v| v.parse::<usize>().ok())
                    .unwrap_or(0)
            };
            let mut style = CellStyle::default();
            if let Some(font) = fonts.get(index("fontId")) {
                read_font(font, &default_font, palette, &mut style, report);
            }
            if let Some(fill) = fills.get(index("fillId")) {
                style.bg = read_fill(fill, palette, report);
            }
            if let Some(border) = borders.get(index("borderId")) {
                style.borders = read_border(border, palette, report);
            }
            let id = xf
                .attr("numFmtId")
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(0);
            let code = custom_codes
                .get(&id)
                .map(String::as_str)
                .or_else(|| builtin_code(id));
            style.format = code.map_or(NumberFormat::General, number_format_of);
            read_alignment(xf.child("alignment"), &mut style, report);
            read_clip(xf, &mut style);
            style
        })
        .collect::<Vec<_>>();
    let dxfs = root
        .child("dxfs")
        .map(|d| {
            d.children("dxf")
                .map(|dxf| read_dxf(dxf, palette))
                .collect()
        })
        .unwrap_or_default();
    ReadStyles {
        dxfs,
        by_xf: if by_xf.is_empty() {
            vec![CellStyle::default()]
        } else {
            by_xf
        },
    }
}

/// The style a differential format draws: its text colour, its fill and its
/// weight. It reads approximated when a part Trame does not draw was
/// dropped: another font attribute, a border or a number format.
fn read_dxf(dxf: &Element, palette: &Palette) -> (Highlight, Outcome) {
    let font = dxf.child("font");
    let fill = dxf.child("fill").and_then(|f| f.child("patternFill"));
    // A differential fill states its colour as the background; a solid
    // pattern may state it as the foreground instead.
    let bg = fill.and_then(|p| {
        p.child("bgColor")
            .or_else(|| p.child("fgColor"))
            .and_then(|c| palette.color(c))
    });
    let lossy_font = font.is_some_and(|f| {
        [
            "i",
            "strike",
            "u",
            "sz",
            "name",
            "vertAlign",
            "outline",
            "shadow",
        ]
        .iter()
        .any(|name| f.child(name).is_some())
    });
    let lossy = lossy_font
        || dxf.child("border").is_some()
        || dxf.child("numFmt").is_some()
        || dxf
            .child("fill")
            .is_some_and(|f| f.child("gradientFill").is_some());
    (
        Highlight {
            fg: font
                .and_then(|f| f.child("color"))
                .and_then(|c| palette.color(c)),
            bg,
            weight: if is_on(font.and_then(|f| f.child("b"))) {
                Weight::Bold
            } else {
                Weight::Regular
            },
        },
        if lossy {
            Outcome::Approximated
        } else {
            Outcome::Carried
        },
    )
}

/// Whether an element that toggles a font attribute turns it on: present,
/// and not `val="0"` or `val="false"`.
fn is_on(element: Option<&Element>) -> bool {
    element.is_some_and(|e| !matches!(e.attr("val"), Some("0" | "false")))
}

fn read_font(
    font: &Element,
    default: &DefaultFont,
    palette: &Palette,
    style: &mut CellStyle,
    report: &mut Report,
) {
    style.weight = if is_on(font.child("b")) {
        Weight::Bold
    } else {
        Weight::Regular
    };
    style.slant = if is_on(font.child("i")) {
        Slant::Italic
    } else {
        Slant::Upright
    };
    style.strikethrough = if is_on(font.child("strike")) {
        Strikethrough::Struck
    } else {
        Strikethrough::Plain
    };
    style.underline = match font.child("u").map(|u| u.attr("val").unwrap_or("single")) {
        None | Some("none") => Underline::Plain,
        Some("single") => Underline::Underlined,
        Some(_) => {
            report.record(XlsxConstruct::FontEffect, Outcome::Approximated);
            Underline::Underlined
        }
    };
    let effect = font
        .child("vertAlign")
        .is_some_and(|v| v.attr("val") != Some("baseline"))
        || is_on(font.child("outline"))
        || is_on(font.child("shadow"));
    if effect {
        report.record(XlsxConstruct::FontEffect, Outcome::Dropped);
    }
    // The default font's colour is the theme's text colour, which Trame
    // draws in the reader's light or dark theme.
    style.fg = font
        .child("color")
        .and_then(|c| palette.color(c))
        .filter(|fg| Some(*fg) != default.color);
    style.font = font
        .child("name")
        .and_then(|n| n.attr("val"))
        .filter(|name| *name != default.name)
        .map(FontFamily::from_label);
    style.size = font
        .child("sz")
        .and_then(|s| s.attr("val"))
        .and_then(|v| v.parse::<f32>().ok())
        .and_then(FontSize::new)
        .filter(|size| Some(*size) != default.size);
}

fn read_fill(fill: &Element, palette: &Palette, report: &mut Report) -> Option<Rgb> {
    if fill.child("gradientFill").is_some() {
        report.record(XlsxConstruct::GradientFill, Outcome::Dropped);
        return None;
    }
    let pattern = fill.child("patternFill")?;
    match pattern.attr("patternType").unwrap_or("none") {
        "none" => None,
        kind => {
            if kind != "solid" {
                report.record(XlsxConstruct::PatternFill, Outcome::Approximated);
            }
            pattern.child("fgColor").and_then(|c| palette.color(c))
        }
    }
}

fn read_border(border: &Element, palette: &Palette, report: &mut Report) -> Borders {
    let mut edge = |name: &str| -> Option<CellBorder> {
        let e = border.child(name)?;
        let style = match e.attr("style")? {
            "none" => return None,
            "thin" => BorderStyle::Solid,
            "medium" => BorderStyle::Medium,
            "thick" => BorderStyle::Thick,
            "double" => BorderStyle::Double,
            "dashed" => BorderStyle::Dashed,
            "dotted" => BorderStyle::Dotted,
            "hair" => {
                report.record(XlsxConstruct::BorderStroke, Outcome::Approximated);
                BorderStyle::Dotted
            }
            "mediumDashed" | "dashDot" | "mediumDashDot" | "dashDotDot" | "mediumDashDotDot"
            | "slantDashDot" => {
                report.record(XlsxConstruct::BorderStroke, Outcome::Approximated);
                BorderStyle::Dashed
            }
            _ => {
                report.record(XlsxConstruct::BorderStroke, Outcome::Approximated);
                BorderStyle::Solid
            }
        };
        let color = e.child("color").and_then(|c| palette.color(c));
        Some(CellBorder { style, color })
    };
    let borders = Borders {
        top: edge("top"),
        right: edge("right").or_else(|| edge("end")),
        bottom: edge("bottom"),
        left: edge("left").or_else(|| edge("start")),
    };
    let diagonal = border
        .child("diagonal")
        .and_then(|d| d.attr("style"))
        .is_some_and(|s| s != "none");
    if diagonal {
        report.record(XlsxConstruct::DiagonalBorder, Outcome::Dropped);
    }
    borders
}

/// Set `style` to clip when the cell format `xf` holds the clip extension
/// the writer adds.
pub(super) fn read_clip(xf: &Element, style: &mut CellStyle) {
    let clips = xf
        .child("extLst")
        .is_some_and(|list| list.children("ext").any(|ext| ext.child("clip").is_some()));
    if clips {
        style.wrap = Wrapping::Clip;
    }
}

pub(super) fn read_alignment(
    alignment: Option<&Element>,
    style: &mut CellStyle,
    report: &mut Report,
) {
    // An Excel cell without alignment sits at the bottom.
    style.v_align = VAlign::Bottom;
    let Some(a) = alignment else {
        return;
    };
    style.h_align = match a.attr("horizontal").unwrap_or("general") {
        "general" => HAlign::Auto,
        "left" => HAlign::Left,
        "center" => HAlign::Center,
        "right" => HAlign::Right,
        "centerContinuous" => {
            report.record(XlsxConstruct::Alignment, Outcome::Approximated);
            HAlign::Center
        }
        _ => {
            report.record(XlsxConstruct::Alignment, Outcome::Approximated);
            HAlign::Left
        }
    };
    style.v_align = match a.attr("vertical").unwrap_or("bottom") {
        "top" => VAlign::Top,
        "center" => VAlign::Middle,
        "bottom" => VAlign::Bottom,
        _ => {
            report.record(XlsxConstruct::Alignment, Outcome::Approximated);
            VAlign::Middle
        }
    };
    style.wrap = if matches!(a.attr("wrapText"), Some("1" | "true")) {
        Wrapping::Wrap
    } else {
        Wrapping::Overflow
    };
    let turned = a.attr("textRotation").is_some_and(|r| r != "0")
        || a.attr("indent").is_some_and(|i| i != "0");
    if turned {
        report.record(XlsxConstruct::TextOrientation, Outcome::Dropped);
    }
}
