use ambre_core::index::Pos;
#[test]
fn a_shaping_key_prints_its_held_text_by_length_alone() {
    let key = super::Key {
        generation: ambre_core::Seq::ZERO,
        version: ambre_core::Seq::ZERO,
        splitting: None,
        held: "held behind".into(),
    };
    assert!(crate::logic::redact::tests::hides(&key, "held behind"));
}

#[test]
fn a_slash_menu_prints_its_query_by_length_alone() {
    let menu = crate::ui::slash::SlashMenu {
        origin: (
            crate::logic::outcome::block_id(loro::TreeID::new(1, 0)),
            Pos::<super::DocChar>::ZERO,
        ),
        query: "headi".into(),
        selected: Pos::<crate::ui::slash::SlashChoice>::default(),
    };
    assert!(crate::logic::redact::tests::hides(&menu, "headi"));
    let state = crate::ui::slash::SlashMenuState {
        query: "headi".into(),
        ..crate::ui::slash::SlashMenuState::default()
    };
    assert!(crate::logic::redact::tests::hides(&state, "headi"));
}
