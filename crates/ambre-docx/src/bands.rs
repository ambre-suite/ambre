//! How far a header or a footer reaches into the page (`ambre-spec-prose-import-export.md section 3`).
//!
//! Word stands a footer at its distance from the bottom edge of the paper.
//! When the footer reaches above the bottom margin, Word ends the body above
//! it. A header pushes the body down the same way. The reader counts that
//! push in the margin, since a Prose band stands inside the body. The writer
//! stands each band close enough to the edge to stay inside its margin.

use ambre_core::{PrintLength, Pt};

use crate::model::{Block, Inline, LineSpacing, Paragraph, Placement, RunFormat, WordDocument};

/// The height of `blocks`, as Word stacks them: each paragraph is its line
/// of its tallest run, with its spacing. A table counts nothing, and neither
/// does a paragraph in a frame, which stands out of the flow.
#[must_use]
pub fn band_height(document: &WordDocument, blocks: &[Block]) -> PrintLength<Pt> {
    blocks
        .iter()
        .map(|block| match block {
            Block::Paragraph(paragraph) if paragraph.placement == Placement::InFlow => {
                paragraph_height(document, paragraph)
            }
            _ => PrintLength::ZERO,
        })
        .fold(PrintLength::ZERO, |sum, height| sum + height)
}

/// The run format and the paragraph format of a style, its parents' under
/// its own.
fn chain(document: &WordDocument, id: Option<&str>) -> (RunFormat, crate::model::ParagraphFormat) {
    let mut run = RunFormat::default();
    let mut format = crate::model::ParagraphFormat::default();
    let mut next = id.map(str::to_owned);
    // A chain of a file is a few styles long; a loop is cut short.
    for _ in 0..16 {
        let Some(style) = next
            .as_deref()
            .and_then(|id| document.styles.iter().find(|style| style.id == id))
        else {
            break;
        };
        run.size = run.size.or(style.run.size);
        if run.font.is_none() {
            run.font.clone_from(&style.run.font);
        }
        format.line = format.line.or(style.paragraph.line);
        format.space_before = format.space_before.or(style.paragraph.space_before);
        format.space_after = format.space_after.or(style.paragraph.space_after);
        next.clone_from(&style.based_on);
    }
    (run, format)
}

/// The single line of `paragraph`: the line of its tallest run, or of its
/// mark when it holds no text, before any line spacing.
#[must_use]
pub fn single_line(document: &WordDocument, paragraph: &Paragraph) -> PrintLength<Pt> {
    single(document, paragraph)
}

fn single(document: &WordDocument, paragraph: &Paragraph) -> PrintLength<Pt> {
    let (styled, _) = chain(document, paragraph.style.as_ref().map(|s| s.as_str()));
    let size_of = |run: &RunFormat| {
        run.size
            .or(styled.size)
            .or(document.default_run.size)
            .map_or(10.0, ambre_core::FontSize::points)
    };
    let font_of = |run: &RunFormat| {
        run.font
            .clone()
            .or_else(|| styled.font.clone())
            .or_else(|| document.default_run.font.clone())
    };
    let natural = |run: &RunFormat| {
        let leading = font_of(run)
            .as_deref()
            .and_then(ambre_core::MetricFace::for_label)
            .map_or(1.17, ambre_core::MetricFace::line_factor);
        size_of(run) * leading
    };
    let runs: Vec<&RunFormat> = paragraph
        .inlines
        .iter()
        .filter_map(|inline| match inline {
            Inline::Run(run) => Some(&run.format),
            _ => None,
        })
        .collect();
    PrintLength::new(if runs.is_empty() {
        natural(&paragraph.mark)
    } else {
        runs.into_iter().map(natural).fold(0.0, f32::max)
    })
}

fn paragraph_height(document: &WordDocument, paragraph: &Paragraph) -> PrintLength<Pt> {
    let (_, format) = chain(document, paragraph.style.as_ref().map(|s| s.as_str()));
    let single = single(document, paragraph).get();
    let line = paragraph
        .format
        .line
        .or(format.line)
        .or(document.default_paragraph.line);
    let height = match line {
        None => single,
        Some(LineSpacing::Auto(share)) => single * share.get() / 12.0,
        Some(LineSpacing::Exact(exact)) => exact.get(),
        Some(LineSpacing::AtLeast(floor)) => floor.get().max(single),
    };
    let space = |own: Option<PrintLength<Pt>>, styled: Option<PrintLength<Pt>>, default| {
        own.or(styled).or(default).unwrap_or(PrintLength::ZERO)
    };
    PrintLength::new(height)
        + space(
            paragraph.format.space_before,
            format.space_before,
            document.default_paragraph.space_before,
        )
        + space(
            paragraph.format.space_after,
            format.space_after,
            document.default_paragraph.space_after,
        )
}

/// The tests of the `bands` module.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Run;

    /// A footer whose page number stands in a frame, over an empty line.
    /// The frame stands out of the flow, so the footer is one line high, as
    /// Word stacks it.
    #[test]
    fn a_framed_paragraph_adds_nothing_to_the_height_of_a_band() {
        let document = WordDocument {
            default_run: RunFormat {
                size: ambre_core::FontSize::new(12.0),
                font: Some("Times New Roman".to_owned()),
                ..RunFormat::default()
            },
            ..WordDocument::default()
        };
        let number = Block::Paragraph(Paragraph {
            placement: Placement::Framed,
            drop_cap: None,
            inlines: vec![Inline::Run(Run::plain("6"))],
            ..Paragraph::default()
        });
        let empty = Block::Paragraph(Paragraph::default());
        let alone = band_height(&document, std::slice::from_ref(&empty));
        assert_eq!(band_height(&document, &[number, empty]), alone);
        assert!(alone.get() > 13.0, "one line of 12 pt is {}", alone.get());
    }
}
