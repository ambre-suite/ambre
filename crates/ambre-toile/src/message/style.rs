//! The style register: one last-writer-wins binary per element
//! (`toile-styles`).

use super::{ElementKind, ShapeKind};
use ambre_core::cell::CellVAlign;
use ambre_core::index::Len;
use ambre_core::{
    FontFamily, FontSize, Px, Rgba, Slant, StoredBoard, Strikethrough, TextAlign, Underline,
};
use serde::{Deserialize, Serialize};

/// Font attributes for sticky / text bodies. `underline` / `strikethrough` are
/// the text decorations, and they match Trame's cell font attributes. The shared
/// format controls (`ambre_chrome`) therefore drive one field set in both apps.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct FontSpec {
    /// The family the user picked, or `None` when the style names none. The
    /// two draw the same face, and only the picker tells them apart.
    pub family: Option<FontFamily>,
    /// The size, or automatic: a note's body then tracks its card.
    pub size: FontSizeChoice,
    pub weight: ambre_core::Bounded<ambre_core::FontWeight>,
    pub italic: Slant,
    pub underline: Underline,
    pub strikethrough: Strikethrough,
}

impl Default for FontSpec {
    fn default() -> Self {
        Self {
            family: None,
            size: FontSizeChoice::DEFAULT,
            weight: ambre_core::Bounded::<ambre_core::FontWeight>::REGULAR,
            italic: Slant::Upright,
            underline: Underline::Plain,
            strikethrough: Strikethrough::Plain,
        }
    }
}

/// The face a style that names no family draws in.
static DEFAULT_FAMILY: FontFamily = FontFamily::Sans;

impl FontSpec {
    /// The family the renderer resolves to a face. A style that names no
    /// family draws in the default one.
    #[must_use]
    pub fn face(&self) -> &FontFamily {
        self.family.as_ref().unwrap_or(&DEFAULT_FAMILY)
    }

    /// The label the font picker shows, or `None` for a family it does not
    /// offer. A style that names no family shows the face that draws it,
    /// marked as the default, and a named family shows its own label
    /// (`TOILE-UI-397`).
    #[must_use]
    pub fn picker_label(&self) -> Option<&'static str> {
        self.family
            .as_ref()
            .map_or(Some(default_face_label()), FontFamily::picker_label)
    }
}

/// The entry of the font picker that names no family. It names the base face
/// the canvas draws such an element in, marked as the default. A user then
/// knows which face is drawn (`TOILE-UI-397`).
#[must_use]
pub fn default_face_label() -> &'static str {
    ambre_commands::tr!("Noto Sans (default)")
}

/// The name of the base face the canvas draws an element that names no
/// family in. The closed font field shows it, and the open list adds the
/// default mark (`TOILE-UI-397`).
#[must_use]
pub fn default_face_name() -> &'static str {
    "Noto Sans"
}

/// Optional drop shadow. Its offset and its blur are board lengths, so the
/// camera scales them with the shape. Each encodes as the bare `f32` it was.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Shadow {
    pub color: Rgba,
    pub dx: Px<StoredBoard>,
    pub dy: Px<StoredBoard>,
    pub blur: Px<StoredBoard>,
}

/// The whole visual style of an element, held as **one** postcard-encoded LWW
/// register (`toile-styles`). One register means a fill update racing a stroke
/// update cannot leave a half-applied tear.
///
/// Schema note: postcard decodes the blob whole and tolerates no missing or
/// extra field. ANY layout change here or in `FontSpec` therefore makes a blob
/// from an older binary fall back to `default()` (`from_bytes` ->
/// `unwrap_or_default`). That is acceptable pre-1.0, since no persisted-format
/// guarantee holds yet. GA needs a versioned register.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct ElementStyle {
    pub fill: Option<Rgba>, // None = no fill
    pub stroke: Option<Rgba>,
    pub stroke_w: Px<StoredBoard>,
    pub opacity: ambre_core::Bounded<ambre_core::Opacity>,
    /// The corner radius of a rectangle or a sticky.
    pub corner: Px<StoredBoard>,
    pub font: FontSpec,
    pub shadow: Option<Shadow>,
    /// Text (foreground) colour, RGBA. `None` = the kind's default ink (a
    /// sticky's fixed readable ink, or the theme text colour for a free text
    /// element). Distinct from `fill`, which is the card / shape background.
    pub text_color: Option<Rgba>,
    /// The alignment of a paragraph that names none. `None` = the one of the
    /// kind: centred in a shape, at the left elsewhere (`TOILE-UI-503`).
    pub align: Option<TextAlign>,
    /// Where the text stands in the height of the element. `None` = the place
    /// of the kind: the middle of a shape, the top elsewhere
    /// (`TOILE-UI-504`).
    pub place: Option<CellVAlign>,
}

impl Default for ElementStyle {
    fn default() -> Self {
        Self {
            fill: Some(Rgba::from_bits(0xFFFF_FFFF)),
            stroke: Some(Rgba::from_bits(0x3333_33FF)),
            stroke_w: Px::<StoredBoard>::new(1.0),
            opacity: ambre_core::Bounded::<ambre_core::Opacity>::OPAQUE,
            corner: Px::<StoredBoard>::ZERO,
            font: FontSpec::default(),
            shadow: None,
            text_color: None,
            align: None,
            place: None,
        }
    }
}

/// Longest frame title the document carries, in characters (`TOILE-249`). A
/// title names a region of a board and is read in a one-line field, so nothing
/// legible reaches this. The cut is what keeps an unbounded register out of a
/// document every peer replicates.
pub const FRAME_NAME_MAX: Len<ambre_core::Char> = Len::<ambre_core::Char>::new(120);

/// The longest stroke width, corner, shadow offset or blur a style is read
/// with, in board units (`TOILE-319`). No surface offers a length near it.
pub const STYLE_MAX_LENGTH: Px<StoredBoard> = Px::<StoredBoard>::new(1_000.0);

/// The default sticky-note card colour (RGBA): a warm pastel yellow, the Miro /
/// Figma-whiteboard default. Used as the seeded fill for a `sticky` element and
/// as the Sticky tool's default colour (`toile-tools`).
pub const STICKY_DEFAULT_FILL: Rgba = Rgba::from_bits(0xFEF0_8AFF);

/// Corner radius (world units) of a sticky-note card. A sticky is a plain
/// rectangle (Miro-style), so this is zero. A named constant keeps the card's
/// shape spec-anchored and easy to revisit.
pub const STICKY_CORNER: Px<StoredBoard> = Px::<StoredBoard>::ZERO;

/// Corner radius (world units) a rectangle is born with, as the mockup draws
/// it (`TOILE-UI-439`). Only the birth seeds it: a stored style keeps its own.
pub const SHAPE_CORNER: Px<StoredBoard> = Px::<StoredBoard>::new(10.0);

/// The size of a text body: automatic, or a positive size the style names.
///
/// Automatic sizes a note's body from its card (`toile-styles`). A free text
/// has no card, so it draws an automatic size at [`FontSizeChoice::DEFAULT`].
/// A named size is never zero, so the two meanings cannot collide. The type is
/// stored as the bare `f32` of points, where zero is automatic, so the style
/// register keeps its layout.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct FontSizeChoice(Option<FontSize>);

/// The size behind [`FontSizeChoice::DEFAULT`].
const DEFAULT_FONT_SIZE: FontSize = FontSize::from_whole_points(12);

/// The largest named size a board carries: 4000 points, the cap of the
/// presentation formats (`CANVAS-088`).
pub const TEXT_FONT_SIZE_MAX: FontSize = FontSize::from_whole_points(4000);

impl FontSizeChoice {
    /// The automatic size.
    pub const AUTO: Self = Self(None);

    /// The size a fresh element names, and the one an automatic free text
    /// draws at: 12 points.
    pub const DEFAULT: Self = Self(Some(DEFAULT_FONT_SIZE));

    /// The named size `size`, or `None` for a zero size, which names nothing.
    #[must_use]
    pub fn fixed(size: FontSize) -> Option<Self> {
        (size.points() > 0.0).then_some(Self(Some(size)))
    }

    /// The choice a size picker holds: `None` is automatic, and so is a
    /// zero, which no picker lists.
    #[must_use]
    pub fn picked(size: Option<FontSize>) -> Self {
        size.and_then(Self::fixed).unwrap_or(Self::AUTO)
    }

    /// The choice a whole-point picker holds: `None` is automatic, and so is
    /// a zero, which no picker lists.
    #[must_use]
    pub fn from_whole_points(points: Option<u16>) -> Self {
        Self::picked(points.map(FontSize::from_whole_points))
    }

    /// The named size, or `None` when the size is automatic.
    #[must_use]
    pub const fn as_fixed(self) -> Option<FontSize> {
        self.0
    }

    /// The size rounded to whole points, as a picker lists it, or `None`
    /// when the size is automatic.
    #[must_use]
    pub fn whole_points(self) -> Option<u16> {
        self.0.map(FontSize::whole_points)
    }

    /// The size a free text draws at: the named size, or the default when
    /// the size is automatic. The board and the export both read it, so a
    /// text leaves at the size it was drawn with.
    #[must_use]
    pub fn or_default(self) -> FontSize {
        self.0.unwrap_or(DEFAULT_FONT_SIZE)
    }
}

impl TryFrom<f32> for FontSizeChoice {
    type Error = ambre_core::Refused<ambre_core::FontPoints>;

    /// Zero points read as automatic; a negative or non-finite number is
    /// refused. A size past [`TEXT_FONT_SIZE_MAX`] reads as it (`CANVAS-088`).
    fn try_from(points: f32) -> Result<Self, Self::Error> {
        let size = FontSize::try_from(points)?.at_most(TEXT_FONT_SIZE_MAX);
        Ok(Self::fixed(size).unwrap_or(Self::AUTO))
    }
}

impl From<FontSizeChoice> for f32 {
    fn from(choice: FontSizeChoice) -> Self {
        choice.0.map_or(0.0, FontSize::points)
    }
}

ambre_core::define_layout_version! {
    /// The style register's own layout version, its first byte (`TOILE-UI-071`).
    /// A later layout change adds a variant and a migration row, so an older
    /// build's style survives instead of resetting to the default.
    pub enum StyleLayout {
        /// The fields of [`ElementStyle`] up to its text colour, in postcard.
        V1 = 1,
        /// The whole [`ElementStyle`]: the alignment and the place of the
        /// text come last (`TOILE-329`).
        V2 = 2,
    }
    current = V2;
}

impl FontSpec {
    /// The four switches of the font, as a run states them.
    #[must_use]
    pub fn switches(&self) -> ambre_core::RunLook {
        ambre_core::RunLook {
            weight: Some(ambre_core::Flag::from_bool(self.weight.is_bold())),
            slant: Some(self.italic),
            underline: Some(self.underline),
            strike: Some(self.strikethrough),
            ..ambre_core::RunLook::default()
        }
    }
}

impl ElementStyle {
    /// The style seeded at element birth (`toile-styles`, "Per-kind
    /// defaults"). Every kind uses [`ElementStyle::default`] EXCEPT `sticky` and
    /// the three shapes that carry a label. Those are born with an automatic
    /// font size, and the rectangle with [`SHAPE_CORNER`] too. A
    /// sticky gets the sticky yellow, no border, `corner = 0` (a plain card) and
    /// an automatic font size. A fresh, still-empty note is therefore
    /// visible at once, and its text tracks the card size. The Sticky tool
    /// overrides the fill per placement via `CreateElement.fill`.
    pub fn for_kind(kind: ElementKind) -> Self {
        match kind {
            ElementKind::Sticky => Self {
                fill: Some(STICKY_DEFAULT_FILL),
                stroke: None,
                stroke_w: Px::<StoredBoard>::ZERO,
                corner: STICKY_CORNER,
                font: FontSpec {
                    size: FontSizeChoice::AUTO,
                    ..FontSpec::default()
                },
                ..Self::default()
            },
            // A shape's label draws at its own automatic size (`TOILE-311`).
            ElementKind::Shape(ShapeKind::Rect) => Self {
                corner: SHAPE_CORNER,
                font: FontSpec {
                    size: FontSizeChoice::AUTO,
                    ..FontSpec::default()
                },
                ..Self::default()
            },
            ElementKind::Shape(ShapeKind::Ellipse | ShapeKind::Triangle) => Self {
                font: FontSpec {
                    size: FontSizeChoice::AUTO,
                    ..FontSpec::default()
                },
                ..Self::default()
            },
            _ => Self::default(),
        }
    }

    /// Serialize for the element's `"style"` binary register. Infallible in
    /// practice (a fixed, all-owned struct); a failure logs a line and yields an
    /// empty blob, which decodes back to `default()`.
    ///
    /// The first byte is [`StyleLayout`], the register's own layout version
    /// (`TOILE-UI-071`). It lets a later layout change add a migration instead
    /// of resetting every element an older build drew.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = vec![StyleLayout::CURRENT.byte()];
        out.extend_from_slice(&postcard::to_allocvec(self).unwrap_or_default());
        out
    }

    /// Decode a `"style"` register, saying so when the bytes will not decode.
    ///
    /// `None` marks a register this build does not understand, that is a layout
    /// a newer client wrote. The caller then owes the user a word about it
    /// (`SCHEMA-003`). An **empty** register is not that case. An element with
    /// no style carries no bytes and reads as the default, so it comes back as
    /// `Some(default)`.
    ///
    /// The first byte selects the layout (`TOILE-UI-071`). A version this build
    /// does not know is reported, never silently reset. A later layout change
    /// then adds a migration row that decodes the older version.
    pub fn try_from_bytes(bytes: &[u8]) -> Option<Self> {
        match bytes.split_first() {
            None => Some(Self::default()),
            Some((&first, body)) => match StyleLayout::from_byte(first)? {
                // The two fields V2 adds are absent options, one zero byte
                // each, so a V1 value reads as the same style with neither.
                StyleLayout::V1 => {
                    let mut whole = Vec::with_capacity(body.len() + 2);
                    whole.extend_from_slice(body);
                    whole.extend_from_slice(&[0, 0]);
                    postcard::from_bytes::<Self>(&whole).ok().map(Self::held)
                }
                StyleLayout::V2 => postcard::from_bytes::<Self>(body).ok().map(Self::held),
            },
        }
    }

    /// The style with each length held inside the style bound. A peer writes
    /// the register, and a stroke width or a blur that is not finite, or
    /// huge, reaches the tessellation of the UI thread. One that is not finite
    /// reads as zero (`TOILE-319`, audit `W445`).
    fn held(mut self) -> Self {
        let bound = STYLE_MAX_LENGTH;
        let length = |v: Px<StoredBoard>| {
            if v.is_finite() {
                v.clamp(Px::new(0.0), bound)
            } else {
                Px::new(0.0)
            }
        };
        let offset = |v: Px<StoredBoard>| {
            if v.is_finite() {
                v.clamp(-bound, bound)
            } else {
                Px::new(0.0)
            }
        };
        self.stroke_w = length(self.stroke_w);
        self.corner = length(self.corner);
        if let Some(shadow) = &mut self.shadow {
            shadow.dx = offset(shadow.dx);
            shadow.dy = offset(shadow.dy);
            shadow.blur = length(shadow.blur);
        }
        self
    }

    /// Merge a whole-register restyle value over one element's own style
    /// (`TOILE-UI-174`). The fields a surface shows come from `sent`. The
    /// fields no surface shows -- the corner radius, the shadow, a non-bold
    /// exact weight -- come from `self`. A restyle of a mixed selection then
    /// cannot square off one member's corner or drop its shadow.
    pub fn merged_over(&self, sent: &Self) -> Self {
        let mut out = sent.clone();
        out.corner = self.corner;
        out.shadow = self.shadow;
        // The bold toggle writes 700 or 400. A sent non-bold weight must not
        // collapse an element's own non-bold weight (500, 600), which the
        // surface folds to "not bold" and never shows exactly.
        if !sent.font.weight.is_bold() && !self.font.weight.is_bold() {
            out.font.weight = self.font.weight;
        }
        out
    }
}
