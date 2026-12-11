//! The interface language of the page (`SETTINGS-024`, `SETTINGS-033`).
//!
//! The page holds one language at a time. The launcher sets it from the boot
//! hint before the first frame, and again from every settings change. Every
//! view of a label reads it through [`language`], which a reactive scope
//! tracks, so a change redraws each label that read it.

use ambre_client_core::DocumentLocale;
use ambre_commands::Locale;
use leptos::prelude::{ArcTrigger, Notify, Track};

thread_local! {
    // The UI thread alone draws labels. `ambre_commands` holds the language
    // itself, so a view the host compiles reads it too. A trigger beside it
    // lets a reactive scope track it, and costs Main less than a signal of
    // `Locale`. A signal of a new type compiles its own copy of the reactive
    // code. The `Arc` trigger needs no reactive owner, so an event handler
    // reads it as a view does.
    static CHANGED: ArcTrigger = ArcTrigger::new();
}

/// The interface language of the page. Inside a reactive scope, the scope
/// tracks it and runs again on a change.
#[must_use]
pub fn language() -> Locale {
    CHANGED.with(Track::track);
    ambre_commands::shown_locale()
}

/// Make `locale` the interface language of the page.
pub fn set_language(locale: Locale) {
    if ambre_commands::shown_locale() != locale {
        ambre_commands::show_locale(locale);
        CHANGED.with(Notify::notify);
    }
}

/// The language the page shows for a stored tag. A tag of none takes the
/// browser's language (`SETTINGS-024`). A French tag, of any region, shows
/// French; every other tag shows English, the language every label is
/// declared in.
#[must_use]
pub fn interface_locale(stored: &DocumentLocale, browser: &DocumentLocale) -> Locale {
    let tag = stored.as_str().or(browser.as_str()).unwrap_or_default();
    let primary = tag.split(['-', '_']).next().unwrap_or_default();
    if primary.eq_ignore_ascii_case("fr") {
        Locale::Fr
    } else {
        Locale::En
    }
}

/// The tag the settings store for `locale`: its bare language subtag.
#[must_use]
pub fn stored_tag(locale: Locale) -> DocumentLocale {
    let tag = match locale {
        Locale::En => "en",
        Locale::Fr => "fr",
    };
    DocumentLocale::parse(tag).unwrap_or(DocumentLocale::NONE)
}

/// The name of a language in that language, which a person reads in the
/// picker. `Validated<LanguageName>`: no rule bounds it.
pub enum LanguageName {}

impl ambre_core::Free for LanguageName {}

impl ambre_core::Displayed for LanguageName {}

/// The name of `locale` in its own language, as the picker lists it. A
/// reader finds their language whatever the interface shows.
#[must_use]
pub fn endonym(locale: Locale) -> ambre_core::Validated<LanguageName> {
    ambre_core::Validated::new(match locale {
        Locale::En => "English",
        Locale::Fr => "Fran\u{e7}ais",
    })
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "language_tests.rs"]
mod tests;
