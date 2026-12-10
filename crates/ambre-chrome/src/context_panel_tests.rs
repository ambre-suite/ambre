use super::*;

#[test]
fn a_width_is_held_between_the_two_bounds() {
    assert_eq!(PanelWidth::clamped(Px::<Css>::new(100.0)), PanelWidth::MIN);
    assert_eq!(PanelWidth::clamped(Px::<Css>::new(900.0)), PanelWidth::MAX);
    assert_eq!(
        PanelWidth::clamped(Px::<Css>::new(333.0)).get(),
        Px::<Css>::new(333.0)
    );
}

#[test]
fn a_damaged_store_reads_as_the_defaults() {
    assert_eq!(PanelWidth::from_stored(None), PanelWidth::DEFAULT);
    assert_eq!(PanelWidth::from_stored(Some("wide")), PanelWidth::DEFAULT);
    assert_eq!(PanelWidth::from_stored(Some("NaN")), PanelWidth::DEFAULT);
    assert_eq!(PanelWidth::from_stored(Some("9000")), PanelWidth::MAX);
    assert_eq!(DockSide::from_stored(Some("up")), DockSide::Right);
    assert_eq!(Fold::from_stored(Some("")), Fold::Open);
}

#[test]
fn each_pref_reads_back_what_it_stored() {
    let w = PanelWidth::clamped(Px::<Css>::new(412.0));
    assert_eq!(PanelWidth::from_stored(Some(&w.to_stored())), w);
    for side in [DockSide::Left, DockSide::Right] {
        assert_eq!(DockSide::from_stored(Some(side.as_str())), side);
    }
    for fold in [Fold::Open, Fold::Rail] {
        assert_eq!(Fold::from_stored(Some(fold.as_str())), fold);
    }
}

#[test]
fn the_panel_chord_is_ctrl_period() {
    assert!(is_toggle(KeyBinding::primary(
        ambre_commands::KeyChar::new('.')
    )));
    assert!(!is_toggle(KeyBinding::primary(ambre_commands::KeyChar::K)));
}
