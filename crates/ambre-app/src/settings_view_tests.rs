use super::*;
use ambre_chrome::commands::Locale;

fn hint(theme: ThemeChoice) -> BootHint {
    BootHint {
        theme,
        interface_language: DocumentLocale::NONE,
    }
}

/// `UI-THREAD-065`: a page boots in the theme its boot hint names. With
/// no hint, or a hint at `system`, it boots in the system's theme.
#[test]
fn a_page_boots_in_the_theme_of_its_boot_hint() {
    for system in [Theme::Light, Theme::Dark] {
        assert_eq!(
            boot_theme(Some(&hint(ThemeChoice::Light)), system),
            Theme::Light
        );
        assert_eq!(
            boot_theme(Some(&hint(ThemeChoice::Dark)), system),
            Theme::Dark
        );
        assert_eq!(boot_theme(Some(&hint(ThemeChoice::System)), system), system);
        assert_eq!(boot_theme(None, system), system);
    }
}

/// A switch writes the theme it shows, and a choice draws the theme it
/// names whatever the page shows.
#[test]
fn a_switch_writes_the_theme_it_shows() {
    for theme in [Theme::Light, Theme::Dark] {
        assert_eq!(rendered(chosen(theme), Theme::Dark), theme);
        assert_eq!(rendered(chosen(theme), Theme::Light), theme);
    }
    assert_eq!(rendered(ThemeChoice::System, Theme::Light), Theme::Light);
}

/// `SETTINGS-033`: a page boots in the language of its boot hint,
/// whatever the browser asks for, and in the browser's without one.
#[test]
fn a_page_boots_in_the_language_of_its_boot_hint() {
    let french = BootHint {
        theme: ThemeChoice::System,
        interface_language: DocumentLocale::parse("fr").expect("a tag"),
    };
    let english = DocumentLocale::parse("en-GB").expect("a tag");
    assert_eq!(boot_language(Some(&french), &english), Locale::Fr);
    assert_eq!(boot_language(None, &english), Locale::En);
    let browser_fr = DocumentLocale::parse("fr-CA").expect("a tag");
    assert_eq!(boot_language(None, &browser_fr), Locale::Fr);
    assert_eq!(
        boot_language(Some(&hint(ThemeChoice::Dark)), &browser_fr),
        Locale::Fr
    );
}
