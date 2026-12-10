use ambre_core::Byte;
use ambre_core::index::Span;
use parley::{FontContext, FontFamily, LayoutContext, PositionedLayoutItem, StyleProperty};

use super::{emoji_sequences, holds_emoji_sequence, text_builder};
use crate::ParleyBrush;
use crate::text::fallback_tests::{context_with_all, read};
use crate::text::{BundledFamily, LazyFont};

const FAMILIES: [BundledFamily; 3] = [
    BundledFamily::Sans,
    BundledFamily::Serif,
    BundledFamily::Mono,
];

/// One glyph as shaped: its id, and the size of the face file it came
/// from, which tells the shipped faces apart.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
struct Shaped {
    glyph: u32,
    face: usize,
}

/// The glyphs of `text` built by `build`, in visual order.
fn shaped(
    font_cx: &mut FontContext,
    text: &str,
    build: impl FnOnce(&mut super::TextBuilder<'_, ParleyBrush>),
) -> Vec<Shaped> {
    let mut layout_cx: LayoutContext<ParleyBrush> = LayoutContext::new();
    let mut builder = text_builder(&mut layout_cx, font_cx, text, BundledFamily::Sans);
    builder.push_default(StyleProperty::FontSize(16.0));
    build(&mut builder);
    let mut layout = builder.build();
    layout.break_all_lines(None);
    let mut out = Vec::new();
    for line in layout.lines() {
        for item in line.items() {
            if let PositionedLayoutItem::GlyphRun(run) = item {
                let face = run.run().font().data.as_ref().len();
                out.extend(run.glyphs().map(|g| Shaped { glyph: g.id, face }));
            }
        }
    }
    out
}

/// The size of a shipped face file.
fn face_len(file: &str) -> usize {
    read(file).into_bytes().len()
}

fn emoji_len() -> usize {
    face_len("NotoColorEmoji.ttf")
}

/// `U+2764 U+FE0F` and `U+263A U+FE0F` draw one colour glyph from the
/// emoji face under each base family, alone and inside a word
/// (`CANVAS-090`). Before the fix the first drew glyph 0, and the second
/// the monochrome glyph of the serif and mono faces.
#[test]
fn an_emoji_closed_by_a_selector_draws_from_the_emoji_face_under_every_base_family() {
    let mut font_cx = context_with_all(&[LazyFont::Emoji]);
    let emoji = emoji_len();
    for family in FAMILIES {
        for (text, emoji_glyphs) in [
            ("\u{2764}\u{FE0F}", 1),
            ("\u{263A}\u{FE0F}", 1),
            ("ok \u{2764}\u{FE0F} ok", 1),
            ("\u{2764}\u{FE0F}\u{263A}\u{FE0F}", 2),
            ("\u{2764}\u{FE0F}\u{200D}\u{1F525}", 1),
        ] {
            let glyphs = shaped(&mut font_cx, text, |b| {
                b.push_family(family, Span::from_usize_range(0..text.len()));
            });
            let from_emoji: Vec<_> = glyphs.iter().filter(|g| g.face == emoji).collect();
            assert_eq!(
                from_emoji.len(),
                emoji_glyphs,
                "`{}` under {family:?}: {glyphs:?}",
                text.escape_unicode()
            );
            assert!(
                glyphs.iter().all(|g| g.glyph != 0),
                "`{}` under {family:?} drew tofu: {glyphs:?}",
                text.escape_unicode()
            );
        }
    }
}

/// A bare `U+2764` shapes as before the fix: the parley 0.12 spike
/// regressed it. The sans and the serif lack it, so the fallback table
/// finds the emoji face. The mono holds a text glyph of its own, which a
/// bare heart asks for.
#[test]
fn a_bare_heart_shapes_as_before() {
    let mut font_cx = context_with_all(&[LazyFont::Emoji]);
    let emoji = emoji_len();
    for (family, face) in [
        (BundledFamily::Sans, emoji),
        (BundledFamily::Serif, emoji),
        (BundledFamily::Mono, face_len("DejaVuSansMono.ttf")),
    ] {
        let glyphs = shaped(&mut font_cx, "\u{2764}", |b| {
            b.push_family(family, Span::from_usize_range(0..3));
        });
        assert_eq!(glyphs.len(), 1, "{family:?}: {glyphs:?}");
        assert_eq!(glyphs[0].face, face, "{family:?}: {glyphs:?}");
        assert_ne!(glyphs[0].glyph, 0, "{family:?}: {glyphs:?}");
    }
}

/// Before the emoji face arrives, the generic emoji family is empty. The
/// sequence shapes in its base family, as it did before the fix. Its base
/// character arms the fetch.
#[test]
fn before_the_emoji_face_arrives_a_sequence_shapes_in_its_base_family() {
    let mut font_cx = context_with_all(&[]);
    let serif = face_len("DejaVuSerif.ttf");
    let text = "\u{263A}\u{FE0F}";
    let glyphs = shaped(&mut font_cx, text, |b| {
        b.push_family(BundledFamily::Serif, Span::from_usize_range(0..text.len()));
    });
    assert!(!glyphs.is_empty());
    assert!(glyphs.iter().all(|g| g.face == serif), "{glyphs:?}");
    assert_eq!(LazyFont::for_char('\u{263A}'), Some(LazyFont::Emoji));
}

/// The letters around a sequence keep the family of their span, and the
/// sequence takes that family as its base.
#[test]
fn the_letters_around_a_sequence_keep_their_family() {
    let mut font_cx = context_with_all(&[LazyFont::Emoji]);
    let (serif, emoji) = (face_len("DejaVuSerif.ttf"), emoji_len());
    let text = "a\u{2764}\u{FE0F}b";
    let glyphs = shaped(&mut font_cx, text, |b| {
        b.push_family(BundledFamily::Serif, Span::from_usize_range(0..text.len()));
    });
    let faces: Vec<usize> = glyphs.iter().map(|g| g.face).collect();
    assert_eq!(faces, vec![serif, emoji, serif], "{glyphs:?}");
}

/// A family pushed as a plain property is dropped, so the family of
/// every stretch is one the builder knows (`CANVAS-090`).
#[test]
fn a_family_pushed_as_a_property_is_dropped() {
    let mut font_cx = context_with_all(&[]);
    let sans = face_len("NotoSans-Regular.ttf");
    let mono = FontFamily::named(BundledFamily::Mono.face_name());
    let glyphs = shaped(&mut font_cx, "ab", |b| {
        b.push_default(StyleProperty::FontFamily(mono.clone()));
        b.push(
            StyleProperty::FontFamily(mono),
            Span::from_usize_range(0..2),
        );
    });
    assert!(glyphs.iter().all(|g| g.face == sans), "{glyphs:?}");
}

fn sequences(text: &str) -> Vec<core::ops::Range<usize>> {
    emoji_sequences(text)
        .map(Span::<Byte>::to_usize_range)
        .collect()
}

/// Each sequence spans its base, its modifiers and each joined character.
/// A sequence with no presentation selector is left to the fallback table.
#[test]
fn a_sequence_spans_its_base_and_what_follows_it() {
    assert_eq!(sequences("\u{2764}\u{FE0F}"), vec![0..6]);
    assert_eq!(sequences("a\u{2764}\u{FE0F}b"), vec![1..7]);
    // A keycap: the digit, the selector and the enclosing keycap.
    assert_eq!(sequences("1\u{FE0F}\u{20E3}"), vec![0..7]);
    // A flag of four characters, joined.
    assert_eq!(sequences("\u{1F3F3}\u{FE0F}\u{200D}\u{1F308}"), vec![0..14]);
    // A man with a beard: the selector closes the joined character.
    assert_eq!(sequences("\u{1F9D4}\u{200D}\u{2642}\u{FE0F}"), vec![0..13]);
    // A skin tone, then a second sequence.
    assert_eq!(
        sequences("\u{270C}\u{1F3FD}\u{FE0F}\u{2764}\u{FE0F}"),
        vec![0..10, 10..16]
    );
    assert!(sequences("\u{2764}").is_empty());
    assert!(sequences("\u{1F469}\u{200D}\u{1F4BB}").is_empty());
    assert!(sequences("plain text").is_empty());
    assert!(sequences("\u{FE0F}").is_empty());
    assert!(holds_emoji_sequence("ok \u{263A}\u{FE0F}"));
    assert!(!holds_emoji_sequence("ok \u{263A}"));
}
