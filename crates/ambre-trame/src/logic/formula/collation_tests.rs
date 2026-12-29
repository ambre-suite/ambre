use super::*;

fn sorted(texts: &[&'static str]) -> Vec<&'static str> {
    let mut texts = texts.to_vec();
    texts.sort_by(|a, b| collate(a, b).then_with(|| case_order(a, b)));
    texts
}

/// `TRAME-441`: the letters first, then the accents, then the case. An accent
/// or a capital decides between two texts of the same letters alone.
#[test]
fn letters_then_accents_then_case() {
    assert_eq!(
        sorted(&[
            "zoe",
            "\u{c9}mile",
            "eric",
            "Emile",
            "emile",
            "emil",
            "\u{e9}mile"
        ]),
        [
            "emil",
            "emile",
            "Emile",
            "\u{e9}mile",
            "\u{c9}mile",
            "eric",
            "zoe"
        ]
    );
    assert_eq!(
        sorted(&["cot\u{e9}", "c\u{f4}te", "cote", "coter"]),
        ["cote", "cot\u{e9}", "c\u{f4}te", "coter"]
    );
    assert_eq!(
        sorted(&["of", "\u{153}uf", "od"]),
        ["od", "\u{153}uf", "of"]
    );
}

/// `TRAME-441`: one accented letter and its two parts are one text.
#[test]
fn the_two_spellings_of_an_accent_are_equal() {
    assert_eq!(collate("\u{e9}", "e\u{301}"), Ordering::Equal);
}

/// The short way of the plain texts answers as the table does.
#[test]
fn a_plain_text_orders_as_the_table_says() {
    let plain = ["", "a", "A", "a b", "a_b", "Ab", "ab1", "b", "[", "~"];
    for a in plain {
        for b in plain {
            let table = letters(accents(a)).cmp(letters(accents(b)));
            assert_eq!(collate(a, b), table, "{a:?} {b:?}");
        }
    }
}

/// `TRAME-444`: a comparison finds two texts equal exactly when `=` does, and
/// reads the order of a sort everywhere else.
#[test]
fn a_comparison_is_equal_only_where_the_equals_sign_is() {
    let texts = [
        "",
        "a",
        "A",
        "e",
        "\u{e9}",
        "e\u{301}",
        "\u{c9}mile",
        "emile",
        "f",
        "\u{153}",
        "oe",
        "z",
        "\u{3c3}",
        "\u{3c2}",
        "\u{df}",
        "ss",
    ];
    for a in texts {
        for b in texts {
            assert_eq!(
                text_order(a, b).is_eq(),
                fold_cmp(a, b).is_eq(),
                "{a:?} {b:?}"
            );
            assert_eq!(text_order(a, b), text_order(b, a).reverse(), "{a:?} {b:?}");
            if collate(a, b).is_ne() {
                assert_eq!(text_order(a, b), collate(a, b), "{a:?} {b:?}");
            }
        }
    }
}
