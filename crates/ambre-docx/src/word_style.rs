//! The named styles of `styles.xml`: what each formats, and the paragraph
//! and run formats a style or the document defaults set.

use std::fmt;

use ambre_core::{PrintLength, Pt, Redacted};
use serde::{Deserialize, Serialize};

use crate::model::{Alignment, RunFormat};

/// What a style of `styles.xml` formats.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WordStyleKind {
    /// A paragraph style: `w:type="paragraph"`.
    #[default]
    Paragraph,
    /// A character style: `w:type="character"`.
    Character,
}

ambre_core::define_flag! {
    /// Whether a paragraph keeps on the page of the next one.
    pub enum KeepNext {
        /// It may sit apart from the next.
        Apart,
        /// It stays with the next.
        WithNext,
    }
    /// Whether a paragraph keeps its lines on one page.
    pub enum KeepLines {
        /// Its lines may break across pages.
        Split,
        /// Its lines stay together.
        Together,
    }
    /// Whether a break may leave one line of a paragraph alone on a page:
    /// `w:widowControl`, on where no level of the file sets it.
    pub enum WidowControl {
        /// A break may leave one line alone.
        Off,
        /// A break leaves at least two lines on each side.
        On,
    }
    /// Whether a paragraph adds no space toward a neighbour of its own style:
    /// `w:contextualSpacing`.
    pub enum ContextualSpacing {
        /// Its spaces stand between any two paragraphs.
        Off,
        /// Its space toward a neighbour of its style is left out.
        On,
    }
}

/// The paragraph properties a style or the document defaults set: each one
/// set, or left to the style below.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ParagraphFormat {
    pub align: Option<Alignment>,
    pub indent_left: Option<PrintLength<Pt>>,
    pub indent_right: Option<PrintLength<Pt>>,
    /// The first-line indent: negative for a hanging indent.
    pub indent_first: Option<PrintLength<Pt>>,
    pub space_before: Option<PrintLength<Pt>>,
    pub space_after: Option<PrintLength<Pt>>,
    pub keep_next: Option<KeepNext>,
    pub keep_lines: Option<KeepLines>,
    pub widow_control: Option<WidowControl>,
    pub contextual: Option<ContextualSpacing>,
    /// The spacing of the lines, as `w:spacing` sets it.
    pub line: Option<LineSpacing>,
}

/// How a paragraph spaces its lines (`w:spacing`, `w:line` and
/// `w:lineRule`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum LineSpacing {
    /// A share of a single line. Word counts 240 to the line, so a single
    /// line reads 12 pt here and a line and a half 18 pt.
    Auto(PrintLength<Pt>),
    /// An exact height.
    Exact(PrintLength<Pt>),
    /// A floor on the height.
    AtLeast(PrintLength<Pt>),
}

/// One paragraph or character style of `styles.xml`.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WordStyle {
    /// The `w:styleId` a paragraph or a run names.
    pub id: String,
    /// The name the file gives it, as it spells it.
    pub name: String,
    pub kind: WordStyleKind,
    /// The `w:styleId` of the style this one is based on.
    pub based_on: Option<String>,
    /// The `w:styleId` of the style of the other kind this one is linked to.
    pub linked: Option<String>,
    /// The `w:styleId` of the style the paragraph after this one takes:
    /// `w:next`.
    pub next: Option<String>,
    /// What the first level of the numbering the style gives its paragraphs
    /// shows: `w:numPr` in the `w:pPr` of the style. `None` for a style that
    /// numbers nothing.
    pub numbering: Option<crate::model::ListKind>,
    pub paragraph: ParagraphFormat,
    /// The run format the style sets, its parents left out.
    pub run: RunFormat,
}

impl fmt::Debug for WordStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WordStyle")
            .field("id", &Redacted::new(&self.id))
            .field("name", &Redacted::new(&self.name))
            .field("kind", &self.kind)
            .field("based_on", &self.based_on.as_ref().map(Redacted::new))
            .field("linked", &self.linked.as_ref().map(Redacted::new))
            .field("next", &self.next.as_ref().map(Redacted::new))
            .field("numbering", &self.numbering)
            .field("paragraph", &self.paragraph)
            .field("run", &self.run)
            .finish()
    }
}
