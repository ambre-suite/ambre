//! The number format codes a cell style carries: the built-in ids Excel
//! implies, and the reading and the writing of a code.

use super::*;

/// The number format codes Excel implies for the built-in ids
/// (ECMA-376 part 1, 18.8.30). An id missing here is locale-specific.
pub(super) fn builtin_code(id: u32) -> Option<&'static str> {
    Some(match id {
        0 => "General",
        1 => "0",
        2 => "0.00",
        3 => "#,##0",
        4 => "#,##0.00",
        9 => "0%",
        10 => "0.00%",
        11 => "0.00E+00",
        12 => "# ?/?",
        13 => "# ??/??",
        14 => "mm-dd-yy",
        15 => "d-mmm-yy",
        16 => "d-mmm",
        17 => "mmm-yy",
        18 => "h:mm AM/PM",
        19 => "h:mm:ss AM/PM",
        20 => "h:mm",
        21 => "h:mm:ss",
        22 => "m/d/yy h:mm",
        37 => "#,##0 ;(#,##0)",
        38 => "#,##0 ;[Red](#,##0)",
        39 => "#,##0.00;(#,##0.00)",
        40 => "#,##0.00;[Red](#,##0.00)",
        45 => "mm:ss",
        46 => "[h]:mm:ss",
        47 => "mmss.0",
        48 => "##0.0E+0",
        49 => "@",
        _ => return None,
    })
}

/// The number format a code reads as: a family where the code is one of a
/// family's own, a pattern otherwise.
pub(crate) fn number_format_of(code: &str) -> NumberFormat {
    let decimals_after = |prefix: &str, suffix: &str| -> Option<Bounded<Decimals>> {
        let rest = code.strip_prefix(prefix)?.strip_suffix(suffix)?;
        if rest.is_empty() {
            return Bounded::new(0);
        }
        let zeros = rest.strip_prefix('.')?;
        if zeros.is_empty() || !zeros.bytes().all(|b| b == b'0') {
            return None;
        }
        Bounded::new(u8::try_from(zeros.len()).ok()?)
    };
    match code {
        "General" | "general" => return NumberFormat::General,
        "@" => return NumberFormat::Text,
        "# ?/?" | "# ??/??" => return NumberFormat::Fraction,
        "mm-dd-yy" | "yyyy-mm-dd" | "yyyy\\-mm\\-dd" => return NumberFormat::Date,
        "h:mm:ss" | "hh:mm:ss" => return NumberFormat::Time,
        _ => {}
    }
    // The `#,##0` family groups the whole part.
    for (whole, grouping) in [("0", Grouping::Ungrouped), ("#,##0", Grouping::Grouped)] {
        if let Some(d) = decimals_after(whole, "%") {
            return NumberFormat::Percent(d, grouping);
        }
        if let Some(d) = decimals_after(whole, "") {
            return NumberFormat::Number(d, grouping);
        }
    }
    if let Some(d) = decimals_after("0", "E+00") {
        return NumberFormat::Scientific(d);
    }
    Validated::<FormatCode>::parse(code.to_owned())
        .map_or(NumberFormat::General, NumberFormat::Custom)
}

/// The code a number format writes as, and whether the code only
/// approximates the family.
pub(crate) fn code_of(format: &NumberFormat) -> (String, Outcome) {
    let zeros = |d: Bounded<Decimals>| -> String {
        if d.get() == 0 {
            String::new()
        } else {
            format!(".{}", "0".repeat(usize::from(d.get())))
        }
    };
    // The whole part: grouped by the reader's mark, which the code spells
    // as a comma whatever the locale.
    let whole = |g: Grouping| match g {
        Grouping::Ungrouped => "0",
        Grouping::Grouped => "#,##0",
    };
    match format {
        NumberFormat::General => ("General".to_owned(), Outcome::Carried),
        NumberFormat::Number(d, g) => (format!("{}{}", whole(*g), zeros(*d)), Outcome::Carried),
        // Trame draws the currency of the reader's locale; the file names
        // the generic currency sign, which Excel draws in its own locale.
        NumberFormat::Currency(d, g) => (
            format!("{}{} [$\u{a4}]", whole(*g), zeros(*d)),
            Outcome::Approximated,
        ),
        NumberFormat::Percent(d, g) => (format!("{}{}%", whole(*g), zeros(*d)), Outcome::Carried),
        NumberFormat::Scientific(d) => (format!("0{}E+00", zeros(*d)), Outcome::Carried),
        NumberFormat::Fraction => ("# ?/?".to_owned(), Outcome::Carried),
        NumberFormat::Date => ("yyyy-mm-dd".to_owned(), Outcome::Carried),
        NumberFormat::Time => ("hh:mm:ss".to_owned(), Outcome::Carried),
        NumberFormat::Text => ("@".to_owned(), Outcome::Carried),
        NumberFormat::Custom(code) => (code.as_str().to_owned(), Outcome::Carried),
    }
}

/// Whether a number format shows its value as a calendar date. A 1904
/// workbook moves the serial of such a cell to the 1900 date system. A time
/// of day and an elapsed time read the same in both systems, and stay.
pub(crate) fn is_calendar_date(format: &NumberFormat) -> bool {
    match format {
        NumberFormat::Date => true,
        NumberFormat::Custom(code) => {
            let mut in_quote = false;
            let mut in_bracket = false;
            code.as_str().chars().any(|c| {
                match c {
                    '"' => in_quote = !in_quote,
                    '[' => in_bracket = true,
                    ']' => in_bracket = false,
                    _ => {}
                }
                !in_quote && !in_bracket && matches!(c.to_ascii_lowercase(), 'd' | 'y')
            })
        }
        _ => false,
    }
}

/// The built-in id of a code, when one implies it.
pub(super) fn builtin_id(code: &str) -> Option<u32> {
    (0..=49).find(|&id| builtin_code(id) == Some(code))
}
