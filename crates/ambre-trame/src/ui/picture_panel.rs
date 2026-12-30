//! The panel, the menu and the bar of the picture the user selected
//! (`features/ambre-spec-trame-sheet-pictures.md`).

use ambre_chart_panel::ChartParts;
use ambre_commands::Reach;
use ambre_core::id::{Floating, Id, Sheet};
use ambre_core::{Commands, Doc, PanelSections, Properties, Px, Size, StaticKey};

use super::chart_panel::ChartPanel;
use super::commands::{DELETE_PICTURE, DUPLICATE_PICTURE, PICTURE_BACK, PICTURE_FRONT};
use crate::message::{FloatingBody, FloatingView, FloatingWrite, TrameCommand};

/// The selected picture, which heads its panel.
pub const PICTURE: StaticKey<PanelSections> = StaticKey::new("trame.picture");
/// The words a screen reader says of a picture.
pub const PICTURE_DESCRIPTION: StaticKey<Properties> = StaticKey::new("trame.picture.description");

/// The commands of the menu of the picture under the pointer.
pub const PICTURE_MENU: &[StaticKey<Commands>] = &[
    DUPLICATE_PICTURE,
    PICTURE_FRONT,
    PICTURE_BACK,
    DELETE_PICTURE,
];

/// The commands the panel shows as icons over a selected picture.
pub const PICTURE_ACTS: &[StaticKey<Commands>] = &[
    DUPLICATE_PICTURE,
    PICTURE_FRONT,
    PICTURE_BACK,
    DELETE_PICTURE,
];

/// The entries of the bar above the selected picture, in order. Each one is a
/// control of the panel over a picture (`CHROME-208`).
pub const PICTURE_BAR: [Reach; 2] = [
    Reach::Command(DUPLICATE_PICTURE),
    Reach::Command(DELETE_PICTURE),
];

/// The selected picture, as the panel shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct PicturePanel {
    pub sheet: Id<Sheet>,
    pub id: Id<Floating>,
    pub size: Size<Px<Doc>>,
    pub description: String,
}

impl PicturePanel {
    /// The command that gives the picture the words `text`.
    #[must_use]
    pub fn describe(&self, text: &str) -> TrameCommand {
        TrameCommand::Floating {
            sheet_id: self.sheet.clone(),
            write: FloatingWrite::Describe {
                id: self.id.clone(),
                text: text.trim().to_owned(),
            },
        }
    }
}

/// The sections the panel shows over the selected object.
#[derive(Clone, Debug, PartialEq)]
pub enum ObjectParts {
    Chart(ChartParts),
    Picture,
}

/// The object the user selected over the cells, as the panel shows it.
#[derive(Clone, Debug, PartialEq)]
pub enum ObjectPanel {
    Chart(Box<ChartPanel>),
    Picture(PicturePanel),
}

impl ObjectPanel {
    /// The panel of `view` on `sheet`, `None` for a kind a later build writes.
    #[must_use]
    pub fn of(sheet: &Id<Sheet>, view: &FloatingView) -> Option<Self> {
        match &view.body {
            FloatingBody::Picture(_) => Some(Self::Picture(PicturePanel {
                sheet: sheet.clone(),
                id: view.id.clone(),
                size: view.place.size,
                description: view.description.clone(),
            })),
            _ => ChartPanel::of(sheet, view).map(|chart| Self::Chart(Box::new(chart))),
        }
    }

    /// What the panel builds its sections from. A new value of the same object
    /// changes none of it.
    #[must_use]
    pub fn parts(&self) -> ObjectParts {
        match self {
            Self::Chart(chart) => ObjectParts::Chart(chart.facts.parts()),
            Self::Picture(_) => ObjectParts::Picture,
        }
    }

    /// The chart, when the object is one.
    #[must_use]
    pub fn chart(&self) -> Option<&ChartPanel> {
        match self {
            Self::Chart(chart) => Some(chart),
            Self::Picture(_) => None,
        }
    }

    /// The picture, when the object is one.
    #[must_use]
    pub const fn picture(&self) -> Option<&PicturePanel> {
        match self {
            Self::Picture(picture) => Some(picture),
            Self::Chart(_) => None,
        }
    }
}
