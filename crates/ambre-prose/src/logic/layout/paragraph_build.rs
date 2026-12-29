//! The shaping of one paragraph (`PROSE-UI-207`). Its marks, its indents and
//! its tabs are set on the builder of the shaper, then its lines are broken to
//! the width. A justified paragraph is broken as Word breaks it
//! (`PROSE-FEAT-371`).

use crate::logic::layout::calls::{self, CallRoom};
use crate::logic::layout::measure::{EffectiveStyle, MarkedSpan, drawn_text};
use crate::logic::layout::tabs;
use crate::message::Align;
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Byte, Doc, Px, Weight};
use ambre_draw::{BundledFamily, ParleyBrush};
use parley::{
    Alignment, AlignmentOptions, FontContext, FontStyle, FontWeight, Layout, LayoutContext,
    LineHeight, StyleProperty,
};

/// `text` comes with the spans of it that carry a mark (`PROSE-UI-207`).
///
/// A paragraph that holds a tab is shaped again until each tab ends on its
/// stop (`PROSE-FEAT-340`).
pub(super) fn build(
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<ParleyBrush>,
    (text, marks): (&str, &[MarkedSpan]),
    style: &EffectiveStyle,
    family: BundledFamily,
    line_height: LineHeight,
    width: Option<Px<Doc>>,
) -> Layout<ParleyBrush> {
    let first_box = if width.is_some() {
        style.indent_first.max(Px::<Doc>::ZERO)
    } else {
        Px::<Doc>::ZERO
    };
    let stops = tabs::LaidStop::of(&style.tab_stops, style.indent_left);
    let rooms = calls::rooms(font_cx, layout_cx, (text, marks), style);
    let mut layout = tabs::shape(text, first_box, &stops, &mut |text, tabbed| {
        build_once(
            font_cx,
            layout_cx,
            (text, marks, &rooms),
            style,
            family,
            line_height,
            width,
            tabbed,
        )
    });
    layout.align(alignment_of(style.align), AlignmentOptions::default());
    layout
}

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
fn build_once(
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<ParleyBrush>,
    (text, marks, rooms): (&str, &[MarkedSpan], &[CallRoom]),
    style: &EffectiveStyle,
    family: BundledFamily,
    line_height: LineHeight,
    width: Option<Px<Doc>>,
    tabbed: &tabs::Tabbed<'_>,
) -> Layout<ParleyBrush> {
    let natural = build_pass(
        font_cx,
        layout_cx,
        (text, marks, rooms),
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
        width,
        &|line, top| {
            let cap = style
                .beside_cap
                .map_or(Px::ZERO, |room| room.inset_of(line));
            cap.max(style.beside.map_or(Px::ZERO, |room| room.narrows(top)))
        },
        style.indent_first,
        style.font_size * WORD_SLACK,
    );
    if tight.is_empty() {
        return natural;
    }
    build_pass(
        font_cx,
        layout_cx,
        (text, marks, rooms),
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

/// What each space of a tightened line gives back beyond its share of the
/// overrun, so that the word it keeps fits past rounding.
const TIGHTEN_MARGIN: Px<Doc> = Px::<Doc>::new(0.01);

/// The stretch of one line whose spaces tighten, and by how much each.
#[derive(Debug, Clone, PartialEq)]
struct Tightened {
    /// The bytes of the line, its last word's trailing spaces left out.
    range: Span<Byte>,
    /// What each space of the stretch gives back.
    by: Px<Doc>,
}

/// One cluster of a shaped paragraph, as [`word_lines`] reads it.
struct Piece {
    /// The first byte past the cluster.
    end: Pos<Byte>,
    /// The width the cluster takes on its line.
    advance: Px<Doc>,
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
///
/// `taken` is what a drop cap or a picture takes from a line, by its index
/// and its top.
fn word_lines(
    natural: &Layout<ParleyBrush>,
    width: Px<Doc>,
    taken: &dyn Fn(usize, Px<Doc>) -> Px<Doc>,
    indent_first: Px<Doc>,
    slack: Px<Doc>,
) -> Vec<Tightened> {
    let mut pieces: Vec<(Pos<Byte>, Piece)> = Vec::new();
    // Each run once: a run a colour splits into several glyph runs hands
    // each of them all its clusters.
    for line in natural.lines() {
        for run in line.runs() {
            for cluster in run.clusters() {
                let range = Span::<Byte>::from_usize_range(cluster.text_range());
                let ch = cluster.source_char();
                pieces.push((
                    range.start,
                    Piece {
                        end: range.end,
                        advance: Px::<Doc>::new(cluster.advance()),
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
    let tops: Vec<Px<Doc>> = natural
        .lines()
        .map(|line| Px::<Doc>::new(line.metrics().block_min_coord))
        .collect();
    let past = Px::<Doc>::new(natural.height());
    let mut out = Vec::new();
    let mut at = 0;
    let mut line = 0_usize;
    while at < pieces.len() {
        let room = if line == 0 {
            width - indent_first
        } else {
            width
        } - taken(line, tops.get(line).copied().unwrap_or(past));
        line += 1;
        let line_start = pieces
            .get(at)
            .map_or(Pos::<Byte>::ZERO, |(start, _)| *start);
        let (mut x, mut spaces, mut words) = (Px::<Doc>::ZERO, Px::<Doc>::ZERO, 0_usize);
        loop {
            // The next word: its body, then the spaces that end it. A hyphen
            // ends a word too, which a line may break after.
            let after_hyphen = at
                .checked_sub(1)
                .and_then(|before| pieces.get(before))
                .is_some_and(|(_, piece)| piece.hyphen);
            let mut next = at;
            let mut body = Px::<Doc>::ZERO;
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
            let mut trail = Px::<Doc>::ZERO;
            while let Some((_, piece)) = pieces.get(next) {
                if !piece.space {
                    break;
                }
                trail += piece.advance;
                next += 1;
            }
            let hard = pieces.get(next).is_some_and(|(_, piece)| piece.hard);
            let over = x + body - room;
            if words > 0 && over > Px::<Doc>::ZERO {
                let stands = if after_hyphen {
                    body * PIECE_OVER
                } else {
                    body * WORD_OVER + slack
                };
                let kept = over <= spaces * SPACE_SHRINK && over <= stands;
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
                            range: Span::<Byte>::new(line_start, end),
                            by: over / count as f32 + TIGHTEN_MARGIN,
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
    (text, marks, rooms): (&str, &[MarkedSpan], &[CallRoom]),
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
            (text, marks, rooms),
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
    let drawn = calls::joined(drawn_text(text, marks, style.casing), rooms);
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
        match span.italic {
            Some(ambre_core::Slant::Italic) => {
                builder.push(StyleProperty::FontStyle(FontStyle::Italic), range);
            }
            // Upright over an italic block (`PROSE-FEAT-544`).
            Some(ambre_core::Slant::Upright) => {
                builder.push(StyleProperty::FontStyle(FontStyle::Normal), range);
            }
            None => {}
        }
        // A block draws no line of its own: a style gives one by span.
        if span.underline == Some(ambre_core::Underline::Underlined) {
            builder.push(StyleProperty::Underline(true), range);
        }
        if span.strike == Some(ambre_core::Strikethrough::Struck) {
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
    for room in rooms {
        builder.push(StyleProperty::LetterSpacing(room.width.get()), room.at);
    }
    for line in tight {
        builder.push(StyleProperty::WordSpacing(-line.by.get()), line.range);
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
    match (width, style.beside_cap, style.beside) {
        (Some(width), Some(room), _) => super::drop_cap::break_beside(&mut layout, width, room),
        (Some(width), None, Some(room)) => super::beside::break_beside(&mut layout, width, room),
        _ => layout.break_all_lines(width.map(Px::<Doc>::get)),
    }
    layout
}

/// The parley alignment one document alignment asks for.
fn alignment_of(align: Align) -> Alignment {
    match align {
        Align::Left => Alignment::Left,
        Align::Center => Alignment::Center,
        Align::Right => Alignment::Right,
        Align::Justify => Alignment::Justify,
    }
}
