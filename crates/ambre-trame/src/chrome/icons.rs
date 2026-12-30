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

use ambre_chrome::Checked;
use ambre_chrome::cell::glyphs::{
    COLUMN_DELETE, COLUMN_LEFT, COLUMN_RIGHT, MERGE_ACROSS, MERGE_DOWN, ROW_ABOVE, ROW_BELOW,
    ROW_DELETE, UNMERGE,
};
use ambre_commands::{TitleWords, words};
use ambre_core::{Availability, Commands, Flag as _, Icons, StaticKey};
use leptos::prelude::{Callback, Get as _, RwSignal, With as _};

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
        "lock" => icondata::LuLock,
        "tag" => icondata::LuTag,
        "paintbrush" => icondata::LuPaintbrush,
        "rows-duplicate" => icondata::LuListX,
        "text-split" => icondata::LuColumns3,
        "content-cut" => icondata::LuScissors,
        "content-copy" => icondata::LuCopy,
        "content-paste" => icondata::LuClipboard,
        "paste-values" => icondata::LuHash,
        "paste-formulas" => icondata::LuSquareFunction,
        "paste-formats" => icondata::LuClipboardPen,
        "paste-turned" => icondata::LuRotateCwSquare,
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
        "chart-column" => icondata::LuChartColumn,
        "table-pivot" => icondata::LuTableProperties,
        "image" => icondata::LuImage,
        "image-down" => icondata::LuImageDown,
        "bring-to-front" => icondata::LuBringToFront,
        "send-to-back" => icondata::LuSendToBack,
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
// of `research/mockups/shared-chrome.html`. The border glyphs live with the
// shared cell controls (`ambre_chrome::cell`).

ambre_chrome::stroke_glyph!(
    /// Group thousands: a one, a gap, then three zeros, drawn as the zeros
    /// of the decimal steps are (`TRAME-333`).
    pub(crate) GROUPING,
    r#"<path d="M2.5 9l2-2v10 M10.25 7a1.75 1.75 0 0 0-1.75 1.75v6.5a1.75 1.75 0 0 0 3.5 0v-6.5A1.75 1.75 0 0 0 10.25 7z M15.25 7a1.75 1.75 0 0 0-1.75 1.75v6.5a1.75 1.75 0 0 0 3.5 0v-6.5A1.75 1.75 0 0 0 15.25 7z M20.25 7a1.75 1.75 0 0 0-1.75 1.75v6.5a1.75 1.75 0 0 0 3.5 0v-6.5A1.75 1.75 0 0 0 20.25 7z" />"#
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

// The glyphs of the sort, which the mockup draws in its own paths
// (`CHROME-449`). Those of the rows, the columns and the merge live with the
// shared cell controls.
ambre_chrome::stroke_glyph!(
    pub(crate) SORT_ASCENDING,
    r#"<path d="M3 6h12 M3 12h8 M3 18h4 M18 4v16 M15 17l3 3 3-3" />"#
);
ambre_chrome::stroke_glyph!(
    pub(crate) SORT_DESCENDING,
    r#"<path d="M3 6h4 M3 12h8 M3 18h12 M18 4v16 M15 17l3 3 3-3" />"#
);

/// What the answers of the page of a sheet read.
#[derive(Clone, Copy)]
pub struct Reads {
    /// What the view last published of the selection.
    pub place: RwSignal<crate::ui::why_off::Place>,
    pub history: super::Toggles,
    pub filter: RwSignal<super::SheetFilter>,
    /// The page setup of the active sheet.
    pub setup: RwSignal<Option<crate::ui::panel::ActiveSheet>>,
    /// The style of the active cell.
    pub style: super::StyleState,
}

/// What a page of this application offers its user (`CHROME-696`), and why a
/// command is off now (`CHROME-727`). It checks the page setup the sheet has
/// (`TRAME-UI-355`).
#[must_use]
pub fn page_access(reads: Reads) -> ambre_chrome::PageAccess {
    ambre_chrome::PageAccess::new(crate::ui::commands::READS)
        .with_off(Callback::new(move |id| why_off(reads, id)))
        .with_current(Callback::new(move |id| {
            let page = reads.setup.with(|sheet| sheet.as_ref().map(|s| s.page));
            page.and_then(|page| page_choice(page, id))
        }))
}

/// Whether `page` already has the paper, the orientation or the margins the
/// command `id` gives (`TRAME-UI-355`), and `None` for another command.
fn page_choice(page: crate::message::PageSetup, id: StaticKey<Commands>) -> Option<Checked> {
    use crate::ui::commands as c;
    use crate::ui::panel;
    let held = match id {
        c::PAPER_A4 | c::PAPER_A3 | c::PAPER_LETTER | c::PAPER_LEGAL => {
            panel::paper_choice(page.paper) == id
        }
        c::PAGE_PORTRAIT | c::PAGE_LANDSCAPE => panel::orientation_choice(page.orientation) == id,
        c::MARGINS_NORMAL | c::MARGINS_NARROW | c::MARGINS_WIDE => {
            panel::margin_choice(page.margins) == Some(id)
        }
        _ => return None,
    };
    Some(Checked::from_bool(held))
}

/// Why the command `id` cannot run now. It tracks what it reads.
fn why_off(reads: Reads, id: StaticKey<Commands>) -> Option<TitleWords> {
    use crate::ui::commands as c;
    let spent = |step: RwSignal<Availability>| step.get() == Availability::Disabled;
    match id {
        c::UNDO => spent(reads.history.undo_enabled).then_some(words!("There is nothing to undo")),
        c::REDO => spent(reads.history.redo_enabled).then_some(words!("There is nothing to redo")),
        c::CLEAR_FILTER => {
            (!reads.filter.get().is_filtered()).then_some(words!("The sheet has no filter"))
        }
        // The answer of the panel, whose toggle carries no words.
        c::GROUPING => {
            let kind = reads.style.numeric.get();
            let offered = (reads.style.format)
                .with(|format| crate::ui::panel::grouping_offered(format, kind));
            (offered == Availability::Disabled)
                .then_some(words!("Select a cell with a number first"))
        }
        _ => reads.place.get().why_off(id),
    }
}

/// The glyph a command of the sheet declares, resolved to its asset.
#[must_use]
pub fn icon_of(command: &ambre_chrome::commands::Command) -> Option<icondata::Icon> {
    of(command)
}
