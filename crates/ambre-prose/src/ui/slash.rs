//! The slash menu's state, published to the chrome
//! (`features/ambre-spec-prose-slash-command.md section 3`).
//!
//! The menu is a DOM element, and this view is what knows where the caret is.
//! The slash and the query reach the document through the ordinary input
//! path (`PROSE-UI-059`). The menu remembers where the slash sits and what
//! was typed after it, and writes none of that (`PROSE-UI-087`).

use crate::logic::layout::run::Affinity;
use crate::logic::outcome::tree_id;
use crate::message::DocChar;
use crate::message::{
    BlockId, BlockInit, BlockType, BreakKind, HeadingLevel, ListStyle, OrderedStyle, ProseCommand,
};
use crate::ui::caret::Spot;
use crate::ui::state::ProseUiState;
use ambre_bus::app::grid::{Col, Row};
use ambre_core::Flag as _;
use ambre_core::index::{Axis, IdxVec, Len, Pos, Span};
use ambre_core::{Doc, Point, Px, View};

/// The place of an item in the menu as a query filters it.
#[derive(PartialEq, Eq)]
pub enum SlashChoice {}

impl Axis for SlashChoice {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("SlashChoice");
}

/// The rows of the table the menu inserts.
const TABLE_ROWS: Len<Row> = Len::<Row>::new(3);
/// The columns of the table the menu inserts.
const TABLE_COLS: Len<Col> = Len::<Col>::new(3);

/// The deepest heading a table of contents from the menu lists.
const TOC_LEVEL: HeadingLevel = HeadingLevel::H3;

/// What an item asks for. Each resolves to a command the plane declares
/// (`PROSE-UI-062`); the menu has none of its own (`PROSE-UI-088`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlashCommand {
    Paragraph,
    Heading(HeadingLevel),
    List(ListStyle),
    Table,
    Code,
    Rule,
    /// A page break or a section break at the caret (`PROSE-UI-770`).
    Break(BreakKind),
    Toc,
    /// The picker of a cross reference, which the item opens.
    Reference,
    /// The picker of a special character, which the item opens.
    Sign,
}

/// The item of the slash menu a command of the creation bar inserts, or
/// `None` for a command that inserts no block. The bar and the menu then
/// insert one object the same way (`PROSE-UI-062`).
#[must_use]
pub fn inserted(id: ambre_core::StaticKey<ambre_core::Commands>) -> Option<SlashCommand> {
    use crate::ui::commands::{INSERT_SEPARATOR, INSERT_TABLE, INSERT_TEXT};
    match id {
        INSERT_TEXT => Some(SlashCommand::Paragraph),
        INSERT_TABLE => Some(SlashCommand::Table),
        INSERT_SEPARATOR => Some(SlashCommand::Rule),
        _ => None,
    }
}

/// One item of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlashItem {
    pub label: ambre_commands::TitleWords,
    pub command: SlashCommand,
}

/// The fifteen items, in the order the menu lists them.
pub const ITEMS: [SlashItem; 15] = [
    SlashItem {
        label: ambre_commands::words!("Text"),
        command: SlashCommand::Paragraph,
    },
    SlashItem {
        label: ambre_commands::words!("Heading 1"),
        command: SlashCommand::Heading(HeadingLevel::H1),
    },
    SlashItem {
        label: ambre_commands::words!("Heading 2"),
        command: SlashCommand::Heading(HeadingLevel::H2),
    },
    SlashItem {
        label: ambre_commands::words!("Heading 3"),
        command: SlashCommand::Heading(HeadingLevel::H3),
    },
    SlashItem {
        label: ambre_commands::words!("Bullet list"),
        command: SlashCommand::List(ListStyle::Bullet),
    },
    SlashItem {
        label: ambre_commands::words!("Numbered list"),
        command: SlashCommand::List(ListStyle::Ordered(OrderedStyle::Decimal)),
    },
    SlashItem {
        label: ambre_commands::words!("Task list"),
        command: SlashCommand::List(ListStyle::Todo(crate::message::TodoMark::Open)),
    },
    SlashItem {
        label: crate::ui::commands::TABLE_ITEM,
        command: SlashCommand::Table,
    },
    SlashItem {
        label: ambre_commands::words!("Code"),
        command: SlashCommand::Code,
    },
    SlashItem {
        label: crate::ui::commands::SEPARATOR_ITEM,
        command: SlashCommand::Rule,
    },
    SlashItem {
        label: crate::ui::commands::PAGE_BREAK_ITEM,
        command: SlashCommand::Break(BreakKind::Page),
    },
    SlashItem {
        label: crate::ui::commands::SECTION_BREAK_ITEM,
        command: SlashCommand::Break(BreakKind::Section),
    },
    SlashItem {
        label: ambre_commands::words!("Table of contents"),
        command: SlashCommand::Toc,
    },
    SlashItem {
        label: crate::ui::commands::REFERENCE_ITEM,
        command: SlashCommand::Reference,
    },
    SlashItem {
        label: crate::ui::commands::SIGN_ITEM,
        command: SlashCommand::Sign,
    },
];

impl SlashCommand {
    /// Another word that finds the item: a user who wants a sign may not call
    /// it a special character (`PROSE-UI-708`).
    const fn also(self) -> Option<ambre_commands::TitleWords> {
        match self {
            Self::Sign => Some(ambre_commands::words!("Sign, symbol")),
            _ => None,
        }
    }

    /// The one command this item sends, addressed to the block the menu
    /// recorded (`PROSE-UI-174`). A heading turns that block; every other
    /// item lands after it. `None` for the special characters, whose picker
    /// writes, and for a break, which needs the place of the caret.
    #[must_use]
    pub fn resolve(self, origin: crate::message::BlockId) -> Option<ProseCommand> {
        let after = |init: BlockInit| ProseCommand::InsertBlock {
            parent_id: None,
            after_id: Some(origin),
            init,
            style_id: None,
        };
        Some(match self {
            Self::Paragraph => after(BlockInit::Paragraph),
            Self::Heading(level) => ProseCommand::SetHeadingLevel {
                block_id: origin,
                level: Some(level),
            },
            Self::List(style) => after(BlockInit::ListItem { style }),
            Self::Table => ProseCommand::InsertTable {
                parent_id: None,
                after_id: Some(origin),
                rows: TABLE_ROWS,
                cols: TABLE_COLS,
            },
            Self::Code => after(BlockInit::CodeBlock { lang: None }),
            Self::Rule => after(BlockInit::HRule),
            Self::Reference => ProseCommand::ListRefTargets,
            Self::Sign | Self::Break(_) => return None,
            Self::Toc => ProseCommand::InsertToc {
                parent_id: None,
                after_id: Some(origin),
                max_level: TOC_LEVEL,
                numbered: crate::message::TocNumbering::Plain,
            },
        })
    }
}

/// The items a query keeps: those whose label or other word holds it, case
/// folded, in the menu's order.
#[must_use]
pub fn filter(query: &str) -> IdxVec<SlashChoice, SlashItem> {
    let query = query.to_lowercase();
    ITEMS
        .into_iter()
        .filter(|item| {
            [Some(item.label), item.command.also()]
                .iter()
                .flatten()
                .any(|words| ambre_commands::shown(words).to_lowercase().contains(&query))
        })
        .collect()
}

/// The open menu, as the view keeps it. The query is what the user typed,
/// so `Debug` prints its length alone.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct SlashMenu {
    /// The block the slash was typed in, and the offset of the slash
    /// (`PROSE-UI-091`).
    pub(crate) origin: Spot,
    /// What was typed after the slash.
    pub(crate) query: String,
    pub(crate) selected: Pos<SlashChoice>,
}

impl std::fmt::Debug for SlashMenu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SlashMenu")
            .field("origin", &self.origin)
            .field("query", &ambre_core::Redacted::new(&self.query))
            .field("selected", &self.selected)
            .finish()
    }
}

impl SlashMenu {
    /// The range the slash and the query take in the origin block.
    pub(crate) fn span(&self) -> Span<DocChar> {
        let start = self.origin.1;
        Span::<DocChar>::new(
            start,
            start + Len::<DocChar>::ONE + ambre_core::char_len(&self.query).as_axis::<DocChar>(),
        )
    }
}

/// What the menu shows, rebuilt on every frame. The query is what the user
/// typed, so `Debug` prints its length alone.
#[derive(Clone, Default, PartialEq)]
pub struct SlashMenuState {
    /// Under the slash, on the canvas. `None` hides the menu.
    pub anchor: Option<Point<Px<View>>>,
    pub query: String,
    pub items: IdxVec<SlashChoice, &'static str>,
    pub selected: Pos<SlashChoice>,
}

impl std::fmt::Debug for SlashMenuState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SlashMenuState")
            .field("anchor", &self.anchor)
            .field("query", &ambre_core::Redacted::new(&self.query))
            .field("items", &self.items)
            .field("selected", &self.selected)
            .finish()
    }
}

impl SlashMenuState {
    #[must_use]
    pub fn visible(&self) -> bool {
        self.anchor.is_some()
    }
}

ambre_core::define_flag! {
    /// Whether a block takes the slash menu at its start (`PROSE-UI-058`).
    pub enum MenuRoom {
        /// A band, a note, a cell, a list item, or a block of another kind.
        Closed,
        /// A paragraph or a heading of the flow.
        Open,
    }
}

impl ProseUiState {
    /// The menu as it stands. Only the author who opened it sees it: it is
    /// view state and never reaches the document (`PROSE-UI-090`).
    #[must_use]
    pub fn slash_menu(&self) -> SlashMenuState {
        let Some(menu) = &self.slash else {
            return SlashMenuState::default();
        };
        SlashMenuState {
            anchor: self.under(menu.origin),
            query: menu.query.clone(),
            items: filter(&menu.query)
                .iter()
                .map(|item| ambre_commands::shown(&item.label))
                .collect(),
            selected: menu.selected,
        }
    }

    /// Whether a slash typed at this place opens the menu. It opens at the
    /// start of a paragraph or a heading of the flow, where a block command
    /// is legal (`PROSE-UI-058`).
    pub(crate) fn opens_menu(&self, spot: Spot) -> bool {
        spot.1 == Pos::<DocChar>::ZERO && self.menu_room(spot.0) == MenuRoom::Open
    }

    /// Whether a block takes the menu at its start: a paragraph or a heading
    /// of the flow. A block a split minted, and no layout holds yet, answers
    /// as the block it was split from (`PROSE-UI-499`).
    pub(crate) fn menu_room(&self, block: BlockId) -> MenuRoom {
        if let Some(split) = self
            .splitting
            .filter(|split| split.new_block == Some(block))
        {
            return split.room;
        }
        MenuRoom::from_bool(
            !self.is_band(block)
                && self
                    .flow_index(&tree_id(block))
                    .and_then(|index| self.shaped.block(index))
                    .is_some_and(|block| {
                        matches!(block.block_type, BlockType::Paragraph | BlockType::Heading)
                    }),
        )
    }

    /// Move the menu's selection by one, wrapping. Nothing is sent
    /// (`PROSE-UI-089`).
    pub(crate) fn step_menu(&mut self, direction: ambre_core::StepDirection) {
        let Some(menu) = &mut self.slash else {
            return;
        };
        let count = filter(&menu.query).len();
        if count.is_zero() {
            return;
        }
        let (selected, count) = (menu.selected.get(), count.get());
        menu.selected =
            Pos::<SlashChoice>::new(if direction == ambre_core::StepDirection::Forward {
                (selected + 1) % count
            } else {
                (selected + count - 1) % count
            });
    }

    /// The bottom of the line holding a place, on the canvas. A header, a
    /// footer and a note stand outside the flow, each at its own place on a
    /// page.
    pub(crate) fn under(&self, (block, offset): Spot) -> Option<Point<Px<View>>> {
        let run = self.run_of(block)?;
        let caret = run.caret_box_at(self.to_laid(block, offset), Affinity::Downstream);
        let (x, y0, y1) = (caret.x0 as f32, caret.y0 as f32, caret.y1 as f32);
        if self.reading_rank(block).is_none() {
            let (page, top) = self.aside_top(block)?;
            let left = self.part(page).sheet.margin_left + run.indent();
            return Some(self.column.doc_to_screen(
                &self.viewport,
                page,
                left + Px::<Doc>::new(x),
                top + Px::<Doc>::new(y1),
            ));
        }
        // The top picks the page, so a line that ends a page stays on it.
        let top = self.run_to_screen(block, Point::new(Px::<Doc>::new(x), Px::<Doc>::new(y0)))?;
        let height = Px::<View>::new((y1 - y0) * self.viewport.scale());
        Some(Point::new(top.x, top.y + height))
    }
}

/// The `language_tests` of the `slash` module.
#[cfg(test)]
#[path = "slash_language_tests.rs"]
mod language_tests;
