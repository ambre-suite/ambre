use super::inputs::readout_text;
use super::*;
use ambre_core::{Bounded, UnitFraction};

#[test]
fn each_size_names_its_step_of_the_scale() {
    let words: Vec<&str> = [ControlSize::Small, ControlSize::Medium, ControlSize::Large]
        .into_iter()
        .map(ControlSize::as_str)
        .collect();
    assert_eq!(words, ["sm", "md", "lg"]);
    assert_eq!(ControlSize::default(), ControlSize::Medium);
    assert_eq!(IconLook::default(), IconLook::Outlined);
    assert_eq!(IconLook::Ghost.as_str(), "ghost");
}

#[test]
fn a_percent_readout_rounds_to_a_whole_percent() {
    let p = Bounded::<UnitFraction>::new(0.426).expect("in range");
    assert_eq!(readout_text(Readout::Percent, p), "43%");
    assert_eq!(readout_text(Readout::Hidden, p), "");
    assert_eq!(
        readout_text(Readout::Percent, Bounded::<UnitFraction>::ONE),
        "100%"
    );
}
