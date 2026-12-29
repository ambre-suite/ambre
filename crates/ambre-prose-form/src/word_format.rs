//! The format a Word paragraph carries into the form
//! (`4-Prose/features/ambre-spec-prose-import-export.md section 3`).
//!
//! A paragraph inherits its format from its style chain. The reader keeps
//! only what the paragraph sets on its own, and a note keeps it all. An
//! empty paragraph takes the line height Word gives its mark.

use std::collections::BTreeMap;

use ambre_docx::model::Paragraph;

use crate::IrRun;
use crate::word_read::Reader;

impl Reader<'_> {
    /// The paragraph's own format. A paragraph of no style and no line
    /// spacing of its own takes the document's when Prose does not keep it.
    pub(super) fn word_lines(&self, paragraph: &Paragraph) -> ambre_docx::model::ParagraphFormat {
        // The alignment is the paragraph's own field in the model; the form
        // carries it with the rest of the format.
        // A field its style gives already is no format of the paragraph's.
        // A file that spells its style out reads as one that leaves it
        // implicit. An alignment no style gives is the start.
        let inherited = paragraph
            .style
            .as_ref()
            .and_then(|style| self.style_formats.get(style.as_str()))
            .copied()
            .unwrap_or_default();
        fn own<T: PartialEq>(field: Option<T>, inherited: Option<T>) -> Option<T> {
            field.filter(|value| Some(value) != inherited.as_ref())
        }
        let own_format = paragraph.format;
        let zero = ambre_core::PrintLength::<ambre_core::Pt>::ZERO;
        let mut format = ambre_docx::model::ParagraphFormat {
            align: own(
                paragraph.align,
                Some(
                    inherited
                        .align
                        .unwrap_or(ambre_docx::model::Alignment::Start),
                ),
            ),
            // An indent no style gives is none: an own indent of zero sets
            // nothing.
            indent_left: own(own_format.indent_left, inherited.indent_left.or(Some(zero))),
            indent_right: own(
                own_format.indent_right,
                inherited.indent_right.or(Some(zero)),
            ),
            indent_first: own(
                own_format.indent_first,
                inherited.indent_first.or(Some(zero)),
            ),
            space_before: own(own_format.space_before, inherited.space_before),
            space_after: own(own_format.space_after, inherited.space_after),
            keep_next: own(own_format.keep_next, inherited.keep_next),
            keep_lines: own(own_format.keep_lines, inherited.keep_lines),
            // Widow control is on where no level of the file sets it.
            widow_control: own(
                own_format.widow_control,
                Some(
                    inherited
                        .widow_control
                        .unwrap_or(ambre_docx::model::WidowControl::On),
                ),
            ),
            // A paragraph keeps its spaces where no level of the file says.
            contextual: own(
                own_format.contextual,
                Some(inherited.contextual.unwrap_or_default()),
            ),
            line: own(own_format.line, inherited.line),
        };
        // Prose keeps a document line spacing that is a multiple of the
        // line (`PROSE-IO-170`). It keeps an exact or a least height on the
        // paragraph alone.
        if format.line.is_none()
            && paragraph.style.is_none()
            && !matches!(
                self.default_line,
                Some(ambre_docx::model::LineSpacing::Auto(_))
            )
        {
            format.line = self.default_line;
        }
        format
    }

    /// The whole format of a note's paragraph: its own fields over its
    /// style's, over the document's. No named style of the document carries
    /// a note, so the note holds them all, as Word lays a note out
    /// (`PROSE-IO-169`).
    pub(super) fn note_format(&self, paragraph: &Paragraph) -> ambre_docx::model::ParagraphFormat {
        let style = paragraph
            .style
            .as_ref()
            .and_then(|style| self.style_formats.get(style.as_str()))
            .copied()
            .unwrap_or_default();
        let own = paragraph.format;
        ambre_docx::model::ParagraphFormat {
            align: paragraph.align.or(style.align),
            indent_left: own.indent_left.or(style.indent_left),
            indent_right: own.indent_right.or(style.indent_right),
            indent_first: own.indent_first.or(style.indent_first),
            space_before: own.space_before.or(style.space_before),
            space_after: own.space_after.or(style.space_after),
            keep_next: own.keep_next.or(style.keep_next),
            keep_lines: own.keep_lines.or(style.keep_lines),
            widow_control: own.widow_control.or(style.widow_control),
            contextual: own.contextual.or(style.contextual),
            line: own.line.or(style.line).or(self.default_line),
        }
    }
}

/// The format each paragraph style gives: each field its own, or its
/// nearest parent's.
pub(super) fn style_formats(
    styles: &[ambre_docx::model::WordStyle],
) -> BTreeMap<String, ambre_docx::model::ParagraphFormat> {
    let by_id: BTreeMap<&str, &ambre_docx::model::WordStyle> = styles
        .iter()
        .map(|style| (style.id.as_str(), style))
        .collect();
    let mut out = BTreeMap::new();
    for style in styles {
        let mut format = ambre_docx::model::ParagraphFormat::default();
        let mut at = Some(style);
        let mut steps = 0;
        while let Some(current) = at {
            let set = current.paragraph;
            format.align = format.align.or(set.align);
            format.indent_left = format.indent_left.or(set.indent_left);
            format.indent_right = format.indent_right.or(set.indent_right);
            format.indent_first = format.indent_first.or(set.indent_first);
            format.space_before = format.space_before.or(set.space_before);
            format.space_after = format.space_after.or(set.space_after);
            format.keep_next = format.keep_next.or(set.keep_next);
            format.keep_lines = format.keep_lines.or(set.keep_lines);
            format.widow_control = format.widow_control.or(set.widow_control);
            format.contextual = format.contextual.or(set.contextual);
            format.line = format.line.or(set.line);
            steps += 1;
            if steps > 16 {
                break;
            }
            at = current
                .based_on
                .as_deref()
                .and_then(|parent| by_id.get(parent).copied());
        }
        out.insert(style.id.clone(), format);
    }
    out
}

/// The height of a single Word line over the size of its font: the face's
/// ascent and descent over its em. A family no metric face stands in for
/// takes the common figure.
fn word_leading(face: Option<&str>) -> f32 {
    face.and_then(ambre_core::MetricFace::for_label)
        .map_or(1.17, ambre_core::MetricFace::line_factor)
}

/// The format of a paragraph, with the floor Word gives the line of an empty
/// one. The floor is the size of its mark times its line, as
/// [`Reader::word_lines`] gave it. Prose sizes an empty line by the document defaults alone.
pub(super) fn empty_line(
    paragraph: &Paragraph,
    mut format: ambre_docx::model::ParagraphFormat,
    runs: &[IrRun],
) -> ambre_docx::model::ParagraphFormat {
    use ambre_docx::model::LineSpacing;
    let empty = runs.iter().all(|run| run.text.is_empty());
    let share = match format.line {
        None => Some(word_leading(paragraph.mark.font.as_deref())),
        Some(LineSpacing::Auto(share)) => {
            Some(share.get() / 12.0 * word_leading(paragraph.mark.font.as_deref()))
        }
        Some(LineSpacing::Exact(_) | LineSpacing::AtLeast(_)) => None,
    };
    if empty
        && let Some(size) = paragraph.mark.size
        && let Some(share) = share
    {
        format.line = Some(LineSpacing::AtLeast(ambre_core::PrintLength::<
            ambre_core::Pt,
        >::new(size.points() * share)));
    }
    format
}
