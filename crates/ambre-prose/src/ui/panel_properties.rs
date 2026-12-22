//! The properties the context panel of the page edits, each with its title
//! (`ambre-spec-shell.md` section 2, `features/ambre-spec-prose-toolbar.md`).

use ambre_commands::Property;
use ambre_core::{Properties, StaticKey};

use crate::ui::panel_table::TABLE_PROPERTIES;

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
    let all = PROPERTIES.iter().chain(TABLE_PROPERTIES);
    all.into_iter().find(|p| p.id == id).unwrap_or(&UNNAMED)
}
