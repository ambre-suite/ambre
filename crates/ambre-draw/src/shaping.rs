// ambre-draw/src/shaping.rs
// ============================================================================
// The one constructor of a ranged text layout (`CANVAS-090`).
//
// parley 0.10 maps a cluster on the first family of its style that holds the
// base character. It counts a presentation selector `U+FE0F` as mapped.
// So a base face claims `U+2764 U+FE0F` whole: it draws glyph 0 for the heart,
// or its own monochrome glyph for `U+263A`. The fallback table never sees the
// cluster, since the base face already answered it.
//
// The fix is in the style, not in the shaper. Each emoji sequence that holds a
// presentation selector takes a family list of its own. The generic emoji
// family comes first, then the base family it sits in. The base family still draws
// the sequence until the emoji face arrives, since the generic family is empty
// before then.
//
// Every layout of the workspace starts here. So the screen, the page measure
// and the PDF export shape one sequence on one face. The
// driver of `ambre-primitives` refuses a parley builder called anywhere else.
// ============================================================================

use ambre_core::index::Span;
use ambre_core::{Byte, MetricFace};
use parley::{
    FontContext, FontFamily, FontFamilyName, GenericFamily, InlineBox, Layout, LayoutContext,
    RangedBuilder, StyleProperty,
};

use crate::text::BundledFamily;
use crate::types::ParleyBrush;

/// A layout under construction: the parley builder, and the family of each
/// stretch of the text.
///
/// The family is set by [`text_builder`] and [`TextBuilder::push_family`]
/// alone. [`TextBuilder::build`] then knows the base family of each emoji
/// sequence, and pushes its family list last, over every other span.
///
/// The brush is fixed, so this crate alone instantiates the parley shaper. A
/// builder generic over its brush was instantiated in each crate that builds a
/// layout, and Main carried one copy of the shaper per crate.
#[must_use]
pub struct TextBuilder<'a> {
    builder: RangedBuilder<'a, ParleyBrush>,
    text: &'a str,
    family: BundledFamily,
    families: Vec<(Span<Byte>, BundledFamily)>,
}

/// Start the layout of `text` in `family`, at scale one and with quantized
/// positions, as every layout of the workspace is built (`CANVAS-090`).
///
/// This is the only call of a parley builder in the workspace: the primitive
/// gate refuses any other.
pub fn text_builder<'a>(
    layout_cx: &'a mut LayoutContext<ParleyBrush>,
    font_cx: &'a mut FontContext,
    text: &'a str,
    family: BundledFamily,
) -> TextBuilder<'a> {
    let mut builder = layout_cx.ranged_builder(font_cx, text, 1.0, true);
    builder.push_default(StyleProperty::FontFamily(family_stack(family)));
    TextBuilder {
        builder,
        text,
        family,
        families: Vec::new(),
    }
}

impl TextBuilder<'_> {
    /// Set `property` on the whole text.
    ///
    /// A family property is dropped: the family comes from [`text_builder`],
    /// so that an emoji sequence knows its base family.
    pub fn push_default<'p>(&mut self, property: impl Into<StyleProperty<'p, ParleyBrush>>) {
        let property = property.into();
        if !matches!(property, StyleProperty::FontFamily(_)) {
            self.builder.push_default(property);
        }
    }

    /// Set `property` on `span` of the text.
    ///
    /// A family property is dropped: [`TextBuilder::push_family`] sets the
    /// family of a span.
    pub fn push<'p>(
        &mut self,
        property: impl Into<StyleProperty<'p, ParleyBrush>>,
        span: Span<Byte>,
    ) {
        let property = property.into();
        if !matches!(property, StyleProperty::FontFamily(_)) {
            self.builder.push(property, span.to_usize_range());
        }
    }

    /// Set the family of `span` of the text.
    pub fn push_family(&mut self, family: BundledFamily, span: Span<Byte>) {
        self.builder.push(
            StyleProperty::FontFamily(family_stack(family)),
            span.to_usize_range(),
        );
        self.families.push((span, family));
    }

    /// Add an inline box to the layout.
    pub fn push_inline_box(&mut self, inline_box: InlineBox) {
        self.builder.push_inline_box(inline_box);
    }

    /// Shape the text. Each emoji sequence closed by a presentation selector
    /// takes the emoji family before its base family (`CANVAS-090`).
    #[inline(never)]
    pub fn build(mut self) -> Layout<ParleyBrush> {
        for sequence in emoji_sequences(self.text) {
            // The last family pushed over the sequence wins, as it does in
            // parley.
            let base = self
                .families
                .iter()
                .rev()
                .find(|(span, _)| span.contains(sequence.start))
                .map_or(self.family, |&(_, family)| family);
            let stack = [
                FontFamilyName::Generic(GenericFamily::Emoji),
                FontFamilyName::Named(base.face_name().into()),
            ];
            self.builder.push(
                StyleProperty::FontFamily(FontFamily::List(stack[..].into())),
                sequence.to_usize_range(),
            );
        }
        self.builder.build(self.text)
    }
}

/// The family property that names `family`. A lazy family names a base face
/// after it: the serif names DejaVu Serif (`CANVAS-107`), and a metric face
/// the sans. Until its face arrives, a run in it shapes on that base face,
/// never into nothing (`CANVAS-103`). A script it lacks reaches that face
/// too. The inline editors name the same stack, so an edit opens on the face
/// the body draws in.
#[must_use]
pub fn family_stack(family: BundledFamily) -> FontFamily<'static> {
    macro_rules! stand_in {
        ($name:literal) => {
            stand_in!($name, "Noto Sans")
        };
        ($name:literal, $waiting:literal) => {{
            const STACK: [FontFamilyName<'static>; 2] = [
                FontFamilyName::Named(std::borrow::Cow::Borrowed($name)),
                FontFamilyName::Named(std::borrow::Cow::Borrowed($waiting)),
            ];
            FontFamily::List(std::borrow::Cow::Borrowed(&STACK))
        }};
    }
    match family {
        BundledFamily::PageSerif => stand_in!("Noto Serif", "DejaVu Serif"),
        BundledFamily::Metric(MetricFace::Gelasio) => stand_in!("Gelasio"),
        BundledFamily::Metric(MetricFace::Carlito) => stand_in!("Carlito"),
        BundledFamily::Metric(MetricFace::Caladea) => stand_in!("Caladea"),
        BundledFamily::Metric(MetricFace::Arimo) => stand_in!("Arimo"),
        BundledFamily::Metric(MetricFace::Tinos) => stand_in!("Tinos"),
        BundledFamily::Metric(MetricFace::Cousine) => stand_in!("Cousine"),
        BundledFamily::Metric(MetricFace::EbGaramond) => stand_in!("EB Garamond"),
        other => FontFamily::Single(FontFamilyName::Named(other.face_name().into())),
    }
}

/// Whether `text` holds an emoji sequence closed by a presentation selector.
///
/// The inline editor lays such a text out through [`text_builder`], since
/// the parley editor builds its own layout with one family.
#[must_use]
pub fn holds_emoji_sequence(text: &str) -> bool {
    emoji_sequences(text).next().is_some()
}

/// The emoji sequences of `text` that hold a presentation selector, in order.
///
/// A sequence is a character, then each selector, keycap, skin tone and tag
/// after it, then each joiner with the character it joins. A sequence with no
/// presentation selector is left alone: the fallback table already finds its
/// face (`CANVAS-089`).
fn emoji_sequences(text: &str) -> impl Iterator<Item = Span<Byte>> + '_ {
    // Nearly every text holds no selector, and this scan is all it costs.
    let mut chars = text
        // The emoji presentation selector.
        .contains('\u{FE0F}')
        .then(|| text.char_indices())
        .into_iter()
        .flatten()
        .peekable();
    core::iter::from_fn(move || {
        while let Some((start, first)) = chars.next() {
            let mut end = start + first.len_utf8();
            let mut selected = false;
            while let Some(&(at, next)) = chars.peek() {
                match next {
                    // The presentation selector asks for the colour glyph.
                    '\u{FE0F}' => selected = true,
                    // The zero width joiner glues the next emoji on.
                    '\u{200D}' => {
                        chars.next();
                        end = at + next.len_utf8();
                        if let Some((joined_at, joined)) = chars.next() {
                            end = joined_at + joined.len_utf8();
                        }
                        continue;
                    }
                    '\u{20E3}' | '\u{1F3FB}'..='\u{1F3FF}' | '\u{E0020}'..='\u{E007F}' => {}
                    _ => break,
                }
                chars.next();
                end = at + next.len_utf8();
            }
            if selected {
                return Some(Span::from_usize_range(start..end));
            }
        }
        None
    })
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "shaping_tests.rs"]
mod tests;
