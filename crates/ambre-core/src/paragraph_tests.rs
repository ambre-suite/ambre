use super::*;

enum Item {}

impl OrdinalKind for Item {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Item");
}

enum Depth {}

impl NarrowCount for Depth {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Depth");
}

fn nth(n: u32) -> Ordinal<Item> {
    (1..n).fold(Ordinal::<Item>::FIRST, |at, _| at.next())
}

#[test]
fn a_code_reads_back_as_the_value_that_wrote_it_and_another_is_refused() {
    for code in 0..4 {
        assert_eq!(TextAlign::try_from(code).unwrap().code(), code);
    }
    assert!(TextAlign::try_from(4).is_err());
    for code in 0..5 {
        assert_eq!(OrderedStyle::try_from(code).unwrap().code(), code);
    }
    assert!(OrderedStyle::try_from(5).is_err());
}

#[test]
fn each_numbering_spells_a_number_its_own_way() {
    let spelled = |style: OrderedStyle, n| style.spell(nth(n));
    assert_eq!(spelled(OrderedStyle::Decimal, 12), "12");
    assert_eq!(spelled(OrderedStyle::LowerAlpha, 28), "ab");
    assert_eq!(spelled(OrderedStyle::UpperAlpha, 3), "C");
    assert_eq!(spelled(OrderedStyle::LowerRoman, 4), "iv");
    assert_eq!(spelled(OrderedStyle::UpperRoman, 14), "XIV");
}

#[test]
fn the_bullets_repeat_every_three_levels() {
    let bullets: String = (0..4).map(|n| bullet_at(Count::<Depth>::new(n))).collect();
    assert_eq!(bullets, "\u{2022}\u{25e6}\u{25aa}\u{2022}");
}
