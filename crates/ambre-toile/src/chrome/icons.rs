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
        "content-cut" => icondata::MdiContentCut,
        // The Ambre menu draws the stroke of the header set (`TOILE-UI-436`).
        "presentation" => icondata::LuPresentation,
        "content-copy" => icondata::MdiContentCopy,
        "content-paste" => icondata::MdiContentPaste,
        "content-duplicate" => icondata::MdiContentDuplicate,
        "delete" => icondata::MdiDelete,
        "group" => icondata::MdiGroup,
        "ungroup" => icondata::MdiUngroup,
        "arrange-bring-to-front" => icondata::MdiArrangeBringToFront,
        "arrange-bring-forward" => icondata::MdiArrangeBringForward,
        "arrange-send-backward" => icondata::MdiArrangeSendBackward,
        "arrange-send-to-back" => icondata::MdiArrangeSendToBack,
        "lock" => icondata::MdiLock,
        "lock-open-variant" => icondata::MdiLockOpenVariant,
        "align-horizontal-left" => icondata::MdiAlignHorizontalLeft,
        "align-horizontal-center" => icondata::MdiAlignHorizontalCenter,
        "align-horizontal-right" => icondata::MdiAlignHorizontalRight,
        "align-vertical-top" => icondata::MdiAlignVerticalTop,
        "align-vertical-center" => icondata::MdiAlignVerticalCenter,
        "align-vertical-bottom" => icondata::MdiAlignVerticalBottom,
        "align-horizontal-distribute" => icondata::MdiAlignHorizontalDistribute,
        "align-vertical-distribute" => icondata::MdiAlignVerticalDistribute,
        "image-frame" => icondata::MdiImageFrame,
        "selection-drag" => icondata::MdiSelectionDrag,
        "select-all" => icondata::MdiSelectAll,
        "thumb-up" => icondata::MdiThumbUp,
        "heart" => icondata::MdiHeart,
        "check" => icondata::MdiCheck,
        "party-popper" => icondata::MdiPartyPopper,
        "close" => icondata::MdiClose,
        "plus" => icondata::MdiPlus,
        "minus" => icondata::MdiMinus,
        "fit-to-screen-outline" => icondata::MdiFitToScreenOutline,
        "selection-search" => icondata::MdiSelectionSearch,
        "dots-grid" => icondata::MdiDotsGrid,
        "ruler" => icondata::MdiRuler,
        "cursor-default-outline" => icondata::MdiCursorDefaultOutline,
        "vector-polyline" => icondata::MdiVectorPolyline,
        "square-outline" => icondata::MdiSquareOutline,
        "circle-outline" => icondata::MdiCircleOutline,
        "arrow-top-right" => icondata::MdiArrowTopRight,
        "pencil-outline" => icondata::MdiPencilOutline,
        "image-outline" => icondata::MdiImageOutline,
        "note-outline" => icondata::MdiNoteOutline,
        "format-text" => icondata::MdiFormatText,
        "comment-outline" => icondata::MdiCommentOutline,
        "cursor-pointer" => icondata::MdiCursorPointer,
        "comment-multiple-outline" => icondata::MdiCommentMultipleOutline,
        "hand-back-right-outline" => icondata::MdiHandBackRightOutline,
        "web" => icondata::MdiWeb,
        "file-document-outline" => icondata::MdiFileDocumentOutline,
        "view-carousel-outline" => icondata::MdiViewCarouselOutline,
        "file-import-outline" => icondata::MdiFileImportOutline,
        "file-export-outline" => icondata::MdiFileExportOutline,
        "file-pdf-box" => icondata::MdiFilePdfBox,
        "file-image-outline" => icondata::MdiFileImageOutline,
        _ => return None,
    };
    Some(icon)
}
