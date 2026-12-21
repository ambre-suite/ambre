//! Shaping one paragraph broken to a width. A justified one breaks as Word
//! breaks it (`PROSE-FEAT-371`). It is shaped with its spaces whole, then again
//! with the spaces of each line that keeps a word tightened.

use super::effective::EffectiveStyle;
use super::marked::MarkedSpan;
use super::measure::drawn_text;
use crate::logic::layout::tabs;
use crate::message::Align;
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Byte, Weight};
use ambre_core::{Doc, Px};
use ambre_draw::{BundledFamily, ParleyBrush};
use parley::{
    FontContext, FontStyle, FontWeight, Layout, LayoutContext, LineHeight, StyleProperty,
};

/// One shaping of `text`, broken to `width` and not yet aligned.
///
/// A justified paragraph is broken as Word breaks it (`PROSE-FEAT-371`). It
/// is shaped once with its spaces whole, then broken by [`word_lines`]. It is
/// then shaped again. Each line that keeps a word tightens its spaces by what
/// that line runs over.
#[expect(
    clippy::too_many_arguments,
    reason = "the seven inputs of one shaping, each a different concern of the paragraph"
)]
pub(super) fn build_once(
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<ParleyBrush>,
    (text, marks): (&str, &[MarkedSpan]),
    style: &EffectiveStyle,
    family: BundledFamily,
    line_height: LineHeight,
    width: Option<Px<Doc>>,
    tabbed: &tabs::Tabbed<'_>,
) -> Layout<ParleyBrush> {
    let natural = build_pass(
        font_cx,
        layout_cx,
        (text, marks),
        style,
        family,
        line_height,
        width,
        tabbed,
        &[],
    );
    let Some(width) = width.filter(|_| style.align == Align::Justify) else {
        return natural;
    };
    let tight = word_lines(
        &natural,
        width.get(),
        style.indent_first.get(),
        style.font_size.get() * WORD_SLACK,
    );
    if tight.is_empty() {
        return natural;
    }
    build_pass(
        font_cx,
        layout_cx,
        (text, marks),
        style,
        family,
        line_height,
        Some(width),
        tabbed,
        &tight,
    )
}

/// The share of its spaces a justified line may give back to keep a word,
/// as Word 2013 and later justify (`PROSE-FEAT-371`).
const SPACE_SHRINK: f32 = 0.25;

/// The share of a word that may stand past the end of the line, beside
/// [`WORD_SLACK`] (`PROSE-FEAT-371`). The line tightens its spaces to keep the
/// word. Fit on 3,100 paragraphs Word laid out.
const WORD_OVER: f32 = 0.35;

/// The room past the end of the line a word may take beyond its share, over
/// the font size (`PROSE-FEAT-371`). It is a twelfth: a point at 12 pt.
const WORD_SLACK: f32 = 1.0 / 12.0;

/// The share of the piece after a hyphen that may stand past the end of the
/// line, with no slack (`PROSE-FEAT-371`). Word keeps less of a compound than
/// of a word.
const PIECE_OVER: f32 = 0.33;

/// The stretch of one line whose spaces tighten, and by how much each.
#[derive(Debug, Clone, PartialEq)]
struct Tightened {
    /// The bytes of the line, its last word's trailing spaces left out.
    range: std::ops::Range<usize>,
    /// What each space of the stretch gives back, in pixels.
    by: f32,
}

/// One cluster of a shaped paragraph, as [`word_lines`] reads it.
struct Piece {
    end: usize,
    advance: f32,
    /// A space a line may break after, U+0020.
    space: bool,
    /// A space a justification stretches or tightens, a no-break one too.
    spread: bool,
    /// A hard line break.
    hard: bool,
    /// A hyphen, which a line may break after.
    hyphen: bool,
}

/// The lines of `natural`, a justified paragraph shaped with its spaces
/// whole, as Word breaks them (`PROSE-FEAT-371`). A word that does not fit
/// stays on the line under two conditions. The line gives back at most
/// [`SPACE_SHRINK`] of its spaces for it. No more than [`WORD_OVER`] of the
/// word, and `slack`, stands past the end. Each line that keeps a word so
/// comes back with what its spaces give back.
fn word_lines(
    natural: &Layout<ParleyBrush>,
    width: f32,
    indent_first: f32,
    slack: f32,
) -> Vec<Tightened> {
    let mut pieces: Vec<(usize, Piece)> = Vec::new();
    // Each run once: a run a colour splits into several glyph runs hands
    // each of them all its clusters.
    for line in natural.lines() {
        for run in line.runs() {
            for cluster in run.clusters() {
                let range = cluster.text_range();
                let ch = cluster.source_char();
                pieces.push((
                    range.start,
                    Piece {
                        end: range.end,
                        advance: cluster.advance(),
                        space: ch == ' ',
                        spread: cluster.is_space_or_nbsp(),
                        hard: cluster.is_hard_line_break(),
                        hyphen: ch == '-',
                    },
                ));
            }
        }
    }
    pieces.sort_by_key(|(start, _)| *start);
    let mut out = Vec::new();
    let mut at = 0;
    let mut first = true;
    while at < pieces.len() {
        let room = if first { width - indent_first } else { width };
        first = false;
        let line_start = pieces.get(at).map_or(0, |(start, _)| *start);
        let (mut x, mut spaces, mut words) = (0.0_f32, 0.0_f32, 0_usize);
        loop {
            // The next word: its body, then the spaces that end it. A hyphen
            // ends a word too, which a line may break after.
            let after_hyphen = at
                .checked_sub(1)
                .and_then(|before| pieces.get(before))
                .is_some_and(|(_, piece)| piece.hyphen);
            let mut next = at;
            let mut body = 0.0;
            while let Some((_, piece)) = pieces.get(next) {
                if piece.space || piece.hard {
                    break;
                }
                body += piece.advance;
                next += 1;
                if piece.hyphen
                    && pieces
                        .get(next)
                        .is_some_and(|(_, after)| !after.space && !after.hard)
                {
                    break;
                }
            }
            let body_end = next;
            let mut trail = 0.0;
            while let Some((_, piece)) = pieces.get(next) {
                if !piece.space {
                    break;
                }
                trail += piece.advance;
                next += 1;
            }
            let hard = pieces.get(next).is_some_and(|(_, piece)| piece.hard);
            let over = x + body - room;
            if words > 0 && over > 0.0 {
                let stands = if after_hyphen {
                    PIECE_OVER * body
                } else {
                    WORD_OVER * body + slack
                };
                let kept = over <= SPACE_SHRINK * spaces && over <= stands;
                if kept {
                    let end = body_end
                        .checked_sub(1)
                        .and_then(|last| pieces.get(last))
                        .map_or(line_start, |(_, piece)| piece.end);
                    let count = pieces
                        .iter()
                        .filter(|(start, piece)| {
                            *start >= line_start && piece.end <= end && piece.spread
                        })
                        .count();
                    if count > 0 {
                        out.push(Tightened {
                            range: line_start..end,
                            by: over / count as f32 + 0.01,
                        });
                    }
                    at = next;
                }
                break;
            }
            x += body + trail;
            spaces += trail;
            words += 1;
            at = next;
            if hard {
                at += 1;
                first = false;
                break;
            }
            if at >= pieces.len() {
                break;
            }
        }
    }
    out
}

/// One shaping pass; the spaces of each stretch of `tight` tighten.
#[expect(
    clippy::too_many_arguments,
    reason = "the inputs of one shaping, and the stretches whose spaces tighten"
)]
fn build_pass(
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<ParleyBrush>,
    (text, marks): (&str, &[MarkedSpan]),
    style: &EffectiveStyle,
    family: BundledFamily,
    line_height: LineHeight,
    width: Option<Px<Doc>>,
    tabbed: &tabs::Tabbed<'_>,
    tight: &[Tightened],
) -> Layout<ParleyBrush> {
    // An empty paragraph has no text to give its line a height. Its
    // first-line indent stands as high as the empty line would stand without
    // it (`PROSE-FEAT-370`).
    let empty_height = if text.is_empty() && width.is_some() && style.indent_first > Px::<Doc>::ZERO
    {
        let bare = EffectiveStyle {
            indent_first: Px::<Doc>::ZERO,
            ..style.clone()
        };
        build_once(
            font_cx,
            layout_cx,
            (text, marks),
            &bare,
            family,
            line_height,
            width,
            tabbed,
        )
        .height()
    } else {
        0.0
    };
    // Capitals are drawn over the text as typed (`PROSE-IO-164`).
    let drawn = drawn_text(text, marks, style.casing);
    let mut builder = ambre_draw::text_builder(layout_cx, font_cx, &drawn, family);
    builder.push_default(StyleProperty::FontSize(style.font_size.get()));
    // No pair of letters is kerned, as Word sets a run that asks for no
    // kerning, its default (`PROSE-FEAT-372`).
    builder.push_default(StyleProperty::FontFeatures("\"kern\" 0".into()));
    // A multiple counts the height of the face, as Word reads it: each span
    // in a family of its own takes that family's height.
    let of_face = |face: BundledFamily| match line_height {
        LineHeight::FontSizeRelative(multiple) => {
            LineHeight::FontSizeRelative(multiple * face.line_factor())
        }
        other => other,
    };
    builder.push_default(StyleProperty::LineHeight(of_face(family)));
    // A face narrower than the family it stands in for is set out to its
    // width, in proportion to the size of each span (`PROSE-FEAT-368`).
    let tracking =
        |face: BundledFamily, size: f32| StyleProperty::LetterSpacing(size * face.tracking());
    if family.tracking() != 0.0 {
        builder.push_default(tracking(family, style.font_size.get()));
    }
    if style.weight == Weight::Bold {
        builder.push_default(StyleProperty::FontWeight(FontWeight::BOLD));
    }
    if style.slant == ambre_core::Slant::Italic {
        builder.push_default(StyleProperty::FontStyle(FontStyle::Italic));
    }
    for span in marks {
        let range = Span::<Byte>::new(span.start, span.end);
        match span.bold {
            Some(Weight::Bold) => builder.push(StyleProperty::FontWeight(FontWeight::BOLD), range),
            // The regular weight over a bold block (`PROSE-IO-161`).
            Some(Weight::Regular) => {
                builder.push(StyleProperty::FontWeight(FontWeight::NORMAL), range);
            }
            None => {}
        }
        if span.italic == ambre_core::Slant::Italic {
            builder.push(StyleProperty::FontStyle(FontStyle::Italic), range);
        }
        if span.underline == ambre_core::Underline::Underlined {
            builder.push(StyleProperty::Underline(true), range);
        }
        if span.strike == ambre_core::Strikethrough::Struck {
            builder.push(StyleProperty::Strikethrough(true), range);
        }
        if let Some(size) = span.size {
            builder.push(StyleProperty::FontSize(size.to_px().get()), range);
        }
        if let Some(family) = span.family {
            builder.push_family(family, range);
            builder.push(StyleProperty::LineHeight(of_face(family)), range);
        }
        if span.size.is_some() || span.family.is_some() {
            let face = span.family.unwrap_or(family);
            let size = span
                .size
                .map_or(style.font_size.get(), |size| size.to_px().get());
            builder.push(tracking(face, size), range);
        }
        // The glyph run carries its ink as its brush, and the painter draws
        // it in that colour (`PROSE-UI-210`).
        if let Some(ink) = span.ink {
            builder.push(
                StyleProperty::Brush(ambre_draw::Brush::Solid(ambre_draw::list::color_of(ink))),
                range,
            );
        }
    }
    for line in tight {
        builder.push(
            StyleProperty::WordSpacing(-line.by),
            Span::<Byte>::new(
                Pos::<Byte>::from_usize(line.range.start),
                Pos::<Byte>::from_usize(line.range.end),
            ),
        );
    }
    // The first-line indent is an empty box ahead of the text, so the line
    // breaks, aligns and hit-tests around it (`PROSE-FEAT-309`). Only a whole
    // paragraph takes it: a draft is a piece typed inside one. A hanging
    // indent is a text indent instead, set below (`PROSE-FEAT-310`).
    if width.is_some() && style.indent_first > Px::<Doc>::ZERO {
        builder.push_inline_box(parley::InlineBox {
            id: 0,
            kind: parley::InlineBoxKind::InFlow,
            index: 0,
            width: style.indent_first.get(),
            height: empty_height,
        });
    }
    // Each tab, shaped as a space, takes the spacing that carries it to its
    // stop (`PROSE-FEAT-340`).
    for (&at, &spacing) in tabbed.tabs.iter().zip(tabbed.spacing) {
        if spacing != Px::<Doc>::ZERO {
            builder.push(
                StyleProperty::LetterSpacing(spacing.get()),
                Span::<Byte>::new(at, at + Len::<Byte>::ONE),
            );
        }
    }
    let mut layout: Layout<ParleyBrush> = builder.build();
    // A negative first-line indent sets the first line out to the left of
    // the left indent (`PROSE-FEAT-310`). The line breaks over the room it
    // gains.
    if width.is_some() && style.indent_first < Px::<Doc>::ZERO {
        layout.set_text_indent(style.indent_first.get(), parley::IndentOptions::default());
    }
    layout.break_all_lines(width.map(Px::<Doc>::get));
    layout
}
