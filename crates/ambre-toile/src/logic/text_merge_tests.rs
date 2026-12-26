use super::*;

/// `TOILE-289`: an edit's debug form prints the insert's length, none of it.
#[test]
fn an_edit_debug_form_prints_no_text() {
    let edit = Edit {
        at: Pos::<Char>::new(3),
        delete: Len::<Char>::new(1),
        insert: "wire funds".to_owned(),
    };
    let form = format!("{edit:?}");
    assert!(!form.contains("funds"), "{form}");
    assert!(form.contains("insert: 10 chars"), "{form}");
}

/// `TOILE-UI-381`: two changes to separate runs of the body both apply.
#[test]
fn two_runs_apart_both_apply() {
    assert_eq!(
        merge_text("buy milk", "please buy milk", "buy milk and eggs"),
        "please buy milk and eggs"
    );
    assert_eq!(
        merge_text("cost", "unit cost", "cost in EUR"),
        "unit cost in EUR"
    );
}

/// `TOILE-UI-381`: two changes inside a long body both apply.
#[test]
fn edits_inside_a_long_text_both_apply() {
    let base = "alpha beta gamma delta epsilon";
    let stored = "alpha BETA gamma delta epsilon";
    let typed = "alpha beta gamma delta EPSILON!";
    assert_eq!(
        merge_text(base, stored, typed),
        "alpha BETA gamma delta EPSILON!"
    );
}

/// `TOILE-UI-381`: a deletion on one side and an insertion elsewhere on the
/// other both apply.
#[test]
fn a_deletion_and_an_edit_elsewhere_both_apply() {
    assert_eq!(
        merge_text("one two three", "one three", "one two three four"),
        "one three four"
    );
}

/// `TOILE-UI-381`: where both sides replace one run, the merge keeps both
/// words, the peer's first.
#[test]
fn a_clash_keeps_both_words_peer_first() {
    assert_eq!(merge_text("red", "pink", "cyan"), "pinkcyan");
}

/// `TOILE-UI-401`: a change both sides made the same way lands once in the
/// merged body.
#[test]
fn the_same_change_on_both_sides_lands_once() {
    assert_eq!(merge_text("a b", "a X b", "a X b c"), "a X b c");
}

/// `TOILE-UI-381`: an insertion at the edge of the peer's deletion stays in
/// the merged body.
#[test]
fn an_insert_at_the_edge_of_a_deletion_survives() {
    assert_eq!(
        merge_text("keep gone", "keep ", "keep NEW gone"),
        "keep NEW "
    );
}

/// `TOILE-UI-381`: when one side did not change the base, the merge gives
/// the other side.
#[test]
fn an_untouched_side_yields_the_other() {
    assert_eq!(merge_text("x", "x", "y"), "y");
    assert_eq!(merge_text("x", "y", "x"), "y");
    assert_eq!(merge_text("x", "y", "y"), "y");
}

/// `TOILE-UI-381`: both changes apply to a body with multibyte characters.
#[test]
fn multibyte_text_merges_by_character() {
    assert_eq!(merge_text("été", "un été", "été chaud"), "un été chaud");
}

/// `TOILE-UI-381`: a change longer than the edit cap still keeps both
/// changes.
#[test]
fn a_change_past_the_cap_still_keeps_both_changes() {
    let base: String = "ab".repeat(400);
    let stored = format!("X{base}");
    let typed: String = base.replace('a', "c");
    let merged = merge_text(&base, &stored, &typed);
    assert!(merged.starts_with('X'), "the peer's insertion was lost");
    assert!(merged.ends_with(&typed), "the typed text was lost");
}

/// The length of the longest common subsequence of `a` and `b`.
fn common_subsequence(a: &[char], b: &[char]) -> usize {
    let mut row = vec![0_usize; b.len() + 1];
    for x in a {
        let mut diagonal = 0;
        for (j, y) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = if x == y {
                diagonal + 1
            } else {
                above.max(row[j])
            };
            diagonal = above;
        }
    }
    row[b.len()]
}

proptest::proptest! {
    /// `TOILE-UI-402`: under the cap the search finds a script, and the shortest one. It
    /// deletes and inserts every character outside a longest common
    /// subsequence, and no other.
    #[test]
    fn the_search_finds_the_shortest_script(a in "[abc]{1,40}", b in "[abc]{1,40}") {
        let a: Vec<char> = a.chars().collect();
        let b: Vec<char> = b.chars().collect();
        let steps = myers(&a, &b);
        proptest::prop_assert!(steps.is_some(), "no script under the cap");
        let shortest = a.len() + b.len() - 2 * common_subsequence(&a, &b);
        proptest::prop_assert_eq!(steps.map_or(0, |s| s.len()), shortest);
    }

    /// `TOILE-UI-382`: a diff applied to its base rebuilds the other text exactly, on a
    /// small alphabet, so the texts share many characters.
    #[test]
    fn a_diff_rebuilds_its_target(base in "[abc ]{0,40}", side in "[abc ]{0,40}") {
        let base: Vec<char> = base.chars().collect();
        let side: Vec<char> = side.chars().collect();
        let hunks = diff(&base, &side, Side::Typed);
        let end = Pos::<Char>::from_usize(base.len());
        let rebuilt = region(&base, &hunks, Side::Typed, Pos::<Char>::ZERO, end)
            .unwrap_or_else(|| base.iter().collect());
        proptest::prop_assert_eq!(rebuilt, side.iter().collect::<String>());
    }

    /// `TOILE-UI-382`: the edits of a merge, replayed on the stored text in order, yield
    /// the merged text: what Logic writes is what the view echoes. The
    /// alphabet carries a multibyte character, so a position counted in
    /// bytes fails.
    #[test]
    fn the_edits_of_a_merge_rebuild_it_from_the_stored_text(
        base in "[ab é]{0,30}",
        stored in "[ab é]{0,30}",
        typed in "[ab é]{0,30}",
    ) {
        let merge = merge_edits(&base, &stored, &typed);
        let mut text: Vec<char> = stored.chars().collect();
        for e in &merge.edits {
            let (at, delete) = (e.at.to_usize(), e.delete.to_usize());
            proptest::prop_assert!(at + delete <= text.len());
            text.splice(at..at + delete, e.insert.chars());
        }
        proptest::prop_assert_eq!(text.into_iter().collect::<String>(), merge.text);
    }

    /// `TOILE-UI-381`: a user replaces a range of the text by a word while a
    /// peer changes the same body. Every letter of the word ends in the merge,
    /// in the order it was typed.
    #[test]
    fn every_letter_typed_over_a_selection_is_kept(
        base in "[a-c ]{0,12}",
        stored in "[a-e ]{0,16}",
        word in "[A-Z]{1,8}",
        (start, end) in (0_usize..13, 0_usize..13),
    ) {
        let (start, end) = (start.min(end).min(base.len()), start.max(end).min(base.len()));
        let typed = format!("{}{word}{}", &base[..start], &base[end..]);
        let merged = merge_text(&base, &stored, &typed);
        let kept: String = merged.chars().filter(char::is_ascii_uppercase).collect();
        proptest::prop_assert_eq!(kept, word);
    }
}
