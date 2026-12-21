use super::{FontFamily, FontSize, FontWeight, MetricFace, Weight, WordBreak, Wrapping};

#[test]
fn each_named_family_maps_to_its_metric_face() {
    let map = [
        ("Georgia", MetricFace::Gelasio),
        ("Calibri", MetricFace::Carlito),
        ("Cambria", MetricFace::Caladea),
        ("Arial", MetricFace::Arimo),
        ("Times New Roman", MetricFace::Tinos),
        ("Times", MetricFace::Tinos),
        ("Courier New", MetricFace::Cousine),
        ("Courier", MetricFace::Cousine),
        ("Garamond", MetricFace::EbGaramond),
    ];
    for (label, face) in map {
        assert_eq!(
            FontFamily::from_label(label).metric_face(),
            Some(face),
            "{label}"
        );
        // A spelling that differs in ASCII case names the same family.
        let upper = FontFamily::from_label(&label.to_ascii_uppercase());
        assert_eq!(upper.metric_face(), Some(face), "{label}");
        // The face name reads as its own face, so the map is idempotent.
        let own = FontFamily::from_label(face.face_name());
        assert_eq!(own.metric_face(), Some(face), "{label}");
    }
    for label in ["Comic Sans MS", "Helvetica Neue", "Georgian", ""] {
        assert_eq!(
            FontFamily::from_label(label).metric_face(),
            None,
            "{label:?}"
        );
    }
    for family in [FontFamily::Sans, FontFamily::Serif, FontFamily::Mono] {
        assert_eq!(family.metric_face(), None);
    }
}

#[test]
fn the_shown_label_names_the_family_and_its_face() {
    let shown = |label: &str| FontFamily::from_label(label).shown_label();
    assert_eq!(shown("Georgia"), "Georgia (Gelasio)");
    assert_eq!(shown("Times New Roman"), "Times New Roman (Tinos)");
    assert_eq!(shown("Gelasio"), "Gelasio");
    assert_eq!(shown("Comic Sans MS"), "Comic Sans MS");
}
use crate::{Bounded, Doc, Px};

/// A weight lies on the CSS scale, and bold starts at 700.
#[test]
fn a_font_weight_lies_on_the_css_scale() {
    assert_eq!(Bounded::<FontWeight>::new(0), None);
    assert_eq!(Bounded::<FontWeight>::new(1001), None);
    assert_eq!(
        Bounded::<FontWeight>::new(700),
        Some(Bounded::<FontWeight>::BOLD)
    );
    assert!(Bounded::<FontWeight>::new(800).is_some_and(Bounded::<FontWeight>::is_bold));
    assert!(!Bounded::<FontWeight>::new(600).is_some_and(Bounded::<FontWeight>::is_bold));
    assert_eq!(
        Bounded::<FontWeight>::of(Weight::Regular),
        Bounded::<FontWeight>::REGULAR
    );
    assert_eq!(
        Bounded::<FontWeight>::of(Weight::Bold),
        Bounded::<FontWeight>::BOLD
    );
    assert!(Bounded::<FontWeight>::try_new(0).is_err());
}

#[test]
fn twelve_points_are_sixteen_pixels() {
    assert_eq!(
        FontSize::from_whole_points(12).to_px(),
        Px::<Doc>::new(16.0)
    );
    assert_eq!(FontSize::from_whole_points(9).to_px(), Px::<Doc>::new(12.0));
}

#[test]
fn a_size_outside_the_range_is_refused() {
    assert_eq!(FontSize::new(f32::NAN), None);
    assert_eq!(FontSize::new(f32::INFINITY), None);
    assert_eq!(FontSize::new(-1.0), None);
    assert_eq!(FontSize::new(0.0), Some(FontSize::from_whole_points(0)));
}

#[test]
fn a_size_serializes_as_its_points() {
    let size = FontSize::from_whole_points(14);
    let bytes = postcard::to_allocvec(&size).unwrap();
    assert_eq!(bytes, postcard::to_allocvec(&14.0_f32).unwrap());
    assert_eq!(postcard::from_bytes::<FontSize>(&bytes).unwrap(), size);
    let nan = postcard::to_allocvec(&f32::NAN).unwrap();
    assert!(postcard::from_bytes::<FontSize>(&nan).is_err());
    let refused = FontSize::try_from(-2.0).expect_err("negative");
    assert_eq!(refused.get(), -2.0);
    assert_eq!(
        refused.to_string(),
        "a font size must be a finite, non-negative number of points, not -2"
    );
    assert_eq!(format!("{refused:?}"), "InvalidFontSize(-2.0)");
}

/// A stored size past the cap reads as the cap (`CANVAS-088`). A peer
/// cannot ask for a glyph a million points high, and an earlier style
/// still decodes.
#[test]
fn a_size_past_the_cap_reads_as_the_cap() {
    let huge = postcard::to_allocvec(&1.0e6_f32).unwrap();
    assert_eq!(postcard::from_bytes::<FontSize>(&huge), Ok(FontSize::MAX));
    assert_eq!(FontSize::MAX.points(), 4000.0);
    assert_eq!(FontSize::new(1.0e6), Some(FontSize::MAX));
    assert_eq!(FontSize::from_whole_points(u16::MAX), FontSize::MAX);
    let at_cap = postcard::to_allocvec(&FontSize::MAX).unwrap();
    assert_eq!(at_cap, postcard::to_allocvec(&4000.0_f32).unwrap());
    let cap = FontSize::from_whole_points(409);
    assert_eq!(FontSize::from_whole_points(410).at_most(cap), cap);
    let under = FontSize::from_whole_points(408);
    assert_eq!(under.at_most(cap), under);
    let in_range = postcard::to_allocvec(&7.5_f32).unwrap();
    let size = postcard::from_bytes::<FontSize>(&in_range).unwrap();
    assert_eq!(size.points(), 7.5);
    assert_eq!(postcard::to_allocvec(&size).unwrap(), in_range);
}

#[test]
fn a_size_in_whole_points_keeps_the_bytes_of_a_u16() {
    #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
    struct Stored(#[serde(with = "super::whole_points")] Option<FontSize>);
    let stored = Stored(Some(FontSize::from_whole_points(14)));
    let bytes = postcard::to_allocvec(&stored).unwrap();
    assert_eq!(bytes, postcard::to_allocvec(&Some(14_u16)).unwrap());
    assert_eq!(postcard::from_bytes::<Stored>(&bytes).unwrap(), stored);
}

#[test]
fn every_spelling_of_a_family_reads_as_it_and_stores_one() {
    for label in ["", "Default", "Sans", "sans-serif", "Noto Sans"] {
        assert_eq!(FontFamily::from_label(label), FontFamily::Sans, "{label:?}");
    }
    assert_eq!(FontFamily::from_label("serif"), FontFamily::Serif);
    assert_eq!(FontFamily::from_label("Monospace"), FontFamily::Mono);
    assert_eq!(FontFamily::Sans.picker_label(), Some("Noto Sans"));
    assert_eq!(FontFamily::Serif.label(), "Serif");
    assert_eq!(FontFamily::Mono.label(), "Monospace");
    let other = FontFamily::from_label("Comic Sans MS");
    assert_eq!(other.picker_label(), None);
    assert_eq!(other.label(), "Comic Sans MS");
    let bytes = postcard::to_allocvec(&FontFamily::Sans).unwrap();
    assert_eq!(bytes, postcard::to_allocvec("sans-serif").unwrap());
    for family in [FontFamily::Sans, FontFamily::Serif, FontFamily::Mono, other] {
        let bytes = postcard::to_allocvec(&family).unwrap();
        assert_eq!(postcard::from_bytes::<FontFamily>(&bytes).unwrap(), family);
    }
}

/// A wrapping encodes overflow and wrap as the bytes of a word break,
/// and a word break decodes as the matching wrapping.
#[test]
fn a_word_break_record_reads_as_its_wrapping() {
    for (flag, wrapping) in [
        (WordBreak::Whole, Wrapping::Overflow),
        (WordBreak::Anywhere, Wrapping::Wrap),
    ] {
        let bytes = postcard::to_allocvec(&flag).expect("encodes");
        assert_eq!(postcard::to_allocvec(&wrapping).expect("encodes"), bytes);
        assert_eq!(
            postcard::from_bytes::<Wrapping>(&bytes).expect("decodes"),
            wrapping
        );
        assert_eq!(wrapping.word_break(), flag);
    }
    let clip = postcard::to_allocvec(&Wrapping::Clip).expect("encodes");
    assert_eq!(
        postcard::from_bytes::<Wrapping>(&clip).expect("decodes"),
        Wrapping::Clip
    );
    assert_eq!(Wrapping::Clip.word_break(), WordBreak::Whole);
}

/// A face of the same widths keeps a family exact. A face of other widths,
/// or no face, approximates it (`ambre-spec-prose-import-export.md section 3`).
#[test]
fn only_a_face_of_other_widths_or_none_approximates_a_family() {
    for label in ["Calibri", "Arial", "Times New Roman", "Georgia"] {
        assert!(!FontFamily::from_label(label).is_approximated(), "{label}");
    }
    for label in ["Garamond", "Comic Sans MS"] {
        assert!(FontFamily::from_label(label).is_approximated(), "{label}");
    }
    for family in [FontFamily::Sans, FontFamily::Serif, FontFamily::Mono] {
        assert!(!family.is_approximated());
    }
}

/// Word for Windows sets Helvetica in Arial, which Arimo stands in for. A
/// line of Helvetica is as high and as long as a line of Arial.
#[test]
fn helvetica_is_set_in_the_face_that_stands_in_for_arial() {
    assert_eq!(MetricFace::for_label("Helvetica"), Some(MetricFace::Arimo));
}
