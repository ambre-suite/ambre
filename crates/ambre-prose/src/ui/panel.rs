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

use ambre_commands::Reach;
use ambre_core::index::Pos;
use ambre_core::{Commands, Count, Mm, PanelSections, PrintLength, StaticKey};

use crate::logic::document::PageFormat;
use crate::logic::layout::run::Flow;
use crate::message::{HfTarget, Words};
use crate::ui::band::BandSide;
use crate::ui::commands;

/// The Format source section, which closes the panel and starts folded.
const SOURCE: StaticKey<PanelSections> = crate::ui::format_source::FORMAT_SOURCE;

pub use super::code_block::{CODE_BLOCK, CODE_LANGUAGE, CodeAsk, CodeFocus, CodeNames, ShownName};
pub use super::panel_contents::{CONTENTS, ContentsEdit, ContentsFocus, EmptyContents};
pub use super::panel_drop_cap::{DROP_CAP_FONTS, DROP_CAP_PLACES, drop_cap_write};
pub use super::panel_picture::{PICTURE, PictureEdit, PictureWords};
pub use crate::ui::panel_properties::{
    ALIGN, BAND_FIELD, BODY_FONT, COLOUR, CONTENTS_DEPTH, CONTENTS_NUMBERS, DROP_CAP,
    DROP_CAP_FONT, DROP_CAP_LINES, FIRST_PAGE, FONT, FOOTER_SHOWN, HEADER_SHOWN, HEADING_FONT,
    HIGHLIGHT, INDENT_FIRST, INDENT_IN, INDENT_LEFT, INDENT_OUT, KIND, LINE_SPACING, LONE_LINES,
    MARGIN_BOTTOM, MARGIN_LEFT, MARGIN_RIGHT, MARGIN_TOP, ORIENTATION, PAPER, PICTURE_ALT,
    PICTURE_CAPTION, PROPERTIES, SCRIPT, SIZE, property,
};
pub use crate::ui::panel_table::{
    CELL, GridCount, ROWS_COLS, TABLE, TABLE_PROPERTIES, TableFocus, table_subtitle,
};

/// The page, with no text selected.
pub const PAGE: StaticKey<PanelSections> = StaticKey::new("prose.page");
/// The page under a caret, folded last (`PROSE-UI-310`). A key of its own
/// keeps its fold apart from the page that Page setup... opens.
pub const PAGE_AT_CARET: StaticKey<PanelSections> = StaticKey::new("prose.page_at_caret");
/// The header or the footer that holds the caret (`PROSE-UI-608`).
pub const BAND: StaticKey<PanelSections> = StaticKey::new("prose.band");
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
    /// A caret in a cell of a table (`PROSE-UI-472`).
    CaretInCell,
    /// A selection of cells (`PROSE-UI-473`).
    Cells,
    /// A whole table (`PROSE-UI-474`).
    Table,
    /// A caret in a header or a footer (`PROSE-UI-608`).
    Band(BandSide, HfTarget),
    /// A caret in a table of contents (`PROSE-UI-639`).
    Contents,
    /// A picture (`PROSE-UI-644`).
    Picture,
    /// A caret in a code block (`PROSE-UI-649`).
    Code,
}

impl PanelKind {
    /// Every kind, for a test that walks them all.
    pub const ALL: [Self; 10] = [
        Self::Page,
        Self::Caret,
        Self::Text,
        Self::CaretInCell,
        Self::Cells,
        Self::Table,
        Self::Band(BandSide::Header, HfTarget::Regular),
        Self::Contents,
        Self::Picture,
        Self::Code,
    ];

    /// The kind the view state names. A selection wins over a caret, and
    /// Page setup... wins over both until a key brings the caret back
    /// (`PROSE-UI-323`, `PROSE-UI-325`).
    ///
    /// A selection of cells or a whole table wins over the text. A caret in
    /// a cell is a caret of its own (`PROSE-UI-472` to `PROSE-UI-474`).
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

    /// The kind with the caret in `band`. A selection of its text and Page
    /// setup... keep their own sections.
    #[must_use]
    pub fn in_band(self, setup: PageSetup, band: Option<(BandSide, HfTarget)>) -> Self {
        match (self, setup, band) {
            (Self::Page | Self::Caret, PageSetup::Closed, Some((side, target))) => {
                Self::Band(side, target)
            }
            _ => self,
        }
    }

    /// The header of the panel for this kind (`PROSE-UI-319`,
    /// `PROSE-UI-320`).
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Page => ambre_commands::tr!("Document"),
            Self::Caret | Self::CaretInCell => ambre_commands::tr!("Caret"),
            Self::Text => ambre_commands::tr!("Selection"),
            Self::Cells => ambre_commands::tr!("Cells"),
            Self::Table => ambre_commands::tr!("Table"),
            Self::Band(side, _) => side.title(),
            Self::Contents => ambre_commands::tr!("Table of contents"),
            Self::Picture => ambre_commands::tr!("Picture"),
            Self::Code => ambre_commands::tr!("Code"),
        }
    }

    /// The subtitle of the panel for this kind (`CHROME-241`): nothing in
    /// focus, the paragraph of the caret, or the words of the selected text.
    /// A count the view could not read shows nothing.
    /// A selection of cells reads its cells, its rows and its columns, and
    /// a table its rows and its columns (`PROSE-UI-475`).
    #[must_use]
    pub fn subtitle(
        self,
        words: Option<Count<Words>>,
        caret: Option<Pos<Flow>>,
        table: TableFocus,
    ) -> String {
        let in_table = matches!(self, Self::Cells | Self::Table);
        let table = table_subtitle(table).filter(|_| in_table);
        table.unwrap_or_else(|| self.text_subtitle(words, caret))
    }

    /// The subtitle of a kind that is no part of a table.
    fn text_subtitle(self, words: Option<Count<Words>>, caret: Option<Pos<Flow>>) -> String {
        match self {
            Self::Page | Self::Cells | Self::Table => {
                ambre_commands::tr!("nothing in focus").to_owned()
            }
            Self::Picture => String::new(),
            Self::Band(_, HfTarget::Regular) => ambre_commands::tr!("every page").to_owned(),
            Self::Band(_, HfTarget::FirstPage) => ambre_commands::tr!("first page").to_owned(),
            Self::Caret | Self::CaretInCell | Self::Contents | Self::Code => caret.map_or_else(
                || ambre_commands::tr!("no selection").to_owned(),
                |at| ambre_commands::trf!("no selection \u{b7} paragraph {}", at.to_usize() + 1),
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
            Self::Page => &[PAGE, DEFAULT_STYLES, crate::ui::style_list::STYLES],
            Self::Caret => &[
                PARAGRAPH_STYLE,
                TEXT,
                PARAGRAPH,
                ACTIONS,
                SOURCE,
                PAGE_AT_CARET,
            ],
            Self::Text => &[PARAGRAPH_STYLE, TEXT, PARAGRAPH, ACTIONS, SOURCE],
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
            Self::Band(..) => &[BAND, PAGE, TEXT],
            Self::Contents => &[CONTENTS, PAGE_AT_CARET],
            Self::Picture => &[PICTURE, PAGE_AT_CARET],
            Self::Code => &[
                CODE_BLOCK,
                PARAGRAPH_STYLE,
                TEXT,
                PARAGRAPH,
                ACTIONS,
                SOURCE,
                PAGE_AT_CARET,
            ],
        }
    }

    /// Whether `section` starts folded: the actions (`PROSE-UI-313`), and
    /// the page under a caret (`PROSE-UI-310`). The page that Page setup...
    /// opens has a key of its own, and starts open (`PROSE-UI-323`).
    #[must_use]
    ///
    /// In a table, the sections of what holds the focus open, and the others
    /// start folded (`PROSE-UI-472` to `PROSE-UI-474`).
    pub fn folds_first(self, section: StaticKey<PanelSections>) -> bool {
        let folded: &[StaticKey<PanelSections>] = match self {
            Self::Page | Self::Caret | Self::Text | Self::Code => &[ACTIONS, SOURCE, PAGE_AT_CARET],
            Self::CaretInCell => &[ACTIONS, ROWS_COLS, TABLE, PAGE_AT_CARET],
            Self::Band(..) => &[TEXT],
            Self::Contents | Self::Picture => &[PAGE_AT_CARET],
            Self::Cells => &[TABLE, TEXT, PARAGRAPH],
            Self::Table => &[ROWS_COLS, TEXT, PARAGRAPH],
        };
        folded.contains(&section)
    }

    /// The entries of the context bar for this kind (`CHROME-208`), in the
    /// mockup's order. Over a selection, they are three marks, the link and
    /// the paragraph style list. The comment and the copy of a format follow (`PROSE-UI-262`, `PROSE-UI-290`). Over the page or a caret, none.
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
                Reach::Command(commands::COPY_FORMAT),
            ],
            // The bar over a selection of cells, whole table included
            // (`PROSE-UI-478`).
            Self::Cells | Self::Table => &CELL_BAR,
            // No bar shows without a selection (`PROSE-UI-053`).
            Self::Page
            | Self::Caret
            | Self::CaretInCell
            | Self::Band(..)
            | Self::Contents
            | Self::Picture
            | Self::Code => &[],
        }
    }
}

/// The entries of the bar over a selection of cells (`PROSE-UI-478`). Fill,
/// borders and merge come first. A row below, a column to the right and the
/// delete of the rows follow.
pub const CELL_BAR: [Reach; 6] = [
    Reach::Property(crate::ui::panel_table::CELL_FILL),
    Reach::Property(crate::ui::panel_table::CELL_BORDERS),
    Reach::Command(commands::TABLE_MERGE),
    Reach::Command(commands::TABLE_INSERT_BELOW),
    Reach::Command(commands::TABLE_INSERT_RIGHT),
    Reach::Command(commands::TABLE_DELETE_ROWS),
];

/// The commands the actions section shows: the link, the comment of the
/// selection, clearing the formatting, then its copy and its paste. The comment is the panel's own
/// command, so the section reaches no command of the creation bar.
pub const ACTION_COMMANDS: [StaticKey<Commands>; 5] = [
    commands::LINK,
    commands::COMMENT_SELECTION,
    commands::CLEAR_FORMATTING,
    commands::COPY_FORMAT,
    commands::PASTE_FORMAT,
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
    /// The alignment of the picture selected at the pick. It needs no
    /// selection of text (`PROSE-UI-494`).
    Picture(
        crate::ui::picture_handles::SelectedPicture,
        crate::message::Align,
    ),
    /// One setting of a table of contents (`PROSE-UI-582`). It needs no
    /// selection.
    Contents(crate::message::BlockId, ContentsEdit),
    /// One text of a picture (`PROSE-UI-581`). It needs no selection.
    PictureWords(crate::message::BlockId, PictureEdit),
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
    /// A style made of the selection, under a name, of one kind
    /// (`PROSE-STYLE-043`).
    NewStyle {
        name: ambre_core::Opaque<crate::logic::document::sheet::StyleNames>,
        kind: crate::logic::document::sheet::StyleKind,
    },
    /// The style of the first block of the selection takes what that block
    /// sets over it (`PROSE-STYLE-057`).
    UpdateStyle,
    /// One field of a style, written or taken back. It needs no selection.
    EditStyle {
        style: crate::message::StyleId,
        edit: crate::message::StyleEdit,
    },
    /// A new name for a style. It needs no selection.
    RenameStyle {
        style: crate::message::StyleId,
        name: ambre_core::Opaque<crate::logic::document::sheet::StyleNames>,
    },
    /// A style marked deleted. It needs no selection.
    DeleteStyle(crate::message::StyleId),
    /// A deleted entry made live again. It needs no selection.
    RestoreStyle(crate::message::StyleId),
    /// The edit view closed, so a remote change no longer reads its style.
    StopReadingStyle,
    /// The character style the text of the selection takes, or `None` to
    /// take it off.
    CharacterStyle(Option<crate::message::StyleId>),
    /// A write of a control of the edit view, into the style it edits.
    InStyle(crate::message::StyleId, Box<TextValue>),
    /// The clear of a direct row of the format source over the selection
    /// (`PROSE-STYLE-075`).
    ClearSource(crate::message::SourceProperty),
    /// A read of the values of a style, which the edit view shows. It
    /// writes nothing and needs no selection.
    ReadStyle(crate::message::StyleId),
    /// The fields of the drop cap every paragraph of the selection takes
    /// (`PROSE-UI-449`).
    DropCap(crate::message::DropCapEdit),
}

/// The line spacings the paragraph section offers. `None` is the
/// document's own.
/// The two choices of the widow and orphan control (`PROSE-UI-410`).
pub const LONE_CHOICES: [(crate::message::LoneLines, ambre_commands::TitleWords); 2] = [
    (
        crate::message::LoneLines::Guarded,
        ambre_commands::words!("Avoided"),
    ),
    (
        crate::message::LoneLines::Allowed,
        ambre_commands::words!("Allowed"),
    ),
];

pub const LINE_SPACINGS: [(
    Option<crate::message::LineHeight>,
    ambre_commands::TitleWords,
); 6] = {
    use crate::message::{LineHeight, LineSpacingMultiple};
    [
        (None, ambre_commands::words!("Default")),
        (
            Some(LineHeight::Multiple(LineSpacingMultiple::SINGLE)),
            ambre_commands::words!("1"),
        ),
        (
            Some(LineHeight::Multiple(LineSpacingMultiple::SEEDED)),
            ambre_commands::words!("1.1"),
        ),
        (
            Some(LineHeight::Multiple(LineSpacingMultiple::ONE_AND_FIFTEEN)),
            ambre_commands::words!("1.15"),
        ),
        (
            Some(LineHeight::Multiple(LineSpacingMultiple::ONE_AND_HALF)),
            ambre_commands::words!("1.5"),
        ),
        (
            Some(LineHeight::Multiple(LineSpacingMultiple::DOUBLE)),
            ambre_commands::words!("2"),
        ),
    ]
};

/// The paragraph kinds the paragraph style section offers, in the mockup's
/// order, with their labels.
pub const KINDS: [(crate::message::ParagraphKind, ambre_commands::TitleWords); 5] = [
    (
        crate::message::ParagraphKind::Body,
        ambre_commands::words!("Body"),
    ),
    (
        crate::message::ParagraphKind::Heading(crate::message::HeadingLevel::H1),
        ambre_commands::words!("Heading 1"),
    ),
    (
        crate::message::ParagraphKind::Heading(crate::message::HeadingLevel::H2),
        ambre_commands::words!("Heading 2"),
    ),
    (
        crate::message::ParagraphKind::Quote,
        ambre_commands::words!("Quote"),
    ),
    (
        crate::message::ParagraphKind::List(crate::message::ListStyle::Bullet),
        ambre_commands::words!("List"),
    ),
];

/// The paragraph kinds the floating bar's list offers, with their labels.
pub const BAR_KINDS: [(crate::message::ParagraphKind, ambre_commands::TitleWords); 5] = [
    (
        crate::message::ParagraphKind::Body,
        ambre_commands::words!("Body"),
    ),
    (
        crate::message::ParagraphKind::Heading(crate::message::HeadingLevel::H1),
        ambre_commands::words!("Heading 1"),
    ),
    (
        crate::message::ParagraphKind::Heading(crate::message::HeadingLevel::H2),
        ambre_commands::words!("Heading 2"),
    ),
    (
        crate::message::ParagraphKind::Heading(crate::message::HeadingLevel::H3),
        ambre_commands::words!("Heading 3"),
    ),
    (
        crate::message::ParagraphKind::Quote,
        ambre_commands::words!("Quote"),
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
        ambre_commands::words!("Bulleted list"),
    ),
    (
        crate::message::ListStyle::Ordered(crate::message::OrderedStyle::Decimal),
        ambre_commands::words!("Numbered list"),
    ),
    (
        crate::message::ListStyle::Todo(crate::message::TodoMark::Open),
        ambre_commands::words!("Checklist"),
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
            Self::Letter => ambre_commands::tr!("Letter"),
            Self::Legal => ambre_commands::tr!("Legal"),
            Self::Other => ambre_commands::tr!("Custom"),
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
            Self::Letter => ambre_commands::tr!("Letter \u{b7} 21.59 \u{d7} 27.94 cm"),
            Self::Legal => ambre_commands::tr!("Legal \u{b7} 21.59 \u{d7} 35.56 cm"),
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

/// The page in words, for a reader who gets no control: its paper, its
/// orientation and its margins (`CHROME-698`). Four margins of one length
/// read once. Others read in the order top, bottom, left, right.
#[must_use]
pub fn page_words(format: &PageFormat, measure: ambre_client_core::MeasureSystem) -> String {
    use crate::logic::document::Orientation;
    let paper = Paper::of(format).label();
    let orientation = match orientation_of(format) {
        Orientation::Portrait => ambre_commands::tr!("portrait"),
        Orientation::Landscape => ambre_commands::tr!("landscape"),
    };
    let all = [
        format.margin_top,
        format.margin_bottom,
        format.margin_left,
        format.margin_right,
    ]
    .map(|margin| super::ruler::length_text(margin.in_unit::<ambre_core::Pt>(), measure));
    let one = all.iter().all(|margin| Some(margin) == all.first());
    let margins = if one {
        all.into_iter().next().unwrap_or_default()
    } else {
        all.join(" / ")
    };
    ambre_commands::trf!(
        "{paper}, {orientation}, margins of {margins}",
        paper = paper,
        orientation = orientation,
        margins = margins
    )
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
