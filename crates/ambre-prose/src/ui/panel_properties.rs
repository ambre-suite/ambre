//! The properties the context panel of the page edits, each with its title
//! (`ambre-spec-shell.md` section 2, `features/ambre-spec-prose-toolbar.md`).

use ambre_commands::{Property, words};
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
/// The height of a line, in points, while the spacing is a fixed height
/// (`PROSE-UI-718`).
pub const LINE_HEIGHT: StaticKey<Properties> = StaticKey::new("prose.paragraph.line_height");
/// The left indent of the paragraphs of the selection.
pub const INDENT_LEFT: StaticKey<Properties> = StaticKey::new("prose.paragraph.indent_left");
/// The first-line indent of the paragraphs of the selection.
pub const INDENT_FIRST: StaticKey<Properties> = StaticKey::new("prose.paragraph.indent_first");
/// The space above the paragraphs of the selection.
pub const SPACE_BEFORE: StaticKey<Properties> = StaticKey::new("prose.paragraph.space_before");
/// The space under the paragraphs of the selection.
pub const SPACE_AFTER: StaticKey<Properties> = StaticKey::new("prose.paragraph.space_after");
/// Whether the paragraphs of the selection stay on the page of the next one
/// (`PROSE-UI-720`).
pub const KEEP_NEXT: StaticKey<Properties> = StaticKey::new("prose.paragraph.keep_next");
/// Whether every line of a paragraph of the selection stays on one page
/// (`PROSE-UI-720`).
pub const KEEP_LINES: StaticKey<Properties> = StaticKey::new("prose.paragraph.keep_lines");
/// Where a tab stop stands (`PROSE-UI-721`).
pub const STOP_AT: StaticKey<Properties> = StaticKey::new("prose.paragraph.stop_at");
/// The side of a tab stop the text stands on (`PROSE-UI-721`).
pub const STOP_ALIGN: StaticKey<Properties> = StaticKey::new("prose.paragraph.stop_align");
/// What fills the gap before a tab stop (`PROSE-UI-721`).
pub const STOP_LEADER: StaticKey<Properties> = StaticKey::new("prose.paragraph.stop_leader");
/// One more tab stop (`PROSE-UI-721`).
pub const STOP_ADD: StaticKey<Properties> = StaticKey::new("prose.paragraph.stop_add");
/// A tab stop taken away (`PROSE-UI-721`).
pub const STOP_REMOVE: StaticKey<Properties> = StaticKey::new("prose.paragraph.stop_remove");
/// Whether a break may leave one line of the paragraphs of the selection
/// alone on a page (`PROSE-UI-410`).
pub const LONE_LINES: StaticKey<Properties> = StaticKey::new("prose.paragraph.lone_lines");
/// Whether the paragraphs of the selection add no space toward a neighbour
/// of their style (`PROSE-UI-753`).
pub const SAME_STYLE_GAP: StaticKey<Properties> = StaticKey::new("prose.paragraph.same_style_gap");
/// The place of the drop cap of the paragraphs of the selection: none, in
/// the text or in the margin (`PROSE-UI-449`).
pub const DROP_CAP: StaticKey<Properties> = StaticKey::new("prose.paragraph.drop_cap");
/// How many lines the drop cap of the selection spans (`PROSE-UI-449`).
pub const DROP_CAP_LINES: StaticKey<Properties> = StaticKey::new("prose.paragraph.drop_cap_lines");
/// The font of the letter of the drop cap of the selection (`PROSE-UI-449`).
pub const DROP_CAP_FONT: StaticKey<Properties> = StaticKey::new("prose.paragraph.drop_cap_font");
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
/// Whether each page shows a header (`PROSE-UI-616`).
pub const HEADER_SHOWN: StaticKey<Properties> = StaticKey::new("prose.page.header");
/// Whether each page shows a footer.
pub const FOOTER_SHOWN: StaticKey<Properties> = StaticKey::new("prose.page.footer");
/// Whether the first page has bands of its own.
pub const FIRST_PAGE: StaticKey<Properties> = StaticKey::new("prose.page.first_page");
/// Whether a control of the page changes this section or the document
/// (`PROSE-UI-764`).
pub const SECTION_REACH: StaticKey<Properties> = StaticKey::new("prose.section.reach");
/// Whether a section repeats the bands of the one before (`PROSE-UI-765`).
pub const SECTION_BANDS: StaticKey<Properties> = StaticKey::new("prose.section.bands");
/// Whether the page numbers of a section continue (`PROSE-UI-766`).
pub const SECTION_NUMBERS: StaticKey<Properties> = StaticKey::new("prose.section.numbers");
/// The number of the first page of a section (`PROSE-UI-766`).
pub const SECTION_START: StaticKey<Properties> = StaticKey::new("prose.section.start");
/// A field in the band that holds the caret (`PROSE-UI-612`).
pub const BAND_FIELD: StaticKey<Properties> = StaticKey::new("prose.band.field");
/// How many levels of headings a table of contents lists (`PROSE-UI-582`).
pub const CONTENTS_DEPTH: StaticKey<Properties> = StaticKey::new("prose.contents.depth");
/// Whether a table of contents numbers its entries (`PROSE-UI-638`).
pub const CONTENTS_NUMBERS: StaticKey<Properties> = StaticKey::new("prose.contents.numbers");
/// The text that stands for a picture (`PROSE-UI-581`).
pub const PICTURE_ALT: StaticKey<Properties> = StaticKey::new("prose.picture.alt");
/// The caption under a picture (`PROSE-UI-642`).
pub const PICTURE_CAPTION: StaticKey<Properties> = StaticKey::new("prose.picture.caption");
/// Whether text runs beside a picture (`PROSE-UI-743`).
pub const PICTURE_BESIDE: StaticKey<Properties> = StaticKey::new("prose.picture.beside");
/// The distance between a picture and the text beside it.
pub const PICTURE_DISTANCE: StaticKey<Properties> = StaticKey::new("prose.picture.distance");

/// Describe one property per line: its id, its title function and its label.
macro_rules! properties {
    ($($title_fn:ident: $id:expr, $title:expr;)*) => {

        /// Every property the page's panel edits, described once.
        pub const PROPERTIES: &[Property] = &[
            $(Property { id: $id, title: $title, icon: None },)*
        ];
    };
}

properties! {
    PAPER: PAPER, words!("Paper");
    ORIENTATION: ORIENTATION, words!("Orientation");
    MARGIN_TOP: MARGIN_TOP, words!("Top margin");
    MARGIN_BOTTOM: MARGIN_BOTTOM, words!("Bottom margin");
    MARGIN_LEFT: MARGIN_LEFT, words!("Left margin");
    MARGIN_RIGHT: MARGIN_RIGHT, words!("Right margin");
    HEADER_SHOWN: HEADER_SHOWN, words!("Header");
    FOOTER_SHOWN: FOOTER_SHOWN, words!("Footer");
    FIRST_PAGE: FIRST_PAGE, words!("Different first page");
    SECTION_REACH: SECTION_REACH, words!("Applies to");
    SECTION_BANDS: SECTION_BANDS, words!("Same as the section before");
    SECTION_NUMBERS: SECTION_NUMBERS, words!("Page numbers");
    SECTION_START: SECTION_START, words!("First page number");
    BAND_FIELD: BAND_FIELD, words!("Field");
    CONTENTS_DEPTH: CONTENTS_DEPTH, words!("Levels");
    CONTENTS_NUMBERS: CONTENTS_NUMBERS, words!("Show numbers");
    CODE_LANGUAGE: super::code_block::CODE_LANGUAGE, words!(ctxt = "code", "Language");
    PICTURE_ALT: PICTURE_ALT, words!("Alternative text");
    PICTURE_CAPTION: PICTURE_CAPTION, words!("Caption");
    PICTURE_BESIDE: PICTURE_BESIDE, words!("Text around the picture");
    PICTURE_DISTANCE: PICTURE_DISTANCE, words!("Distance from the text");
    FONT: FONT, words!("Font");
    SIZE: SIZE, words!("Font size");
    SCRIPT: SCRIPT, words!("Position");
    COLOUR: COLOUR, words!("Text colour");
    HIGHLIGHT: HIGHLIGHT, words!("Highlight");
    ALIGN: ALIGN, words!("Alignment");
    LINE_SPACING: LINE_SPACING, words!("Line spacing");
    LINE_HEIGHT: LINE_HEIGHT, words!("Height of a line");
    INDENT_LEFT: INDENT_LEFT, words!("Left indent");
    INDENT_FIRST: INDENT_FIRST, words!("First-line indent");
    SPACE_BEFORE: SPACE_BEFORE, words!("Space before");
    SPACE_AFTER: SPACE_AFTER, words!("Space after");
    KEEP_NEXT: KEEP_NEXT, words!("Keep with the next paragraph");
    KEEP_LINES: KEEP_LINES, words!("Keep the lines together");
    LONE_LINES: LONE_LINES, words!("Avoid lone lines");
    SAME_STYLE_GAP: SAME_STYLE_GAP, words!("No space between paragraphs of the same style");
    STOP_AT: STOP_AT, words!("Position of the tab stop");
    STOP_ALIGN: STOP_ALIGN, words!("Alignment of the tab stop");
    STOP_LEADER: STOP_LEADER, words!("Leader of the tab stop");
    STOP_ADD: STOP_ADD, words!("Add a tab stop");
    STOP_REMOVE: STOP_REMOVE, words!("Remove the tab stop");
    DROP_CAP: DROP_CAP, words!("Drop cap");
    DROP_CAP_LINES: DROP_CAP_LINES, words!("Drop cap lines");
    DROP_CAP_FONT: DROP_CAP_FONT, words!("Drop cap font");
    INDENT_OUT: INDENT_OUT, words!("Decrease indent");
    INDENT_IN: INDENT_IN, words!("Increase indent");
    KIND: KIND, words!("Paragraph style");
    BODY_FONT: BODY_FONT, words!("Body font");
    HEADING_FONT: HEADING_FONT, words!("Heading font");
}

/// The title of a property no table describes.
const UNNAMED_TITLE: ambre_commands::TitleWords = words!("Property");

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
    let all = PROPERTIES
        .iter()
        .chain(TABLE_PROPERTIES)
        .chain(crate::ui::style_list::STYLE_PROPERTIES.iter());
    all.into_iter().find(|p| p.id == id).unwrap_or(&UNNAMED)
}
