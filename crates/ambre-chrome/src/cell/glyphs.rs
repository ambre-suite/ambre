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

// The glyphs of the rows and columns section and of the merge, which the
// mockup draws in its own paths (`CHROME-449`, `CHROME-643`).
crate::stroke_glyph!(
    /// Delete row: `rowdel` of the mockup, a band between two short rules.
    pub ROW_DELETE,
    r#"<path d="M3 9h18v6H3z M9 4l6 0 M9 20h6" />"#
);
crate::stroke_glyph!(
    /// Delete column: `coldel` of the mockup, an upright band.
    pub COLUMN_DELETE,
    r#"<path d="M9 3h6v18H9z" />"#
);
crate::stroke_glyph!(
    /// Insert a row above: a band, then the plus above it.
    pub ROW_ABOVE,
    r#"<path d="M3 13h18v7H3z M12 3v7 M9 6.5h6" />"#
);
crate::stroke_glyph!(
    /// Insert a row below: a band, then the plus under it.
    pub ROW_BELOW,
    r#"<path d="M3 4h18v7H3z M12 14v7 M9 17.5h6" />"#
);
crate::stroke_glyph!(
    /// Insert a column to the left.
    pub COLUMN_LEFT,
    r#"<path d="M13 3h7v18h-7z M3 12h7 M6.5 9v6" />"#
);
crate::stroke_glyph!(
    /// Insert a column to the right.
    pub COLUMN_RIGHT,
    r#"<path d="M4 3h7v18H4z M14 12h7 M17.5 9v6" />"#
);
crate::stroke_glyph!(
    /// Merge across: two arrows that meet in a row.
    pub MERGE_ACROSS,
    r#"<path d="M3 5h18v14H3z M6 12h4 M8 10l2 2-2 2 M18 12h-4 M16 10l-2 2 2 2" />"#
);
crate::stroke_glyph!(
    /// Merge down: two arrows that meet in a column.
    pub MERGE_DOWN,
    r#"<path d="M5 3h14v18H5z M12 6v4 M10 8l2 2 2-2 M12 18v-4 M10 16l2-2 2 2" />"#
);
crate::stroke_glyph!(
    /// Unmerge: two arrows that part in a row.
    pub UNMERGE,
    r#"<path d="M3 5h18v14H3z M10 12H6 M8 10l-2 2 2 2 M14 12h4 M16 10l2 2-2 2" />"#
);
