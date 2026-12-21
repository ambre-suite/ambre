//! The page format and the document defaults, read and written
//! (`PROSE-032`).

use super::Fields;
use super::containers::{map_at, map_read, meta, meta_read};
use super::error::{RefusalCause, WriteError};
use super::keys::{DefaultsKey, MetaKey, PageKey};
use super::values::{read_f32, read_string};
use crate::logic::Roots;
use crate::message::LineSpacingMultiple;
use ambre_core::{FontSize, Mm, PrintLength};
use loro::{LoroDoc, LoroMap};

// -----------------------------------------------------------------------------
// The page format (`PROSE-032`)
// -----------------------------------------------------------------------------

/// The two page orientations, and the one rule that binds each to its two
/// dimensions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Portrait,
    Landscape,
}

impl Orientation {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Portrait => "portrait",
            Self::Landscape => "landscape",
        }
    }

    /// Whether the two dimensions agree with the orientation. A square page
    /// agrees with both, because neither dimension is the greater one.
    #[must_use]
    pub fn agrees_with(self, width: PrintLength<Mm>, height: PrintLength<Mm>) -> bool {
        match self {
            Self::Portrait => width <= height,
            Self::Landscape => width >= height,
        }
    }
}

/// A4 portrait: the page a fresh document opens on.
pub(super) const A4_WIDTH: PrintLength<Mm> = PrintLength::<Mm>::new(210.0);
pub(super) const A4_HEIGHT: PrintLength<Mm> = PrintLength::<Mm>::new(297.0);
/// The four margins of a fresh document.
pub(super) const DEFAULT_MARGIN: PrintLength<Mm> = PrintLength::<Mm>::new(20.0);

/// The two text defaults of a fresh document that carry a number.
///
/// The family is a value, not a key. It lives in `DocDefaults::default` alone,
/// because a string constant in this module is read as a schema key
/// (`SCHEMA-018`).
const DEFAULT_FONT_SIZE: FontSize = FontSize::from_whole_points(11);
const DEFAULT_LINE_HEIGHT: LineSpacingMultiple = LineSpacingMultiple::SEEDED;

/// The page format a document declares, in millimetres.
///
/// Read out of `meta/page` and converted to pixels by the layout, which is the
/// one place a page number or a measured height exists (`PROSE-065`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageFormat {
    pub width: PrintLength<Mm>,
    pub height: PrintLength<Mm>,
    pub margin_top: PrintLength<Mm>,
    pub margin_bottom: PrintLength<Mm>,
    pub margin_left: PrintLength<Mm>,
    pub margin_right: PrintLength<Mm>,
}

impl Default for PageFormat {
    /// A4 portrait with the four default margins: what `seed` writes.
    fn default() -> Self {
        Self {
            width: A4_WIDTH,
            height: A4_HEIGHT,
            margin_top: DEFAULT_MARGIN,
            margin_bottom: DEFAULT_MARGIN,
            margin_left: DEFAULT_MARGIN,
            margin_right: DEFAULT_MARGIN,
        }
    }
}

/// The three document defaults `meta/defaults` holds: what a block that names
/// no style of its own is measured with.
///
/// The full four-level cascade is the inline-styles feature's
/// (`features/ambre-spec-prose-inline-styles.md`). This is its bottom level,
/// which is what pagination needs to shape a run.
#[derive(Clone, Debug, PartialEq)]
pub struct DocDefaults {
    pub font_family: ambre_core::FontFamily,
    pub font_size: FontSize,
    /// A multiple of the font size, never an absolute length.
    pub line_height: LineSpacingMultiple,
    /// The font of every heading. `None` sets each heading in
    /// [`font_family`](Self::font_family) (`PROSE-UI-266`).
    pub heading_font_family: Option<ambre_core::FontFamily>,
    /// The named styles of the document, read with its defaults: every reader
    /// of the cascade takes them from here. A change of a style is a change of
    /// the defaults a layout compares, so it lays the document out again.
    pub styles: std::sync::Arc<super::sheet::StyleSheet>,
}

/// The default fonts of a document, as the context panel shows them
/// (`PROSE-UI-261`).
#[derive(Clone, Debug, PartialEq)]
pub struct DocFonts {
    /// The font of every block no mark and no block type sets.
    pub body: ambre_core::FontFamily,
    /// The font of every heading, or `None` when the headings follow the
    /// body font (`PROSE-UI-266`).
    pub heading: Option<ambre_core::FontFamily>,
    /// The size of every run no mark sizes. The text section reads it where
    /// the selection names no size of its own (`PROSE-UI-300`).
    pub size: FontSize,
    /// The line spacing of every paragraph that names none. The paragraph
    /// section reads it where the selection names none (`PROSE-UI-300`).
    pub line_height: LineSpacingMultiple,
}

impl DocFonts {
    /// The fonts, the size and the line spacing of a set of defaults.
    #[must_use]
    pub fn of(defaults: &DocDefaults) -> Self {
        Self {
            body: defaults.font_family.clone(),
            heading: defaults.heading_font_family.clone(),
            size: defaults.font_size,
            line_height: defaults.line_height,
        }
    }
}

impl Default for DocFonts {
    /// What `seed` writes.
    fn default() -> Self {
        Self::of(&DocDefaults::default())
    }
}

impl Default for DocDefaults {
    /// What `seed` writes.
    fn default() -> Self {
        Self {
            font_family: ambre_core::FontFamily::Other("Inter".to_owned()),
            font_size: DEFAULT_FONT_SIZE,
            line_height: DEFAULT_LINE_HEIGHT,
            heading_font_family: None,
            styles: std::sync::Arc::default(),
        }
    }
}

/// The defaults `meta/defaults` holds.
///
/// A key that is missing, or that holds a number no text can be set in, falls
/// back for that key alone. A size of zero would measure every block as a
/// zero-height one, and place a whole document on one page.
#[must_use]
pub fn read_defaults(doc: &LoroDoc, roots: &Roots) -> DocDefaults {
    let styles = std::sync::Arc::new(super::sheet::read_sheet(doc, roots));
    let fallback = DocDefaults {
        styles: std::sync::Arc::clone(&styles),
        ..DocDefaults::default()
    };
    let Some(defaults) = meta_read(doc, roots)
        .and_then(|meta| map_read(&meta, MetaKey::Defaults))
        .map(Fields::<DefaultsKey>::new)
    else {
        return fallback;
    };
    DocDefaults {
        font_family: read_string(&defaults, DefaultsKey::FontFamily)
            .filter(|name| !name.is_empty())
            .map_or(fallback.font_family, |name| {
                ambre_core::FontFamily::from_label(&name)
            }),
        font_size: read_f32(&defaults, DefaultsKey::FontSizePt)
            .filter(|number| *number > 0.0)
            .and_then(FontSize::new)
            .map_or(fallback.font_size, |size| {
                size.at_most(crate::logic::document::mark::FONT_SIZE_MAX)
            }),
        line_height: read_f32(&defaults, DefaultsKey::LineHeight)
            .and_then(LineSpacingMultiple::new)
            .unwrap_or(fallback.line_height),
        heading_font_family: read_string(&defaults, DefaultsKey::HeadingFontFamily)
            .filter(|name| !name.is_empty())
            .map(|name| ambre_core::FontFamily::from_label(&name)),
        styles,
    }
}

/// The page format `meta/page` holds.
///
/// A key that is missing, or that holds a number no page can have, falls back
/// to the default for that key alone. A document with one bad margin lays out
/// on the right sheet rather than on none.
#[must_use]
pub fn read_page_format(doc: &LoroDoc, roots: &Roots) -> PageFormat {
    let fallback = PageFormat::default();
    let Some(page) = meta_read(doc, roots)
        .and_then(|meta| map_read(&meta, MetaKey::Page))
        .map(Fields::<PageKey>::new)
    else {
        return fallback;
    };
    let read = |key: PageKey, default: PrintLength<Mm>| -> PrintLength<Mm> {
        read_f32(&page, key)
            .filter(|number| number.is_finite() && *number >= 0.0)
            .map_or(default, PrintLength::<Mm>::new)
    };
    let width = read(PageKey::WidthMm, fallback.width);
    let height = read(PageKey::HeightMm, fallback.height);
    let format = PageFormat {
        width: if width > PrintLength::<Mm>::ZERO {
            width
        } else {
            fallback.width
        },
        height: if height > PrintLength::<Mm>::ZERO {
            height
        } else {
            fallback.height
        },
        margin_top: read(PageKey::MarginTopMm, fallback.margin_top),
        margin_bottom: read(PageKey::MarginBottomMm, fallback.margin_bottom),
        margin_left: read(PageKey::MarginLeftMm, fallback.margin_left),
        margin_right: read(PageKey::MarginRightMm, fallback.margin_right),
    };
    // A box under the floor would hold a line or none per page. A block of
    // L lines then costs L squared to place (`PROSE-160`, audit `W456`).
    if format.has_content_floor() {
        format
    } else {
        fallback
    }
}

/// The least width and height of the content box a page leaves inside its
/// margins (`PROSE-160`, `ambre-spec-budgets.md section 6`).
pub(crate) const CONTENT_MIN: PrintLength<Mm> = PrintLength::<Mm>::new(10.0);

impl PageFormat {
    /// Whether the margins leave a content box at least the floor wide and
    /// the floor tall.
    #[must_use]
    pub(crate) fn has_content_floor(&self) -> bool {
        self.margin_left + self.margin_right + CONTENT_MIN <= self.width
            && self.margin_top + self.margin_bottom + CONTENT_MIN <= self.height
    }
}

/// The orientation `meta/page` stores, or `None` for a missing or unknown
/// word.
pub(crate) fn read_orientation(doc: &LoroDoc, roots: &Roots) -> Option<Orientation> {
    let page = meta_read(doc, roots)
        .and_then(|meta| map_read(&meta, MetaKey::Page))
        .map(Fields::<PageKey>::new)?;
    match read_string(&page, PageKey::Orientation)?.as_str() {
        "portrait" => Some(Orientation::Portrait),
        "landscape" => Some(Orientation::Landscape),
        _ => None,
    }
}

/// Write the page format, and refuse an orientation its two dimensions
/// contradict (`PROSE-032`).
///
/// The one place the three keys are written together, so no path can leave the
/// register holding a portrait page wider than it is tall.
///
/// # Errors
/// `false` when the orientation contradicts the dimensions, or when the CRDT
/// engine refuses the write. The register is then left as it was.
pub(crate) fn write_page_format(
    doc: &LoroDoc,
    orientation: Orientation,
    width: PrintLength<Mm>,
    height: PrintLength<Mm>,
) -> bool {
    if !width.is_finite()
        || !height.is_finite()
        || width <= PrintLength::<Mm>::ZERO
        || height <= PrintLength::<Mm>::ZERO
    {
        return false;
    }
    if !orientation.agrees_with(width, height) {
        return false;
    }
    // The register the document already holds: minting a fresh one would drop
    // the four margins `seed` wrote beside these three keys.
    let Some(page) = map_at(&meta(doc), MetaKey::Page).map(Fields::<PageKey>::new) else {
        return false;
    };
    page.insert(PageKey::Orientation, orientation.as_str())
        .is_ok()
        && page
            .insert(PageKey::WidthMm, f64::from(width.get()))
            .is_ok()
        && page
            .insert(PageKey::HeightMm, f64::from(height.get()))
            .is_ok()
}

/// Write the body font of the document (`PROSE-UI-261`). The register
/// `seed` opened takes the key, so the other defaults stay.
///
/// # Errors
/// [`RefusalCause::DefaultsRefused`] when the document holds no defaults
/// register, or the engine's own error when it refuses the write.
pub(crate) fn write_default_font(
    doc: &LoroDoc,
    family: &ambre_core::FontFamily,
) -> Result<(), WriteError> {
    let defaults = map_at(&meta(doc), MetaKey::Defaults)
        .map(Fields::<DefaultsKey>::new)
        .ok_or(WriteError::Refused(RefusalCause::DefaultsRefused))?;
    defaults.insert(DefaultsKey::FontFamily, family.label())?;
    Ok(())
}

/// Write the body size of the document, as the import of a file that
/// replaces the empty document does (`PROSE-IO-140`).
///
/// # Errors
/// [`RefusalCause::DefaultsRefused`] when the document holds no defaults
/// register, or the engine's own error when it refuses the write.
/// Write the line height of the body text, a multiple of its size.
///
/// # Errors
/// [`RefusalCause::DefaultsRefused`] when the document holds no defaults
/// register, or the engine's own error when it refuses the write.
pub(crate) fn write_default_line(
    doc: &LoroDoc,
    line: crate::message::LineSpacingMultiple,
) -> Result<(), WriteError> {
    let defaults = map_at(&meta(doc), MetaKey::Defaults)
        .map(Fields::<DefaultsKey>::new)
        .ok_or(WriteError::Refused(RefusalCause::DefaultsRefused))?;
    defaults.insert(DefaultsKey::LineHeight, f64::from(line.get()))?;
    Ok(())
}

pub(crate) fn write_default_size(doc: &LoroDoc, size: FontSize) -> Result<(), WriteError> {
    let defaults = map_at(&meta(doc), MetaKey::Defaults)
        .map(Fields::<DefaultsKey>::new)
        .ok_or(WriteError::Refused(RefusalCause::DefaultsRefused))?;
    defaults.insert(
        DefaultsKey::FontSizePt,
        f64::from(
            size.at_most(crate::logic::document::mark::FONT_SIZE_MAX)
                .points(),
        ),
    )?;
    Ok(())
}

/// The body family and size the defaults register holds, as stored, so a
/// take-back puts them back (`PROSE-IO-113`).
#[derive(Debug, Default)]
pub(crate) struct HeldDefaults {
    family: Option<loro::LoroValue>,
    size: Option<loro::LoroValue>,
    line: Option<loro::LoroValue>,
}

/// Read the body family and size as the register holds them.
pub(crate) fn hold_defaults(doc: &LoroDoc) -> HeldDefaults {
    map_at(&meta(doc), MetaKey::Defaults)
        .map(Fields::<DefaultsKey>::new)
        .map(|defaults| HeldDefaults {
            family: defaults.value(DefaultsKey::FontFamily),
            size: defaults.value(DefaultsKey::FontSizePt),
            line: defaults.value(DefaultsKey::LineHeight),
        })
        .unwrap_or_default()
}

/// Put back the body family and size `held` read, deleting a key it found
/// absent.
///
/// # Errors
/// [`RefusalCause::DefaultsRefused`] when the document holds no defaults
/// register, or the engine's own error when it refuses the write.
pub(crate) fn restore_defaults(doc: &LoroDoc, held: &HeldDefaults) -> Result<(), WriteError> {
    let defaults = map_at(&meta(doc), MetaKey::Defaults)
        .map(Fields::<DefaultsKey>::new)
        .ok_or(WriteError::Refused(RefusalCause::DefaultsRefused))?;
    for (key, value) in [
        (DefaultsKey::FontFamily, &held.family),
        (DefaultsKey::FontSizePt, &held.size),
        (DefaultsKey::LineHeight, &held.line),
    ] {
        match value {
            Some(value) => defaults.insert(key, value.clone())?,
            None if defaults.contains(key) => defaults.delete(key)?,
            None => {}
        }
    }
    Ok(())
}

/// Write the heading font of the document (`PROSE-UI-266`). `None` deletes
/// the key, so the headings follow the body font again.
///
/// # Errors
/// [`RefusalCause::DefaultsRefused`] when the document holds no defaults
/// register, or the engine's own error when it refuses the write.
pub(crate) fn write_heading_font(
    doc: &LoroDoc,
    family: Option<&ambre_core::FontFamily>,
) -> Result<(), WriteError> {
    let defaults = map_at(&meta(doc), MetaKey::Defaults)
        .map(Fields::<DefaultsKey>::new)
        .ok_or(WriteError::Refused(RefusalCause::DefaultsRefused))?;
    match family {
        Some(family) => defaults.insert(DefaultsKey::HeadingFontFamily, family.label())?,
        None => defaults.delete(DefaultsKey::HeadingFontFamily)?,
    }
    Ok(())
}

/// Write the whole page format: the orientation the two dimensions name, the
/// dimensions, and the four margins (`PROSE-144`).
///
/// # Errors
/// `false` when a length is not finite or negative, or a dimension is not
/// positive. `false` too when the margins leave a box under the floor
/// (`PROSE-160`). The register is then left as it was: every check runs
/// before the first write.
pub(crate) fn write_whole_page_format(doc: &LoroDoc, format: PageFormat) -> bool {
    let lengths = [
        format.width,
        format.height,
        format.margin_top,
        format.margin_bottom,
        format.margin_left,
        format.margin_right,
    ];
    if lengths
        .iter()
        .any(|l| !l.is_finite() || *l < PrintLength::<Mm>::ZERO)
    {
        return false;
    }
    if !format.has_content_floor() {
        return false;
    }
    let orientation = if format.width > format.height {
        Orientation::Landscape
    } else {
        Orientation::Portrait
    };
    // A fresh register takes the seven keys. Two peers that set the page at
    // once then race on one value, and one peer's whole page wins. A write
    // into the register already there skips a key whose value is unchanged.
    // That key then survives beside the other peer's keys: a landscape word
    // over portrait dimensions (`PROSE-145`).
    let Ok(page) = meta(doc).insert_container(MetaKey::Page, LoroMap::new()) else {
        return false;
    };
    let page = Fields::<PageKey>::new(page);
    page.insert(PageKey::Orientation, orientation.as_str())
        .is_ok()
        && [
            (PageKey::WidthMm, format.width),
            (PageKey::HeightMm, format.height),
            (PageKey::MarginTopMm, format.margin_top),
            (PageKey::MarginBottomMm, format.margin_bottom),
            (PageKey::MarginLeftMm, format.margin_left),
            (PageKey::MarginRightMm, format.margin_right),
        ]
        .into_iter()
        .all(|(key, value)| page.insert(key, f64::from(value.get())).is_ok())
}
