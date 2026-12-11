use super::Redacted;

/// A newtype over a redacted text, as a domain type composes one.
#[derive(Debug)]
struct Secretish(Redacted<String>);

#[test]
fn debug_prints_the_length_and_serde_the_text() {
    let text = Redacted::new("h\u{e9}llo".to_owned());
    assert_eq!(format!("{text:?}"), "5 chars");
    let wrapped = Secretish(text.clone());
    assert_eq!(format!("{wrapped:?}"), "Secretish(5 chars)");
    assert_eq!(wrapped.0, text);
    assert_eq!(
        serde_json::to_string(&text).ok().as_deref(),
        Some("\"h\u{e9}llo\"")
    );
    assert_eq!(text.as_str(), "h\u{e9}llo");
}
