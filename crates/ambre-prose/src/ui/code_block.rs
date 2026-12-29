//! The name each code block shows, and the keys that write in one
//! (`features/ambre-spec-prose-code-blocks.md section 4`).

use ambre_core::index::Pos;
use ambre_core::{Doc, PanelSections, Point, Properties, Px, StaticKey, Validated, View};
use ambre_draw::Consumed;

use crate::logic::layout::run::NAME_ROOM;
use crate::logic::outcome::{block_id, tree_id};
use crate::message::{BlockId, BlockType, CodeLang, CodeName, DocChar, ProseCommand};
use crate::ui::panel::PanelKind;
use crate::ui::state::{ProseUiState, SendResult};

/// The code block that holds the caret.
pub const CODE_BLOCK: StaticKey<PanelSections> = StaticKey::new("prose.code_block");
/// The language of a code block (`PROSE-UI-676`).
pub const CODE_LANGUAGE: StaticKey<Properties> = StaticKey::new("prose.code_block.language");

/// The code block that holds the caret, and its name.
#[derive(Clone, Debug, PartialEq)]
pub struct CodeFocus {
    pub block: BlockId,
    pub name: CodeName,
}

/// One name on the page.
#[derive(Clone, Debug, PartialEq)]
pub struct ShownName {
    pub block: BlockId,
    pub name: CodeName,
    /// The top left corner of the room the layout keeps over the code.
    pub at: Point<Px<View>>,
    /// The height of that room.
    pub tall: Px<View>,
}

/// The names of the code blocks in view (`PROSE-UI-678`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CodeNames {
    pub focus: Option<CodeFocus>,
    pub shown: Vec<ShownName>,
    /// The width and the height of the canvas, which clips the names.
    pub canvas: (Px<View>, Px<View>),
}

/// What the list of languages asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum CodeAsk {
    /// It closed: the keys come back to the page.
    Page,
    /// The language picked for a block, `None` for plain text.
    Mark(BlockId, Option<Validated<CodeLang>>),
}

impl CodeAsk {
    /// The command that marks the block, `None` for a list that closed.
    #[must_use]
    pub fn command(self) -> Option<ProseCommand> {
        match self {
            Self::Page => None,
            Self::Mark(block_id, lang) => Some(ProseCommand::SetCodeLang { block_id, lang }),
        }
    }
}

/// What Enter does in a code block.
enum CodeBreak {
    /// A new line of the same block.
    Line,
    /// The code ends, and a paragraph starts after it.
    Leaves,
}

impl PanelKind {
    /// The kind with the caret in a code block. A selection and Page setup...
    /// keep their own sections.
    #[must_use]
    pub fn in_code(self, held: Option<&CodeFocus>) -> Self {
        match (self, held) {
            (Self::Caret, Some(_)) => Self::Code,
            _ => self,
        }
    }
}

impl ProseUiState {
    /// The code block that holds the caret. `None` over a selection.
    pub(super) fn code_focus(&self) -> Option<CodeFocus> {
        if self.selection().is_some() {
            return None;
        }
        let block = self.cursor.as_ref()?.block_id;
        let name = self.shaped.codes.get(&tree_id(block))?.clone();
        Some(CodeFocus { block, name })
    }

    /// The names of the code blocks in view.
    #[must_use]
    pub fn code_names(&self) -> CodeNames {
        let mut names = CodeNames::default();
        if self.shaped.codes.is_empty() {
            return names;
        }
        names.focus = self.code_focus();
        names.canvas = (self.viewport.width, self.viewport.height);
        let pages = self.column.built_pages(&self.viewport);
        for page in pages.into_iter().flatten() {
            let part = self.part(page);
            let (pieces, _) = self.pieces(page);
            for piece in pieces {
                let Some(block) = self.shaped.block(piece.index) else {
                    continue;
                };
                // The code goes on over a page: its name is on the first one.
                let Some(name) = self
                    .shaped
                    .codes
                    .get(&block.block_id)
                    .filter(|_| block.page_start == page)
                else {
                    continue;
                };
                let top = part.body_top() + piece.fragment.top;
                // The name stands over the first letter of the code.
                let left = part.sheet.margin_left
                    + piece
                        .run
                        .as_ref()
                        .map_or(Px::<Doc>::ZERO, |run| run.data().indent());
                let point = |y: Px<Doc>| self.column.doc_to_screen(&self.viewport, page, left, y);
                let (at, end) = (point(top - NAME_ROOM), point(top));
                names.shown.push(ShownName {
                    block: block_id(block.block_id),
                    name: name.clone(),
                    at,
                    tall: end.y - at.y,
                });
            }
        }
        names
    }

    /// Enter in a code block (`PROSE-UI-654`, `PROSE-UI-655`). It starts a new
    /// line of the same block. On an empty last line it leaves the block, and
    /// the split that follows gives a paragraph. Answers whether the key is
    /// done.
    pub(crate) fn break_code(
        &mut self,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> Consumed {
        let Some(cursor) = self.cursor else {
            return Consumed::No;
        };
        match self.code_break(cursor.block_id, cursor.offset) {
            None | Some(CodeBreak::Leaves) => Consumed::No,
            Some(CodeBreak::Line) => {
                let command = ProseCommand::InsertText {
                    block_id: cursor.block_id,
                    pos: cursor.offset,
                    text: "\n".to_owned(),
                };
                if send(command).accepted() {
                    self.advance_cursor(ambre_core::char_len("\n").as_axis::<DocChar>());
                }
                Consumed::Yes
            }
        }
    }

    fn code_break(&self, block: BlockId, at: Pos<DocChar>) -> Option<CodeBreak> {
        let laid = self.block_layout(block)?;
        if laid.block_type != BlockType::CodeBlock {
            return None;
        }
        let text = self.shown_text(block).unwrap_or_default();
        let end = ambre_core::char_len(&text).as_axis::<DocChar>().as_end();
        let empty_line = text.is_empty() || text.ends_with('\n');
        Some(if at == end && empty_line {
            CodeBreak::Leaves
        } else {
            CodeBreak::Line
        })
    }
}
