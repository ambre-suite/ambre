//! The values a caller shapes a control with. Each names a step of the
//! control scale, the look of an icon box, or a choice by its place.

use ambre_commands::Reach;
use ambre_core::index::{Axis, Circular};

/// The height of a control, one step of the control scale of the tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ControlSize {
    /// A dense list: a row of a popover.
    Small,
    /// A row of the context panel.
    #[default]
    Medium,
    /// A floating bar, which a pointer reaches from afar.
    Large,
}

impl ControlSize {
    /// The word the stylesheet reads off `data-size`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Small => "sm",
            Self::Medium => "md",
            Self::Large => "lg",
        }
    }
}

ambre_core::define_flag! {
    /// Whether the Tab key stops at a control.
    pub enum TabStop {
        /// It does.
        Held,
        /// It does not: a key reaches the command elsewhere.
        Skipped,
    }
}

/// How an [`IconButton`](crate::IconButton) draws its box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IconLook {
    /// A border on a sunken ground: a toggle or an action of a panel section.
    #[default]
    Outlined,
    /// No border and no ground until the pointer comes: the frame of the
    /// panel, a rail, a floating bar.
    Ghost,
}

impl IconLook {
    /// The word the stylesheet reads off `data-look`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Outlined => "outlined",
            Self::Ghost => "ghost",
        }
    }
}

/// The choices of a [`Select`] or a [`SegmentBar`], in the order they show.
///
/// [`Select`]: crate::Select
/// [`SegmentBar`]: crate::SegmentBar
#[derive(PartialEq, Eq)]
pub enum ChoiceRow {}

impl Axis for ChoiceRow {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ChoiceRow");
}

/// The arrows wrap in an open list: past the last choice comes the first.
impl Circular for ChoiceRow {}

/// The rows of a list of choices count the choices of one question of an
/// options dialog, in their order (`CHROME-454`).
impl ambre_core::index::MeasuresAs<ambre_commands::options::Choices> for ChoiceRow {}

/// A row and a choice start at the first choice of the question.
impl ambre_core::index::MapsTo<ambre_commands::options::Choices> for ChoiceRow {}

/// One choice a [`Select`] or a [`SegmentBar`] shows: a label, and an icon
/// a segment shows in place of its label.
///
/// [`Select`]: crate::Select
/// [`SegmentBar`]: crate::SegmentBar
#[derive(Clone)]
pub struct ChoiceView {
    /// The label a person reads, and the tooltip of an icon.
    pub label: String,
    /// The icon of a segment. A choice with none shows its label.
    pub icon: Option<icondata::Icon>,
    /// The command a pick of this choice runs, when the list runs one
    /// command per choice (`CHROME-207`). `None` for a choice that writes a
    /// value of the property the control names.
    pub reach: Option<Reach>,
    /// The CSS `font-family` stack the choice shows in, so a list of fonts
    /// previews each one. `None` keeps the face of the control.
    pub face: Option<&'static str>,
    /// A muted hint at the end of the row of a [`Select`](crate::Select), as the chord that
    /// picks the choice. The list of keys announces it, so a screen reader
    /// skips it here.
    pub hint: Option<String>,
    /// The size, the weight, the slant and the ink the row draws its label
    /// in, so a list of styles previews each one. `None` keeps the look of
    /// the control.
    pub look: Option<ChoiceLook>,
}

/// How a row of a list draws its label, beyond its face: a preview of what
/// the choice formats. The size is clamped to the row, so a large heading
/// still fits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChoiceLook {
    /// `None` for the size of the control.
    pub size: Option<ambre_core::FontSize>,
    pub weight: ambre_core::Weight,
    pub slant: ambre_core::Slant,
    /// `None` for the ink of the control.
    pub ink: Option<ambre_core::Rgba>,
}

impl ChoiceLook {
    /// The CSS `font-size` of the row: the size, held between 0.9 and 1.5
    /// times the size of the control.
    #[must_use]
    pub fn css_size(&self) -> Option<String> {
        self.size
            .map(|size| format!("clamp(0.9em, {}pt, 1.5em)", size.points()))
    }
}

impl ChoiceView {
    /// A choice that shows its label.
    pub fn text(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            reach: None,
            face: None,
            hint: None,
            look: None,
        }
    }

    /// A choice that shows `icon`, its label the tooltip.
    pub fn icon(label: impl Into<String>, icon: icondata::Icon) -> Self {
        Self {
            icon: Some(icon),
            ..Self::text(label)
        }
    }

    /// The same choice, shown in the face of the CSS `font-family` stack `css`.
    #[must_use]
    pub fn in_face(self, css: &'static str) -> Self {
        Self {
            face: Some(css),
            ..self
        }
    }

    /// The same choice, with `hint` at the end of its row.
    #[must_use]
    pub fn hinted(self, hint: impl Into<String>) -> Self {
        Self {
            hint: Some(hint.into()),
            ..self
        }
    }

    /// The same choice, naming the command its pick runs.
    #[must_use]
    pub fn reaching(self, reach: Reach) -> Self {
        Self {
            reach: Some(reach),
            ..self
        }
    }
}
