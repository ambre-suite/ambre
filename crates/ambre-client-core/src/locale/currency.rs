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
