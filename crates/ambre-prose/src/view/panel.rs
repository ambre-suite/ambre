// ambre-prose/src/view/panel.rs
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

use crate::commands;
use crate::doc::PageFormat;
use crate::events::Words;
use crate::layout::run::Flow;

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
}

impl PanelKind {
    /// Every kind, for a test that walks them all.
    pub const ALL: [Self; 3] = [Self::Page, Self::Caret, Self::Text];

    /// The kind the view state names. A selection wins over a caret, and
    /// Page setup... wins over both until a key brings the caret back
    /// (`PROSE-UI-323`, `PROSE-UI-325`).
    #[must_use]
    pub fn of(selected: TextSelected, caret: Option<Pos<Flow>>, setup: PageSetup) -> Self {
        match (setup, selected, caret) {
            (PageSetup::Shown, _, _) => Self::Page,
            (PageSetup::Closed, TextSelected::Held, _) => Self::Text,
            (PageSetup::Closed, TextSelected::Empty, Some(_)) => Self::Caret,
            (PageSetup::Closed, TextSelected::Empty, None) => Self::Page,
        }
    }

    /// The header of the panel for this kind (`PROSE-UI-319`,
    /// `PROSE-UI-320`).
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Page => ambre_commands::tr!("Document", "Document"),
            Self::Caret => ambre_commands::tr!("Caret", "Curseur"),
            Self::Text => ambre_commands::tr!("Selection", "S\u{e9}lection"),
        }
    }

    /// The subtitle of the panel for this kind (`CHROME-241`): nothing in
    /// focus, the paragraph of the caret, or the words of the selected text.
    /// A count the view could not read shows nothing.
    #[must_use]
    pub fn subtitle(self, words: Option<Count<Words>>, caret: Option<Pos<Flow>>) -> String {
        match self {
            Self::Page => ambre_commands::tr!("nothing in focus", "rien n'a le focus").to_owned(),
            Self::Caret => caret.map_or_else(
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
        }
    }

    /// Whether `section` starts folded: the actions (`PROSE-UI-313`), and
    /// the page under a caret (`PROSE-UI-310`). The page that Page setup...
    /// opens has a key of its own, and starts open (`PROSE-UI-323`).
    #[must_use]
    pub fn folds_first(self, section: StaticKey<PanelSections>) -> bool {
        section == ACTIONS || section == PAGE_AT_CARET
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
            // No bar shows without a selection (`PROSE-UI-053`).
            Self::Page | Self::Caret => &[],
        }
    }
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
    pub anchor: (crate::events::BlockId, Pos<crate::message::DocChar>),
    /// The end that comes last in the flow.
    pub focus: (crate::events::BlockId, Pos<crate::message::DocChar>),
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
    Paragraph(crate::events::ParagraphStyle),
    /// What every paragraph of the selection becomes.
    Kind(crate::message::ParagraphKind),
    /// One step in or out for every block of the selection: a list item
    /// changes level, another block moves its left indent.
    Indent(crate::message::IndentStep),
    /// A default font of the document. It needs no selection.
    DefaultFont(crate::message::DefaultFont),
}

/// The line spacings the paragraph section offers. `None` is the
/// document's own.
pub const LINE_SPACINGS: [(
    Option<crate::events::LineHeight>,
    ambre_commands::TitleWords,
); 5] = {
    use crate::events::{LineHeight, LineSpacingMultiple};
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
        crate::message::ParagraphKind::List(crate::events::ListStyle::Bullet),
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
            crate::events::ListStyle::Bullet,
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
pub const LISTS: [(crate::events::ListStyle, ambre_commands::TitleWords); 3] = [
    (
        crate::events::ListStyle::Bullet,
        ambre_commands::TitleWords {
            en: "Bulleted list",
            fr: "Liste \u{e0} puces",
        },
    ),
    (
        crate::events::ListStyle::Ordered(crate::message::OrderedStyle::Decimal),
        ambre_commands::TitleWords {
            en: "Numbered list",
            fr: "Liste num\u{e9}rot\u{e9}e",
        },
    ),
    (
        crate::events::ListStyle::Todo(crate::message::TodoMark::Open),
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
pub fn orientation_of(format: &PageFormat) -> crate::doc::Orientation {
    if format.width > format.height {
        crate::doc::Orientation::Landscape
    } else {
        crate::doc::Orientation::Portrait
    }
}

/// The page with `paper`, in the orientation the page has now. `None` for
/// [`Paper::Other`], which names no dimensions.
#[must_use]
pub fn with_paper(format: PageFormat, paper: Paper) -> Option<PageFormat> {
    let (w, h) = paper.portrait()?;
    let (width, height) = match orientation_of(&format) {
        crate::doc::Orientation::Portrait => (w, h),
        crate::doc::Orientation::Landscape => (h, w),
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
pub fn with_orientation(format: PageFormat, orientation: crate::doc::Orientation) -> PageFormat {
    if orientation_of(&format) == orientation {
        return format;
    }
    PageFormat {
        width: format.height,
        height: format.width,
        ..format
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The subtitle counts the words of a text selection (`CHROME-241`).
    #[test]
    fn the_subtitle_counts_the_selected_words() {
        assert_eq!(PanelKind::Text.subtitle(Some(Count::of(1)), None), "1 word");
        assert_eq!(
            PanelKind::Text.subtitle(Some(Count::of(4)), None),
            "4 words"
        );
        assert_eq!(PanelKind::Text.subtitle(None, None), "");
    }

    /// `PROSE-UI-319`, `PROSE-UI-320`: a caret reads `Caret` over `no
    /// selection` and its paragraph, and nothing in focus reads `Document`
    /// over `nothing in focus`.
    #[test]
    fn the_head_names_the_caret_and_its_paragraph_or_nothing_in_focus() {
        ambre_commands::show_locale(ambre_commands::Locale::En);
        let second = Some(Pos::<Flow>::from_usize(1));
        assert_eq!(PanelKind::Caret.title(), "Caret");
        assert_eq!(
            PanelKind::Caret.subtitle(None, second),
            "no selection \u{b7} paragraph 2"
        );
        assert_eq!(PanelKind::Caret.subtitle(None, None), "no selection");
        assert_eq!(PanelKind::Page.title(), "Document");
        assert_eq!(PanelKind::Page.subtitle(None, None), "nothing in focus");
    }

    /// `PROSE-UI-309` to `PROSE-UI-313`, `PROSE-UI-291`: the sections of
    /// each kind, in order, and the two that start folded.
    #[test]
    fn each_kind_shows_its_sections_in_the_order_of_the_mockup() {
        let text = [PARAGRAPH_STYLE, TEXT, PARAGRAPH, ACTIONS];
        assert_eq!(PanelKind::Text.sections(), &text);
        assert_eq!(
            PanelKind::Caret.sections()[..4],
            text,
            "a caret shows the text sections"
        );
        assert_eq!(PanelKind::Caret.sections().last(), Some(&PAGE_AT_CARET));
        assert!(
            !PanelKind::Text.sections().contains(&PAGE)
                && !PanelKind::Text.sections().contains(&PAGE_AT_CARET),
            "a selection shows no page"
        );
        assert_eq!(PanelKind::Page.sections(), &[PAGE, DEFAULT_STYLES]);
        for kind in PanelKind::ALL {
            assert!(kind.folds_first(ACTIONS), "{kind:?}");
            assert!(!kind.folds_first(TEXT), "{kind:?}");
        }
        assert!(PanelKind::Caret.folds_first(PAGE_AT_CARET));
        assert!(
            !PanelKind::Page.folds_first(PAGE),
            "Page setup... opens the page"
        );
    }

    /// `PROSE-UI-323`, `PROSE-UI-325`: Page setup... shows
    /// the page over a caret or a selection, and a caret comes back once it
    /// closes. Nothing in focus shows the page.
    #[test]
    fn page_setup_shows_the_page_whatever_holds_the_focus() {
        let caret = Some(Pos::<Flow>::from_usize(0));
        for selected in [TextSelected::Empty, TextSelected::Held] {
            assert_eq!(
                PanelKind::of(selected, caret, PageSetup::Shown),
                PanelKind::Page
            );
        }
        assert_eq!(
            PanelKind::of(TextSelected::Empty, caret, PageSetup::Closed),
            PanelKind::Caret
        );
        assert_eq!(
            PanelKind::of(TextSelected::Held, caret, PageSetup::Closed),
            PanelKind::Text
        );
        assert_eq!(
            PanelKind::of(TextSelected::Empty, None, PageSetup::Closed),
            PanelKind::Page
        );
    }
    use crate::doc::Orientation;

    #[test]
    fn each_bar_reaches_the_panel_and_holds_no_clipboard() {
        for kind in PanelKind::ALL {
            assert_eq!(
                ambre_commands::bar_defects(kind.bar(), commands::COMMANDS, PROPERTIES),
                vec![],
                "{kind:?}"
            );
            for entry in kind.bar() {
                if let Reach::Command(id) = entry {
                    assert!(
                        TEXT_COMMANDS.contains(id) || ACTION_COMMANDS.contains(id),
                        "{id:?} is in a section of the panel"
                    );
                }
            }
        }
    }

    /// `PROSE-UI-317`, `PROSE-UI-321`: the suggestion section comes first
    /// with the caret in a suggestion. No section holds the suggestion mode,
    /// which homes in the status bar.
    #[test]
    fn the_suggestion_comes_first_and_no_section_holds_the_mode() {
        let shown = sections(PanelKind::Caret, CaretSuggestion::Held);
        assert_eq!(shown.first(), Some(&SUGGESTION));
        assert_eq!(shown[1..], *PanelKind::Caret.sections());
        assert_eq!(
            sections(PanelKind::Caret, CaretSuggestion::Outside),
            PanelKind::Caret.sections()
        );
        for kind in PanelKind::ALL {
            for at_caret in [CaretSuggestion::Outside, CaretSuggestion::Held] {
                assert!(
                    sections(kind, at_caret)
                        .iter()
                        .all(|key| key.as_str() != "prose.review"),
                    "{kind:?} {at_caret:?}"
                );
            }
        }
        let command =
            ambre_commands::find(commands::COMMANDS, commands::SUGGEST_CHANGES).expect("declared");
        assert_eq!(command.home, ambre_commands::Home::StatusBar);
    }

    /// `PROSE-UI-294`: the paragraph style list offers Body, Heading 1,
    /// Heading 2, Quote and List, in that order.
    #[test]
    fn the_paragraph_style_list_offers_five_styles() {
        let labels: Vec<&str> = KINDS.iter().map(|(_, words)| words.en).collect();
        assert_eq!(labels, ["Body", "Heading 1", "Heading 2", "Quote", "List"]);
    }

    /// `PROSE-UI-290`: the trigger of the bar list names the style of the
    /// selection, and the list marks it when it offers it. A style the list
    /// leaves out still names itself, and several styles read Mixed.
    #[test]
    fn the_bar_list_names_the_style_of_the_selection() {
        use crate::events::ListStyle;
        use crate::message::{HeadingLevel, ParagraphKind};
        use ambre_commands::Reading::{Mixed, Uniform};
        let named = |kind| bar_style_words(kind).en;
        assert_eq!(named(Uniform(Some(ParagraphKind::Body))), "Body");
        assert_eq!(
            named(Uniform(Some(ParagraphKind::Heading(HeadingLevel::H2)))),
            "Heading 2"
        );
        assert_eq!(named(Uniform(Some(ParagraphKind::Quote))), "Quote");
        assert_eq!(
            named(Uniform(Some(ParagraphKind::Heading(HeadingLevel::H5)))),
            "Heading 5"
        );
        assert_eq!(
            named(Uniform(Some(ParagraphKind::List(ListStyle::Bullet)))),
            "List"
        );
        assert_eq!(named(Mixed), "Mixed");
        assert_eq!(bar_style_words(Mixed).fr, "Mixte");
        assert_eq!(
            bar_kind(Uniform(Some(ParagraphKind::Heading(HeadingLevel::H1)))),
            Some(ParagraphKind::Heading(HeadingLevel::H1))
        );
        assert_eq!(
            bar_kind(Uniform(Some(ParagraphKind::List(ListStyle::Bullet)))),
            None
        );
        assert_eq!(bar_kind(Mixed), None);
    }

    #[test]
    fn a_paper_keeps_the_orientation_and_a_turn_swaps_the_dimensions() {
        let a4 = PageFormat::default();
        assert_eq!(Paper::of(&a4), Paper::A4);
        let wide = with_orientation(a4, Orientation::Landscape);
        assert_eq!(orientation_of(&wide), Orientation::Landscape);
        assert_eq!(Paper::of(&wide), Paper::A4, "a turned A4 is still A4");
        let letter = with_paper(wide, Paper::Letter).expect("a named paper");
        assert_eq!(Paper::of(&letter), Paper::Letter);
        assert_eq!(orientation_of(&letter), Orientation::Landscape);
        assert_eq!(letter.margin_left, a4.margin_left, "the margins stay");
        assert_eq!(with_paper(a4, Paper::Other), None);
    }

    /// The page's context menu lists cut, copy and paste first. Then come
    /// commands the text and actions sections show (`CHROME-182`,
    /// `CHROME-209`). They are bold, italic and the link, then the comment
    /// and clearing the formatting (`CHROME-179`, `CHROME-214`).
    #[test]
    fn the_page_menu_opens_on_the_clipboard_then_reaches_the_panel() {
        assert_eq!(
            commands::CONTEXT_MENU,
            [
                commands::CUT,
                commands::COPY,
                commands::PASTE,
                commands::BOLD,
                commands::ITALIC,
                commands::LINK,
                commands::COMMENT_SELECTION,
                commands::CLEAR_FORMATTING,
            ]
        );
        assert_eq!(commands::MENU_GROUP_ENDS, [commands::PASTE, commands::LINK]);
        let menu: Vec<Reach> = commands::CONTEXT_MENU
            .into_iter()
            .map(Reach::Command)
            .collect();
        assert_eq!(
            ambre_commands::menu_defects(&menu, commands::COMMANDS, PROPERTIES),
            vec![]
        );
        for id in commands::CONTEXT_MENU {
            assert!(
                commands::MENU_CLIPBOARD.contains(&id)
                    || TEXT_COMMANDS.contains(&id)
                    || ACTION_COMMANDS.contains(&id),
                "{id:?} is a control of the text or actions section"
            );
        }
    }

    /// Cut, copy and paste live in the context menu (`CHROME-178`). Every
    /// formatting command of the page reaches the text section
    /// (`CHROME-166`). The format bar shows the declared list (`CHROME-150`).
    #[test]
    fn the_clipboard_homes_in_the_menu_and_the_panel_holds_every_formatting_command() {
        use ambre_commands::{Home, shared};
        for id in [shared::CUT, shared::COPY, shared::PASTE] {
            let command = ambre_commands::find(commands::COMMANDS, id).expect("declared");
            assert_eq!(command.home, Home::ContextMenu, "{id:?}");
        }
        for command in commands::COMMANDS
            .iter()
            .filter(|c| c.category.as_str() == "format")
        {
            assert!(
                TEXT_COMMANDS.contains(&command.id) || ACTION_COMMANDS.contains(&command.id),
                "{:?} is in the panel",
                command.id
            );
        }
        let bar: Vec<Reach> = commands::BAR_MARKS
            .iter()
            .map(|(id, _)| Reach::Command(*id))
            .chain([
                Reach::Command(commands::LINK),
                Reach::Property(KIND),
                Reach::Command(commands::COMMENT_SELECTION),
            ])
            .collect();
        assert_eq!(bar, PanelKind::Text.bar());
    }
}
