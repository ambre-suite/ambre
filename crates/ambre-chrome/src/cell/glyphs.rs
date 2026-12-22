//! The glyphs of the borders row: one per preset and one per line. Lucide
//! carries none of them, so each is copied from the paths of
//! `research/mockups/shared-chrome.html`.

use ambre_core::{BorderLine, BorderPreset};

/// The dotted grid under each border glyph: `BGRID` of the mockup. A border
/// glyph draws the faint grid of the cells under its solid edges.
macro_rules! border_glyph {
    ($name:ident, $edges:literal) => {
        crate::stroke_glyph!(
            $name,
            concat!(
                r#"<path d="M4 4h16v16H4z M4 12h16 M12 4v16" stroke-width="1.3" stroke-dasharray="1.2 2.4" opacity=".5" />"#,
                $edges
            )
        );
    };
}

border_glyph!(
    BORDER_ALL,
    r#"<path d="M4 4h16v16H4z M4 12h16 M12 4v16" />"#
);
border_glyph!(BORDER_INNER, r#"<path d="M4 12h16 M12 4v16" />"#);
// The mockup draws no inner horizontal and no inner vertical preset: these two
// take the one line of `bd_in` each.
border_glyph!(BORDER_INNER_HORIZONTAL, r#"<path d="M4 12h16" />"#);
border_glyph!(BORDER_INNER_VERTICAL, r#"<path d="M12 4v16" />"#);
border_glyph!(BORDER_OUTER, r#"<path d="M4 4h16v16H4z" />"#);
border_glyph!(BORDER_TOP, r#"<path d="M4 4h16" />"#);
border_glyph!(BORDER_BOTTOM, r#"<path d="M4 20h16" />"#);
border_glyph!(BORDER_LEFT, r#"<path d="M4 4v16" />"#);
border_glyph!(BORDER_RIGHT, r#"<path d="M20 4v16" />"#);
// No border draws the grid alone at full opacity: at half opacity it reads
// as an empty button.
crate::stroke_glyph!(
    BORDER_NONE,
    r#"<path d="M4 4h16v16H4z M4 12h16 M12 4v16" stroke-width="1.3" stroke-dasharray="1.2 2.4" />"#
);

/// The glyph of a preset of the grid of borders. The trigger of the grid
/// shows the glyph of [`BorderPreset::All`].
pub fn border_glyph(preset: BorderPreset) -> icondata::Icon {
    match preset {
        BorderPreset::All => BORDER_ALL,
        BorderPreset::Inner => BORDER_INNER,
        BorderPreset::InnerHorizontal => BORDER_INNER_HORIZONTAL,
        BorderPreset::InnerVertical => BORDER_INNER_VERTICAL,
        BorderPreset::Outline => BORDER_OUTER,
        BorderPreset::Top => BORDER_TOP,
        BorderPreset::Bottom => BORDER_BOTTOM,
        BorderPreset::Left => BORDER_LEFT,
        BorderPreset::Right => BORDER_RIGHT,
        BorderPreset::None => BORDER_NONE,
    }
}

/// A stroke drawn across the box of an icon, for the button of the line
/// list: it previews the line of the pen (`CHROME-417`).
macro_rules! line_glyph {
    ($name:ident, $data:literal) => {
        static $name: icondata::Icon = &crate::glyph::__icondata_core::IconData {
            style: None,
            x: None,
            y: None,
            width: Some("24"),
            height: Some("24"),
            view_box: Some("0 0 24 24"),
            stroke_linecap: Some("butt"),
            stroke_linejoin: None,
            stroke_width: Some("1.5"),
            stroke: Some("currentColor"),
            fill: Some("none"),
            data: $data,
        };
    };
}

line_glyph!(SOLID_LINE, r#"<path d="M2 12h20" />"#);
line_glyph!(
    DASHED_LINE,
    r#"<path d="M2 12h20" stroke-dasharray="4 3" />"#
);
line_glyph!(
    DOTTED_LINE,
    r#"<path d="M2 12h20" stroke-dasharray="1.5 2" />"#
);
line_glyph!(MEDIUM_LINE, r#"<path d="M2 12h20" stroke-width="2.5" />"#);
line_glyph!(THICK_LINE, r#"<path d="M2 12h20" stroke-width="4" />"#);
line_glyph!(DOUBLE_LINE, r#"<path d="M2 10.5h20 M2 13.5h20" />"#);

/// The glyph of the button of the line list for `line`.
pub fn line_glyph(line: BorderLine) -> icondata::Icon {
    match line {
        BorderLine::Solid => SOLID_LINE,
        BorderLine::Dashed => DASHED_LINE,
        BorderLine::Dotted => DOTTED_LINE,
        BorderLine::Medium => MEDIUM_LINE,
        BorderLine::Thick => THICK_LINE,
        BorderLine::Double => DOUBLE_LINE,
    }
}
