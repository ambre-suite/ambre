use super::*;

/// A target's `Debug` form holds none of its text, so a log carries none.
#[test]
fn a_target_prints_its_length_and_none_of_its_text() {
    let url = LinkUrl::from("https://a.example");
    assert_eq!(format!("{url:?}"), "LinkUrl(17 chars)");
}

/// A web address passes, whatever the case of its scheme, and nothing else
/// does: another scheme, a blank, a control character or no host.
#[test]
fn only_a_web_address_with_a_host_and_no_blank_passes() {
    for text in ["https://ambre.dev", "HTTP://ambre.dev/a?b=c", "http://x"] {
        assert!(is_web_address(text), "{text}");
    }
    for text in [
        "",
        "https://",
        "https:///path",
        "javascript:alert(1)",
        "mailto:a@b.c",
        "ftp://ambre.dev",
        "ambre.dev",
        " https://ambre.dev",
        "https://ambre.dev/a b",
        "https://ambre.dev/\u{7}",
        "https://ambre.dev\n",
    ] {
        assert!(!is_web_address(text), "{text:?}");
    }
}
