use super::*;

#[test]
fn a_length_shows_a_decimal_only_when_it_has_one() {
    let mm = PrintLength::<Mm>::UNIT;
    assert_eq!(mm.text(20.0), "20");
    assert_eq!(mm.text(PrintLength::<Mm>::new(12.7).to_field()), "12.7");
    assert_eq!(mm.text(0.04), "0");
    assert_eq!(Px::<StoredBoard>::UNIT.text(1.5), "1.5");
}

/// `CHROME-247`: a place on the board reads either sign, a stroke width
/// stays positive, and a rotation reads and shows degrees.
#[test]
fn a_place_reads_either_sign_and_a_rotation_reads_degrees() {
    let board = Px::<Board>::UNIT;
    assert_eq!(board.parse("-12.5"), Some(-12.5));
    assert_eq!(board.text(-3.0), "-3");
    assert_eq!(Px::<StoredBoard>::UNIT.parse("-1"), None);
    assert_eq!(
        Px::<StoredBoard>::UNIT.stepped(0.2, Step::Down),
        0.0,
        "held at the floor"
    );
    let deg = Radians::UNIT;
    let quarter = deg.parse("90").expect("a number");
    assert!((quarter - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    assert_eq!(deg.text(quarter), "90");
    assert_eq!(
        deg.parse("-45").map(|v| deg.text(v)),
        Some("-45".to_owned())
    );
    assert_eq!(deg.text(deg.stepped(quarter, Step::Up)), "91");
    assert_eq!(deg.parse("a"), None);
}
