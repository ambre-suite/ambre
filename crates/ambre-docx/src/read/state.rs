//! The state of the walk: the reader, the fields it is inside, and the run
//! properties and styles it resolves.

use std::collections::{BTreeMap, BTreeSet};

use ambre_core::{Flag as _, FontSize, Rgb, Slant, Strikethrough, Underline, Weight};

use crate::model::{
    Alignment, CommentMarker, Inline, ListKind, Revision, RunFormat, VerticalPosition, WordId,
};
use crate::read::values::{hex_color, highlight, on_off};
use crate::report::WordReport;
use crate::xml::{Element, Ns};

/// Where a reader stands in a computed field.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FieldPhase {
    /// Between the field's start and its separator: the instruction.
    Instruction,
    /// Between the separator and the end: the result the field last showed.
    Result,
}

/// How many open fields keep their instruction: deeper ones are read as
/// fields the model does not hold.
const MAX_NAMED_FIELDS: usize = 16;
/// How long an instruction is read: the field's name is its first word.
const MAX_INSTRUCTION: ambre_core::Count<ambre_core::Octets> = ambre_core::Count::new(256);

/// An open field the reader keeps the instruction of.
#[derive(Default)]
struct OpenField {
    /// The instruction, as far as it is read.
    instruction: String,
    /// The field the model holds that the instruction names, once it ends.
    kind: Option<crate::model::FieldKind>,
    /// The value the field showed, as far as it is read.
    shown: String,
}

/// The fields open in an instruction, counted.
enum InstructionFields {}

impl ambre_core::NarrowCount for InstructionFields {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("InstructionFieldCount");
}

/// The open fields, the innermost last, and how many of them stand in
/// their instruction. A run asks the count, so a file of fields opened and
/// never ended costs no scan of the stack per run (`W305`).
#[derive(Default)]
pub(super) struct Fields {
    stack: Vec<FieldPhase>,
    instructions: ambre_core::Count<InstructionFields>,
    /// The instruction of each open field, as far as it is read, and the
    /// field the model holds it names once its instruction ends.
    named: Vec<OpenField>,
}

impl Fields {
    pub(super) fn begin(&mut self) {
        self.stack.push(FieldPhase::Instruction);
        self.instructions = self.instructions.incremented();
        // The instruction of a field nested past the bound is not read.
        if self.named.len() < MAX_NAMED_FIELDS {
            self.named.push(OpenField::default());
        }
    }

    /// Add to the instruction of the innermost open field.
    pub(super) fn instruction(&mut self, text: &str) {
        if self.named.len() == self.stack.len()
            && let Some(field) = self.named.last_mut()
            && ambre_core::Count::<ambre_core::Octets>::of(field.instruction.len())
                < MAX_INSTRUCTION
        {
            field.instruction.push_str(text);
        }
    }

    pub(super) fn separate(&mut self) {
        if let Some(top) = self.stack.last_mut()
            && *top == FieldPhase::Instruction
        {
            *top = FieldPhase::Result;
            self.instructions = self.instructions.minus(ambre_core::Count::new(1));
            if self.named.len() == self.stack.len()
                && let Some(field) = self.named.last_mut()
            {
                field.kind = crate::model::FieldKind::of_instruction(&field.instruction);
            }
        }
    }

    /// Close the innermost field. Answers the field the model holds it
    /// names, which stands where its result stood (`ambre-spec-prose-import-export.md section 3`).
    pub(super) fn end(&mut self) -> Option<(crate::model::FieldKind, String)> {
        let named = if self.named.len() == self.stack.len() {
            self.named.pop()
        } else {
            None
        };
        let phase = self.stack.pop();
        if phase == Some(FieldPhase::Instruction) {
            self.instructions = self.instructions.minus(ambre_core::Count::new(1));
        }
        let field = named?;
        let kind = match phase {
            Some(FieldPhase::Instruction) => {
                crate::model::FieldKind::of_instruction(&field.instruction)
            }
            Some(FieldPhase::Result) => field.kind,
            None => None,
        };
        kind.map(|kind| (kind, field.shown))
    }

    /// Add to the value the innermost held field showed.
    pub(super) fn shown(&mut self, text: &str) {
        if let Some(field) = self
            .named
            .iter_mut()
            .rev()
            .find(|field| field.kind.is_some())
            && ambre_core::Count::<ambre_core::Octets>::of(field.shown.len()) < MAX_INSTRUCTION
        {
            field.shown.push_str(text);
        }
    }

    pub(super) fn clear(&mut self) {
        self.stack.clear();
        self.named.clear();
        self.instructions = ambre_core::Count::ZERO;
    }

    /// Whether the walk stands in the result of a field the model holds:
    /// its text is the value it showed last, which the field replaces.
    pub(super) fn in_held_result(&self) -> bool {
        self.named.iter().any(|field| field.kind.is_some())
    }

    /// Whether the walk stands in the instruction of an open field.
    pub(super) fn in_instruction(&self) -> bool {
        !self.instructions.is_zero()
    }
}

pub(super) struct Reader {
    pub(super) report: WordReport,
    pub(super) styles: BTreeMap<String, StyleDef>,
    /// The ids of the styles the writer gives a document with none of its
    /// own, as this file defines them. A paragraph or a run that names one
    /// names no style of the file: its role carries it.
    pub(super) own: BTreeSet<String>,
    pub(super) numbering: BTreeMap<String, [Option<ListLevel>; 9]>,
    /// The comments whose anchor has started, so a reference with no anchor
    /// reads as an anchor on its own position.
    pub(super) comments_started: BTreeSet<WordId<CommentMarker>>,
    /// The open fields, the innermost last. A field may span paragraphs.
    pub(super) fields: Fields,
    /// Comment starts met between blocks, for the next paragraph.
    pub(super) pending_starts: Vec<Inline>,
    /// The width of the text of the page, which a floating picture placed by
    /// a distance is read against.
    pub(super) column: Option<ambre_core::PrintLength<ambre_core::Pt>>,
    /// The same width for each section still to read, the next one last.
    pub(super) columns: Vec<Option<ambre_core::PrintLength<ambre_core::Pt>>>,
    /// The section breaks met so far, `None` out of the body.
    pub(super) ends: Option<Vec<crate::read::sections::SectionEnd>>,
}

/// One level of a list definition, and whether the model carries its
/// numbering format.
#[derive(Clone, Copy)]
pub(super) struct ListLevel {
    /// What the level shows, or `None` for a level that shows nothing, as
    /// the outline numbering LibreOffice gives its headings.
    pub(super) kind: Option<ListKind>,
    pub(super) exact: Exactness,
    /// The text the level draws, `None` for the plain one.
    pub(super) marker: Option<crate::model::MarkerText>,
    /// The indents the level sets, which a paragraph of no indent of its
    /// own takes.
    pub(super) indent_left: Option<ambre_core::PrintLength<ambre_core::Pt>>,
    pub(super) indent_first: Option<ambre_core::PrintLength<ambre_core::Pt>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Exactness {
    Exact,
    Approximated,
}

/// The revision the runs under a container belong to.
pub(super) struct InlineState {
    pub(super) revision: Option<Revision>,
}

/// The run properties one style or one run sets: a property it leaves
/// unset lets the level beneath show.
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
    /// The run effects the model has no form for: the reader names each in
    /// its report rather than drop it in silence.
    pub(super) small_caps: Option<bool>,
    pub(super) caps: Option<bool>,
    pub(super) vanish: Option<bool>,
    pub(super) double_strike: Option<bool>,
}

impl RunProps {
    pub(super) fn read(properties: &Element) -> Self {
        let toggle = |name: &str| {
            properties
                .child(Ns::W, name)
                .map(|e| on_off(e.w_attr("val")))
        };
        let highlight_fill = properties
            .child(Ns::W, "highlight")
            .and_then(|h| h.w_attr("val"))
            .and_then(highlight);
        let shading_fill = properties
            .child(Ns::W, "shd")
            .and_then(|s| s.w_attr("fill"))
            .and_then(hex_color);
        Self {
            bold: toggle("b").map(Weight::from_bool),
            italic: toggle("i").map(Slant::from_bool),
            underline: properties
                .child(Ns::W, "u")
                .map(|u| Underline::from_bool(u.w_attr("val") != Some("none"))),
            small_caps: toggle("smallCaps"),
            caps: toggle("caps"),
            vanish: toggle("vanish"),
            double_strike: toggle("dstrike"),
            strike: match (toggle("strike"), toggle("dstrike")) {
                (None, None) => None,
                (a, b) => Some(Strikethrough::from_bool(
                    a.unwrap_or(false) || b.unwrap_or(false),
                )),
            },
            position: properties
                .child(Ns::W, "vertAlign")
                .and_then(|v| v.w_attr("val"))
                .map(|v| match v {
                    "superscript" => VerticalPosition::Superscript,
                    "subscript" => VerticalPosition::Subscript,
                    _ => VerticalPosition::Baseline,
                }),
            size: properties
                .child(Ns::W, "sz")
                .and_then(|s| s.w_attr("val"))
                .and_then(|v| v.parse::<u16>().ok())
                .and_then(|half_points| FontSize::new(f32::from(half_points) / 2.0)),
            color: properties
                .child(Ns::W, "color")
                .and_then(|c| c.w_attr("val"))
                .and_then(hex_color),
            fill: highlight_fill.or(shading_fill),
            font: properties
                .child(Ns::W, "rFonts")
                .and_then(|f| f.w_attr("ascii").or_else(|| f.w_attr("hAnsi")))
                .filter(|name| !name.is_empty())
                .map(str::to_owned),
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
        self.vanish = top.vanish.or(self.vanish);
        self.double_strike = top.double_strike.or(self.double_strike);
        if top.font.is_some() {
            self.font.clone_from(&top.font);
        }
    }

    pub(super) fn into_format(self) -> RunFormat {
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
            font: self.font,
        }
    }
}

/// One style of `styles.xml`, as the reader resolves it.
pub(super) struct StyleDef {
    /// The name, in lower case.
    pub(super) name: String,
    /// The name as the file spells it.
    pub(super) spelled: String,
    /// A paragraph or a character style, or `None` for a table or a
    /// numbering style.
    pub(super) kind: Option<crate::model::WordStyleKind>,
    /// The `w:link` of the style: the style of the other kind it pairs with.
    pub(super) linked: Option<String>,
    /// The paragraph properties the style itself sets.
    pub(super) paragraph: crate::model::ParagraphFormat,
    pub(super) based_on: Option<String>,
    /// The `w:next` of the style: the style of the paragraph after it.
    pub(super) next: Option<String>,
    /// The outline level, 0 for a first-level heading.
    pub(super) outline: Option<u8>,
    /// The `numId` and the `ilvl` the style gives its paragraphs.
    pub(super) numbering: Option<(Option<String>, Option<String>)>,
    pub(super) align: Option<Alignment>,
    /// The `w:tabs` entries of the style's paragraph properties.
    pub(super) tabs: Vec<crate::read::tabs::TabEntry>,
    pub(super) run: RunProps,
    /// A character style that draws a structure the model already holds: a
    /// link, a note call, a comment mark. Its look stays off the run.
    pub(super) structural: bool,
    /// What a table style draws, flattened to the cells it reaches.
    pub(super) table: crate::read::table_look::TableLook,
}
