// ambre-prose/src/ui/panel.rs
// ============================================================================
// What the page's context panel shows, and what its controls write
// (`ambre-spec-shell.md` section 2, `features/ambre-spec-prose-toolbar.md`).
// Pure, so the host tier reads it.
//
// With nothing in focus the panel shows the page: its paper, its orientation
// and its four margins, then the default styles (`PROSE-UI-253`,
// `PROSE-UI-291`). Over a selection or a caret it opens on the paragraph
// style, then the text, the paragraph and the actions (`PROSE-UI-312`). A
// caret adds a folded page section last (`PROSE-UI-310`). A page control
// writes the whole format in one command, so one undo takes it back
// (`PROSE-UI-252`).
// ============================================================================

use ambre_commands::{Property, Reach};
use ambre_core::index::Pos;
use ambre_core::{Commands, Count, Mm, PanelSections, PrintLength, Properties, StaticKey};

use crate::logic::document::PageFormat;
use crate::logic::layout::run::Flow;
use crate::message::Words;
use crate::ui::commands;

/// The page, with no text selected.
pub const PAGE: StaticKey<PanelSections> = StaticKey::new("prose.page");
/// The page under a caret, folded last (`PROSE-UI-310`). A key of its own
/// keeps its fold apart from the page that Page setup... opens.
pub const PAGE_AT_CARET: StaticKey<PanelSections> = StaticKey::new("prose.page_at_caret");
/// The text of the selection.
pub const TEXT: StaticKey<PanelSections> = StaticKey::new("prose.text");
/// The suggestion at the caret, whatever the kind (`PROSE-UI-273`).
pub const SUGGESTION: StaticKey<PanelSections> = StaticKey::new("prose.suggestion");
/// The paragraphs of the selection: alignment, line spacing, indents.
pub const PARAGRAPH: StaticKey<PanelSections> = StaticKey::new("prose.paragraph");
/// The kind of each paragraph of the selection.
pub const PARAGRAPH_STYLE: StaticKey<PanelSections> = StaticKey::new("prose.paragraph_style");
/// The actions over the selection: link, comment, clear the formatting.
pub const ACTIONS: StaticKey<PanelSections> = StaticKey::new("prose.actions");
/// The default fonts of the document, with no text selected.
pub const DEFAULT_STYLES: StaticKey<PanelSections> = StaticKey::new("prose.default_styles");
/// The cells of a table: fill, borders, alignments, merge and padding
/// (`1-Foundations/ambre-spec-cell-controls.md`).
pub const CELL: StaticKey<PanelSections> = StaticKey::new("prose.table.cell");
/// The rows and the columns of a table: inserts, deletes and sizes.
pub const ROWS_COLS: StaticKey<PanelSections> = StaticKey::new("prose.table.rows_cols");
/// The table as a whole: width, place, header rows and delete.
pub const TABLE: StaticKey<PanelSections> = StaticKey::new("prose.table.table");

/// The font of the selection.
pub const FONT: StaticKey<Properties> = StaticKey::new("prose.text.font");
/// The size of the selection.
pub const SIZE: StaticKey<Properties> = StaticKey::new("prose.text.size");
/// The place of the text of the selection on its line: the baseline, raised
/// or lowered (`PROSE-UI-292`).
pub const SCRIPT: StaticKey<Properties> = StaticKey::new("prose.text.script");
/// The colour of the text of the selection.
pub const COLOUR: StaticKey<Properties> = StaticKey::new("prose.text.colour");
/// The highlight behind the text of the selection.
pub const HIGHLIGHT: StaticKey<Properties> = StaticKey::new("prose.text.highlight");
/// The alignment of the paragraphs of the selection.
pub const ALIGN: StaticKey<Properties> = StaticKey::new("prose.paragraph.align");
/// The line spacing of the paragraphs of the selection.
pub const LINE_SPACING: StaticKey<Properties> = StaticKey::new("prose.paragraph.line_spacing");
/// The left indent of the paragraphs of the selection.
pub const INDENT_LEFT: StaticKey<Properties> = StaticKey::new("prose.paragraph.indent_left");
/// The first-line indent of the paragraphs of the selection.
pub const INDENT_FIRST: StaticKey<Properties> = StaticKey::new("prose.paragraph.indent_first");
/// Whether a break may leave one line of the paragraphs of the selection
/// alone on a page (`PROSE-UI-410`).
pub const LONE_LINES: StaticKey<Properties> = StaticKey::new("prose.paragraph.lone_lines");
/// One step out for the paragraphs of the selection (`PROSE-UI-267`).
pub const INDENT_OUT: StaticKey<Properties> = StaticKey::new("prose.paragraph.indent_out");
/// One step in for the paragraphs of the selection (`PROSE-UI-267`).
pub const INDENT_IN: StaticKey<Properties> = StaticKey::new("prose.paragraph.indent_in");
/// What each paragraph of the selection is: body, heading, quote, list.
pub const KIND: StaticKey<Properties> = StaticKey::new("prose.paragraph.kind");
/// The body font of the document.
pub const BODY_FONT: StaticKey<Properties> = StaticKey::new("prose.defaults.body_font");
/// The font of every heading of the document.
pub const HEADING_FONT: StaticKey<Properties> = StaticKey::new("prose.defaults.heading_font");

/// The paper of the page.
pub const PAPER: StaticKey<Properties> = StaticKey::new("prose.page.paper");
/// The orientation of the page.
pub const ORIENTATION: StaticKey<Properties> = StaticKey::new("prose.page.orientation");
/// The top margin.
pub const MARGIN_TOP: StaticKey<Properties> = StaticKey::new("prose.page.margin_top");
/// The bottom margin.
pub const MARGIN_BOTTOM: StaticKey<Properties> = StaticKey::new("prose.page.margin_bottom");
/// The left margin.
pub const MARGIN_LEFT: StaticKey<Properties> = StaticKey::new("prose.page.margin_left");
/// The right margin.
pub const MARGIN_RIGHT: StaticKey<Properties> = StaticKey::new("prose.page.margin_right");

/// Describe one property per line: its id, its title function and its label.
macro_rules! properties {
    ($($title_fn:ident: $id:expr, $label:literal, $fr:literal;)*) => {

        /// Every property the page's panel edits, described once.
        pub const PROPERTIES: &[Property] = &[
            $(Property { id: $id, title: ambre_commands::TitleWords { en: $label, fr: $fr }, icon: None },)*
        ];
    };
}

properties! {
    PAPER: PAPER, "Paper", "Papier";
    ORIENTATION: ORIENTATION, "Orientation", "Orientation";
    MARGIN_TOP: MARGIN_TOP, "Top margin", "Marge haute";
    MARGIN_BOTTOM: MARGIN_BOTTOM, "Bottom margin", "Marge basse";
    MARGIN_LEFT: MARGIN_LEFT, "Left margin", "Marge gauche";
    MARGIN_RIGHT: MARGIN_RIGHT, "Right margin", "Marge droite";
    FONT: FONT, "Font", "Police";
    SIZE: SIZE, "Font size", "Taille de police";
    SCRIPT: SCRIPT, "Position", "Position";
    COLOUR: COLOUR, "Text colour", "Couleur du texte";
    HIGHLIGHT: HIGHLIGHT, "Highlight", "Surlignage";
    ALIGN: ALIGN, "Alignment", "Alignement";
    LINE_SPACING: LINE_SPACING, "Line spacing", "Interligne";
    INDENT_LEFT: INDENT_LEFT, "Left indent", "Retrait gauche";
    INDENT_FIRST: INDENT_FIRST, "First-line indent", "Retrait de premi\u{e8}re ligne";
    LONE_LINES: LONE_LINES, "Widows and orphans", "Veuves et orphelines";
    INDENT_OUT: INDENT_OUT, "Decrease indent", "Diminuer le retrait";
    INDENT_IN: INDENT_IN, "Increase indent", "Augmenter le retrait";
    KIND: KIND, "Paragraph style", "Style de paragraphe";
    BODY_FONT: BODY_FONT, "Body font", "Police du corps";
    HEADING_FONT: HEADING_FONT, "Heading font", "Police des titres";
}

/// The title of a property no table describes.
const UNNAMED_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Property",
    fr: "Propri\u{e9}t\u{e9}",
};

/// What [`property`] answers for an id no table describes. Every id the
/// panel names is in the table, which a wasm test holds.
const UNNAMED: Property = Property {
    id: StaticKey::new("prose.unnamed"),
    title: UNNAMED_TITLE,
    icon: None,
};

/// The property of `id`, as the panel's controls take it.
#[must_use]
pub fn property(id: StaticKey<Properties>) -> &'static Property {
    PROPERTIES.iter().find(|p| p.id == id).unwrap_or(&UNNAMED)
}

/// What of a table holds the focus, as the view publishes it to the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TableFocus {
    /// No table: the caret or the selection sits outside one.
    #[default]
    Outside,
    /// A caret in a cell, with no selection of cells.
    Caret,
    /// A selection of cells: its count of cells, rows and columns.
    Cells {
        cells: Count<GridCount>,
        rows: Count<GridCount>,
        cols: Count<GridCount>,
    },
    /// The whole table: its rows and columns.
    Table {
        rows: Count<GridCount>,
        cols: Count<GridCount>,
    },
}

/// The unit a [`TableFocus`] counts in: cells, rows or columns of a table.
pub enum GridCount {}

impl ambre_core::NarrowCount for GridCount {
    const NAME: StaticKey<ambre_core::DebugNames> = StaticKey::new("GridCount");
}

/// What holds the focus, as the panel reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PanelKind {
    /// Nothing in the document holds the focus, or Page setup... asked for
    /// the page: the panel shows the page (`PROSE-UI-291`, `PROSE-UI-323`).
    Page,
    /// A caret with no selection (`PROSE-UI-309`).
    Caret,
    /// Some text is selected.
    Text,
    /// A caret in a cell of a table (`PROSE-UI-425`).
    CaretInCell,
    /// A selection of cells (`PROSE-UI-426`).
    Cells,
    /// A whole table (`PROSE-UI-427`).
    Table,
}

impl PanelKind {
    /// Every kind, for a test that walks them all.
    pub const ALL: [Self; 6] = [
        Self::Page,
        Self::Caret,
        Self::Text,
        Self::CaretInCell,
        Self::Cells,
        Self::Table,
    ];

    /// The kind the view state names. A selection wins over a caret, and
    /// Page setup... wins over both until a key brings the caret back
    /// (`PROSE-UI-323`, `PROSE-UI-325`).
    ///
    /// A selection of cells or a whole table wins over the text. A caret in
    /// a cell is a caret of its own (`PROSE-UI-425` to `PROSE-UI-427`).
    #[must_use]
    pub fn of(
        selected: TextSelected,
        caret: Option<Pos<Flow>>,
        setup: PageSetup,
        table: TableFocus,
    ) -> Self {
        match (setup, table, selected, caret) {
            (PageSetup::Shown, _, _, _) => Self::Page,
            (PageSetup::Closed, TableFocus::Cells { .. }, _, _) => Self::Cells,
            (PageSetup::Closed, TableFocus::Table { .. }, _, _) => Self::Table,
            (PageSetup::Closed, _, TextSelected::Held, _) => Self::Text,
            (PageSetup::Closed, TableFocus::Caret, TextSelected::Empty, Some(_)) => {
                Self::CaretInCell
            }
            (PageSetup::Closed, _, TextSelected::Empty, Some(_)) => Self::Caret,
            (PageSetup::Closed, _, TextSelected::Empty, None) => Self::Page,
        }
    }

    /// The header of the panel for this kind (`PROSE-UI-319`,
    /// `PROSE-UI-320`).
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Page => ambre_commands::tr!("Document", "Document"),
            Self::Caret | Self::CaretInCell => ambre_commands::tr!("Caret", "Curseur"),
            Self::Text => ambre_commands::tr!("Selection", "S\u{e9}lection"),
            Self::Cells => ambre_commands::tr!("Cells", "Cellules"),
            Self::Table => ambre_commands::tr!("Table", "Tableau"),
        }
    }

    /// The subtitle of the panel for this kind (`CHROME-241`): nothing in
    /// focus, the paragraph of the caret, or the words of the selected text.
    /// A count the view could not read shows nothing.
    /// A selection of cells reads its cells, its rows and its columns, and
    /// a table its rows and its columns (`PROSE-UI-428`).
    #[must_use]
    pub fn subtitle(
        self,
        words: Option<Count<Words>>,
        caret: Option<Pos<Flow>>,
        table: TableFocus,
    ) -> String {
        match (self, table) {
            (Self::Cells, TableFocus::Cells { cells, rows, cols }) => format!(
                "{} \u{b7} {}, {}",
                counted(cells, GridNoun::Cell),
                counted(rows, GridNoun::Row),
                counted(cols, GridNoun::Column)
            ),
            (Self::Table, TableFocus::Table { rows, cols }) => format!(
                "{}, {}",
                counted(rows, GridNoun::Row),
                counted(cols, GridNoun::Column)
            ),
            _ => self.text_subtitle(words, caret),
        }
    }

    /// The subtitle of a kind that is no part of a table.
    fn text_subtitle(self, words: Option<Count<Words>>, caret: Option<Pos<Flow>>) -> String {
        match self {
            Self::Page | Self::Cells | Self::Table => {
                ambre_commands::tr!("nothing in focus", "rien n'a le focus").to_owned()
            }
            Self::Caret | Self::CaretInCell => caret.map_or_else(
                || ambre_commands::tr!("no selection", "aucune s\u{e9}lection").to_owned(),
                |at| {
                    ambre_commands::trf!(
                        "no selection \u{b7} paragraph {}",
                        "aucune s\u{e9}lection \u{b7} paragraphe {}",
                        at.to_usize() + 1
                    )
                },
            ),
            Self::Text => words.map_or_else(String::new, |n| {
                let n = n.get();
                format!("{n} {}", if n == 1 { "word" } else { "words" })
            }),
        }
    }

    /// The sections the panel shows for this kind (`PROSE-UI-291`,
    /// `PROSE-UI-309` to `PROSE-UI-312`).
    #[must_use]
    pub fn sections(self) -> &'static [StaticKey<PanelSections>] {
        match self {
            Self::Page => &[PAGE, DEFAULT_STYLES],
            Self::Caret => &[PARAGRAPH_STYLE, TEXT, PARAGRAPH, ACTIONS, PAGE_AT_CARET],
            Self::Text => &[PARAGRAPH_STYLE, TEXT, PARAGRAPH, ACTIONS],
            Self::CaretInCell => &[
                PARAGRAPH_STYLE,
                TEXT,
                PARAGRAPH,
                ACTIONS,
                CELL,
                ROWS_COLS,
                TABLE,
                PAGE_AT_CARET,
            ],
            Self::Cells => &[CELL, ROWS_COLS, TABLE, TEXT, PARAGRAPH],
            Self::Table => &[TABLE, CELL, ROWS_COLS, TEXT, PARAGRAPH],
        }
    }

    /// Whether `section` starts folded: the actions (`PROSE-UI-313`), and
    /// the page under a caret (`PROSE-UI-310`). The page that Page setup...
    /// opens has a key of its own, and starts open (`PROSE-UI-323`).
    #[must_use]
    ///
    /// In a table, the sections of what holds the focus open, and the others
    /// start folded (`PROSE-UI-425` to `PROSE-UI-427`).
    pub fn folds_first(self, section: StaticKey<PanelSections>) -> bool {
        let folded: &[StaticKey<PanelSections>] = match self {
            Self::Page | Self::Caret | Self::Text => &[ACTIONS, PAGE_AT_CARET],
            Self::CaretInCell => &[ACTIONS, ROWS_COLS, TABLE, PAGE_AT_CARET],
            Self::Cells => &[TABLE, TEXT, PARAGRAPH],
            Self::Table => &[ROWS_COLS, TEXT, PARAGRAPH],
        };
        folded.contains(&section)
    }

    /// The entries of the context bar for this kind (`CHROME-208`), in the
    /// mockup's order. Over a selection, they are three marks, the link, the
    /// paragraph style list and the comment of the actions section
    /// (`PROSE-UI-262`, `PROSE-UI-290`). Over the page or a caret, none.
    #[must_use]
    pub fn bar(self) -> &'static [Reach] {
        match self {
            Self::Text => &[
                Reach::Command(commands::BOLD),
                Reach::Command(commands::ITALIC),
                Reach::Command(commands::UNDERLINE),
                Reach::Command(commands::LINK),
                Reach::Property(KIND),
                Reach::Command(commands::COMMENT_SELECTION),
            ],
            // No bar shows without a selection (`PROSE-UI-053`). The bar of
            // the cells lands with their commands (`PROSE-UI-430`).
            Self::Page | Self::Caret | Self::CaretInCell | Self::Cells | Self::Table => &[],
        }
    }
}

/// What a count of a table counts, for the head of the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GridNoun {
    Cell,
    Row,
    Column,
}

/// `count` and its noun, singular for one.
fn counted(count: Count<GridCount>, noun: GridNoun) -> String {
    let n = count.get();
    let word = match (noun, n == 1) {
        (GridNoun::Cell, true) => "cell",
        (GridNoun::Cell, false) => "cells",
        (GridNoun::Row, true) => "row",
        (GridNoun::Row, false) => "rows",
        (GridNoun::Column, true) => "column",
        (GridNoun::Column, false) => "columns",
    };
    format!("{n} {word}")
}

/// The commands the actions section shows: the link, the comment of the
/// selection, then clearing the formatting. The comment is the panel's own
/// command, so the section reaches no command of the creation bar.
pub const ACTION_COMMANDS: [StaticKey<Commands>; 3] = [
    commands::LINK,
    commands::COMMENT_SELECTION,
    commands::CLEAR_FORMATTING,
];

/// The commands the text section shows, in order: the five marks of the
/// bar, then superscript and subscript. The last two end the size row
/// (`PROSE-UI-315`). Clearing the formatting is an action (`PROSE-UI-314`).
pub const TEXT_COMMANDS: [StaticKey<Commands>; 7] = [
    commands::BOLD,
    commands::ITALIC,
    commands::UNDERLINE,
    commands::STRIKETHROUGH,
    commands::CODE,
    commands::SUPERSCRIPT,
    commands::SUBSCRIPT,
];

/// The commands the suggestion section shows, in order (`PROSE-UI-273`).
pub const SUGGESTION_COMMANDS: [StaticKey<Commands>; 2] =
    [commands::ACCEPT_SUGGESTION, commands::REJECT_SUGGESTION];

/// The sections the panel shows. The suggestion section comes first while
/// a suggestion holds the caret (`PROSE-UI-317`), then those of `kind`. No
/// section holds the suggestion mode, which the status bar shows
/// (`PROSE-UI-321`).
#[must_use]
pub fn sections(kind: PanelKind, at_caret: CaretSuggestion) -> Vec<StaticKey<PanelSections>> {
    (at_caret == CaretSuggestion::Held)
        .then_some(SUGGESTION)
        .into_iter()
        .chain(kind.sections().iter().copied())
        .collect()
}

ambre_core::define_flag! {
    /// Whether the view holds a selection of text, as the format bar reads
    /// it.
    pub enum TextSelected {
        /// A caret alone, or nothing.
        Empty,
        /// A range of text.
        Held,
    }
}

ambre_core::define_flag! {
    /// Whether Page setup... shows the page in the panel, until a typed
    /// character or Escape brings back the sections of the caret
    /// (`PROSE-UI-323`, `PROSE-UI-325`).
    pub enum PageSetup {
        /// The panel follows the focus.
        Closed,
        /// The panel shows the page and the default styles.
        Shown,
    }
}

ambre_core::define_flag! {
    /// Whether a suggestion holds the character after the caret.
    pub enum CaretSuggestion {
        /// The caret is outside every suggestion.
        Outside,
        /// A suggestion holds the caret.
        Held,
    }
}

/// The selection the context panel showed when a control was picked: its
/// two ends, in flow order.
///
/// The view publishes it every frame, and a pick copies it into its write.
/// A caret that moves before the outbox frees then moves no write
/// (`PROSE-UI-281`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PickedSelection {
    /// The end that comes first in the flow.
    pub anchor: (crate::message::BlockId, Pos<crate::message::DocChar>),
    /// The end that comes last in the flow.
    pub focus: (crate::message::BlockId, Pos<crate::message::DocChar>),
}

/// What a control of the text, paragraph or default styles sections asks
/// for, until the view turns it into one command (`PROSE-UI-098`).
///
/// The write carries the selection the panel showed at the pick. The view
/// writes over that selection, never over the one it holds when the outbox
/// frees (`PROSE-UI-281`).
#[derive(Clone, Debug, PartialEq)]
pub struct TextWrite {
    /// What the control asks for.
    pub value: TextValue,
    /// The selection at the pick, or `None` when the panel showed none.
    pub selection: Option<PickedSelection>,
}

/// The value a control of the context panel writes.
#[derive(Clone, Debug, PartialEq)]
pub enum TextValue {
    /// A font, or `None` for the block's own.
    Font(Option<ambre_core::FontFamily>),
    /// A size, or `None` for the block's own.
    Size(Option<ambre_core::FontSize>),
    /// A text colour, or `None` for the theme's.
    Colour(Option<ambre_core::Rgba>),
    /// A highlight, or `None` for none.
    Highlight(Option<ambre_core::Rgba>),
    /// A link address, or `None` to take the link off.
    Link(Option<ambre_core::LinkUrl>),
    /// The paragraph properties the style names, and no other.
    Paragraph(crate::message::ParagraphStyle),
    /// What every paragraph of the selection becomes.
    Kind(crate::message::ParagraphKind),
    /// A list item of one style, drawing one marker, for every paragraph of
    /// the selection.
    List(crate::message::ListStyle, crate::message::ListMarker),
    /// The named style of the document every paragraph of the selection
    /// takes (`PROSE-UI-398`).
    Named(crate::message::StyleId),
    /// One step in or out for every block of the selection: a list item
    /// changes level, another block moves its left indent.
    Indent(crate::message::IndentStep),
    /// A default font of the document. It needs no selection.
    DefaultFont(crate::message::DefaultFont),
}

/// The line spacings the paragraph section offers. `None` is the
/// document's own.
/// The two choices of the widow and orphan control (`PROSE-UI-410`).
pub const LONE_CHOICES: [(crate::message::LoneLines, ambre_commands::TitleWords); 2] = [
    (
        crate::message::LoneLines::Guarded,
        ambre_commands::TitleWords {
            en: "Avoided",
            fr: "\u{c9}vit\u{e9}es",
        },
    ),
    (
        crate::message::LoneLines::Allowed,
        ambre_commands::TitleWords {
            en: "Allowed",
            fr: "Permises",
        },
    ),
];

pub const LINE_SPACINGS: [(
    Option<crate::message::LineHeight>,
    ambre_commands::TitleWords,
); 6] = {
    use crate::message::{LineHeight, LineSpacingMultiple};
    [
        (
            None,
            ambre_commands::TitleWords {
                en: "Default",
                fr: "Par d\u{e9}faut",
            },
        ),
        (
            Some(LineHeight::Multiple(LineSpacingMultiple::SINGLE)),
            ambre_commands::TitleWords { en: "1", fr: "1" },
        ),
        (
            Some(LineHeight::Multiple(LineSpacingMultiple::SEEDED)),
            ambre_commands::TitleWords {
                en: "1.1",
                fr: "1,1",
            },
        ),
        (
            Some(LineHeight::Multiple(LineSpacingMultiple::ONE_AND_FIFTEEN)),
            ambre_commands::TitleWords {
                en: "1.15",
                fr: "1,15",
            },
        ),
        (
            Some(LineHeight::Multiple(LineSpacingMultiple::ONE_AND_HALF)),
            ambre_commands::TitleWords {
                en: "1.5",
                fr: "1,5",
            },
        ),
        (
            Some(LineHeight::Multiple(LineSpacingMultiple::DOUBLE)),
            ambre_commands::TitleWords { en: "2", fr: "2" },
        ),
    ]
};

/// The paragraph kinds the paragraph style section offers, in the mockup's
/// order, with their labels.
pub const KINDS: [(crate::message::ParagraphKind, ambre_commands::TitleWords); 5] = [
    (
        crate::message::ParagraphKind::Body,
        ambre_commands::TitleWords {
            en: "Body",
            fr: "Corps",
        },
    ),
    (
        crate::message::ParagraphKind::Heading(crate::message::HeadingLevel::H1),
        ambre_commands::TitleWords {
            en: "Heading 1",
            fr: "Titre 1",
        },
    ),
    (
        crate::message::ParagraphKind::Heading(crate::message::HeadingLevel::H2),
        ambre_commands::TitleWords {
            en: "Heading 2",
            fr: "Titre 2",
        },
    ),
    (
        crate::message::ParagraphKind::Quote,
        ambre_commands::TitleWords {
            en: "Quote",
            fr: "Citation",
        },
    ),
    (
        crate::message::ParagraphKind::List(crate::message::ListStyle::Bullet),
        ambre_commands::TitleWords {
            en: "List",
            fr: "Liste",
        },
    ),
];

/// The paragraph kinds the floating bar's list offers, with their labels.
pub const BAR_KINDS: [(crate::message::ParagraphKind, ambre_commands::TitleWords); 5] = [
    (
        crate::message::ParagraphKind::Body,
        ambre_commands::TitleWords {
            en: "Body",
            fr: "Corps",
        },
    ),
    (
        crate::message::ParagraphKind::Heading(crate::message::HeadingLevel::H1),
        ambre_commands::TitleWords {
            en: "Heading 1",
            fr: "Titre 1",
        },
    ),
    (
        crate::message::ParagraphKind::Heading(crate::message::HeadingLevel::H2),
        ambre_commands::TitleWords {
            en: "Heading 2",
            fr: "Titre 2",
        },
    ),
    (
        crate::message::ParagraphKind::Heading(crate::message::HeadingLevel::H3),
        ambre_commands::TitleWords {
            en: "Heading 3",
            fr: "Titre 3",
        },
    ),
    (
        crate::message::ParagraphKind::Quote,
        ambre_commands::TitleWords {
            en: "Quote",
            fr: "Citation",
        },
    ),
];

/// The kind a chip of [`KINDS`] shows for a reading: every list reads as
/// the one list chip.
#[must_use]
pub fn kind_chip(
    kind: Option<crate::message::ParagraphKind>,
) -> Option<crate::message::ParagraphKind> {
    match kind {
        Some(crate::message::ParagraphKind::List(_)) => Some(crate::message::ParagraphKind::List(
            crate::message::ListStyle::Bullet,
        )),
        other => other,
    }
}

/// The kind of [`BAR_KINDS`] a reading of the selection marks in the list
/// of the format bar, if the list offers it (`PROSE-UI-290`).
#[must_use]
pub fn bar_kind(
    kind: ambre_commands::Reading<Option<crate::message::ParagraphKind>>,
) -> Option<crate::message::ParagraphKind> {
    match kind {
        ambre_commands::Reading::Uniform(Some(kind)) => BAR_KINDS
            .iter()
            .find(|(offered, _)| *offered == kind)
            .map(|(offered, _)| *offered),
        _ => None,
    }
}

/// The words the trigger of the bar list reads: the style of the selection
/// (`PROSE-UI-290`). A style the list does not offer still names itself:
/// a deeper heading, a list. A selection over several styles reads
/// `Mixed`, as a control of the panel does (`PROSE-UI-096`).
#[must_use]
pub fn bar_style_words(
    kind: ambre_commands::Reading<Option<crate::message::ParagraphKind>>,
) -> ambre_commands::TitleWords {
    use crate::message::{HeadingLevel, ParagraphKind};
    let words = |en, fr| ambre_commands::TitleWords { en, fr };
    match kind {
        ambre_commands::Reading::Mixed => words("Mixed", "Mixte"),
        ambre_commands::Reading::Uniform(None) => words("Paragraph style", "Style de paragraphe"),
        ambre_commands::Reading::Uniform(Some(kind)) => {
            if let Some((_, label)) = BAR_KINDS.iter().find(|(offered, _)| *offered == kind) {
                return *label;
            }
            match kind {
                ParagraphKind::Heading(HeadingLevel::H4) => words("Heading 4", "Titre 4"),
                ParagraphKind::Heading(HeadingLevel::H5) => words("Heading 5", "Titre 5"),
                ParagraphKind::Heading(HeadingLevel::H6) => words("Heading 6", "Titre 6"),
                ParagraphKind::List(_) => words("List", "Liste"),
                // The list offers every other kind, and named it above.
                _ => words("Paragraph style", "Style de paragraphe"),
            }
        }
    }
}

/// The list markers the paragraph section offers.
pub const LISTS: [(crate::message::ListStyle, ambre_commands::TitleWords); 3] = [
    (
        crate::message::ListStyle::Bullet,
        ambre_commands::TitleWords {
            en: "Bulleted list",
            fr: "Liste \u{e0} puces",
        },
    ),
    (
        crate::message::ListStyle::Ordered(crate::message::OrderedStyle::Decimal),
        ambre_commands::TitleWords {
            en: "Numbered list",
            fr: "Liste num\u{e9}rot\u{e9}e",
        },
    ),
    (
        crate::message::ListStyle::Todo(crate::message::TodoMark::Open),
        ambre_commands::TitleWords {
            en: "Checklist",
            fr: "Liste de t\u{e2}ches",
        },
    ),
];

/// A paper the page section offers, in its portrait dimensions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Paper {
    A4,
    A5,
    Letter,
    Legal,
    /// Dimensions no named paper has.
    Other,
}

impl Paper {
    /// The named papers, in the order the select offers them.
    pub const NAMED: [Self; 4] = [Self::A4, Self::A5, Self::Letter, Self::Legal];

    /// The portrait width and height, or `None` for another paper.
    #[must_use]
    pub fn portrait(self) -> Option<(PrintLength<Mm>, PrintLength<Mm>)> {
        let mm = PrintLength::<Mm>::new;
        match self {
            Self::A4 => Some((mm(210.0), mm(297.0))),
            Self::A5 => Some((mm(148.0), mm(210.0))),
            Self::Letter => Some((mm(215.9), mm(279.4))),
            Self::Legal => Some((mm(215.9), mm(355.6))),
            Self::Other => None,
        }
    }

    /// The label a person reads.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::A4 => "A4",
            Self::A5 => "A5",
            Self::Letter => ambre_commands::tr!("Letter", "Lettre US"),
            Self::Legal => ambre_commands::tr!("Legal", "L\u{e9}gal US"),
            Self::Other => ambre_commands::tr!("Custom", "Personnalis\u{e9}"),
        }
    }

    /// The label of the format list: the paper and its portrait size in
    /// centimetres, as `A4 . 21 x 29.7 cm` with a middle dot and a times
    /// sign (`PROSE-UI-291`).
    #[must_use]
    pub fn format_label(self) -> &'static str {
        match self {
            Self::A4 => "A4 \u{b7} 21 \u{d7} 29.7 cm",
            Self::A5 => "A5 \u{b7} 14.8 \u{d7} 21 cm",
            Self::Letter => ambre_commands::tr!(
                "Letter \u{b7} 21.59 \u{d7} 27.94 cm",
                "Lettre US \u{b7} 21,59 \u{d7} 27,94 cm"
            ),
            Self::Legal => ambre_commands::tr!(
                "Legal \u{b7} 21.59 \u{d7} 35.56 cm",
                "L\u{e9}gal US \u{b7} 21,59 \u{d7} 35,56 cm"
            ),
            Self::Other => self.label(),
        }
    }

    /// The paper of a page, whatever its orientation.
    #[must_use]
    pub fn of(format: &PageFormat) -> Self {
        let (short, long) = (
            format.width.min(format.height),
            format.width.max(format.height),
        );
        let near =
            |a: PrintLength<Mm>, b: PrintLength<Mm>| (a - b).abs() < PrintLength::<Mm>::new(0.5);
        Self::NAMED
            .into_iter()
            .find(|paper| {
                paper
                    .portrait()
                    .is_some_and(|(w, h)| near(w, short) && near(h, long))
            })
            .unwrap_or(Self::Other)
    }
}

/// The orientation the panel shows: landscape when the page is wider than
/// tall.
#[must_use]
pub fn orientation_of(format: &PageFormat) -> crate::logic::document::Orientation {
    if format.width > format.height {
        crate::logic::document::Orientation::Landscape
    } else {
        crate::logic::document::Orientation::Portrait
    }
}

/// The page with `paper`, in the orientation the page has now. `None` for
/// [`Paper::Other`], which names no dimensions.
#[must_use]
pub fn with_paper(format: PageFormat, paper: Paper) -> Option<PageFormat> {
    let (w, h) = paper.portrait()?;
    let (width, height) = match orientation_of(&format) {
        crate::logic::document::Orientation::Portrait => (w, h),
        crate::logic::document::Orientation::Landscape => (h, w),
    };
    Some(PageFormat {
        width,
        height,
        ..format
    })
}

/// The page turned to `orientation`: the two dimensions swap when it
/// differs from the page's own.
#[must_use]
pub fn with_orientation(
    format: PageFormat,
    orientation: crate::logic::document::Orientation,
) -> PageFormat {
    if orientation_of(&format) == orientation {
        return format;
    }
    PageFormat {
        width: format.height,
        height: format.width,
        ..format
    }
}

/// The unit tests of the `panel` module.
#[cfg(test)]
#[path = "panel_tests.rs"]
mod tests;
