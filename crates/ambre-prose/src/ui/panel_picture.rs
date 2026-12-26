//! What the context panel shows of the selected picture, and what its fields
//! write (`features/ambre-spec-prose-images.md section 4`).

use ambre_core::{AltText, Caption, PanelSections, StaticKey, Validated};

use crate::logic::layout::run::ShapedRun;
use crate::message::{BlockId, ProseCommand};
use crate::ui::panel::{PageSetup, PanelKind};
use crate::ui::picture_handles::SelectedPicture;
use crate::ui::state::ProseUiState;

/// The selected picture.
pub const PICTURE: StaticKey<PanelSections> = StaticKey::new("prose.picture");

/// The two texts of the selected picture, as the layout in force holds them.
#[derive(Clone, Debug, PartialEq)]
pub struct PictureWords {
    pub block: BlockId,
    pub alt: Validated<AltText>,
    pub caption: Validated<Caption>,
}

/// The one text a field of the section writes (`PROSE-UI-581`,
/// `PROSE-UI-642`).
#[derive(Clone, Debug, PartialEq)]
pub enum PictureEdit {
    Alt(Validated<AltText>),
    Caption(Validated<Caption>),
}

impl PictureEdit {
    /// The command that writes this text on the picture `block_id`.
    #[must_use]
    pub fn on(self, block_id: BlockId) -> ProseCommand {
        match self {
            Self::Alt(alt) => ProseCommand::SetImageAlt { block_id, alt },
            Self::Caption(caption) => ProseCommand::SetImageCaption { block_id, caption },
        }
    }
}

impl PanelKind {
    /// The kind with a picture selected. It wins over the caret and the word
    /// beside the picture, and Page setup... keeps its own sections.
    #[must_use]
    pub fn on_picture(self, setup: PageSetup, picture: Option<SelectedPicture>) -> Self {
        match (setup, picture) {
            (PageSetup::Closed, Some(_)) => Self::Picture,
            _ => self,
        }
    }
}

impl ProseUiState {
    /// The texts of the selected picture. `None` while the picture is on no
    /// page the view holds, so no field shows an empty text for one it does
    /// not know.
    #[must_use]
    pub fn picture_words(&self) -> Option<PictureWords> {
        let block = self.selected_picture()?.block;
        let shape = self
            .shaped
            .pictures
            .get(&crate::logic::outcome::tree_id(block))?;
        let text = |run: &Option<ShapedRun>| {
            run.as_ref()
                .map(|run| run.data().text().to_owned())
                .unwrap_or_default()
        };
        Some(PictureWords {
            block,
            alt: Validated::new(text(&shape.alt)),
            caption: Validated::new(text(&shape.caption)),
        })
    }
}
