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
        "table-row-plus-before" => icondata::LuBetweenHorizontalStart,
        "table-row-plus-after" => icondata::LuBetweenHorizontalEnd,
        "table-column-plus-before" => icondata::LuBetweenVerticalStart,
        "table-column-plus-after" => icondata::LuBetweenVerticalEnd,
        // The trash of a lone delete, universal enough to stand alone
        // (`CHROME-402`).
        "delete" => icondata::LuTrash,
        "table-merge-cells" => icondata::LuFoldHorizontal,
        "table-split-cell" => icondata::LuUnfoldHorizontal,
        // The arrows of a merge down, as the mockup's vertical merge draws
        // them (`CHROME-419`).
        "arrow-collapse-vertical" => icondata::LuFoldVertical,
        "sort-ascending" => icondata::LuArrowDownWideNarrow,
        "sort-descending" => icondata::LuArrowDownNarrowWide,
        "sort" => icondata::LuArrowDownNarrowWide,
        "sort-variant" => icondata::LuArrowDownUp,
        "filter" => icondata::LuFunnel,
        "filter-off" => icondata::LuFunnel,
        "content-cut" => icondata::LuScissors,
        "content-copy" => icondata::LuCopy,
        "content-paste" => icondata::LuClipboard,
        "format-bold" => icondata::LuBold,
        "format-italic" => icondata::LuItalic,
        "undo" => icondata::LuUndo2,
        "redo" => icondata::LuRedo2,
        "search" => icondata::LuSearch,
        "import" => icondata::LuUpload,
        "export" => icondata::LuDownload,
        // The sum glyph of the mockup's creation bar.
        "function-variant" => icondata::LuSigma,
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
