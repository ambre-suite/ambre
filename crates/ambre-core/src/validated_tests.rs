use super::{Displayed, Rule, Validated};

/// A rule that sets nothing, as a text a member wrote takes.
enum Masked {}

impl Rule for Masked {
    type Error = &'static str;

    fn admit(text: String) -> Result<String, Self::Error> {
        if text.is_empty() {
            Err("empty")
        } else {
            Ok(text)
        }
    }
}

/// A text with no rule, as a caption takes.
enum Note {}

impl super::Free for Note {}

#[test]
fn a_free_text_admits_every_text_and_prints_its_length_alone() {
    let note = Validated::<Note>::new("  any text ");
    assert_eq!(note.as_str(), "  any text ");
    assert_eq!(
        format!("{note:?}"),
        format!("{:?}", crate::Redacted::new("  any text "))
    );
    assert!(Validated::<Note>::default().as_str().is_empty());
    let bytes = postcard::to_allocvec(&note).expect("a text encodes");
    assert_eq!(
        bytes,
        postcard::to_allocvec("  any text ").expect("a str encodes")
    );
    assert_eq!(postcard::from_bytes::<Validated<Note>>(&bytes), Ok(note));
}

/// A rule that opts in to a log, as a tag or a digest does.
enum Named {}

impl Rule for Named {
    type Error = &'static str;

    const LOGGED_AS: Option<&'static str> = Some("Named");

    fn admit(text: String) -> Result<String, Self::Error> {
        Ok(text.to_ascii_uppercase())
    }
}

impl Displayed for Named {}

#[test]
fn a_rule_that_sets_nothing_prints_the_length_alone() {
    let text = Validated::<Masked>::parse("secret").unwrap();
    assert_eq!(format!("{text:?}"), "6 chars");
    assert_eq!(format!("{:?}", Some(text)), "Some(6 chars)");
}

#[test]
fn a_logged_rule_prints_the_text_under_its_name() {
    let text = Validated::<Named>::parse("sum").unwrap();
    assert_eq!(format!("{text:?}"), "Named(\"SUM\")");
    assert_eq!(text.to_string(), "SUM");
}

/// The serde form is the bare string in postcard and JSON alike. A decode
/// goes through the rule: it refuses and normalises as a parse.
#[test]
fn serde_reads_and_writes_the_bare_string_through_the_rule() {
    let text = Validated::<Named>::parse("sum").unwrap();
    assert_eq!(serde_json::to_string(&text).unwrap(), "\"SUM\"");
    assert_eq!(
        postcard::to_allocvec(&text).unwrap(),
        postcard::to_allocvec("SUM").unwrap()
    );
    let read: Validated<Named> = serde_json::from_str("\"sum\"").unwrap();
    assert_eq!(read, text);
    assert!(serde_json::from_str::<Validated<Masked>>("\"\"").is_err());
    let bytes = postcard::to_allocvec("").unwrap();
    assert!(postcard::from_bytes::<Validated<Masked>>(&bytes).is_err());
}
