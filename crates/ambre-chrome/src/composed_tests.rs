use super::*;
use ambre_core::{DocType, Name, Validated};

fn name(text: &str) -> Validated<Name> {
    Validated::<Name>::parse(text).unwrap()
}

/// A tab joins the name to the kind label, and a blank name reads as the
/// placeholder (`CHROME-043`).
#[test]
fn a_tab_title_composes_the_name_with_the_kind_label() {
    let title = |doc| ComposedName::tab_title(doc).0;
    let label = DocType::Trame.generic_label();
    let (budget, blank) = (name("Budget"), name("  "));
    assert_eq!(
        title(Some((DocType::Trame, Some(&budget)))),
        format!("Budget - {label}")
    );
    assert_eq!(
        title(Some((DocType::Trame, Some(&blank)))),
        format!("Untitled - {label}")
    );
    assert_eq!(
        title(Some((DocType::Trame, None))),
        format!("Untitled - {label}")
    );
    assert_eq!(title(None), "Ambre");
}

/// A name keeps its text, and only a missing or blank one is the
/// placeholder.
#[test]
fn only_a_missing_or_blank_name_is_the_placeholder() {
    let shown = |name: Option<&Validated<Name>>| ComposedName::or_placeholder(name).0;
    assert_eq!(shown(Some(&name(" Budget "))), "Budget");
    assert_eq!(shown(Some(&name(" "))), ambre_commands::shown(&UNTITLED));
    assert_eq!(shown(None), ambre_commands::shown(&UNTITLED));
}
