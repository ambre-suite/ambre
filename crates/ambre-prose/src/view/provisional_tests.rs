use ambre_core::index::Pos;
#[test]
fn a_shaping_key_prints_its_held_text_by_length_alone() {
    let key = super::Key {
        generation: ambre_core::Seq::ZERO,
        version: ambre_core::Seq::ZERO,
        splitting: None,
        held: "held behind".into(),
    };
    assert!(crate::redact::tests::hides(&key, "held behind"));
}

#[test]
fn a_slash_menu_prints_its_query_by_length_alone() {
    let menu = crate::view::slash::SlashMenu {
        origin: (
            crate::events::block_id(loro::TreeID::new(1, 0)),
            Pos::<super::DocChar>::ZERO,
        ),
        query: "headi".into(),
        selected: Pos::<crate::view::slash::SlashChoice>::default(),
    };
    assert!(crate::redact::tests::hides(&menu, "headi"));
    let state = crate::view::slash::SlashMenuState {
        query: "headi".into(),
        ..crate::view::slash::SlashMenuState::default()
    };
    assert!(crate::redact::tests::hides(&state, "headi"));
}
