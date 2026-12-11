use super::*;
use ambre_client_core::NumberConvention;

fn view(document: &str, own: &str, convention: NumberConvention) -> LocaleView {
    LocaleView {
        document: DocumentLocale::parse(document).unwrap(),
        reader: ReaderLocale {
            own: DocumentLocale::parse(own).unwrap(),
            convention,
        },
    }
}

/// `LOCALE-021`: only a view in another locale than the workbook's says
/// so, and it names both.
#[test]
fn a_view_in_another_locale_says_so() {
    assert_eq!(
        locale_notice(&view("en", "fr", NumberConvention::AllMine)).as_deref(),
        Some("Numbers shown in fr; the document is in en")
    );
    assert_eq!(
        locale_notice(&view("en", "fr", NumberConvention::TypeMine)),
        None
    );
    assert_eq!(
        locale_notice(&view("fr", "fr", NumberConvention::AllMine)),
        None
    );
}

/// `SETTINGS-051`: a word of the Trame chrome shows in the interface
/// language of the page: the notice of another locale reads French.
#[test]
fn the_locale_notice_reads_the_interface_language() {
    ambre_commands::show_locale(ambre_commands::Locale::Fr);
    let french = locale_notice(&view("en", "fr", NumberConvention::AllMine));
    ambre_commands::show_locale(ambre_commands::Locale::En);
    assert_eq!(
        french.as_deref(),
        Some("Nombres affich\u{e9}s en fr\u{a0}; le document est en en")
    );
}

/// `LOCALE-022`: a date whose day and month could swap shows its long
/// form in the reader's language; any other text shows nothing.
#[test]
fn a_swappable_date_shows_its_long_form_before_the_commit() {
    let french = view("en", "fr", NumberConvention::TypeMine);
    assert_eq!(
        date_preview("03/04/2026", &french).as_deref(),
        Some("3 avril 2026")
    );
    assert_eq!(date_preview("13/04/2026", &french), None);
    assert_eq!(date_preview("3,5", &french), None);
    // Under the document's convention, the order is the workbook's, and
    // the words stay the reader's.
    let typed_in_english = view("en", "fr", NumberConvention::Document);
    assert_eq!(
        date_preview("03/04/2026", &typed_in_english).as_deref(),
        Some("4 mars 2026")
    );
}
