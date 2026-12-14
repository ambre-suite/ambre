use super::{
    CaseMatch, FindText, FoldedNeedle, MatchExtent, Replacement, SourceForm, fold_needle,
    replace_ci, rewrite,
};
use crate::logic::formula::text::CellText;

/// `query` folded by `case`.
fn needle(query: &str, case: CaseMatch) -> FoldedNeedle {
    let query = FindText::new(query.to_owned()).expect("a test query is not empty");
    fold_needle(&query, case)
}

/// `raw` with every case-insensitive match of `query` replaced by `with`.
fn ci(raw: &str, query: &str, with: &str) -> String {
    replace_ci(
        raw,
        &needle(query, CaseMatch::Insensitive),
        &Replacement::new(with.to_owned()),
    )
}

#[test]
fn case_insensitive_replace_survives_a_non_length_preserving_lowercase() {
    // `to_lowercase` grows U+0130 (2 bytes -> 3) and shrinks the Kelvin sign
    // U+212A (3 -> 1). Offsets taken from the folded copy used to index the
    // original string, which panicked the Logic worker. That was out of bounds
    // on the first and off a char boundary on the second, and it killed the
    // session.
    assert_eq!(ci("\u{0130}x", "x", "Z"), "\u{0130}Z");
    assert_eq!(ci("\u{212A}elvin", "elvin", "Z"), "\u{212A}Z");
    // The match may also start on the offending char itself.
    assert_eq!(ci("a\u{212A}b", "k", "Z"), "aZb");
}

/// A capital sigma lowercases to a final sigma at the end of a word in a
/// whole string, and to a plain sigma alone. A replace must meet every
/// match a find meets, so both fold a sigma to one letter.
#[test]
fn case_insensitive_replace_meets_what_find_meets_over_a_final_sigma() {
    assert_eq!(ci("\u{39F}\u{3A3}", "\u{39F}\u{3A3}", "Z"), "Z");
    assert_eq!(ci("\u{3BF}\u{3C2}", "\u{39F}\u{3A3}", "Z"), "Z");
    assert_eq!(ci("\u{39F}\u{3A3}", "\u{3BF}\u{3C3}", "Z"), "Z");
    let hit = |hay: &str, query: &str| {
        super::cell_matches(
            hay,
            &needle(query, CaseMatch::Insensitive),
            MatchExtent::Substring,
        )
    };
    assert!(hit("\u{3BF}\u{3C3}", "\u{39F}\u{3A3}"));
    assert!(hit("\u{39F}\u{3A3}", "\u{3BF}\u{3C3}"));
}

/// A capital I with a dot folds to two chars. A needle that ends between
/// them is no match for a replace, so a find must not meet it either.
#[test]
fn a_find_meets_no_cell_a_replace_leaves_untouched() {
    let hit = |hay: &str, query: &str, extent| {
        super::cell_matches(hay, &needle(query, CaseMatch::Insensitive), extent)
    };
    assert!(!hit("\u{130}", "i", MatchExtent::Substring));
    assert_eq!(ci("\u{130}", "i", "Z"), "\u{130}");
    assert!(hit("a\u{130}b", "\u{130}B", MatchExtent::Substring));
    assert!(hit("\u{130}", "\u{130}", MatchExtent::WholeCell));
    assert!(!hit("ab", "a", MatchExtent::WholeCell));
}

#[test]
fn case_insensitive_replace_handles_the_ordinary_cases() {
    assert_eq!(ci("Hello hello", "HELLO", "hi"), "hi hi");
    assert_eq!(ci("aaa", "aa", "b"), "ba");
    assert_eq!(ci("abc", "z", "y"), "abc");
    assert_eq!(ci("abc", "abc", ""), "");
    // A replacement containing the query must not be rescanned.
    assert_eq!(ci("a", "a", "aa"), "aa");
}

/// A replacement is document content, so its Debug form is its length.
#[test]
fn a_replacement_prints_its_length_alone() {
    let printed = format!("{:?}", Replacement::new("secret".to_owned()));
    assert_eq!(printed, "Replacement(6 chars)");
}

#[test]
fn whole_cell_rewrite_swaps_the_entire_content() {
    let y = Replacement::new("y".to_owned());
    let raw = |text: &str| CellText::<SourceForm>::new(text.to_owned());
    let x = needle("x", CaseMatch::Insensitive);
    let whole = rewrite(&raw("=A1+1"), &x, &y, MatchExtent::WholeCell);
    assert_eq!(whole.as_str(), "y");
    let x = needle("x", CaseMatch::Sensitive);
    let part = rewrite(&raw("Xx"), &x, &y, MatchExtent::Substring);
    assert_eq!(part.as_str(), "Xy");
}
