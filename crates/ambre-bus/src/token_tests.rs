use super::{Token, TokenKind};

/// A family for the test.
enum Probe {}
impl TokenKind for Probe {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Probe");
}

#[test]
fn a_token_counts_up_and_saturates() {
    assert_ne!(Token::<Probe>::FIRST, Token::FIRST.next());
    assert_eq!(Token::<Probe>::FIRST.next().to_string(), "2");
    assert_eq!(format!("{:?}", Token::<Probe>::FIRST), "Probe(1)");
    let last = Token::<Probe> {
        raw: std::num::NonZeroU64::MAX,
        kind: std::marker::PhantomData,
    };
    assert_eq!(last.next(), last);
}
