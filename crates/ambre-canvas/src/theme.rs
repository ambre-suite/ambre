// ambre-canvas/src/theme.rs
// ============================================================================
// Design tokens, consumed (ambre-spec-design-tokens.md, ambre-spec-frame.md).
// `just tokens-write` generates the colour palettes and scales from
// `tokens.ron` into the committed `theme_gen.rs` and `theme.css`. This module
// wraps them in the runtime theme switch shared across the canvas/DOM boundary:
//
//   Palette / LIGHT / DARK / SPACE_* / RADIUS / FONT_*   (generated).
//   ChromePalette / CHROME_LIGHT / CHROME_DARK           (generated).
//   THEME_CSS        the DOM custom-property sheet, injected by the launcher.
//   Theme            Light | Dark, selects a Palette and the `data-theme` value.
//   ThemeControl     Send handle: the chrome toggles it, the canvas reads it.
//
// One source (`tokens.ron`) keeps the wgpu content and the DOM chrome coherent.
// ============================================================================

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

// Palette struct, LIGHT/DARK consts, and SPACE_*/RADIUS/FONT_* scales.
pub use crate::theme_gen::{
    CHROME_DARK, CHROME_LIGHT, CONTROL, CONTROL_LG, CONTROL_SM, ChromePalette, DARK, FOCUS_OFFSET,
    FOCUS_WIDTH, FONT_BODY, FONT_DISPLAY, FONT_HEADING, FONT_HERO, FONT_LARGE, FONT_SMALL,
    FONT_SUBHEADING, FONT_UI, FONT_XS, ICON, ICON_LG, ICON_SM, ICON_XL, LIGHT, Palette, RADIUS,
    RADIUS_FULL, RADIUS_LG, RADIUS_MD, RADIUS_SM, SPACE_1, SPACE_2, SPACE_3, SPACE_4, SPACE_5,
    SPACE_6, SPACE_7, SPACE_8, SPACE_10, SPACE_11, SPACE_12, SPACE_13, SPACE_14, SPACE_20,
    SPACE_24,
};

/// The generated CSS custom-property sheet (`:root` light + `[data-theme=dark]`).
/// The launcher injects this into a `<style>` so the DOM chrome reads the same
/// tokens the canvas draws with.
pub const THEME_CSS: &str = include_str!("theme.css");

/// The active colour scheme. `Light` is the unmarked CSS `:root` default; the
/// app boots `Dark` (and sets `data-theme="dark"`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

impl Theme {
    /// The canvas colour palette for this theme.
    pub fn palette(self) -> &'static Palette {
        match self {
            Theme::Light => &LIGHT,
            Theme::Dark => &DARK,
        }
    }

    /// The chrome colours for this theme, for canvas content that shares
    /// their meaning: an accent, a status.
    pub fn chrome_palette(self) -> &'static ChromePalette {
        match self {
            Theme::Light => &CHROME_LIGHT,
            Theme::Dark => &CHROME_DARK,
        }
    }

    /// The `data-theme` attribute value for the document element.
    pub fn data_attr(self) -> &'static str {
        match self {
            Theme::Dark => "dark",
            Theme::Light => "light",
        }
    }

    /// The opposite theme.
    pub fn toggled(self) -> Theme {
        match self {
            Theme::Dark => Theme::Light,
            Theme::Light => Theme::Dark,
        }
    }

    fn from_u8(v: u8) -> Theme {
        if v == 1 { Theme::Light } else { Theme::Dark }
    }

    fn as_u8(self) -> u8 {
        match self {
            Theme::Dark => 0,
            Theme::Light => 1,
        }
    }
}

/// Shared, `Send` theme switch. The chrome toggle writes it (from a Leptos
/// callback, hence `Arc<AtomicU8>` like `RafControl`). The canvas view reads it
/// each frame and repaints on change. The single source of truth for the active
/// theme on the UI thread.
#[derive(Clone)]
pub struct ThemeControl {
    v: Arc<AtomicU8>,
}

impl ThemeControl {
    pub fn new(theme: Theme) -> Self {
        Self {
            v: Arc::new(AtomicU8::new(theme.as_u8())),
        }
    }

    pub fn get(&self) -> Theme {
        Theme::from_u8(self.v.load(Ordering::Relaxed))
    }

    pub fn set(&self, theme: Theme) {
        self.v.store(theme.as_u8(), Ordering::Relaxed);
    }

    /// Flip the theme and return the new value.
    pub fn toggle(&self) -> Theme {
        let next = self.get().toggled();
        self.set(next);
        next
    }
}

impl Default for ThemeControl {
    fn default() -> Self {
        Self::new(Theme::default())
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "theme_stylesheet_tests.rs"]
mod stylesheet_tests;

/// The unit tests of this module.
#[cfg(test)]
#[path = "theme_canvas_palette_tests.rs"]
mod canvas_palette_tests;
