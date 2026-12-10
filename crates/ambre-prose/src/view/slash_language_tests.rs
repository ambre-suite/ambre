use super::{ITEMS, filter};
use ambre_commands::{Locale, show_locale};

/// `SETTINGS-047`: a word of the Prose chrome shows in the interface
/// language of the page, and the slash menu finds an item by it.
#[test]
fn the_slash_menu_reads_and_finds_its_items_in_the_interface_language() {
    show_locale(Locale::Fr);
    let shown: Vec<&str> = ITEMS
        .iter()
        .map(|item| ambre_commands::shown(&item.label))
        .collect();
    assert!(shown.contains(&"Titre 1"), "{shown:?}");
    assert!(
        filter("puces")
            .iter()
            .any(|item| item.label.en == "Bullet list")
    );
    let notice = crate::view::annotate::LostReply::Deleted.notice();
    assert!(notice.starts_with("Un collaborateur"), "{notice}");
    show_locale(Locale::En);
    assert!(
        filter("bullet")
            .iter()
            .any(|item| item.label.en == "Bullet list")
    );
    assert!(
        crate::view::annotate::LostReply::Deleted
            .notice()
            .starts_with("A collaborator")
    );
}
