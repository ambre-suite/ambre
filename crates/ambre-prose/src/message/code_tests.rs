//! The languages a code block can be marked as.

use super::*;

fn tag(text: &str) -> Validated<CodeLang> {
    Validated::<CodeLang>::parse(text).expect("a tag")
}

/// `PROSE-UI-677`: the list has no language first, then the languages in the
/// order of the alphabet, and each tag it writes reads back as itself.
#[test]
fn the_list_is_in_the_order_of_the_alphabet_and_reads_back() {
    let names: Vec<_> = Language::ALL.iter().map(ToString::to_string).collect();
    let mut sorted = names.clone();
    sorted.sort_by_key(|name| name.to_lowercase());
    assert_eq!(names, sorted);
    for name in CodeName::Plain.offered() {
        assert_eq!(CodeName::of(name.tag()), name);
    }
}

/// `PROSE-UI-653`: another spelling shows the name of its language, and a tag
/// the list lacks is shown, offered and stored as it was written.
#[test]
fn a_tag_the_list_lacks_is_kept_as_written() {
    assert_eq!(CodeName::of(Some(tag("RS"))).to_string(), "Rust");
    let other = CodeName::of(Some(tag("Zig,ignore")));
    assert_eq!(other.to_string(), "Zig,ignore");
    assert_eq!(other.tag(), Some(tag("Zig,ignore")));
    assert_eq!(other.offered().get(1), Some(&other));
}
