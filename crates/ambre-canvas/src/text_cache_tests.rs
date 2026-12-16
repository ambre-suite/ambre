use super::{LazyFaces, SpanShape, TextCache, registered_face};

impl TextCache {
    /// The loader of a fetching cache, so a test delivers a face.
    fn loader(&mut self) -> &mut crate::fonts::LazyFontLoader {
        match &mut self.lazy_fonts {
            LazyFaces::Fetch(loader) => loader,
            LazyFaces::Held => panic!("a cache over held faces has no loader"),
        }
    }
}
use ambre_core::index::Span;
use ambre_core::{Byte, Px, View};
use parley::{Alignment, FontContext};

/// The face the family `label` names resolves to.
fn face_of(label: Option<&str>) -> &'static str {
    registered_face(label.map(ambre_core::FontFamily::from_label).as_ref()).face_name()
}

/// A context holding the shipped Noto Sans face, read from the tree.
fn font_cx() -> FontContext {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ambre-app/fonts/NotoSans-Regular.ttf"
    );
    let face = std::fs::read(path).unwrap_or_default();
    crate::fonts::font_context_from_bytes([ambre_core::Payload::new(face)])
}

/// Shape `text` through the cache and return its width and glyph count.
fn shape(cache: &mut TextCache, cx: &mut FontContext, text: &str) -> (f32, usize) {
    let layout = cache.get_or_build(
        cx,
        text,
        crate::Look::body(Px::<View>::new(14.0), Px::<View>::new(400.0)),
    );
    let glyphs = layout
        .lines()
        .flat_map(|line| line.items())
        .map(|item| match item {
            parley::PositionedLayoutItem::GlyphRun(run) => run.glyphs().count(),
            parley::PositionedLayoutItem::InlineBox(_) => 0,
        })
        .sum();
    (layout.width(), glyphs)
}

/// A span shapes its range in its own face. Each set of spans of one text
/// is cached apart, and the same set is served again (`CANVAS-081`).
#[test]
fn each_set_of_spans_shapes_and_caches_apart() {
    const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ambre-app/fonts/");
    let faces = ["NotoSans-Regular.ttf", "NotoSans-Bold.ttf"]
        .map(|file| std::fs::read(format!("{DIR}{file}")).expect("a shipped face"))
        .map(ambre_core::Payload::new);
    let mut cx = crate::fonts::font_context_from_bytes(faces);
    let mut cache = TextCache::new();
    let bold = SpanShape {
        range: Span::<Byte>::from_usize_range(0..4),
        weight: Some(ambre_core::Bounded::<ambre_core::FontWeight>::BOLD),
        ..SpanShape::default()
    };
    let faces_of = |layout: &parley::Layout<ambre_draw::Brush>| {
        let mut ids: Vec<u64> = layout
            .lines()
            .flat_map(|line| line.items())
            .filter_map(|item| match item {
                parley::PositionedLayoutItem::GlyphRun(run) => Some(run.run().font().data.id()),
                parley::PositionedLayoutItem::InlineBox(_) => None,
            })
            .collect();
        ids.dedup();
        ids.len()
    };
    let plain = cache.get_or_build_spans(
        &mut cx,
        "wide text",
        Px::<View>::new(14.0),
        Px::<View>::new(400.0),
        &[],
    );
    let plain_width = plain.width();
    assert_eq!(faces_of(plain), 1);
    let spanned = cache.get_or_build_spans(
        &mut cx,
        "wide text",
        Px::<View>::new(14.0),
        Px::<View>::new(400.0),
        std::slice::from_ref(&bold),
    );
    assert_eq!(faces_of(spanned), 2, "the span shaped no face of its own");
    assert!(spanned.width() > plain_width);
    let off = SpanShape {
        range: Span::<Byte>::from_usize_range(0..40),
        ..bold.clone()
    };
    let off = cache.get_or_build_spans(
        &mut cx,
        "wide text",
        Px::<View>::new(14.0),
        Px::<View>::new(400.0),
        &[off],
    );
    assert_eq!(faces_of(off), 1, "a range past the text shapes nothing");
    assert_eq!(cache.cache_size().get(), 3);
    cache.reset_frame_stats();
    cache.get_or_build_spans(
        &mut cx,
        "wide text",
        Px::<View>::new(14.0),
        Px::<View>::new(400.0),
        &[bold],
    );
    assert_eq!((cache.frame_hits.get(), cache.frame_misses.get()), (1, 0));
}

/// A span's indent starts each line of the paragraphs it holds that far
/// right, a wrapped line too, and narrows them by as much. The paragraph
/// after it starts at the edge again. Parley 0.10 breaks a CR LF twice, and
/// the empty paragraph between the two starts at the edge (`CANVAS-084`).
#[test]
fn an_indent_starts_each_line_of_its_paragraphs_past_it() {
    let mut cx = font_cx();
    let mut cache = TextCache::new();
    let long = "word ".repeat(20);
    let text = format!("top\r\n{long}\r\nend");
    let indent = SpanShape {
        range: Span::<Byte>::from_usize_range(5..5 + long.len() + 2),
        indent: Px::<crate::space::WholeParley>::new(12),
        ..SpanShape::default()
    };
    let layout = cache.get_or_build_spans(
        &mut cx,
        &text,
        Px::<View>::new(14.0),
        Px::<View>::new(200.0),
        &[indent],
    );
    let lines: Vec<(f32, f32)> = layout
        .lines()
        .map(|line| {
            let m = line.metrics();
            (
                m.inline_min_coord,
                m.inline_min_coord + m.advance - m.trailing_whitespace,
            )
        })
        .collect();
    // The held range ends past the second CR LF. The empty paragraph
    // inside that CR LF is held, and the one inside the first is not.
    let [(top, _), (gap, _), held @ .., (end, _)] = lines.as_slice() else {
        panic!("five paragraphs, got {lines:?}");
    };
    assert_eq!((*top, *end), (0.0, 0.0), "the paragraphs around it");
    assert_eq!(*gap, 0.0, "the empty paragraph inside the first CR LF");
    assert!(held.len() >= 2, "the paragraph wraps, got {held:?}");
    assert!(
        held.iter()
            .all(|(start, end)| *start == 12.0 && *end <= 200.0),
        "each of its lines starts past the indent, within the width: {held:?}"
    );
    let paragraphs: Vec<_> = super::paragraphs("a\r\nb\n\u{2029}")
        .map(Span::<Byte>::to_usize_range)
        .collect();
    assert_eq!(paragraphs, [0..1, 2..2, 3..4, 5..5, 8..8]);
}

/// An overflow drops the coldest layouts and keeps the hot ones
/// (`CANVAS-022`).
///
/// Clearing the cache whole would cost a full re-shape on the frame that
/// is already the busiest.
#[test]
fn an_overflow_evicts_the_coldest_layouts_and_keeps_the_rest() {
    let mut cx = font_cx();
    let mut cache = TextCache::new();
    for i in 0..10 {
        shape(&mut cache, &mut cx, &format!("cell {i}"));
    }
    // Touch the two oldest, so they are the hottest now.
    shape(&mut cache, &mut cx, "cell 0");
    shape(&mut cache, &mut cx, "cell 1");

    cache.evict_if_oversized(ambre_core::Count::new(8));
    assert_eq!(
        cache.cache_size().get(),
        6,
        "the cache trims to three quarters"
    );

    cache.reset_frame_stats();
    for hot in ["cell 0", "cell 1", "cell 9"] {
        shape(&mut cache, &mut cx, hot);
    }
    assert_eq!(
        cache.frame_misses.get(),
        0,
        "a hot layout survives the overflow"
    );
    shape(&mut cache, &mut cx, "cell 2");
    assert_eq!(cache.frame_misses.get(), 1, "the coldest layout is gone");
}

/// A layout that survives an eviction draws what it drew before
/// (`CANVAS-054`).
#[test]
fn an_eviction_changes_nothing_a_surviving_layout_draws() {
    let mut cx = font_cx();
    let mut cache = TextCache::new();
    let before = shape(&mut cache, &mut cx, "Quarterly revenue");
    assert!(before.1 > 0, "the face shaped the string");
    for i in 0..10 {
        shape(&mut cache, &mut cx, &format!("filler {i}"));
    }
    shape(&mut cache, &mut cx, "Quarterly revenue");

    cache.evict_if_oversized(ambre_core::Count::new(8));
    cache.reset_frame_stats();
    let after = shape(&mut cache, &mut cx, "Quarterly revenue");
    assert_eq!(cache.frame_hits.get(), 1, "the layout survived");
    assert_eq!(after, before);
}

/// The frame that meets a missing script shapes at once and arms the
/// fetch; the face lands on a later frame (`CANVAS-053`).
///
/// Its arrival clears the layouts, which shaped without it.
#[test]
fn a_missing_script_arms_a_fetch_and_its_face_lands_later() {
    let mut cx = font_cx();
    let mut cache = TextCache::new();
    shape(&mut cache, &mut cx, "中文");
    assert_eq!(cache.lazy_fonts_requested().get(), 1, "the fetch is armed");
    assert_eq!(
        cache.cache_size().get(),
        1,
        "the frame shaped without waiting"
    );
    assert!(
        cache.poll_lazy_fonts(&mut cx).is_empty(),
        "nothing arrived yet"
    );

    cache.loader().deliver(b"face".to_vec());
    assert_eq!(cache.poll_lazy_fonts(&mut cx).len(), 1);
    assert_eq!(cache.cache_size().get(), 0, "the stale layouts are dropped");
}

/// `CANVAS-107`: a text in the serif arms Noto Serif once. Its arrival
/// drops the layouts shaped on DejaVu Serif, so the next frame lays the
/// text out again on Noto Serif.
#[test]
fn a_serif_text_arms_noto_serif_once_and_its_arrival_lays_it_out_again() {
    let mut cx = font_cx();
    let mut cache = TextCache::new();
    shape(&mut cache, &mut cx, "Plain Latin");
    assert_eq!(
        cache.lazy_fonts_requested().get(),
        0,
        "the sans asks nothing"
    );
    let serif = ambre_core::FontFamily::Serif;
    for text in ["Dear members", "Yours faithfully"] {
        let mut look = crate::Look::body(Px::<View>::new(14.0), Px::<View>::new(400.0));
        look.family = Some(&serif);
        let _ = cache.get_or_build(&mut cx, text, look);
    }
    assert_eq!(cache.lazy_fonts_requested().get(), 1, "one face, one fetch");
    assert!(
        cache.poll_lazy_fonts(&mut cx).is_empty(),
        "nothing arrived yet"
    );
    cache.loader().deliver(b"face".to_vec());
    assert_eq!(cache.poll_lazy_fonts(&mut cx).len(), 1);
    assert_eq!(cache.cache_size().get(), 0, "the stale layouts are dropped");
}

/// `CANVAS-106`: a text at the medium weight in the sans arms the
/// medium face once. The regular and the bold weight arm nothing, and a
/// medium text in the monospace arms nothing either.
#[test]
fn a_medium_sans_text_arms_the_medium_face_once() {
    let mut cx = font_cx();
    let mut cache = TextCache::new();
    let look = |weight| crate::Look {
        weight,
        ..crate::Look::body(Px::<View>::new(14.0), Px::<View>::new(400.0))
    };
    let _ = cache.get_or_build(&mut cx, "Launch plan", look(super::FaceWeight::Regular));
    let _ = cache.get_or_build(&mut cx, "Launch plan", look(super::FaceWeight::Bold));
    assert_eq!(cache.lazy_fonts_requested().get(), 0, "no base weight asks");
    let mono = ambre_core::FontFamily::Mono;
    let _ = cache.get_or_build(
        &mut cx,
        "Launch plan",
        crate::Look {
            family: Some(&mono),
            ..look(super::FaceWeight::Medium)
        },
    );
    assert_eq!(
        cache.lazy_fonts_requested().get(),
        0,
        "the monospace ships none"
    );
    for text in ["Launch plan", "Review"] {
        let _ = cache.get_or_build(&mut cx, text, look(super::FaceWeight::Medium));
    }
    assert_eq!(cache.lazy_fonts_requested().get(), 1, "one face, one fetch");
}

/// A text in Georgia arms the fetch of Gelasio once (`CANVAS-102`). A
/// Latin text in a base family arms none.
#[test]
fn a_named_metric_family_arms_its_face_once() {
    let mut cx = font_cx();
    let mut cache = TextCache::new();
    shape(&mut cache, &mut cx, "Plain Latin");
    assert_eq!(
        cache.lazy_fonts_requested().get(),
        0,
        "a base family asks for nothing"
    );
    let georgia = ambre_core::FontFamily::from_label("Georgia");
    for text in ["Dear members", "Yours faithfully"] {
        let mut look = crate::Look::body(Px::<View>::new(14.0), Px::<View>::new(400.0));
        look.family = Some(&georgia);
        let _ = cache.get_or_build(&mut cx, text, look);
    }
    assert_eq!(cache.lazy_fonts_requested().get(), 1, "one face, one fetch");
    let span = SpanShape {
        range: Span::from_usize_range(0..4),
        family: Some(ambre_core::FontFamily::from_label("Calibri")),
        ..SpanShape::default()
    };
    let _ = cache.get_or_build_spans(
        &mut cx,
        "Body text",
        Px::<View>::new(14.0),
        Px::<View>::new(400.0),
        &[span],
    );
    assert_eq!(
        cache.lazy_fonts_requested().get(),
        2,
        "a span names its own face"
    );
    let mut bold = crate::Look::body(Px::<View>::new(14.0), Px::<View>::new(400.0));
    bold.family = Some(&georgia);
    bold.weight = super::FaceWeight::Bold;
    let _ = cache.get_or_build(&mut cx, "Dear members", bold);
    assert_eq!(
        cache.lazy_fonts_requested().get(),
        3,
        "a bold run asks for the bold file"
    );
}

/// The faces a layout of another thread missed arm their fetch once
/// each, however often the frame asks (`CANVAS-102`).
#[test]
fn the_faces_a_layout_missed_arm_their_fetch_once() {
    use ambre_draw::LazyFont;
    let mut cache = TextCache::new();
    use ambre_draw::MetricStyle;
    let gelasio = LazyFont::Metric(ambre_core::MetricFace::Gelasio, MetricStyle::Regular);
    let tinos = LazyFont::Metric(ambre_core::MetricFace::Tinos, MetricStyle::Italic);
    let missing = gelasio.as_set().with(tinos.as_set());
    cache.require_missing(missing);
    cache.require_missing(missing);
    assert_eq!(cache.lazy_fonts_requested().get(), 2);
    let mut held = TextCache::over_held_faces();
    held.require_missing(missing);
    assert_eq!(
        held.lazy_fonts_requested().get(),
        0,
        "a held cache fetches nothing"
    );
}

/// A cache over held faces arms no fetch, however often it meets a script
/// its context misses, and each new cache arms none either (`PDF-019`).
///
/// The count of the thread is the spy. A fetching cache on the same thread
/// is the control, so the count does not read zero by construction. The
/// count exists on the host only: a wasm build arms a real fetch instead.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_cache_over_held_faces_arms_no_fetch() {
    let armed = crate::fonts::fetches_armed_on_this_thread;
    let before = armed();
    for _ in 0..2 {
        let mut cx = font_cx();
        let mut cache = TextCache::over_held_faces();
        shape(&mut cache, &mut cx, "\u{4e2d}\u{6587} \u{1F44D}");
        shape(&mut cache, &mut cx, "\u{0633}\u{0644}\u{0627}\u{0645}");
        assert_eq!(cache.lazy_fonts_requested().get(), 0);
        assert!(cache.poll_lazy_fonts(&mut cx).is_empty());
    }
    assert_eq!(armed(), before, "a cache over held faces armed a fetch");

    let mut cx = font_cx();
    shape(&mut TextCache::new(), &mut cx, "\u{4e2d}\u{6587}");
    assert_eq!(armed(), before.incremented(), "the spy counts a fetch");
}

/// A lazy face fetched on the UI thread draws its script in the base
/// family the text asked for (`CANVAS-089`).
///
/// The face goes the way a fetch delivers it: armed by the text, drained
/// on a later frame, and the stale layout dropped. The text re-shaped
/// after the drain holds no glyph 0, the missing glyph of a face.
#[test]
fn a_drained_lazy_face_draws_its_script_in_the_base_family() {
    const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ambre-app/fonts/");
    let samples = [
        (
            crate::fonts::LazyFont::Cjk,
            "\u{4e2d}\u{6587}\u{304b}\u{306a}",
        ),
        (
            crate::fonts::LazyFont::Arabic,
            "\u{645}\u{631}\u{62d}\u{628}\u{627}",
        ),
        (
            crate::fonts::LazyFont::Devanagari,
            "\u{928}\u{92e}\u{938}\u{94d}\u{924}\u{947}",
        ),
        (crate::fonts::LazyFont::Emoji, "ok \u{1F44D}"),
    ];
    for (script, text) in samples {
        let mut cx = font_cx();
        let mut cache = TextCache::new();
        shape(&mut cache, &mut cx, text);
        let url = script.asset_urls().first().copied().expect("one file");
        let file = url.as_str().trim_start_matches("/fonts/");
        let face = std::fs::read(format!("{DIR}{file}")).expect("the workspace ships the face");
        cache.loader().deliver(face);
        assert_eq!(
            cache.poll_lazy_fonts(&mut cx).len(),
            1,
            "{script:?} arrived"
        );

        let layout = cache.get_or_build(
            &mut cx,
            text,
            crate::Look::body(Px::<View>::new(14.0), Px::<View>::new(400.0)),
        );
        let ids: Vec<u32> = layout
            .lines()
            .flat_map(|line| line.items())
            .flat_map(|item| match item {
                parley::PositionedLayoutItem::GlyphRun(run) => {
                    run.glyphs().map(|glyph| glyph.id).collect()
                }
                parley::PositionedLayoutItem::InlineBox(_) => Vec::new(),
            })
            .collect();
        assert!(!ids.is_empty(), "{script:?} shaped nothing");
        assert!(!ids.contains(&0), "{script:?} drew tofu: {ids:?}");
    }
}

/// An emoji closed by a presentation selector draws from the emoji face
/// once the face is drained (`CANVAS-090`). Before the drain the base
/// face draws it.
#[test]
fn a_drained_emoji_face_draws_a_selected_emoji_on_the_screen() {
    const EMOJI: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ambre-app/fonts/NotoColorEmoji.ttf"
    );
    let text = "ok \u{2764}\u{FE0F} \u{263A}\u{FE0F}";
    let mut cx = font_cx();
    let mut cache = TextCache::new();
    shape(&mut cache, &mut cx, text);
    let face = std::fs::read(EMOJI).expect("the workspace ships the face");
    let emoji_len = face.len();
    cache.loader().deliver(face);
    assert_eq!(
        cache.poll_lazy_fonts(&mut cx).len(),
        1,
        "the emoji face arrived"
    );

    let layout = cache.get_or_build(
        &mut cx,
        text,
        crate::Look::body(Px::<View>::new(14.0), Px::<View>::new(400.0)),
    );
    let glyphs: Vec<(u32, usize)> = layout
        .lines()
        .flat_map(|line| line.items())
        .flat_map(|item| match item {
            parley::PositionedLayoutItem::GlyphRun(run) => {
                let face = run.run().font().data.as_ref().len();
                run.glyphs().map(|glyph| (glyph.id, face)).collect()
            }
            parley::PositionedLayoutItem::InlineBox(_) => Vec::new(),
        })
        .collect();
    let from_emoji = glyphs.iter().filter(|(_, face)| *face == emoji_len).count();
    assert_eq!(from_emoji, 2, "{glyphs:?}");
    assert!(
        glyphs.iter().all(|(id, _)| *id != 0),
        "drew tofu: {glyphs:?}"
    );
}

/// Each alignment of one text is cached apart. A justified text is never
/// served the start-aligned layout (`CANVAS-086`).
#[test]
fn each_alignment_of_a_text_is_cached_apart() {
    let mut cx = font_cx();
    let mut cache = TextCache::new();
    let text = "word ".repeat(20);
    let all = [
        Alignment::Start,
        Alignment::End,
        Alignment::Left,
        Alignment::Center,
        Alignment::Right,
        Alignment::Justify,
    ];
    for align in all {
        cache.get_or_build(
            &mut cx,
            &text,
            crate::Look {
                align,
                ..crate::Look::body(Px::<View>::new(14.0), Px::<View>::new(120.0))
            },
        );
    }
    assert_eq!(
        cache.cache_size().get() as usize,
        all.len(),
        "two alignments shared an entry"
    );
    // Where the first line's last glyph lands: justify spreads the
    // words, so it lands further right than in the start-aligned line.
    let last_x = |layout: &parley::Layout<ambre_draw::Brush>| {
        layout
            .lines()
            .next()
            .into_iter()
            .flat_map(|line| line.items())
            .filter_map(|item| match item {
                parley::PositionedLayoutItem::GlyphRun(run) => {
                    run.positioned_glyphs().last().map(|glyph| glyph.x)
                }
                parley::PositionedLayoutItem::InlineBox(_) => None,
            })
            .last()
    };
    let start = last_x(cache.get_or_build(
        &mut cx,
        &text,
        crate::Look::body(Px::<View>::new(14.0), Px::<View>::new(120.0)),
    ));
    let justified = last_x(cache.get_or_build(
        &mut cx,
        &text,
        crate::Look {
            align: Alignment::Justify,
            ..crate::Look::body(Px::<View>::new(14.0), Px::<View>::new(120.0))
        },
    ));
    assert!(justified > start, "the justified line was not spread");
}

#[test]
fn family_labels_map_to_registered_faces() {
    // The serif is Noto Serif, by a ruling of the owner (`CANVAS-107`).
    assert_eq!(face_of(Some("Serif")), "Noto Serif");
    assert_eq!(face_of(Some("Monospace")), "DejaVu Sans Mono");
    // Sans / Default / None / any unknown label fall back to the bundled sans.
    assert_eq!(face_of(Some("Sans")), "Noto Sans");
    assert_eq!(face_of(Some("Default")), "Noto Sans");
    assert_eq!(face_of(None), "Noto Sans");
    assert_eq!(face_of(Some("Comic Sans")), "Noto Sans");
    // The CSS-generic `FontSpec` default MUST resolve to a loaded face, not be
    // passed through raw. Otherwise a sticky whose family is the default
    // shapes zero glyphs and renders invisible text. Edit mode already routed
    // through here and showed it fine. The static render bypassed it.
    assert_eq!(face_of(Some("sans-serif")), "Noto Sans");
}

#[test]
fn registered_face_names_pass_through() {
    // A request that already names a loaded face resolves to itself.
    // Routing every family through this single authority never demotes a
    // genuine serif/mono face to the sans fallback.
    // DejaVu Serif names the serif, which Noto Serif draws (`CANVAS-107`).
    assert_eq!(face_of(Some("DejaVu Serif")), "Noto Serif");
    assert_eq!(face_of(Some("Noto Serif")), "Noto Serif");
    assert_eq!(face_of(Some("DejaVu Sans Mono")), "DejaVu Sans Mono");
}
