//! The kinds, and the names a version takes.

use super::*;

#[test]
fn a_kind_reads_back_from_its_code_and_another_code_reads_as_none() {
    for kind in [
        DocVersionKind::Automatic,
        DocVersionKind::Saved,
        DocVersionKind::BeforeRestore,
    ] {
        assert_eq!(DocVersionKind::from_code(kind.code()), Some(kind));
    }
    assert_eq!(DocVersionKind::from_code(3), None);
    assert_eq!(DocVersionKind::from_code(-1), None);
}

#[test]
fn a_version_name_is_trimmed_and_never_blank_nor_too_long() {
    let name = |text: &str| Validated::<DocVersionName>::parse(text.to_owned());
    assert_eq!(
        name("  Sent to the customer ").map(|n| n.as_str().to_owned()),
        Ok("Sent to the customer".to_owned())
    );
    assert_eq!(name("  ").err(), Some(InvalidDocVersionName));
    let longest = "\u{e9}".repeat(DOC_VERSION_NAME_MAX_CHARS);
    assert!(name(&longest).is_ok());
    assert_eq!(
        name(&format!("{longest}x")).err(),
        Some(InvalidDocVersionName)
    );
}

#[test]
fn a_name_a_peer_wrote_too_long_is_cut() {
    let cut = cut_doc_version_name_to_fit(&"x".repeat(200)).expect("a name remains");
    assert_eq!(cut.as_str().chars().count(), DOC_VERSION_NAME_MAX_CHARS);
    assert_eq!(cut_doc_version_name_to_fit(" \n"), None);
}
