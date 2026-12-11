use super::*;
use ambre_commands::{Home, KeyBinding, KeyChar};
use ambre_core::Categories;

static DELETE_ROW: Command = Command {
    id: StaticKey::<Commands>::new("t.row.delete"),
    title: TitleWords {
        en: "Delete row",
        fr: "Supprimer la ligne",
    },
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[KeyBinding::primary(KeyChar::D)],
    category: StaticKey::<Categories>::new("edit"),
    home: Home::ContextPanel,
    description: None,
};

#[test]
fn the_face_shows_the_caption_label_and_the_title_otherwise() {
    assert_eq!(
        face_words(&DELETE_ROW, None, &Locale::En).as_str(),
        "Delete row"
    );
    assert_eq!(
        face_words(&DELETE_ROW, None, &Locale::Fr).as_str(),
        "Supprimer la ligne"
    );
    let above = TitleWords {
        en: "Above",
        fr: "Au-dessus",
    };
    assert_eq!(
        face_words(&DELETE_ROW, Some(above), &Locale::En).as_str(),
        "Above"
    );
}

#[test]
fn each_face_has_its_own_class_under_the_action_class() {
    assert_ne!(ActionFace::Text.classes(), ActionFace::Icon.classes());
    for classes in [
        ActionFace::Text.classes(),
        ActionFace::Icon.classes(),
        BARE_CLASSES,
    ] {
        assert!(
            classes
                .as_str()
                .split(' ')
                .any(|c| c == ACTION_CLASS.as_str())
        );
    }
    assert_eq!(ActionFace::default(), ActionFace::Text);
}
