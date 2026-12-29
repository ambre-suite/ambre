//! One space as the switcher heads it: its name, its mark and what the user
//! may do there.

use ambre_bus::Role;
use ambre_core::id::{Id, Space};

/// One space of the user, as the head of its controls in the sidebar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceHead {
    pub space: Id<Space>,
    /// Absent until its catalogue names it, or when the space has no name.
    pub name: Option<ambre_core::Validated<ambre_core::Name>>,
    /// The role of the user on the space document. Absent until the space
    /// opens, so no control shows before the role is known.
    pub role: Option<Role>,
    /// The mark the space document holds, absent until a writer set it
    /// (`MURMURE-770`).
    pub mark: Option<ambre_bus::SpaceMark>,
    /// Whether a channel of the space the user joined has activity
    /// (`MURMURE-755`).
    pub activity: SpaceActivity,
}

/// Whether a space holds activity past the read cursors of the user: the dot
/// of its row in the switcher (`MURMURE-755`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceActivity {
    /// No joined channel of the space has activity.
    Quiet,
    /// At least one joined channel of the space has activity.
    Active,
}

/// The mark a row of the switcher draws: the initials, and the colour of the
/// tile under them (`MURMURE-754`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownMark {
    /// One or two capitals, none for a space whose name gives none: the tile shows a
    /// question mark.
    pub initials: Option<ambre_core::Validated<ambre_bus::SpaceInitials>>,
    pub colour: ambre_bus::SpaceColour,
}

impl SpaceHead {
    /// Whether the user may change the catalogue: an owner or an editor of
    /// the space document (the Murmure spaces spec, `MURMURE-032`).
    pub fn is_admin(&self) -> bool {
        matches!(self.role, Some(Role::Owner | Role::Editor))
    }

    /// Whether the user owns the space document, and so may invite.
    pub fn is_owner(&self) -> bool {
        self.role == Some(Role::Owner)
    }

    /// The mark to draw: the one the space document holds. Else the initials of
    /// the name, on the colour the identifier gives on every device.
    #[must_use]
    pub fn shown_mark(&self) -> ShownMark {
        match &self.mark {
            Some(mark) => ShownMark {
                initials: Some(mark.initials.clone()),
                colour: mark.colour,
            },
            None => ShownMark {
                initials: self
                    .name
                    .as_ref()
                    .and_then(ambre_bus::SpaceInitials::of_name),
                colour: ambre_bus::SpaceColour::of_space(self.space),
            },
        }
    }
}
