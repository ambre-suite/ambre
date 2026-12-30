//! The state of the walk: the reader, the styles it resolved and the scopes
//! of the changes and the runs it is inside.

use std::collections::BTreeMap;

use ambre_core::{
    Flag as _, FontSize, PrintLength, Pt, Rgb, Slant, Strikethrough, Underline, Weight,
};
use ambre_docx::model::{
    Alignment, BreakKind, Comment, CommentMarker, LinkTarget, ListInstance, ListKind, Note,
    Revision, RevisionMarker, Run, RunFormat, VerticalPosition, WordDate, WordId,
};
use ambre_docx::report::WordReport;

use crate::read::parts::Built;
use crate::read::points;
use crate::read::values::{hex_color, is_bold, position};
use crate::xml::{Element, Ns};

/// A style family of ODF: a name is unique within its family alone.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Family {
    Paragraph,
    Text,
    Table,
    TableColumn,
    TableCell,
    TableRow,
    Graphic,
    Other,
}

impl Family {
    pub(super) fn of(name: Option<&str>) -> Self {
        match name {
            Some("paragraph") => Self::Paragraph,
            Some("text") => Self::Text,
            Some("table") => Self::Table,
            Some("table-column") => Self::TableColumn,
            Some("table-cell") => Self::TableCell,
            Some("table-row") => Self::TableRow,
            Some("graphic") => Self::Graphic,
            _ => Self::Other,
        }
    }
}

/// The `style:horizontal-pos` a graphic style declares.
#[derive(Clone, Copy)]
pub(super) enum FramePlace {
    /// The frame stands on a side of its area, or in the middle.
    Side(Alignment),
    /// A distance, or the side of a facing page: no side, which hides the
    /// parent's.
    Elsewhere,
}

impl FramePlace {
    pub(super) fn read(value: &str) -> Self {
        crate::read::values::alignment(value).map_or(Self::Elsewhere, Self::Side)
    }

    pub(super) const fn side(self) -> Option<Alignment> {
        match self {
            Self::Side(side) => Some(side),
            Self::Elsewhere => None,
        }
    }
}

/// The `style:drop-cap` a style declares
/// (`features/ambre-spec-prose-drop-caps.md section 3`).
#[derive(Clone)]
pub(super) enum DeclaredDropCap {
    /// A drop cap of one line or no letter, which draws none and hides the
    /// parent's.
    Off,
    /// A drop cap the model holds as the file declares it.
    Exact(ambre_docx::model::DropCap),
    /// A drop cap held to the range of the model: more than five lines, a
    /// distance past an inch, or more than one letter. The report names it
    /// approximated.
    Held(ambre_docx::model::DropCap),
}

/// One style, as the reader resolves it.
#[derive(Default)]
pub(super) struct StyleDef {
    /// Where the frame of a graphic style stands across its area.
    pub(super) place: Option<FramePlace>,
    /// How a graphic style lets the text run around its frame.
    pub(super) floating: crate::read::floating::Floating,
    /// The display name, decoded and in lower case: the role a named style
    /// gives.
    pub(super) name: String,
    pub(super) parent: Option<String>,
    /// The style of the paragraph after one of this style:
    /// `style:next-style-name`.
    pub(super) next: Option<String>,
    /// Whether the style sits among the automatic styles: a paragraph's own
    /// format, not a style the user named.
    pub(super) automatic: bool,
    pub(super) outline: Option<u8>,
    pub(super) align: Option<Alignment>,
    /// The tab stops the style declares, `None` when it declares none and
    /// takes its parent's.
    pub(super) tabs: Option<Vec<ambre_docx::model::TabStop>>,
    /// The drop cap the style declares, `None` when it declares none and
    /// takes its parent's.
    pub(super) drop_cap: Option<DeclaredDropCap>,
    pub(super) list_style: Option<String>,
    pub(super) break_before: Option<BreakKind>,
    pub(super) break_after: Option<BreakKind>,
    /// The master page a paragraph or a table of the style starts.
    pub(super) opening: crate::read::masters::Opening,
    pub(super) run: RunProps,
    pub(super) column_width: Option<PrintLength<Pt>>,
    /// The share of a column whose style gives no width: `style:rel-column-width`.
    pub(super) column_share: Option<f32>,
    /// The width of a table style: `style:width`.
    pub(super) table_width: Option<PrintLength<Pt>>,
    /// Where a table of the style sits: `table:align`.
    pub(super) table_place: Option<ambre_docx::model::TablePlace>,
    /// The height a row of the style keeps at least: `style:min-row-height`.
    pub(super) row_height: Option<PrintLength<Pt>>,
    pub(super) fill: Option<Rgb>,
    /// Whether a cell of the style draws a border, or `None` when the
    /// style names none.
    pub(super) rules: Option<ambre_docx::model::TableRules>,
    /// The edges a cell of the style names: top, left, bottom, right.
    pub(super) edges: [crate::read::borders::NamedEdge; 4],
    /// The display name as the file spells it, decoded.
    pub(super) spelled: String,
    /// The paragraph fields a named style carries into the model.
    pub(super) format: ambre_docx::model::ParagraphFormat,
}

/// The format of a run as one style sets it. `None` leaves the style below
/// in force.
#[derive(Clone, Default)]
pub(super) struct RunProps {
    bold: Option<Weight>,
    italic: Option<Slant>,
    underline: Option<Underline>,
    strike: Option<Strikethrough>,
    position: Option<VerticalPosition>,
    size: Option<FontSize>,
    color: Option<Rgb>,
    fill: Option<Rgb>,
    font: Option<String>,
    pub(super) small_caps: Option<bool>,
    pub(super) caps: Option<bool>,
    pub(super) hidden: Option<bool>,
    pub(super) double_strike: Option<bool>,
}

impl RunProps {
    pub(super) fn read(properties: &Element) -> Self {
        let fo = |name: &str| properties.attr(Ns::Fo, name);
        let style = |name: &str| properties.attr(Ns::Style, name);
        let line = |name: &str| style(name).map(|value| value != "none");
        let through = line("text-line-through-style")
            .or_else(|| style("text-line-through-type").map(|value| value != "none"));
        Self {
            bold: fo("font-weight").map(|w| Weight::from_bool(is_bold(w))),
            italic: fo("font-style").map(|s| Slant::from_bool(s != "normal")),
            underline: line("text-underline-style").map(Underline::from_bool),
            strike: through.map(Strikethrough::from_bool),
            double_strike: style("text-line-through-type").map(|value| value == "double"),
            position: style("text-position").map(position),
            size: fo("font-size")
                .and_then(points)
                .and_then(|pt| FontSize::new(pt.get())),
            color: fo("color").and_then(hex_color),
            fill: fo("background-color").and_then(hex_color),
            font: style("font-name")
                .or_else(|| fo("font-family"))
                .map(|name| name.trim_matches(['\'', '"']).to_owned())
                .filter(|name| !name.is_empty()),
            small_caps: fo("font-variant").map(|v| v == "small-caps"),
            caps: fo("text-transform").map(|v| v == "uppercase"),
            hidden: properties.attr(Ns::Text, "display").map(|v| v == "none"),
        }
    }

    pub(super) fn overlay(&mut self, top: &Self) {
        self.bold = top.bold.or(self.bold);
        self.italic = top.italic.or(self.italic);
        self.underline = top.underline.or(self.underline);
        self.strike = top.strike.or(self.strike);
        self.position = top.position.or(self.position);
        self.size = top.size.or(self.size);
        self.color = top.color.or(self.color);
        self.fill = top.fill.or(self.fill);
        self.small_caps = top.small_caps.or(self.small_caps);
        self.caps = top.caps.or(self.caps);
        self.hidden = top.hidden.or(self.hidden);
        self.double_strike = top.double_strike.or(self.double_strike);
        if top.font.is_some() {
            self.font.clone_from(&top.font);
        }
    }

    pub(super) fn format(&self) -> RunFormat {
        RunFormat {
            bold: self.bold,
            italic: self.italic,
            underline: self.underline,
            strike: self.strike,
            casing: ambre_core::Casing::from_bool(self.caps == Some(true)),
            position: self.position.unwrap_or_default(),
            size: self.size,
            color: self.color,
            fill: self.fill,
            font: self.font.clone(),
        }
    }
}

/// One level of a list style: what its paragraphs show before their text.
#[derive(Clone, Copy)]
pub(super) struct ListLevel {
    /// `None` for a level that shows nothing, which makes no list.
    pub(super) kind: Option<ListKind>,
    pub(super) exact: bool,
    /// The text around the number, or the bullet: `None` for the plain
    /// marker, a number and a full stop or a round bullet.
    pub(super) marker: Option<ambre_docx::model::MarkerText>,
    /// The indents of the level's label alignment.
    pub(super) indent_left: Option<PrintLength<Pt>>,
    pub(super) indent_first: Option<PrintLength<Pt>>,
}

/// A tracked change of `text:tracked-changes`.
pub(super) struct Change {
    pub(super) kind: ChangeKind,
    pub(super) id: WordId<RevisionMarker>,
    pub(super) author: String,
    pub(super) date: Option<WordDate>,
    /// The paragraphs a deletion removed. The walk takes them at the first
    /// mark that names the delpub(super) etion.
    pub(super) removed: Vec<Element>,
    /// Whether a mark already named the deletion. A second mark expands
    /// nothing. So a deletion that names itself ends, and a region is
    /// copied once whatever the count of its marks (`W300`, `Wpub(super) 301`).
    pub(super) expansion: Expansion,
}

/// Whether the walk expanded a deletion yet.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Expansion {
    Pending,
    Done,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ChangeKind {
    Insertion,
    Deletion,
    Format,
}

/// Where the walk stands in the nesting of lists.
#[derive(Clone, Default)]
pub(super) struct Scope {
    /// The list style in force and the nesting depth, 1 inside a list.
    pub(super) list: Option<(Option<String>, u8, WordId<ListInstance>)>,
}

#[derive(Default)]
pub(super) struct Reader {
    pub(super) report: WordReport,
    /// The width of the text of the page, which a floating picture placed by
    /// a distance is read against.
    pub(super) column: Option<PrintLength<Pt>>,
    /// The sections met in the body, `None` out of it: a cell, a note and a
    /// band open none.
    pub(super) body: Option<crate::read::masters::BodyWalk>,
    /// The line spacing of the paragraph default style, which every
    /// paragraph that sets none takes (`ambre-spec-prose-import-export.md section 3`).
    pub(super) default_line: Option<ambre_docx::model::LineSpacing>,
    pub(super) styles: BTreeMap<(Family, String), StyleDef>,
    pub(super) lists: BTreeMap<String, Vec<ListLevel>>,
    pub(super) changes: BTreeMap<String, Change>,
    /// The tracked insertion the walk stands inside, between its start and
    /// its end marks. It may span paragraphs.
    pub(super) insertion: Option<Revision>,
    pub(super) comment_ids: BTreeMap<String, WordId<CommentMarker>>,
    pub(super) comments: Vec<Comment>,
    pub(super) footnotes: Vec<Note>,
    pub(super) endnotes: Vec<Note>,
    pub(super) next_list: u32,
    pub(super) last_list: Option<WordId<ListInstance>>,
    /// The list each `xml:id` names, for a list that continues it.
    pub(super) list_ids: BTreeMap<String, WordId<ListInstance>>,
    pub(super) built: Built,
    /// The named styles a paragraph or a span of the text names, by family.
    pub(super) used: std::collections::BTreeSet<(Family, String)>,
    /// The named styles the writer gives a text with none of its own, as
    /// this file defines them: they read as no style.
    pub(super) own: std::collections::BTreeSet<(Family, String)>,
    /// The families whose styles the story being read does not keep. The
    /// form holds the runs of a note, the text of a comment and no band. A
    /// style named there alone so stays out of the list.
    pub(super) unlisted: std::collections::BTreeSet<Family>,
}

/// The vertical merges a table holds open: by grid column, the rows the
/// merge still covers and the columns it spans.
#[derive(Default)]
pub(super) struct Grid {
    pub(super) below: BTreeMap<usize, (u32, u32)>,
    /// Drawn once a cell met so far draws a border.
    pub(super) rules: Option<ambre_docx::model::TableRules>,
    /// The share of each column of no width, in the order of the columns.
    pub(super) shares: Vec<Option<f32>>,
}

/// The state of the walk through one paragraph.
pub(super) struct InlineState {
    pub(super) format: RunProps,
    /// The link the walk stands in, and its runs so far.
    pub(super) link: Option<(LinkTarget, Vec<Run>)>,
    /// Whether the last character met was white space. ODF collapses a run
    /// of it into one space, and drops it at the start of a paragraph.
    pub(super) space: bool,
    /// The named text style the walk stands in.
    pub(super) style: Option<String>,
}

impl InlineState {
    pub(super) fn collapse(&mut self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for ch in text.chars() {
            if matches!(ch, ' ' | '\t' | '\n' | '\r') {
                if !self.space {
                    out.push(' ');
                    self.space = true;
                }
            } else {
                out.push(ch);
                self.space = false;
            }
        }
        out
    }
}
