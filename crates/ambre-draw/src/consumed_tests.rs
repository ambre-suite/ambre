use super::Consumed;

#[test]
fn yes_if_and_is_yes_round_trip() {
    for taken in [Consumed::No, Consumed::Yes].map(Consumed::is_yes) {
        assert_eq!(Consumed::yes_if(taken).is_yes(), taken);
    }
    assert_eq!(Consumed::default(), Consumed::No);
}
