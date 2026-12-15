use super::*;

fn code(locale: &str) -> String {
    DocumentLocale::parse(locale)
        .unwrap()
        .currency()
        .unwrap()
        .into_string()
}

/// A region names the ISO code of its currency, and a tag with
/// no region names the euro. Each code shows the symbol of its region.
#[test]
fn a_region_names_its_currency_code_and_the_code_its_symbol() {
    for (tag, iso) in [
        ("en-US", "USD"),
        ("en-GB", "GBP"),
        ("fr-CH", "CHF"),
        ("fr-CA", "CAD"),
        ("de-AT", "EUR"),
        ("en", "EUR"),
    ] {
        assert_eq!(code(tag), iso, "{tag}");
        let locale = DocumentLocale::parse(tag).unwrap();
        let kept = locale.currency().unwrap();
        assert_eq!(currency_symbol_of(&kept), locale.currency_symbol(), "{tag}");
    }
    assert_eq!(
        DocumentLocale::NONE.currency().unwrap().into_string(),
        "EUR"
    );
}

/// A code is three capital letters, and a code the table lacks shows
/// itself.
#[test]
fn a_code_is_three_capitals_and_an_unknown_one_shows_itself() {
    for text in ["", "usd", "US", "USDX", "U$D"] {
        assert!(Validated::<CurrencyCode>::parse(text).is_err(), "{text}");
    }
    let unknown = Validated::<CurrencyCode>::parse("XQQ").unwrap();
    assert_eq!(currency_symbol_of(&unknown), "XQQ");
}
