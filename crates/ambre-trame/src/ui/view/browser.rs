//! The browser side of the view: the canvas cursor, the file download, the
//! formula bar focus probe, and what a screen reader hears.

use crate::CellPos;

/// What a screen reader hears when the active cell moves (`CHROME-023`): its
/// reference, then its value or "empty".
pub(crate) fn cell_announcement(at: CellPos, value: &str) -> String {
    let at = format!(
        "{}{}",
        crate::logic::document::columns::col_to_alpha(at.col),
        crate::logic::document::columns::row_label(at.row)
    );
    if value.is_empty() {
        ambre_commands::trf!("{at}, empty", at = at)
    } else {
        format!("{at}, {value}")
    }
}

/// Whether the HTML formula bar `<input>` (id `ambre-formula-input`) currently
/// holds DOM focus. The view uses this to decide who owns the formula text: the
/// user (typing in the input) or the grid (mirroring the active cell).
#[cfg(target_arch = "wasm32")]
pub(super) fn formula_input_focused() -> bool {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element())
        .map(|el| el.id() == "ambre-formula-input")
        .unwrap_or(false)
}

/// The bytes the caret or the selection of the formula bar holds, or `None`
/// while the bar has no focus.
#[cfg(target_arch = "wasm32")]
pub(super) fn formula_input_held() -> Option<ambre_core::index::Span<ambre_core::text_offset::Byte>>
{
    use wasm_bindgen::JsCast;
    let input = web_sys::window()?
        .document()?
        .active_element()
        .filter(|el| el.id() == "ambre-formula-input")?
        .dyn_into::<web_sys::HtmlInputElement>()
        .ok()?;
    crate::chrome::held_bytes(&input)
}

/// Trigger a browser download of `data` named `filename` (interop export,
/// `trame-import-export`). Wraps the bytes in a `Blob`, mints an object URL,
/// and clicks a synthetic `<a download>`. The URL is revoked right after so it
/// does not leak. Best-effort: any missing DOM handle is logged and skipped
/// (the export bytes are already computed, only the download is lost).
#[cfg(target_arch = "wasm32")]
pub(super) fn trigger_download(
    filename: &ambre_client_core::ExportFilename,
    data: &ambre_core::Payload<ambre_client_core::FileBytes>,
) {
    use wasm_bindgen::JsCast;
    let array = js_sys::Uint8Array::from(data.as_bytes());
    let parts = js_sys::Array::new();
    parts.push(&array.buffer());
    let blob = match web_sys::Blob::new_with_u8_array_sequence(&parts) {
        Ok(b) => b,
        Err(e) => {
            tracing::warn!("[UI] download blob failed: {e:?}");
            return;
        }
    };
    let url = match web_sys::Url::create_object_url_with_blob(&blob) {
        Ok(u) => u,
        Err(e) => {
            tracing::warn!("[UI] download URL failed: {e:?}");
            return;
        }
    };
    let anchor = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.create_element("a").ok())
        .and_then(|e| e.dyn_into::<web_sys::HtmlAnchorElement>().ok());
    if let Some(anchor) = anchor {
        anchor.set_href(&url);
        anchor.set_download(filename.as_str());
        anchor.click();
    }
    let _ = web_sys::Url::revoke_object_url(&url);
}

/// Host-build stub: there is no DOM to download into outside the browser. Kept
/// so the exhaustive `dispatch_trame` compiles in headless tests.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn trigger_download(
    filename: &ambre_client_core::ExportFilename,
    data: &ambre_core::Payload<ambre_client_core::FileBytes>,
) {
    #[cfg(test)]
    DOWNLOADS.with(|d| {
        d.borrow_mut()
            .push((filename.to_string(), data.as_bytes().to_vec()))
    });
    #[cfg(not(test))]
    let _ = (filename, data);
}

#[cfg(all(test, not(target_arch = "wasm32")))]
thread_local! {
    /// Each file the host stub was handed, in order: its name and its bytes
    /// (`PDF-003`).
    pub(crate) static DOWNLOADS: std::cell::RefCell<Vec<(String, Vec<u8>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// A cursor the view sets on `#ambre-canvas` (`trame-resize`,
/// `trame-autofill`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum GridCursor {
    /// No cursor of the view's own: the stylesheet's applies.
    #[default]
    Unset,
    /// Over a header body or a filter button.
    Pointer,
    /// Over a column boundary, or dragging one.
    ColResize,
    /// Over a row boundary, or dragging one.
    RowResize,
    /// Over the fill handle.
    Crosshair,
    /// Over a chart, which a drag moves.
    Move,
    /// Over the handle of the left or the right side.
    WidthResize,
    /// Over the handle of the top or the bottom side.
    HeightResize,
    /// Over the top left or the bottom right handle.
    FallingResize,
    /// Over the top right or the bottom left handle.
    RisingResize,
}

impl GridCursor {
    /// The CSS `cursor` value, the empty one for [`Self::Unset`].
    #[cfg(target_arch = "wasm32")]
    pub(crate) const fn css(self) -> &'static str {
        match self {
            Self::Unset => "",
            Self::Pointer => "pointer",
            Self::ColResize => "col-resize",
            Self::RowResize => "row-resize",
            Self::Crosshair => "crosshair",
            Self::Move => "move",
            Self::WidthResize => "ew-resize",
            Self::HeightResize => "ns-resize",
            Self::FallingResize => "nwse-resize",
            Self::RisingResize => "nesw-resize",
        }
    }
}
