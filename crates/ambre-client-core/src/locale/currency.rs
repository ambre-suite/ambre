//! The ISO 4217 code a currency cell keeps, and the symbol it shows
//! (`CHROME-381`).

use super::*;

/// The rule of an ISO 4217 currency code: three capital ASCII letters. A
/// `Validated<CurrencyCode>` holds one.
pub enum CurrencyCode {}

/// A text that is no ISO 4217 code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("a currency is three capital letters")]
pub struct NotACurrencyCode;

impl ambre_core::validated::Rule for CurrencyCode {
    type Error = NotACurrencyCode;

    // A code names a currency, never the content of a cell.
    const LOGGED_AS: Option<&'static str> = Some("CurrencyCode");

    fn admit(text: String) -> Result<String, NotACurrencyCode> {
        if text.len() == 3 && text.bytes().all(|b| b.is_ascii_uppercase()) {
            Ok(text)
        } else {
            Err(NotACurrencyCode)
        }
    }
}

/// The code of the euro, the currency of a locale that names no region
/// (`CHROME-381`).
const EURO_CODE: &str = "EUR";

/// The symbol a cell shows for `code`, as CLDR names it. A code the table
/// lacks shows itself.
#[must_use]
pub fn currency_symbol_of(code: &Validated<CurrencyCode>) -> &str {
    let code = code.as_str();
    if code == EURO_CODE {
        return EURO;
    }
    place_in(table::CURRENCY_CODES, 3, code)
        .and_then(symbol_at)
        .unwrap_or(code)
}

/// The place of `key` in `packed`, a run of keys of `width` bytes each. One
/// search serves the regions and the codes, so Main carries one copy.
fn place_in(packed: &str, width: usize, key: &str) -> Option<usize> {
    (0..packed.len() / width).find(|i| packed.get(i * width..i * width + width) == Some(key))
}

/// The symbol of the code at `place` in the table. An empty entry stands for
/// the code itself.
fn symbol_at(place: usize) -> Option<&'static str> {
    let symbol = table::CURRENCY_SYMBOLS.split_terminator('|').nth(place)?;
    if symbol.is_empty() {
        table::CURRENCY_CODES.get(place * 3..place * 3 + 3)
    } else {
        Some(symbol)
    }
}

/// The currencies a shared sign names when the document tenders none of them:
/// the dollar, the pound, the yen and the won.
const SIGNS_FIRST: [&str; 4] = ["USD", "GBP", "JPY", "KRW"];

/// The currency whose sign opens or ends `text`, and the rest of it.
///
/// A sign with letters, `CHF` or `kr`, names the currency of `document` alone.
/// Any other would turn a word before a number into money. One lone letter is
/// no sign, so `Q1` stays a text in Guatemala.
pub(super) fn take_currency<'t>(
    text: &'t str,
    document: &DocumentLocale,
) -> Option<(Validated<CurrencyCode>, &'t str)> {
    let around = |sign: &str| text.strip_prefix(sign).or_else(|| text.strip_suffix(sign));
    let home = document.currency()?;
    let own = [document.currency_symbol(), home.as_str()];
    let mut own = own
        .into_iter()
        .filter(|sign| sign.chars().count() > 1 || !sign.chars().any(char::is_alphabetic));
    if let Some(rest) = own.find_map(around) {
        return Some((home.clone(), rest));
    }
    if let Some(rest) = around(EURO) {
        return Some((Validated::parse(EURO_CODE).ok()?, rest));
    }
    let codes = || {
        (0..table::CURRENCY_CODES.len() / 3)
            .filter_map(|place| table::CURRENCY_CODES.get(place * 3..place * 3 + 3))
    };
    SIGNS_FIRST.into_iter().chain(codes()).find_map(|code| {
        let sign = place_in(table::CURRENCY_CODES, 3, code).and_then(symbol_at)?;
        let bare = !sign.chars().any(char::is_alphanumeric);
        let rest = bare.then(|| around(sign)).flatten()?;
        Some((Validated::parse(code).ok()?, rest))
    })
}

impl DocumentLocale {
    /// The place in the table of the currency this locale's region tenders,
    /// `None` for the euro.
    fn currency_place(&self) -> Option<usize> {
        let region = self.tag().and_then(region_subtag)?;
        let place = place_in(table::CURRENCY_REGIONS, 2, &region)?;
        table::CURRENCY_OF.get(place).map(|&code| usize::from(code))
    }

    /// The ISO 4217 code of the currency this locale's region tenders. A tag
    /// with no known region takes the euro (`CHROME-381`). A cell given the
    /// Currency format keeps it. `None` only for a table that
    /// holds a malformed code, which `just locale-table` refuses to write.
    #[must_use]
    pub fn currency(&self) -> Option<Validated<CurrencyCode>> {
        let code = self
            .currency_place()
            .and_then(|place| table::CURRENCY_CODES.get(place * 3..place * 3 + 3))
            .unwrap_or(EURO_CODE);
        Validated::parse(code).ok()
    }

    /// The currency symbol of this locale, as CLDR names it: the currency
    /// its region tenders. A tag with no known region takes the euro
    /// (`CHROME-381`).
    #[must_use]
    pub fn currency_symbol(&self) -> &'static str {
        self.currency_place().and_then(symbol_at).unwrap_or(EURO)
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "currency_tests.rs"]
mod tests;
