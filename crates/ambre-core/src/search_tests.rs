use super::{SearchQuery, UserSearch};
use crate::Validated;

/// Both searches print their length in `Debug`, and none of the text.
#[test]
fn a_search_prints_its_length_alone() {
    let query = Validated::<SearchQuery>::parse("salary review").expect("a query");
    assert_eq!(format!("{query:?}"), "13 chars");
    let search = Validated::<UserSearch>::parse(" ada ").expect("a search");
    assert_eq!(format!("{search:?}"), "3 chars");
}

/// A message search keeps its text as typed, and refuses a blank one,
/// from the box as from the bytes.
#[test]
fn a_message_search_is_never_blank() {
    let query = Validated::<SearchQuery>::parse(" bud ").expect("a word");
    assert_eq!(query.as_str(), " bud ");
    for blank in ["", " ", "\t\n"] {
        assert!(Validated::<SearchQuery>::parse(blank).is_err(), "{blank:?}");
        let bytes = postcard::to_allocvec(blank).expect("a string encodes");
        assert!(
            postcard::from_bytes::<Validated<SearchQuery>>(&bytes).is_err(),
            "{blank:?}"
        );
    }
    let bytes = postcard::to_allocvec(" bud ").expect("a string encodes");
    assert_eq!(
        postcard::to_allocvec(&query).expect("a query encodes"),
        bytes
    );
    assert_eq!(
        serde_json::to_string(&query).expect("a query encodes"),
        "\" bud \""
    );
    let refused = serde_json::from_str::<Validated<SearchQuery>>("\" \"")
        .expect_err("blank")
        .to_string();
    assert!(refused.starts_with("a search is never blank"), "{refused}");
}

/// A search keeps its trimmed text, and refuses one shorter than two
/// characters, counted as characters rather than bytes.
#[test]
fn a_search_is_two_characters_or_none() {
    assert_eq!(
        Validated::<UserSearch>::parse("  al ").map(Validated::into_string),
        Ok("al".to_owned())
    );
    for short in ["", "   ", "a", " é "] {
        assert!(Validated::<UserSearch>::parse(short).is_err(), "{short:?}");
    }
    assert!(Validated::<UserSearch>::parse("éé").is_ok());
}

/// A user search travels as its bare text, and the bytes of a text too
/// short to search are refused.
#[test]
fn a_user_search_travels_as_its_text_and_refuses_a_short_one() {
    let search = Validated::<UserSearch>::parse(" ab ").expect("two characters");
    let bytes = postcard::to_allocvec(&search).expect("a search encodes");
    assert_eq!(
        bytes,
        postcard::to_allocvec("ab").expect("a string encodes")
    );
    assert_eq!(
        postcard::from_bytes::<Validated<UserSearch>>(&bytes),
        Ok(search)
    );
    for short in ["", "a", " a "] {
        let bytes = postcard::to_allocvec(short).expect("a string encodes");
        assert!(
            postcard::from_bytes::<Validated<UserSearch>>(&bytes).is_err(),
            "{short:?}"
        );
    }
}
