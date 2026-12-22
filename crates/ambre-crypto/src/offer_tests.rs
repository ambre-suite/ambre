//! The tests of the offered passphrase.

use super::{offer, offer_from};
use crate::keys::spell_offer;
use crate::strength::ChosenPassphrase;
use ambre_core::Secret;

/// The BIP39 English list, as the recovery words read it.
const LIST: &str = include_str!("keys/bip39-english.txt");

/// The words of an offer.
fn words(offered: &ambre_core::Confidential<ambre_core::Passphrase>) -> Vec<String> {
    offered
        .secret()
        .expose()
        .split(' ')
        .map(str::to_owned)
        .collect()
}

/// A draw whose six pairs are `pairs`.
fn draw(pairs: [u16; 6]) -> Secret<[u8; 12]> {
    Secret::filled(|bits: &mut [u8; 12]| {
        for (slot, pair) in bits.as_chunks_mut::<2>().0.iter_mut().zip(pairs) {
            *slot = pair.to_be_bytes();
        }
    })
}

#[test]
fn an_offer_is_six_list_words_that_the_floor_admits() {
    for _ in 0..200 {
        let offered = offer();
        let drawn = words(&offered);
        assert_eq!(drawn.len(), 6, "six words, one space apart");
        assert!(
            drawn
                .iter()
                .all(|word| LIST.lines().any(|entry| entry == word)),
            "each word is on the BIP39 English list"
        );
        assert!(
            ChosenPassphrase::check(offered).is_ok(),
            "the setup admits what the worker offers"
        );
    }
}

#[test]
fn a_draw_under_the_floor_is_drawn_again() {
    // The first draw names word 0 six times, which the estimator refuses as
    // a word said again. The second names six distinct words.
    let mut draws = 0_u8;
    let offered = offer_from(|| {
        draws += 1;
        if draws > 1 {
            draw([256, 296, 336, 376, 416, 456])
        } else {
            draw([0; 6])
        }
    });
    assert_eq!(draws, 2, "the refused phrase is drawn again, once");
    let expected: Vec<String> = [256, 296, 336, 376, 416, 456]
        .into_iter()
        .map(|index| LIST.lines().nth(index).unwrap_or_default().to_owned())
        .collect();
    assert_eq!(words(&offered), expected);
}

#[test]
fn eleven_bits_name_each_word_of_the_list_alike() {
    for (index, entry) in (0..2048_u16).zip(LIST.lines()) {
        // The five high bits of a pair are dropped. So each word takes 32 of
        // the 65 536 pairs, and no word is likelier than another.
        for pair in [index, index | 0xF800] {
            assert_eq!(
                words(&spell_offer(&draw([pair; 6]))),
                vec![entry.to_owned(); 6]
            );
        }
    }
}

/// A random source stuck on one refused phrase ends the offer after `MAX_DRAWS` draws, and
/// the worker does not spin. The setup then refuses that phrase, as it refuses any.
#[test]
fn a_stuck_random_source_ends_the_offer_after_its_bound() {
    let mut draws = 0_usize;
    let offered = offer_from(|| {
        draws += 1;
        draw([0; 6])
    });
    assert_eq!(draws, super::MAX_DRAWS);
    assert!(ChosenPassphrase::check(offered).is_err());
}
