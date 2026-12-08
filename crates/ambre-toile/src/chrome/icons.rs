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
        "content-copy" => icondata::LuCopy,
        "content-paste" => icondata::LuClipboard,
        "content-duplicate" => icondata::LuCopyPlus,
        "delete" => icondata::LuTrash,
        "group" => icondata::LuLayoutGrid,
        "ungroup" => icondata::LuLayoutGrid,
        "arrange-bring-to-front" => icondata::LuBringToFront,
        // Lucide draws no one-step move in the stack: these two keep the
        // Material Design glyph.
        "arrange-bring-forward" => icondata::MdiArrangeBringForward,
        "arrange-send-backward" => icondata::MdiArrangeSendBackward,
        "arrange-send-to-back" => icondata::LuSendToBack,
        "lock" => icondata::LuLock,
        "lock-open-variant" => icondata::LuLock,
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
        "party-popper" => icondata::LuPartyPopper,
        "close" => icondata::LuX,
        "plus" => icondata::LuPlus,
        "minus" => icondata::LuMinus,
        "fit-to-screen-outline" => icondata::LuMaximize,
        "selection-search" => icondata::LuSearch,
        "dots-grid" => icondata::LuGrid3x3,
        "ruler" => icondata::LuRuler,
        "cursor-default-outline" => icondata::LuMousePointer2,
        // The pen of the mockup is a polyline with its nodes, a glyph Lucide
        // does not draw.
        "vector-polyline" => icondata::MdiVectorPolyline,
        "square-outline" => icondata::LuSquare,
        "circle-outline" => icondata::LuCircle,
        "arrow-top-right" => icondata::LuArrowUpRight,
        "pencil-outline" => icondata::LuPenLine,
        "image-outline" => icondata::LuImage,
        "note-outline" => icondata::LuStickyNote,
        "format-text" => icondata::LuType,
        "comment-outline" => icondata::LuMessageSquare,
        "cursor-pointer" => icondata::LuMousePointer,
        "comment-multiple-outline" => icondata::LuMessagesSquare,
        "hand-back-right-outline" => icondata::LuHand,
        "web" => icondata::LuGlobe,
        "file-document-outline" => icondata::LuFileText,
        "view-carousel-outline" => icondata::LuGalleryHorizontal,
        "file-import-outline" => icondata::LuUpload,
        "file-export-outline" => icondata::LuDownload,
        "file-pdf-box" => icondata::LuPrinter,
        "file-image-outline" => icondata::LuImage,
        _ => return None,
    };
    Some(icon)
}
