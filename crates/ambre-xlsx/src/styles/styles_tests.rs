use super::*;
use crate::styles::palette::apply_tint;
use crate::styles::read::{read_alignment, read_clip};

/// A cell format of each wrapping reads back as that wrapping, and only
/// a clip writes the extension.
#[test]
fn a_clip_survives_a_write_and_a_read() {
    for wrap in [Wrapping::Overflow, Wrapping::Wrap, Wrapping::Clip] {
        let style = CellStyle {
            wrap,
            ..CellStyle::default()
        };
        let mut report = Report::default();
        let part = write(&[CellStyle::default(), style.clone()], &[], &mut report);
        assert_eq!(
            report
                .count(XlsxConstruct::Clip, Outcome::Approximated)
                .get(),
            u32::from(wrap == Wrapping::Clip),
            "{wrap:?}: the report names a clip alone"
        );
        assert_eq!(
            part.contains("<ambre:clip/>"),
            wrap == Wrapping::Clip,
            "{wrap:?}: {part}"
        );
        let root = crate::xml::parse_tree(part.as_bytes()).expect("the part parses");
        let xf = root
            .child("cellXfs")
            .and_then(|x| x.children("xf").nth(1))
            .expect("the second cell format");
        let mut back = CellStyle::default();
        read_alignment(xf.child("alignment"), &mut back, &mut report);
        read_clip(xf, &mut back);
        assert_eq!(back.wrap, wrap, "{part}");
    }
}

#[test]
fn a_family_code_reads_as_its_family_and_any_other_as_a_pattern() {
    let d = |n: u8| Bounded::<Decimals>::new(n).unwrap_or(Bounded::MIN);
    let (plain, grouped) = (Grouping::Ungrouped, Grouping::Grouped);
    assert_eq!(number_format_of("0.00"), NumberFormat::Number(d(2), plain));
    assert_eq!(number_format_of("0%"), NumberFormat::Percent(d(0), plain));
    assert_eq!(
        number_format_of("0.000E+00"),
        NumberFormat::Scientific(d(3))
    );
    assert_eq!(number_format_of("@"), NumberFormat::Text);
    assert!(matches!(
        number_format_of("#,##0.00 \"kg\""),
        NumberFormat::Custom(_)
    ));
    for format in [
        NumberFormat::Number(d(3), plain),
        NumberFormat::Percent(d(1), plain),
        NumberFormat::Number(d(2), grouped),
        NumberFormat::Scientific(d(2)),
        NumberFormat::Date,
        NumberFormat::Time,
        NumberFormat::Text,
        NumberFormat::Fraction,
        NumberFormat::General,
    ] {
        assert_eq!(number_format_of(&code_of(&format).0), format);
    }
}

/// The `#,##0` family reads as a grouped family, and a
/// grouped family writes back the code it was read from.
#[test]
fn the_grouped_family_round_trips_its_code() {
    let d = |n: u8| Bounded::<Decimals>::new(n).unwrap_or(Bounded::MIN);
    let grouped = Grouping::Grouped;
    for (code, format) in [
        ("#,##0", NumberFormat::Number(d(0), grouped)),
        ("#,##0.00", NumberFormat::Number(d(2), grouped)),
        ("#,##0%", NumberFormat::Percent(d(0), grouped)),
        ("#,##0.0%", NumberFormat::Percent(d(1), grouped)),
    ] {
        assert_eq!(number_format_of(code), format, "{code}");
        assert_eq!(code_of(&format).0, code);
    }
    // The built-in ids 3 and 4 are the same codes.
    assert_eq!(builtin_code(3), Some("#,##0"));
    assert_eq!(builtin_code(4), Some("#,##0.00"));
    let plain_currency = NumberFormat::Currency(d(2), Grouping::Ungrouped);
    assert_eq!(code_of(&plain_currency).0, "0.00 [$\u{a4}]");
}

#[test]
fn a_date_pattern_is_a_calendar_date_and_a_duration_is_not() {
    let custom = |c: &str| {
        NumberFormat::Custom(
            Validated::<FormatCode>::parse(c.to_owned()).unwrap_or_else(|_| panic!("{c}")),
        )
    };
    assert!(is_calendar_date(&custom("d-mmm-yy")));
    assert!(!is_calendar_date(&custom("0.00 \"days\"")));
    assert!(!is_calendar_date(&custom("[Red]0.00")));
    assert!(!is_calendar_date(&custom("[h]:mm:ss")));
    assert!(!is_calendar_date(&NumberFormat::Time));
}

#[test]
fn a_tint_lightens_or_darkens_the_colour() {
    let blue = Rgb::from_bits(0x4472C4);
    assert_eq!(apply_tint(blue, 0.0), blue);
    let lighter = apply_tint(blue, 0.8).channels();
    let darker = apply_tint(blue, -0.5).channels();
    assert!(lighter.iter().zip(blue.channels()).all(|(l, b)| *l >= b));
    assert!(darker.iter().zip(blue.channels()).all(|(d, b)| *d <= b));
    assert_eq!(
        apply_tint(Rgb::from_bits(0x000000), 1.0),
        Rgb::from_bits(0xFFFFFF)
    );
}

/// A differential format reads its weight, its text colour
/// and its fill. One that also sets an italic says the loss. Each writes
/// back as it read.
#[test]
fn a_differential_format_reads_what_trame_draws() {
    let highlight = Highlight {
        fg: Some(Rgb::from_bits(0x9c_00_06)),
        bg: Some(Rgb::from_bits(0xff_c7_ce)),
        weight: Weight::Bold,
    };
    let mut report = Report::default();
    let part = write(&[CellStyle::default()], &[highlight], &mut report);
    let part = part.replace("<b/>", "<b/><i/>");
    let root = crate::xml::parse_tree(part.as_bytes()).expect("the part parses");
    let palette = Palette::new(Theme::default(), Some(&root));
    let read = read(Some(&root), &palette, &mut report);
    assert_eq!(
        read.dxfs,
        vec![(highlight, Outcome::Approximated)],
        "{part}"
    );
    let plain = write(&[CellStyle::default()], &[highlight], &mut report);
    let root = crate::xml::parse_tree(plain.as_bytes()).expect("the part parses");
    let read = super::read(Some(&root), &palette, &mut report);
    assert_eq!(read.dxfs, vec![(highlight, Outcome::Carried)]);
}
