use super::*;

/// `SETTINGS-075`: English takes its singular for one alone, French for
/// zero and one, as the header of `fr.po` states.
#[test]
fn a_count_picks_the_plural_form_of_each_language() {
    assert_eq!(Locale::En.plural(Quantity::Zero), PluralForm::Other);
    assert_eq!(Locale::En.plural(Quantity::One), PluralForm::One);
    assert_eq!(Locale::En.plural(Quantity::Many), PluralForm::Other);
    assert_eq!(Locale::Fr.plural(Quantity::Zero), PluralForm::One);
    assert_eq!(Locale::Fr.plural(Quantity::One), PluralForm::One);
    assert_eq!(Locale::Fr.plural(Quantity::Many), PluralForm::Other);
}

/// `SETTINGS-074`, `SETTINGS-075`: a counted sentence reads its forms from
/// the catalogue, and fills the count and the other values it names.
#[test]
fn a_counted_sentence_reads_its_plural_from_the_catalogue() {
    let items = |n: usize| crate::trn!("{count} item", "{count} items", n);
    show_locale(Locale::En);
    assert_eq!(items(0), "0 items");
    assert_eq!(items(1), "1 item");
    show_locale(Locale::Fr);
    assert_eq!(items(0), "0 \u{e9}l\u{e9}ment");
    assert_eq!(items(1), "1 \u{e9}l\u{e9}ment");
    assert_eq!(items(3), "3 \u{e9}l\u{e9}ments");
    assert_eq!(
        crate::trn!("{count} item", "{count} items", -2_i64),
        "-2 \u{e9}l\u{e9}ments",
        "a count of any integer type reads"
    );
    assert_eq!(crate::tr!("Close"), "Fermer");
    assert_eq!(
        crate::trf!("{verb}: {list}", verb = "x", list = "y"),
        "x\u{a0}: y"
    );
    show_locale(Locale::En);
}

/// A template takes its named values in any order, and its unnamed values
/// in turn. It writes a doubled brace as one, and keeps an unfilled hole.
#[test]
fn fill_names_each_value_and_keeps_an_unfilled_hole() {
    assert_eq!(fill("{b} then {a}", &[("a", &1), ("b", &2)]), "2 then 1");
    assert_eq!(fill("{} and {}", &[("", &"x"), ("", &"y")]), "x and y");
    assert_eq!(fill("{{literal}} {missing}", &[]), "{literal} {missing}");
    assert_eq!(fill("a } b", &[]), "a } b");
}
