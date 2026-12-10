use super::{Bounded, Bounds, OutOfRange, Refusal, Saturates, UnitFraction};

/// A test quantity with the refused value first in its message.
enum Grade {}
impl Bounds for Grade {
    type Repr = u8;
    const MIN: u8 = 1;
    const MAX: u8 = 5;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Grade");
    const REFUSAL: Refusal = Refusal::new("", " is no grade from 1 to 5");
}

#[test]
fn a_bounded_value_admits_both_bounds_and_refuses_past_them() {
    assert_eq!(Bounded::<Grade>::new(1), Some(Bounded::MIN));
    assert_eq!(Bounded::<Grade>::new(5), Some(Bounded::MAX));
    assert_eq!(Bounded::<Grade>::new(0), None);
    assert_eq!(
        Bounded::<Grade>::try_new(6).map_err(|refused| refused.to_string()),
        Err("6 is no grade from 1 to 5".to_owned())
    );
    assert_eq!(Bounded::<UnitFraction>::new(f32::NAN), None);
    assert_eq!(
        format!("{:?}", Bounded::<UnitFraction>::HALF),
        "UnitFraction(0.5)"
    );
}

#[test]
fn a_decode_goes_through_the_check_and_keeps_the_bare_number() {
    let half = serde_json::to_string(&Bounded::<UnitFraction>::HALF).expect("encode");
    assert_eq!(half, "0.5");
    assert_eq!(
        serde_json::from_str::<Bounded<UnitFraction>>(&half).ok(),
        Some(Bounded::HALF)
    );
    let refused = serde_json::from_str::<Bounded<UnitFraction>>("1.5")
        .expect_err("past the bound")
        .to_string();
    assert!(refused.starts_with("a fraction of a side lies in 0..=1, not 1.5"));
    let error: OutOfRange<Grade> = Bounded::<Grade>::try_new(9).expect_err("past");
    assert_eq!(error.refused(), 9);
}

/// A test quantity of 32 bits, for the `const` door, that saturates.
enum Page {}
impl Bounds for Page {
    type Repr = u32;
    const MIN: u32 = 1;
    const MAX: u32 = 1000;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Page");
    const REFUSAL: Refusal = Refusal::new("", " is no page size");
}
impl Saturates for Page {}

/// A test quantity of a signed 16-bit count, that saturates.
enum Shares {}
impl Bounds for Shares {
    type Repr = i16;
    const MIN: i16 = 1;
    const MAX: i16 = i16::MAX;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Shares");
    const REFUSAL: Refusal = Refusal::new("", " is no share count");
}
impl Saturates for Shares {}

/// A test quantity of 16 bits, that saturates.
enum Weight {}
impl Bounds for Weight {
    type Repr = u16;
    const MIN: u16 = 100;
    const MAX: u16 = 900;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Weight");
    const REFUSAL: Refusal = Refusal::new("", " is no weight");
}
impl Saturates for Weight {}

impl Saturates for Grade {}

#[test]
fn a_const_door_checks_its_value_while_the_crate_compiles() {
    const INSIDE: Bounded<Page> = Bounded::<Page>::of::<250>();
    const LOWEST: Bounded<Page> = Bounded::<Page>::of::<1>();
    const HIGHEST: Bounded<Page> = Bounded::<Page>::of::<1000>();
    assert_eq!(INSIDE.get(), 250);
    assert_eq!(LOWEST, Bounded::MIN);
    assert_eq!(HIGHEST, Bounded::MAX);
}

#[test]
fn a_saturating_door_serves_the_nearest_value_and_never_breaks_a_bound() {
    for (wide, served) in [
        (i64::MIN, 1),
        (-3, 1),
        (0, 1),
        (1, 1),
        (1000, 1000),
        (1001, 1000),
        (i64::from(u32::MAX) + 1, 1000),
        (i64::MAX, 1000),
    ] {
        assert_eq!(
            Bounded::<Page>::saturating_from(wide).get(),
            served,
            "{wide}"
        );
    }
    for (wide, served) in [
        (i64::MIN, 1),
        (i64::from(i16::MIN), 1),
        (-7, 1),
        (12, 12),
        (i64::from(i16::MAX), i16::MAX),
        (i64::from(i16::MAX) + 1, i16::MAX),
        (i64::MAX, i16::MAX),
    ] {
        assert_eq!(
            Bounded::<Shares>::saturating_from(wide).get(),
            served,
            "{wide}"
        );
    }
    for (wide, served) in [(-1, 100), (99, 100), (400, 400), (901, 900), (70_000, 900)] {
        assert_eq!(
            Bounded::<Weight>::saturating_from(wide).get(),
            served,
            "{wide}"
        );
    }
    for (wide, served) in [(-1, 1), (0, 1), (3, 3), (6, 5), (256, 5), (i64::MAX, 5)] {
        assert_eq!(
            Bounded::<Grade>::saturating_from(wide).get(),
            served,
            "{wide}"
        );
    }
}

/// A test quantity of an `f64` phase.
enum Share {}
impl Bounds for Share {
    type Repr = f64;
    const MIN: f64 = 0.0;
    const MAX: f64 = 1.0;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Share");
    const REFUSAL: Refusal = Refusal::new("", " is no share");
}

/// A test quantity of a 16-bit code, for the `const` door.
enum Code {}
impl Bounds for Code {
    type Repr = u16;
    const MIN: u16 = 1000;
    const MAX: u16 = 4999;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Code");
    const REFUSAL: Refusal = Refusal::new("", " is no code");
}

#[test]
fn a_double_refuses_nan_and_keeps_the_bytes_of_its_number() {
    assert_eq!(Bounded::<Share>::new(f64::NAN), None);
    assert_eq!(Bounded::<Share>::new(1.5), None);
    let half = Bounded::<Share>::new(0.5).expect("in range");
    let bytes = postcard::to_allocvec(&half).expect("encode");
    assert_eq!(bytes, postcard::to_allocvec(&0.5_f64).expect("encode"));
    assert_eq!(
        postcard::from_bytes::<Bounded<Share>>(&bytes).ok(),
        Some(half)
    );
    let nan = postcard::to_allocvec(&f64::NAN).expect("encode");
    assert!(postcard::from_bytes::<Bounded<Share>>(&nan).is_err());
    assert_eq!(serde_json::to_string(&half).expect("encode"), "0.5");
    assert_eq!(format!("{half:?}"), "Share(0.5)");
}

#[test]
fn a_16_bit_const_door_checks_its_value_while_the_crate_compiles() {
    const LOWEST: Bounded<Code> = Bounded::<Code>::of_u16::<1000>();
    const INSIDE: Bounded<Code> = Bounded::<Code>::of_u16::<4401>();
    assert_eq!(LOWEST, Bounded::MIN);
    assert_eq!(INSIDE.get(), 4401);
}

#[test]
fn a_signed_count_keeps_its_bare_number_and_refuses_below_its_bound() {
    let three = Bounded::<Shares>::new(3).expect("in range");
    assert_eq!(serde_json::to_string(&three).expect("encode"), "3");
    assert_eq!(
        serde_json::from_str::<Bounded<Shares>>("3").ok(),
        Some(three)
    );
    assert!(serde_json::from_str::<Bounded<Shares>>("0").is_err());
    assert!(serde_json::from_str::<Bounded<Shares>>("-1").is_err());
    assert!(serde_json::from_str::<Bounded<Shares>>("40000").is_err());
    assert_eq!(format!("{three:?}"), "Shares(3)");
}
