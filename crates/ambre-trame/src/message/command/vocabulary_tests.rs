use super::{CsvDelimiter, DefinedName, SheetName, SheetNameRefusal};
use ambre_core::Validated;

/// A sheet name, its key and a defined name print their length alone in
/// `Debug`, and none of the text a user typed.
#[test]
fn a_name_of_a_workbook_prints_its_length_alone() {
    let sheet = SheetName::new("Payroll").unwrap();
    assert_eq!(format!("{sheet:?}"), "SheetName(7 chars)");
    assert_eq!(format!("{:?}", sheet.key()), "SheetNameKey(7 chars)");
    let name = Validated::<DefinedName>::parse("TOTAL").unwrap();
    assert_eq!(format!("{name:?}"), "5 chars");
    let refused = Validated::<DefinedName>::parse("Q3 layoffs").unwrap_err();
    assert_eq!(format!("{refused:?}"), "InvalidDefinedName(10 chars)");
    assert!(refused.to_string().contains("Q3 layoffs"));
}

/// A sheet whose document holds no name shows its id, verbatim.
#[test]
fn a_sheet_with_no_name_shows_its_id() {
    let id = ambre_core::id::Id::<ambre_core::id::Sheet>::from_text("s0_a1b2".to_owned());
    assert_eq!(
        SheetName::of_id(&id),
        SheetName::stored("s0_a1b2".to_owned())
    );
}

/// A defined name travels as its bare text, and a decode refuses a text
/// without a name's shape, as the parse does.
#[test]
fn a_defined_name_travels_as_its_text() {
    let name = Validated::<DefinedName>::parse("Total_1").unwrap();
    assert_eq!(serde_json::to_string(&name).unwrap(), "\"Total_1\"");
    assert_eq!(
        postcard::to_allocvec(&name).unwrap(),
        postcard::to_allocvec("Total_1").unwrap()
    );
    assert!(serde_json::from_str::<Validated<DefinedName>>("\"1st\"").is_err());
}

/// The Excel rule: 1 to 31 characters, none of `: \ / ? * [ ]`, and no
/// apostrophe at either end (`TRAME-234`).
#[test]
fn a_sheet_name_follows_the_excel_rule() {
    for name in [
        "Sheet1",
        "My Sheet",
        "Bob's",
        "a",
        "x".repeat(31).as_str(),
        "\u{e9}t\u{e9} 2026",
    ] {
        assert_eq!(
            SheetName::new(name).map(|n| n.as_str().to_owned()),
            Ok(name.to_owned())
        );
    }
    assert_eq!(SheetName::new(""), Err(SheetNameRefusal::Empty));
    assert_eq!(SheetName::new("   "), Err(SheetNameRefusal::Empty));
    assert_eq!(
        SheetName::new(&"x".repeat(32)),
        Err(SheetNameRefusal::TooLong)
    );
    assert_eq!(
        SheetName::new(&"\u{e9}".repeat(32)),
        Err(SheetNameRefusal::TooLong)
    );
    for c in [':', '\\', '/', '?', '*', '[', ']'] {
        assert_eq!(
            SheetName::new(&format!("a{c}b")),
            Err(SheetNameRefusal::Forbidden(c)),
            "{c:?} is refused"
        );
    }
    assert_eq!(
        SheetName::new("'Data"),
        Err(SheetNameRefusal::EdgeApostrophe)
    );
    assert_eq!(
        SheetName::new("Data'"),
        Err(SheetNameRefusal::EdgeApostrophe)
    );
}

/// Two names that differ only in case share one key (`TRAME-078`).
#[test]
fn a_sheet_name_key_ignores_case() -> Result<(), SheetNameRefusal> {
    let data = SheetName::new("Data")?;
    assert_eq!(data.key(), SheetName::new("DATA")?.key());
    assert_eq!(data.key(), SheetName::new("data")?.key());
    assert_eq!(
        SheetName::new("\u{c9}t\u{e9}")?.key(),
        SheetName::new("\u{e9}T\u{c9}")?.key()
    );
    assert_ne!(data.key(), SheetName::new("Data2")?.key());
    Ok(())
}

/// A numbered variant stays within the 31 characters, so it is a name a
/// create can store (`TRAME-234`).
#[test]
fn a_numbered_variant_is_a_valid_name() -> Result<(), SheetNameRefusal> {
    let short = SheetName::new("Data")?;
    let taken = [short.key()];
    assert_eq!(
        short.free_variant(|key| taken.contains(key)).as_str(),
        "Data (2)"
    );
    let long = SheetName::new(&"x".repeat(31))?;
    let variant = long.free_variant(|key| *key == long.key());
    assert_eq!(variant.as_str(), format!("{} (2)", "x".repeat(27)));
    assert_eq!(SheetName::new(variant.as_str()).as_ref(), Ok(&variant));
    Ok(())
}

/// The cap counts characters, not bytes: a name of 31 accented letters
/// is a name, and its variant keeps 27 of them.
#[test]
fn the_cap_counts_characters_not_bytes() -> Result<(), SheetNameRefusal> {
    let accented = SheetName::new(&"\u{e9}".repeat(31))?;
    assert_eq!(
        SheetName::new(&"\u{e9}".repeat(32)),
        Err(SheetNameRefusal::TooLong)
    );
    let variant = accented.free_variant(|key| *key == accented.key());
    assert_eq!(variant.as_str(), format!("{} (2)", "\u{e9}".repeat(27)));
    Ok(())
}

#[test]
fn a_name_is_a_letter_or_underscore_then_word_characters() {
    for name in ["TOTAL", "_TOTAL_2", "a", "_", "A1", "TRUE"] {
        assert!(
            Validated::<DefinedName>::parse(name).is_ok(),
            "{name:?} has a name's shape"
        );
    }
    for text in ["", "1TOTAL", "MY TOTAL", "TOTAL!", "TÔTAL", "A-B"] {
        assert!(
            Validated::<DefinedName>::parse(text).is_err(),
            "{text:?} is refused"
        );
    }
}

/// A separator never opens a quote, ends a record or cuts a character
/// (`TRAME-IO-049`).
#[test]
fn a_separator_is_an_ascii_byte_that_neither_quotes_nor_ends_a_record() {
    for byte in *b",;\t| " {
        assert_eq!(CsvDelimiter::new(byte).map(CsvDelimiter::byte), Ok(byte));
    }
    for byte in [b'"', b'\r', b'\n', 0x80, 0xff] {
        assert!(CsvDelimiter::new(byte).is_err(), "{byte:#04x} is refused");
    }
    let refused = CsvDelimiter::new(b'"').expect_err("a quote");
    assert_eq!(refused.get(), b'"');
    assert_eq!(refused.to_string(), "byte 0x22 cannot separate CSV fields");
    assert_eq!(format!("{refused:?}"), "InvalidCsvDelimiter(34)");
}
