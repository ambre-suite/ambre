//! The write of the styles part: fonts, fills, borders and cell formats, in
//! the order the cell format indexes count.

use super::*;

/// The styles part for `styles`, whose order gives the cell format indexes:
/// the cell format of `styles[i]` is index `i`. Equal fonts, fills, borders
/// and codes are written once. The differential formats `dxfs` follow the
/// cell formats: the place of each is its `dxfId`.
pub(crate) fn write(styles: &[CellStyle], dxfs: &[Highlight], report: &mut Report) -> String {
    let default_font = written_default_font();
    let mut fonts: Vec<String> = vec![font_xml(&CellStyle::default(), &default_font)];
    // The format requires the first two fills: none, and the grey pattern.
    let mut fills: Vec<String> = vec![
        "<fill><patternFill patternType=\"none\"/></fill>".to_owned(),
        "<fill><patternFill patternType=\"gray125\"/></fill>".to_owned(),
    ];
    let mut borders: Vec<String> = vec![border_xml(&Borders::default())];
    let mut codes: Vec<String> = Vec::new();
    let mut xfs = String::new();
    let intern = |list: &mut Vec<String>, item: String| -> usize {
        list.iter().position(|x| *x == item).unwrap_or_else(|| {
            list.push(item);
            list.len() - 1
        })
    };
    for style in styles {
        let font = intern(&mut fonts, font_xml(style, &default_font));
        let fill = match style.bg {
            None => 0,
            Some(bg) => intern(
                &mut fills,
                format!(
                    "<fill><patternFill patternType=\"solid\"><fgColor rgb=\"FF{:06X}\"/><bgColor indexed=\"64\"/></patternFill></fill>",
                    bg.bits()
                ),
            ),
        };
        let border = intern(&mut borders, border_xml(&style.borders));
        let (code, outcome) = code_of(&style.format);
        if outcome != Outcome::Carried {
            report.record(XlsxConstruct::NumberFormat, outcome);
        }
        // Another reader skips the clip mark and draws the text overflowing.
        if style.wrap == Wrapping::Clip {
            report.record(XlsxConstruct::Clip, Outcome::Approximated);
        }
        let num_fmt = builtin_id(&code).unwrap_or_else(|| {
            let at = intern(&mut codes, code.clone());
            164 + u32::try_from(at).unwrap_or(0)
        });
        let _ = write!(
            xfs,
            "<xf numFmtId=\"{num_fmt}\" fontId=\"{font}\" fillId=\"{fill}\" borderId=\"{border}\" xfId=\"0\"{}{}{}{}>{}{}</xf>",
            if num_fmt == 0 {
                ""
            } else {
                " applyNumberFormat=\"1\""
            },
            if font == 0 { "" } else { " applyFont=\"1\"" },
            if fill == 0 { "" } else { " applyFill=\"1\"" },
            if border == 0 {
                ""
            } else {
                " applyBorder=\"1\""
            },
            alignment_xml(style),
            // The format has no clip of its own: an extension of the cell
            // format holds it, which another reader skips.
            match style.wrap {
                Wrapping::Clip => {
                    "<extLst><ext uri=\"{8F3B6A52-1D4E-4C7A-B0E9-5A2C7D1E9F40}\" \
                     xmlns:ambre=\"urn:ambre:spreadsheet:1.0\"><ambre:clip/></ext></extLst>"
                }
                Wrapping::Overflow | Wrapping::Wrap => "",
            },
        );
    }
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n\
         <styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">",
    );
    if !codes.is_empty() {
        let _ = write!(out, "<numFmts count=\"{}\">", codes.len());
        for (i, code) in codes.iter().enumerate() {
            let _ = write!(
                out,
                "<numFmt numFmtId=\"{}\" formatCode=\"{}\"/>",
                164 + i,
                xml::escape(code)
            );
        }
        out.push_str("</numFmts>");
    }
    let _ = write!(
        out,
        "<fonts count=\"{}\">{}</fonts>",
        fonts.len(),
        fonts.concat()
    );
    let _ = write!(
        out,
        "<fills count=\"{}\">{}</fills>",
        fills.len(),
        fills.concat()
    );
    let _ = write!(
        out,
        "<borders count=\"{}\">{}</borders>",
        borders.len(),
        borders.concat()
    );
    out.push_str(
        "<cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs>",
    );
    let _ = write!(
        out,
        "<cellXfs count=\"{}\">{xfs}</cellXfs>",
        styles.len().max(1)
    );
    out.push_str(
        "<cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles>",
    );
    if !dxfs.is_empty() {
        let _ = write!(out, "<dxfs count=\"{}\">", dxfs.len());
        for dxf in dxfs {
            out.push_str(&dxf_xml(dxf));
        }
        out.push_str("</dxfs>");
    }
    out.push_str("</styleSheet>");
    out
}

/// One differential format: the font's weight and colour, then the fill,
/// as the schema orders them. A differential fill states its colour as the
/// background.
fn dxf_xml(dxf: &Highlight) -> String {
    let mut out = String::from("<dxf>");
    if dxf.weight == Weight::Bold || dxf.fg.is_some() {
        out.push_str("<font>");
        if dxf.weight == Weight::Bold {
            out.push_str("<b/>");
        }
        if let Some(fg) = dxf.fg {
            let _ = write!(out, "<color rgb=\"FF{:06X}\"/>", fg.bits());
        }
        out.push_str("</font>");
    }
    if let Some(bg) = dxf.bg {
        let _ = write!(
            out,
            "<fill><patternFill patternType=\"solid\"><bgColor rgb=\"FF{:06X}\"/></patternFill></fill>",
            bg.bits()
        );
    }
    out.push_str("</dxf>");
    out
}

fn font_xml(style: &CellStyle, default: &DefaultFont) -> String {
    let mut out = String::from("<font>");
    if style.weight == Weight::Bold {
        out.push_str("<b/>");
    }
    if style.slant == Slant::Italic {
        out.push_str("<i/>");
    }
    if style.strikethrough == Strikethrough::Struck {
        out.push_str("<strike/>");
    }
    if style.underline == Underline::Underlined {
        out.push_str("<u/>");
    }
    let size = style.size.or(default.size).map_or(11.0, FontSize::points);
    let _ = write!(out, "<sz val=\"{size}\"/>");
    match style.fg {
        Some(fg) => {
            let _ = write!(out, "<color rgb=\"FF{:06X}\"/>", fg.bits());
        }
        None => out.push_str("<color theme=\"1\"/>"),
    }
    let name = style
        .font
        .as_ref()
        .map_or(default.name.as_str(), FontFamily::label);
    let _ = write!(
        out,
        "<name val=\"{}\"/><family val=\"2\"/></font>",
        xml::escape(name)
    );
    out
}

fn border_xml(borders: &Borders) -> String {
    let edge = |name: &str, edge: Option<CellBorder>| -> String {
        match edge {
            None => format!("<{name}/>"),
            Some(b) => {
                let style = match b.style {
                    BorderStyle::Solid => "thin",
                    BorderStyle::Dashed => "dashed",
                    BorderStyle::Dotted => "dotted",
                    BorderStyle::Medium => "medium",
                    BorderStyle::Thick => "thick",
                    BorderStyle::Double => "double",
                };
                let color = b.color.map_or_else(
                    || "<color indexed=\"64\"/>".to_owned(),
                    |c| format!("<color rgb=\"FF{:06X}\"/>", c.bits()),
                );
                format!("<{name} style=\"{style}\">{color}</{name}>")
            }
        }
    };
    format!(
        "<border>{}{}{}{}<diagonal/></border>",
        edge("left", borders.left),
        edge("right", borders.right),
        edge("top", borders.top),
        edge("bottom", borders.bottom)
    )
}

fn alignment_xml(style: &CellStyle) -> String {
    let horizontal = match style.h_align {
        HAlign::Auto => None,
        HAlign::Left => Some("left"),
        HAlign::Center => Some("center"),
        HAlign::Right => Some("right"),
    };
    let vertical = match style.v_align {
        VAlign::Top => Some("top"),
        VAlign::Middle => Some("center"),
        VAlign::Bottom => None,
    };
    let wrap = style.wrap == Wrapping::Wrap;
    if horizontal.is_none() && vertical.is_none() && !wrap {
        return String::new();
    }
    let mut out = String::from("<alignment");
    if let Some(h) = horizontal {
        let _ = write!(out, " horizontal=\"{h}\"");
    }
    if let Some(v) = vertical {
        let _ = write!(out, " vertical=\"{v}\"");
    }
    if wrap {
        out.push_str(" wrapText=\"1\"");
    }
    out.push_str("/>");
    out
}
