//! The header and footer values: the fields, the targets, the settings of a
//! band and the first page. It also holds the edit mode of a session
//! (`features/ambre-spec-prose-headers-footers.md`).

use super::block::BlockId;

/// A value a band resolves when its page is drawn, and never stores
/// (`features/ambre-spec-prose-headers-footers.md`, `PROSE-FEAT-065`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderField {
    PageNumber,
    PageCount,
    Date(DateFieldFormat),
    Title,
}

/// What the date field stores: a format, never a rendered date and never a
/// locale (`PROSE-FEAT-162`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateFieldFormat {
    /// The language's short form.
    Short,
    /// The language's long form.
    Long,
    /// The calendar date, the same in every language.
    Iso,
}

/// Which of the two blocks of a side a field insertion targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HfTarget {
    Regular,
    FirstPage,
}

impl HfTarget {
    /// The one of a regular and a first page's own that the target names.
    #[must_use]
    pub fn pick<T>(self, (regular, first): (T, T)) -> T {
        match self {
            Self::Regular => regular,
            Self::FirstPage => first,
        }
    }
}

/// The four band blocks and their settings, as the view needs them to aim
/// the ordinary text commands at a band (`PROSE-FEAT-160`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BandSet {
    pub header: Option<BlockId>,
    pub footer: Option<BlockId>,
    pub header_first: Option<BlockId>,
    pub footer_first: Option<BlockId>,
    pub header_shown: BandState,
    pub footer_shown: BandState,
    pub first_page: FirstPage,
}

/// Whether a session's edits land or wait as suggestions
/// (`features/ambre-spec-prose-track-changes.md`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EditMode {
    /// An edit lands in the text.
    #[default]
    Editing,
    /// An edit is marked as a suggestion, for another to accept or reject.
    Suggesting,
}

impl EditMode {
    /// The other mode: what the suggestion-mode command asks for
    /// (`PROSE-UI-274`).
    #[must_use]
    pub fn toggled(self) -> Self {
        match self {
            Self::Editing => Self::Suggesting,
            Self::Suggesting => Self::Editing,
        }
    }
}

/// Whether one side, the header or the footer, is drawn (`PROSE-FEAT-167`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BandState {
    #[default]
    Off,
    On,
}

impl BandState {
    /// [`BandState::On`] when the document's setting says the side shows.
    #[must_use]
    pub fn on_if(shown: bool) -> Self {
        if shown { Self::On } else { Self::Off }
    }

    /// The setting as the document stores it.
    #[must_use]
    pub fn is_on(self) -> bool {
        self == Self::On
    }
}

/// Whether the first page draws a header and a footer of its own
/// (`PROSE-FEAT-063`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FirstPage {
    /// The first page draws the regular pair.
    #[default]
    SameAsRest,
    /// The first page draws its own pair.
    OwnBands,
}

impl FirstPage {
    /// [`FirstPage::OwnBands`] when the document's setting says so.
    #[must_use]
    pub fn own_if(own: bool) -> Self {
        if own {
            Self::OwnBands
        } else {
            Self::SameAsRest
        }
    }

    /// The setting as the document stores it.
    #[must_use]
    pub fn has_own(self) -> bool {
        self == Self::OwnBands
    }
}
