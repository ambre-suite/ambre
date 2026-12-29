// ambre-toile/src/chrome/icons.rs
// ============================================================================
// `StaticKey<Icons>` -> `icondata::Icon` for Toile's command registry
// (`ambre-spec-commands.md`, UI-THREAD-019).
//
// The registry carries an opaque string handle, so `ambre-commands` keeps an
// empty dependency table (UI-THREAD-027). The icon set of one application stays
// out of the shared crate. This is the one place that maps a handle to the
// asset, and it is a rendering concern. The icon a command declares is still
// declared once, in `ui::commands`.
// ============================================================================

use ambre_core::{Icons, StaticKey};

/// The icon asset for `id`, or `None` for a handle no Toile command declares.
///
/// A missing handle draws no icon rather than failing the menu: an entry with
/// its label is still usable, an absent entry is not.
pub fn resolve(id: StaticKey<Icons>) -> Option<icondata::Icon> {
    let icon = match id.as_str() {
        "content-cut" => icondata::LuScissors,
        // The Ambre menu draws the stroke of the header set (`TOILE-UI-436`).
        "presentation" => icondata::LuPresentation,
        "slide-plus" => SLIDE_PLUS,
        "content-copy" => icondata::LuCopy,
        "content-paste" => icondata::LuClipboard,
        "content-duplicate" => icondata::LuCopyPlus,
        "delete" => icondata::LuTrash,
        "group" => icondata::LuGroup,
        "ungroup" => icondata::LuUngroup,
        "arrange-bring-to-front" => icondata::LuBringToFront,
        "arrange-bring-forward" => BRING_FORWARD,
        "arrange-send-backward" => SEND_BACKWARD,
        "arrange-send-to-back" => icondata::LuSendToBack,
        "lock" => icondata::LuLock,
        "lock-open-variant" => icondata::LuLockOpen,
        "vector-union" => icondata::LuSquaresUnite,
        "vector-intersection" => icondata::LuSquaresIntersect,
        "vector-difference" => icondata::LuSquaresSubtract,
        "vector-exclude" => icondata::LuSquaresExclude,
        "link-variant" => icondata::LuLink,
        "link-variant-off" => icondata::LuUnlink,
        "align-horizontal-left" => icondata::LuAlignStartVertical,
        "align-horizontal-center" => icondata::LuAlignCenterVertical,
        "align-horizontal-right" => icondata::LuAlignEndVertical,
        "align-vertical-top" => icondata::LuAlignStartHorizontal,
        "align-vertical-center" => icondata::LuAlignCenterHorizontal,
        "align-vertical-bottom" => icondata::LuAlignEndHorizontal,
        "align-horizontal-distribute" => icondata::LuAlignHorizontalSpaceAround,
        "align-vertical-distribute" => icondata::LuAlignVerticalSpaceAround,
        "image-frame" => icondata::LuFrame,
        "selection-drag" => icondata::LuSquareDashedMousePointer,
        "select-all" => icondata::LuSquareDashed,
        "thumb-up" => icondata::LuThumbsUp,
        "heart" => icondata::LuHeart,
        "check" => icondata::LuCheck,
        "arrow-up-bold" => icondata::LuArrowBigUp,
        "party-popper" => icondata::LuPartyPopper,
        "close" => icondata::LuX,
        "plus" => icondata::LuPlus,
        "minus" => icondata::LuMinus,
        "fit-to-screen-outline" => icondata::LuMaximize,
        "selection-search" => icondata::LuSearch,
        "dots-grid" => icondata::LuGrid3x3,
        "ruler" => icondata::LuRuler,
        "cursor-default-outline" => icondata::LuMousePointer2,
        "vector-polyline" => icondata::LuPenTool,
        "square-outline" => icondata::LuSquare,
        "circle-outline" => icondata::LuCircle,
        "square-rounded-outline" => ROUNDED,
        "triangle-outline" => icondata::LuTriangle,
        "rhombus-outline" => icondata::LuDiamond,
        "parallelogram-outline" => PARALLELOGRAM,
        "cylinder-outline" => icondata::LuCylinder,
        "hexagon-outline" => icondata::LuHexagon,
        "line-outline" => icondata::LuSlash,
        "arrow-top-right" => icondata::LuArrowUpRight,
        "arrow-straight" => icondata::LuMoveUpRight,
        "arrow-elbow" => ELBOW,
        "arrow-curved" => CURVED,
        "arrow-head-start" => icondata::LuArrowLeft,
        "arrow-head-end" => icondata::LuArrowRight,
        "pencil-outline" => icondata::LuPenLine,
        "image-outline" => icondata::LuImage,
        "image-down" => icondata::LuImageDown,
        "chart-column" => icondata::LuChartColumn,
        "note-outline" => NOTE,
        "note-split" => icondata::LuLayoutGrid,
        "format-text" => icondata::LuType,
        "comment-outline" => icondata::LuMessageSquare,
        "cursor-pointer" => icondata::LuMousePointer,
        "comment-multiple-outline" => icondata::LuMessagesSquare,
        "hand-back-right-outline" => icondata::LuHand,
        "web" => icondata::LuGlobe,
        "file-document-outline" => icondata::LuFileText,
        "view-carousel-outline" => icondata::LuGalleryHorizontal,
        "file-import-outline" => icondata::LuArrowUpFromLine,
        "file-export-outline" => icondata::LuArrowDownToLine,
        "file-pdf-box" => icondata::LuPrinter,
        "file-image-outline" => icondata::LuImage,
        _ => return None,
    };
    Some(icon)
}

// The glyphs of the mockup that Lucide does not carry, copied from the paths
// of `research/mockups/shared-chrome.html`. A path the mockup fills stays
// filled.

ambre_chrome::stroke_glyph!(
    /// The note tool: `sticky` of the mockup, a card whose lower right corner
    /// folds over (`CHROME-294`).
    pub(crate) NOTE,
    r#"<path d="M15 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h9l7-7V5a2 2 0 0 0-2-2z" /><path d="M14 21v-5a2 2 0 0 1 2-2h5" />"#
);

ambre_chrome::stroke_glyph!(
    /// A rectangle with round corners.
    pub(crate) ROUNDED,
    r#"<path d="M8 5h8a5 5 0 0 1 5 5v4a5 5 0 0 1-5 5H8a5 5 0 0 1-5-5v-4a5 5 0 0 1 5-5z" />"#
);

ambre_chrome::stroke_glyph!(
    /// The parallelogram of a flow chart.
    pub(crate) PARALLELOGRAM,
    r#"<path d="M7 5h14l-4 14H3z" />"#
);

ambre_chrome::stroke_glyph!(
    /// An arrow with square bends.
    pub(crate) ELBOW,
    r#"<path d="M4 19h8V6h8" /><path d="M16 2l4 4-4 4" />"#
);

ambre_chrome::stroke_glyph!(
    /// A curved arrow.
    pub(crate) CURVED,
    r#"<path d="M4 19c12 0 4-13 16-13" /><path d="M16 2l4 4-4 4" />"#
);

ambre_chrome::stroke_glyph!(
    /// New slide: a screen on its stand with a plus in it.
    pub(crate) SLIDE_PLUS,
    r#"<path d="M3 4h18v12H3z" /><path d="M12 8v4" /><path d="M10 10h4" /><path d="M8 20h8" />"#
);

ambre_chrome::stroke_glyph!(
    /// Bring forward: `fwd` of the mockup.
    pub(crate) BRING_FORWARD,
    r#"<path d="M9 9H3v12h12v-6" /><path d="M9 3h12v12H9z" fill="currentColor" />"#
);
ambre_chrome::stroke_glyph!(
    /// Send backward: `bwd` of the mockup.
    pub(crate) SEND_BACKWARD,
    r#"<path d="M9 3h12v12H9z" /><path d="M3 9h6v6h6v6H3z" fill="currentColor" />"#
);
