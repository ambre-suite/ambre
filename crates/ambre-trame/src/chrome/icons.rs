// ambre-trame/src/chrome/icons.rs
// ============================================================================
// `StaticKey<Icons>` -> `icondata::Icon` for Trame's command registry
// (`ambre-spec-commands.md`, UI-THREAD-019).
//
// The registry carries an opaque string handle. So `ambre-commands` keeps an
// empty dependency table (UI-THREAD-027), and the icon set of one application
// stays out of the shared crate. This is the one place that maps a handle to the
// asset, and it is a rendering concern. The icon a command declares is still
// declared once, in `ui::commands`.
// ============================================================================

use ambre_core::{Icons, StaticKey};

/// The icon asset for `id`, or `None` for a handle no Trame command declares.
///
/// A missing handle draws no icon rather than failing the menu: an entry with
/// its label is still usable, an absent entry is not.
pub fn resolve(id: StaticKey<Icons>) -> Option<icondata::Icon> {
    let icon = match id.as_str() {
        "table-row-plus-before" => ROW_ABOVE,
        "table-row-plus-after" => ROW_BELOW,
        "table-column-plus-before" => COLUMN_LEFT,
        "table-column-plus-after" => COLUMN_RIGHT,
        // The trash of a lone delete, universal enough to stand alone
        // (`CHROME-402`).
        "delete" => icondata::LuTrash,
        // The deletes of a row and of a column draw the band of the mockup
        // (`CHROME-572`).
        "table-row-remove" => ROW_DELETE,
        "table-column-remove" => COLUMN_DELETE,
        "table-merge-cells" => MERGE_ACROSS,
        "table-split-cell" => UNMERGE,
        // The arrows of a merge down, as the mockup's vertical merge draws
        // them (`CHROME-419`).
        "arrow-collapse-vertical" => MERGE_DOWN,
        "sort-ascending" => SORT_ASCENDING,
        "sort-descending" => SORT_DESCENDING,
        "sort" => SORT_DESCENDING,
        "sort-variant" => icondata::LuArrowDownUp,
        // The bubble Toile's comment tool draws (`TRAME-UI-225`).
        "comment-outline" => icondata::LuMessageSquare,
        "filter" => icondata::LuFunnel,
        "filter-off" => icondata::LuFunnelX,
        "filter-plus" => icondata::LuFunnelPlus,
        "list-checks" => icondata::LuListChecks,
        "paintbrush" => icondata::LuPaintbrush,
        "content-cut" => icondata::LuScissors,
        "content-copy" => icondata::LuCopy,
        "content-paste" => icondata::LuClipboard,
        "format-bold" => icondata::LuBold,
        "format-italic" => icondata::LuItalic,
        "format-grouping" => GROUPING,
        "undo" => icondata::LuUndo2,
        "redo" => icondata::LuRedo2,
        "search" => icondata::LuSearch,
        "import" => icondata::LuArrowUpFromLine,
        "export" => icondata::LuArrowDownToLine,
        // The sum glyph of the mockup's creation bar.
        "function-variant" => icondata::LuSigma,
        // The link of a cell: follow it, or take it off (`TRAME-UI-228`).
        "open-in-new" => icondata::LuExternalLink,
        "link-off" => icondata::LuUnlink,
        // The `+` of the tab strip, which Add a sheet shares.
        "plus" => icondata::LuPlus,
        _ => return None,
    };
    Some(icon)
}

/// The icon of `command`. The context panel, the context bar and the context
/// menu read this one map, so a command shows one icon in the three
/// (`CHROME-411`).
pub fn of(command: &ambre_commands::Command) -> Option<icondata::Icon> {
    command.icon.and_then(resolve)
}

// The glyphs of the mockup that Lucide does not carry, copied from the paths
// of `research/mockups/shared-chrome.html`. A border glyph draws the faint
// dotted grid of the cells under its solid edges, as the mockup does.

/// The dotted grid under each border glyph: `BGRID` of the mockup.
macro_rules! border_glyph {
    ($name:ident, $edges:literal) => {
        ambre_chrome::stroke_glyph!(
            pub(crate) $name,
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
ambre_chrome::stroke_glyph!(
    pub(crate) BORDER_NONE,
    r#"<path d="M4 4h16v16H4z M4 12h16 M12 4v16" stroke-width="1.3" stroke-dasharray="1.2 2.4" />"#
);

ambre_chrome::stroke_glyph!(
    /// Group thousands: a one, a gap, then three zeros, drawn as the zeros
    /// of the decimal steps are (`TRAME-333`).
    pub(crate) GROUPING,
    r#"<path d="M2.5 9l2-2v10 M10.25 7a1.75 1.75 0 0 0-1.75 1.75v6.5a1.75 1.75 0 0 0 3.5 0v-6.5A1.75 1.75 0 0 0 10.25 7z M15.25 7a1.75 1.75 0 0 0-1.75 1.75v6.5a1.75 1.75 0 0 0 3.5 0v-6.5A1.75 1.75 0 0 0 15.25 7z M20.25 7a1.75 1.75 0 0 0-1.75 1.75v6.5a1.75 1.75 0 0 0 3.5 0v-6.5A1.75 1.75 0 0 0 20.25 7z" />"#
);

ambre_chrome::stroke_glyph!(
    /// Delete row: `rowdel` of the mockup, a band between two short rules.
    pub(crate) ROW_DELETE,
    r#"<path d="M3 9h18v6H3z M9 4l6 0 M9 20h6" />"#
);
ambre_chrome::stroke_glyph!(
    /// Delete column: `coldel` of the mockup, an upright band.
    pub(crate) COLUMN_DELETE,
    r#"<path d="M9 3h6v18H9z" />"#
);

ambre_chrome::stroke_glyph!(
    pub(crate) WRAP_OVERFLOW,
    r#"<path d="M4 4v16 M15 4v16 M7 12h13 M18 9.5l2.5 2.5-2.5 2.5" />"#
);
ambre_chrome::stroke_glyph!(
    pub(crate) WRAP_WRAP,
    r#"<path d="M4 4v16 M20 4v16 M7 9h10 M7 15h6" />"#
);
ambre_chrome::stroke_glyph!(
    pub(crate) WRAP_CLIP,
    r#"<path d="M4 4v16 M15 4v16 M7 12h8" />"#
);

// The glyphs of the rows and columns, the merge and the sort, which the
// mockup draws in its own paths (`CHROME-449`).
ambre_chrome::stroke_glyph!(
    pub(crate) ROW_ABOVE,
    r#"<path d="M3 13h18v7H3z M12 3v7 M9 6.5h6" />"#
);
ambre_chrome::stroke_glyph!(
    pub(crate) ROW_BELOW,
    r#"<path d="M3 4h18v7H3z M12 14v7 M9 17.5h6" />"#
);
ambre_chrome::stroke_glyph!(
    pub(crate) COLUMN_LEFT,
    r#"<path d="M13 3h7v18h-7z M3 12h7 M6.5 9v6" />"#
);
ambre_chrome::stroke_glyph!(
    pub(crate) COLUMN_RIGHT,
    r#"<path d="M4 3h7v18H4z M14 12h7 M17.5 9v6" />"#
);
ambre_chrome::stroke_glyph!(
    pub(crate) MERGE_ACROSS,
    r#"<path d="M3 5h18v14H3z M6 12h4 M8 10l2 2-2 2 M18 12h-4 M16 10l-2 2 2 2" />"#
);
ambre_chrome::stroke_glyph!(
    pub(crate) MERGE_DOWN,
    r#"<path d="M5 3h14v18H5z M12 6v4 M10 8l2 2 2-2 M12 18v-4 M10 16l2-2 2 2" />"#
);
ambre_chrome::stroke_glyph!(
    pub(crate) UNMERGE,
    r#"<path d="M3 5h18v14H3z M10 12H6 M8 10l-2 2 2 2 M14 12h4 M16 10l2 2-2 2" />"#
);
ambre_chrome::stroke_glyph!(
    pub(crate) SORT_ASCENDING,
    r#"<path d="M3 6h12 M3 12h8 M3 18h4 M18 4v16 M15 17l3 3 3-3" />"#
);
ambre_chrome::stroke_glyph!(
    pub(crate) SORT_DESCENDING,
    r#"<path d="M3 6h4 M3 12h8 M3 18h12 M18 4v16 M15 17l3 3 3-3" />"#
);

/// The glyph a command of the sheet declares, resolved to its asset.
#[must_use]
pub fn icon_of(command: &ambre_chrome::commands::Command) -> Option<icondata::Icon> {
    of(command)
}
