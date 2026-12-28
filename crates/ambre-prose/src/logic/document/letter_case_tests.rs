use super::*;

fn recased(text: &str, case: LetterCase, rules: CaseRules) -> String {
    letters(text, case, rules).concat()
}

/// `PROSE-FEAT-528`: the four cases of one text. A mark that ends a sentence
/// counts with a space after it alone.
#[test]
fn a_text_takes_each_of_the_four_cases() {
    let cases = [
        (
            LetterCase::Upper,
            "THE RED CARD MEANS STOP. TELL 3.5 L'ÉTÉ (NOW)",
        ),
        (
            LetterCase::Lower,
            "the red card means stop. tell 3.5 l'été (now)",
        ),
        (
            LetterCase::Words,
            "The Red Card Means Stop. Tell 3.5 L'été (Now)",
        ),
        (
            LetterCase::Sentence,
            "The red card means stop. Tell 3.5 l'été (now)",
        ),
    ];
    for (case, wanted) in cases {
        let text = "the red card means STOP. tell 3.5 l'été (now)";
        assert_eq!(recased(text, case, CaseRules::Common), wanted);
        for (from, _) in cases {
            let from = recased(text, from, CaseRules::Common);
            assert_eq!(recased(&from, case, CaseRules::Common), wanted);
        }
    }
    let quoted = "\u{ab}\u{a0}où\u{a0}?\u{a0}\u{bb} \u{bf}qué? \u{201c}yes.\u{201d} no";
    assert_eq!(
        recased(quoted, LetterCase::Sentence, CaseRules::Common),
        "\u{ab}\u{a0}Où\u{a0}?\u{a0}\u{bb} \u{bf}Qué? \u{201c}Yes.\u{201d} No"
    );
}

/// `PROSE-FEAT-529`: the languages with a rule of their own, and the same
/// letters in a language with none.
#[test]
fn a_language_with_its_own_letters_keeps_its_rule() {
    use CaseRules::{Common, Dotted, Dutch, Greek};
    use LetterCase::{Lower, Upper, Words};
    for (text, case, rules, wanted) in [
        ("istanbul ılık", Upper, Dotted, "İSTANBUL ILIK"),
        ("İSTANBUL ILIK", Lower, Dotted, "istanbul ılık"),
        ("izmir", Words, Dotted, "İzmir"),
        ("izmir", Upper, Common, "IZMIR"),
        ("straße", Upper, Common, "STRASSE"),
        ("ijsland ij", Words, Dutch, "IJsland IJ"),
        ("ijsland", Words, Common, "Ijsland"),
        ("οδός άνω", Upper, Greek, "ΟΔΟΣ ΑΝΩ"),
        ("οδός άνω", Words, Greek, "Οδός Άνω"),
        ("ΟΔΟΣ ΣΑΣ Σ", Lower, Greek, "οδος σας σ"),
        ("ǆep ﬁn", Words, Common, "ǅep Fin"),
    ] {
        assert_eq!(recased(text, case, rules), wanted, "{text}");
    }
}

/// `PROSE-FEAT-530`: the keys go round three cases, whatever the first one.
/// A case that changes nothing is passed over.
#[test]
fn the_next_case_goes_round() {
    for (start, wanted) in [
        (
            "the red Card",
            [
                "THE RED CARD",
                "the red card",
                "The Red Card",
                "THE RED CARD",
            ],
        ),
        (
            "It is. so",
            ["IT IS. SO", "it is. so", "It is. So", "IT IS. SO"],
        ),
        ("i", ["I", "i", "I", "i"]),
    ] {
        let mut text = start.to_owned();
        let seen = [(); 4].map(|()| {
            let case = next_case(&text, |case| recased(&text, case, CaseRules::Common));
            text = recased(&text, case.expect("a case"), CaseRules::Common);
            text.clone()
        });
        assert_eq!(seen, wanted);
    }
    // The end of a word whose first letter is outside the selection.
    let inside = |case| recased("Card", case, CaseRules::Common).split_off(1);
    assert_eq!(next_case("ard", inside), Some(LetterCase::Upper));
    assert_eq!(next_case("3.5 ", |_| "3.5 ".to_owned()), None);
}
