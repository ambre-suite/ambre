//! The paragraph style register: the alignment, the line height, the
//! spacing and the two keep flags of a block (`ambre-spec-prose-schema.md section 3`).

use ambre_core::{PrintLength, Pt, Refused, Refuses};

/// The text a list item draws around its number, or its bullet
/// (`features/ambre-spec-prose-lists.md section 3`).
pub use ambre_prose_form::MarkerText as ListMarker;
/// The drop cap of a paragraph, in the form's types
/// (`features/ambre-spec-prose-drop-caps.md section 3`).
pub use ambre_prose_form::{DropCap, DropCapLines, DropCapPosition, MAX_DROP_CAP_DISTANCE};
/// The tab stops of a paragraph, in the form's types
/// (`features/ambre-spec-prose-tabs.md section 3`).
pub use ambre_prose_form::{MAX_TAB_STOPS, TabAlignment, TabLeader, TabStop};
use std::fmt;

/// Where a paragraph's text sits between its margins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left = 0,
    Center = 1,
    Right = 2,
    Justify = 3,
}

impl Align {
    #[must_use]
    pub fn code(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Left,
            1 => Self::Center,
            2 => Self::Right,
            3 => Self::Justify,
            _ => return None,
        })
    }
}

/// How a line's height is read from its value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineHeightMode {
    /// A multiple of the font size.
    Multiple = 0,
    /// An exact height, in points.
    Exact = 1,
    /// A floor, in points.
    AtLeast = 2,
}

impl LineHeightMode {
    #[must_use]
    pub fn code(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::Multiple,
            1 => Self::Exact,
            2 => Self::AtLeast,
            _ => return None,
        })
    }
}

/// A line height as a multiple of the height of the face, its ascent and its
/// descent, as Word and Google Docs count it. It is a bare ratio, finite and
/// above zero. A zero or negative multiple would stack every line on one.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct LineSpacingMultiple(f32);

impl LineSpacingMultiple {
    /// Single spacing.
    pub const SINGLE: Self = Self(1.0);
    /// One and a half lines.
    pub const ONE_AND_HALF: Self = Self(1.5);
    /// The seeded default: one and a half times the font size in the page
    /// serif, whose face is 1.362 times its size.
    pub const SEEDED: Self = Self(1.1);
    /// The spacing an office suite offers just above single.
    pub const ONE_AND_FIFTEEN: Self = Self(1.15);
    /// Double spacing.
    pub const DOUBLE: Self = Self(2.0);

    /// The multiple `ratio`, `None` unless it is finite and above zero.
    #[must_use]
    pub fn new(ratio: f32) -> Option<Self> {
        (ratio.is_finite() && ratio > 0.0).then_some(Self(ratio))
    }

    /// The bare ratio a layout engine reads.
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }
}

impl fmt::Display for LineSpacingMultiple {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// A line-height multiple that is not finite and above zero: the marker of
/// its [`Refused<LineSpacingRatio>`], which echoes the ratio.
pub enum LineSpacingRatio {}

impl Refuses for LineSpacingRatio {
    type Raw = f32;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("InvalidLineSpacingMultiple");

    fn message(raw: &Self::Raw, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "a line-height multiple is finite and above zero, not {raw}"
        )
    }
}

impl TryFrom<f32> for LineSpacingMultiple {
    type Error = Refused<LineSpacingRatio>;

    fn try_from(ratio: f32) -> Result<Self, Self::Error> {
        Self::new(ratio).ok_or(Refused::new(ratio))
    }
}

impl From<LineSpacingMultiple> for f32 {
    fn from(multiple: LineSpacingMultiple) -> Self {
        multiple.0
    }
}

/// One line-height setting. The mode decides the unit of its number, so each
/// mode carries its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineHeight {
    /// A multiple of the font size.
    Multiple(LineSpacingMultiple),
    /// An exact height.
    Exact(PrintLength<Pt>),
    /// A floor on the height.
    AtLeast(PrintLength<Pt>),
}

impl LineHeight {
    /// The setting a stored mode and number read as. `None` for a multiple
    /// that is not finite and above zero, and for a height that is not finite.
    #[must_use]
    pub fn from_stored(mode: LineHeightMode, value: f32) -> Option<Self> {
        let height = || Some(PrintLength::<Pt>::new(value)).filter(|points| points.is_finite());
        Some(match mode {
            LineHeightMode::Multiple => Self::Multiple(LineSpacingMultiple::new(value)?),
            LineHeightMode::Exact => Self::Exact(height()?),
            LineHeightMode::AtLeast => Self::AtLeast(height()?),
        })
    }

    /// The mode the store writes.
    #[must_use]
    pub fn mode(self) -> LineHeightMode {
        match self {
            Self::Multiple(_) => LineHeightMode::Multiple,
            Self::Exact(_) => LineHeightMode::Exact,
            Self::AtLeast(_) => LineHeightMode::AtLeast,
        }
    }

    /// The number the store writes beside the mode.
    #[must_use]
    pub fn stored_value(self) -> f32 {
        match self {
            Self::Multiple(factor) => factor.get(),
            Self::Exact(height) | Self::AtLeast(height) => height.get(),
        }
    }
}

ambre_core::define_flag! {
    /// Whether a resize keeps the picture's proportions
    /// (`features/ambre-spec-prose-images.md section 3`).
    pub enum AspectLock {
        /// Each dimension takes the value the command names.
        Free,
        /// The dimension that moved most drives, and the other follows the
        /// picture's ratio (`PROSE-FEAT-214`).
        Locked,
    }
}

ambre_core::define_flag! {
    /// Whether a paragraph may split across a page break
    /// (`features/ambre-spec-prose-pagination.md`).
    pub enum KeepTogether {
        /// The paragraph may split across a page break.
        Splittable,
        /// The paragraph moves whole to the next page rather than split.
        Together,
    }

    /// Whether a paragraph stays on the page of the next one
    /// (`features/ambre-spec-prose-pagination.md`).
    pub enum KeepWithNext {
        /// A page break may fall between the paragraph and the next one.
        Free,
        /// The paragraph moves with the next one to its page.
        WithNext,
    }

    /// Whether a page break may leave one line of a paragraph alone on a
    /// page (`features/ambre-spec-prose-pagination.md`).
    pub enum LoneLines {
        /// A break leaves at least two lines on each side (`PROSE-072`,
        /// `PROSE-073`).
        Guarded,
        /// A break may leave one line alone, as a Word paragraph with its
        /// widow control off (`PROSE-164`).
        Allowed,
    }
}

/// The nine paragraph properties, each one optional.
///
/// `None` is "leave this property alone", never "clear it". The command is
/// coarse and the storage is one key per property (`PROSE-030`). The handler
/// writes only what the caller named, so two peers changing two properties lose
/// neither (`PROSE-092`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ParagraphStyle {
    pub align: Option<Align>,
    pub indent_first: Option<PrintLength<Pt>>,
    pub indent_left: Option<PrintLength<Pt>>,
    pub indent_right: Option<PrintLength<Pt>>,
    pub space_before: Option<PrintLength<Pt>>,
    pub space_after: Option<PrintLength<Pt>>,
    pub line_height: Option<LineHeight>,
    pub keep_together: Option<KeepTogether>,
    pub keep_with_next: Option<KeepWithNext>,
    pub lone_lines: Option<LoneLines>,
    /// The text a list item draws around its number, or its bullet.
    pub list_marker: Option<ListMarker>,
}

impl ParagraphStyle {
    /// Whether the value names no property at all. Such a command writes
    /// nothing, and therefore exports no delta (`PROSE-047`).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// The place a write gives a drop cap: none, or one of the two places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropCapPlace {
    /// No drop cap: the first letter is drawn as the text around it.
    Off,
    /// In the text, the lines beside it wrapping around it.
    Dropped,
    /// In the margin, left of the text.
    InMargin,
}

impl DropCapPlace {
    /// The place a drop cap stands at, `None` for no drop cap.
    #[must_use]
    pub fn position(self) -> Option<DropCapPosition> {
        match self {
            Self::Off => None,
            Self::Dropped => Some(DropCapPosition::Dropped),
            Self::InMargin => Some(DropCapPosition::InMargin),
        }
    }

    /// The place a paragraph's drop cap, or its absence, reads as.
    #[must_use]
    pub fn of(cap: Option<&DropCap>) -> Self {
        match cap.map(|cap| cap.position) {
            None => Self::Off,
            Some(DropCapPosition::Dropped) => Self::Dropped,
            Some(DropCapPosition::InMargin) => Self::InMargin,
        }
    }
}

/// The family a drop cap sets its letter in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LetterFont {
    /// The family of the paragraph.
    Paragraph,
    /// A family of its own.
    Family(ambre_core::FontFamily),
}

/// What a write changes of a drop cap. `None` leaves a field alone, so a
/// control writes the one field it shows (`PROSE-FEAT-382`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropCapEdit {
    pub place: Option<DropCapPlace>,
    pub lines: Option<ambre_core::Bounded<DropCapLines>>,
    pub font: Option<LetterFont>,
    pub distance: Option<PrintLength<Pt>>,
}

impl DropCapEdit {
    /// Whether the edit names no field at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}
