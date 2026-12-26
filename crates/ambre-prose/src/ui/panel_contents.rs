//! What the context panel shows of a table of contents, and what its two
//! controls write (`features/ambre-spec-prose-table-of-contents.md section 4`).

use ambre_core::{Commands, Doc, PanelSections, Point, Px, StaticKey, View};

use crate::message::{BlockId, HeadingLevel, ProseCommand, TocNumbering};
use crate::ui::band::ReadsOnly;
use crate::ui::commands::{CONTENTS_DELETE, CONTENTS_NUMBERS};
use crate::ui::panel::PanelKind;
use crate::ui::state::ProseUiState;

/// The table of contents that holds the caret.
pub const CONTENTS: StaticKey<PanelSections> = StaticKey::new("prose.contents");

/// The table of contents that holds the caret, with the settings its entries
/// were last listed by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContentsFocus {
    pub block_id: BlockId,
    pub max_level: HeadingLevel,
    pub numbered: TocNumbering,
}

/// The one setting a control of the section writes. The other is left out of
/// the command, so a second press right after the first keeps both
/// (`PROSE-FEAT-501`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentsEdit {
    Depth(HeadingLevel),
    Numbering(TocNumbering),
}

impl ContentsEdit {
    /// The command that writes this setting on the table `block_id`.
    #[must_use]
    pub const fn on(self, block_id: BlockId) -> ProseCommand {
        let (max_level, numbered) = match self {
            Self::Depth(level) => (Some(level), None),
            Self::Numbering(numbered) => (None, Some(numbered)),
        };
        ProseCommand::UpdateTocConfig {
            block_id,
            max_level,
            numbered,
        }
    }
}

/// Where the page tells a user who writes that a table of contents lists
/// nothing (`PROSE-UI-641`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EmptyContents {
    /// The top left corner of each empty table in view, and the height of its
    /// line.
    pub at: Vec<(Point<Px<View>>, Px<View>)>,
    /// The width and the height of the canvas, which clips the line.
    pub canvas: (Px<View>, Px<View>),
}

impl PanelKind {
    /// The kind with the caret in the table of contents `held`. A selection
    /// and Page setup... keep their own sections.
    #[must_use]
    pub fn in_contents(self, held: Option<ContentsFocus>) -> Self {
        match (self, held) {
            (Self::Caret, Some(_)) => Self::Contents,
            _ => self,
        }
    }
}

impl ProseUiState {
    /// The table of contents that holds the caret, once its entries reached
    /// the view. `None` over a selection.
    #[must_use]
    pub fn contents_focus(&self) -> Option<ContentsFocus> {
        if self.selection().is_some() {
            return None;
        }
        let block = self.cursor.as_ref()?.block_id;
        let (_, toc) = self.tocs.iter().find(|(id, _)| *id == block)?;
        Some(ContentsFocus {
            block_id: block,
            max_level: toc.max_level,
            numbered: toc.numbered,
        })
    }

    /// What the entry `id` of the context menu writes on the table of contents
    /// that holds the caret (`PROSE-UI-640`).
    pub(crate) fn contents_command(&self, id: StaticKey<Commands>) -> Option<ProseCommand> {
        let contents = self.contents_focus()?;
        match id {
            CONTENTS_NUMBERS => {
                let shown = !contents.numbered.is_numbered();
                let edit = ContentsEdit::Numbering(TocNumbering::numbered_if(shown));
                Some(edit.on(contents.block_id))
            }
            CONTENTS_DELETE => Some(ProseCommand::DeleteBlock {
                block_id: contents.block_id,
            }),
            _ => None,
        }
    }

    /// The tables of contents in view that list no heading. None for a reader
    /// (`PROSE-UI-641`).
    #[must_use]
    pub fn empty_contents(&self) -> EmptyContents {
        let mut empty = EmptyContents::default();
        let none = self.tocs.iter().all(|(_, toc)| !toc.entries.is_empty());
        if none || self.band.access != ReadsOnly::Writes {
            return empty;
        }
        empty.canvas = (self.viewport.width, self.viewport.height);
        let layout = &self.shaped.layout;
        for page in self
            .column
            .built_pages(&self.viewport)
            .into_iter()
            .flatten()
        {
            let (pieces, _) = self.pieces(page);
            for piece in pieces {
                let Some(block) = self.shaped.block(piece.index) else {
                    continue;
                };
                let id = crate::logic::outcome::block_id(block.block_id);
                let lists = |(toc, listed): &(BlockId, crate::message::TableOfContents)| {
                    *toc == id && listed.entries.is_empty()
                };
                if !self.tocs.iter().any(lists) {
                    continue;
                }
                let top = layout.body_top() + piece.fragment.top;
                let point = |y: Px<Doc>| {
                    self.column
                        .doc_to_screen(&self.viewport, page, layout.margin_left, y)
                };
                let (at, end) = (point(top), point(top + piece.fragment.height));
                empty.at.push((at, end.y - at.y));
            }
        }
        empty
    }
}
