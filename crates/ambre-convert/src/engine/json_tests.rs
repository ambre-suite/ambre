use super::*;

fn parse(bytes: &[u8]) -> Result<Json<'static>, JsonRefusal> {
    let data: &'static Payload<FileBytes> = Box::leak(Box::new(Payload::new(bytes.to_vec())));
    super::parse(data)
}

#[test]
fn a_document_reads_into_its_tree() {
    let value =
        parse(br#" {"a": [1, -2.5e1, true, null], "b": "x\"\u00e9\ud83d\ude00"} "#).expect("json");
    assert_eq!(
        value.get("a").and_then(Json::as_array).map(Vec::len),
        Some(4)
    );
    assert_eq!(
        value
            .get("a")
            .and_then(Json::as_array)
            .and_then(|a| a.get(1))
            .and_then(Json::as_f64),
        Some(-25.0)
    );
    assert_eq!(
        value.get("b").and_then(Json::as_str),
        Some("x\"\u{e9}\u{1F600}")
    );
}

#[test]
fn text_off_the_grammar_is_refused() {
    for bad in [
        &b"{"[..],
        b"[1,]",
        b"{\"a\" 1}",
        b"+1",
        b"\"\x01\"",
        b"nul",
        b"1 2",
        b"\xff",
    ] {
        assert_eq!(parse(bad), Err(JsonRefusal::Malformed), "{bad:?}");
    }
}

#[test]
fn a_value_nested_past_the_bound_is_refused() {
    let deep = "[".repeat(MAX_NESTING + 1) + &"]".repeat(MAX_NESTING + 1);
    assert_eq!(parse(deep.as_bytes()), Err(JsonRefusal::TooDeep));
    let fits = "[".repeat(MAX_NESTING) + &"]".repeat(MAX_NESTING);
    assert!(parse(fits.as_bytes()).is_ok());
}
