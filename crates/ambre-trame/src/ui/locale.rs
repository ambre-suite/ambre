// ambre-trame/src/ui/locale.rs
// What the chrome says about the locale a reader sees and types in
// (`ambre-spec-locale.md`). Pure functions, so the host tests read them; the
// chrome only mounts their text.

use ambre_client_core::{DateAmbiguity, DocumentLocale, ReaderLocale};

/// The workbook's locale and the reader's half, as the last
/// [`TrameEvent::LocaleState`](crate::TrameEvent::LocaleState) named them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocaleView {
    /// The workbook's locale.
    pub document: DocumentLocale,
    /// The reader's own locale and convention.
    pub reader: ReaderLocale,
}

/// The tag a reader reads for `locale`, or the words for none.
fn spelled(locale: &DocumentLocale) -> &str {
    locale
        .as_str()
        .unwrap_or(ambre_commands::tr!("no language", "aucune langue"))
}

/// The notice a view shows when it formats in a locale other than the
/// workbook's (`LOCALE-021`), `None` when the two agree. The words are the
/// interface's, never the workbook's (`LOCALE-003`).
#[must_use]
pub fn locale_notice(view: &LocaleView) -> Option<String> {
    view.reader.shows_another(&view.document).then(|| {
        ambre_commands::trf!(
            "Numbers shown in {}; the document is in {}",
            "Nombres affich\u{e9}s en {}\u{a0}; le document est en {}",
            spelled(view.reader.shown(&view.document)),
            spelled(&view.document)
        )
    })
}

/// The long form of a numeric date being typed whose day and month could
/// swap, in the reader's own language (`LOCALE-022`). `None` for any other
/// text, so the edit bar shows nothing.
#[must_use]
pub fn date_preview(typed: &str, view: &LocaleView) -> Option<String> {
    let date = view
        .reader
        .typed(&view.document)
        .forms()
        .typed_date(typed)?;
    if date.ambiguity != DateAmbiguity::Swappable {
        return None;
    }
    let own = view.reader.own.forms();
    Some(own.long_date(date.year, date.month, date.day))
}

/// The unit tests of the locale module.
#[cfg(test)]
#[path = "locale_tests.rs"]
mod tests;
