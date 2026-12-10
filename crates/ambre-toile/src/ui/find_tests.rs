use super::*;

fn ids(names: &[&str]) -> Vec<Id<Element>> {
    names
        .iter()
        .map(|n| Id::<Element>::from_text((*n).to_owned()))
        .collect()
}

#[test]
fn active_index_locates_focus_or_none() {
    let hits = ids(&["a", "b", "c"]);
    assert_eq!(
        active_index(&hits, Some(&Id::<Element>::from_text("b".into()))),
        Some(Pos::<Match>::new(1))
    );
    assert_eq!(active_index(&hits, None), None);
    // A focus no longer in the hit set (query changed) reads as no index.
    assert_eq!(
        active_index(&hits, Some(&Id::<Element>::from_text("z".into()))),
        None
    );
    assert_eq!(
        active_index(&[], Some(&Id::<Element>::from_text("a".into()))),
        None
    );
}
