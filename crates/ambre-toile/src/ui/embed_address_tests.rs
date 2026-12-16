use super::{Validated, WebAddress};
use crate::message::AddressError;

/// A host typed on its own is the common case, and it is https.
#[test]
fn a_bare_host_becomes_an_https_address() {
    assert_eq!(
        Validated::<WebAddress>::parse("example.com")
            .as_ref()
            .map(Validated::as_str),
        Ok("https://example.com")
    );
    assert_eq!(
        Validated::<WebAddress>::parse("  example.com/a/b?q=1#top  ")
            .as_ref()
            .map(Validated::as_str),
        Ok("https://example.com/a/b?q=1#top")
    );
}

/// A port is not a scheme, however much its colon looks like one.
#[test]
fn a_host_with_a_port_keeps_its_port() {
    assert_eq!(
        Validated::<WebAddress>::parse("example.com:8443/x")
            .as_ref()
            .map(Validated::as_str),
        Ok("https://example.com:8443/x")
    );
}

#[test]
fn an_https_address_survives_verbatim() {
    assert_eq!(
        Validated::<WebAddress>::parse("https://example.com/a")
            .as_ref()
            .map(Validated::as_str),
        Ok("https://example.com/a")
    );
    // The parser compares the scheme without case, then normalizes it.
    assert_eq!(
        Validated::<WebAddress>::parse("HTTPS://Example.COM/A")
            .as_ref()
            .map(Validated::as_str),
        Ok("https://Example.COM/A")
    );
}

/// `TOILE-088`: the schemes that would run in the board's stead never reach
/// a frame. This is the security-bearing assertion of the whole feature.
#[test]
fn a_scheme_that_could_run_in_the_boards_stead_is_refused() {
    for typed in [
        "javascript:alert(1)",
        "JaVaScRiPt:alert(1)",
        "data:text/html,<script>alert(1)</script>",
        "blob:https://example.com/abc",
        "vbscript:msgbox",
        "file:///etc/passwd",
        "about:blank",
    ] {
        assert_eq!(
            Validated::<WebAddress>::parse(typed),
            Err(AddressError::NotHttps),
            "{typed} must not reach a frame"
        );
    }
}

/// A scheme split by a control character is the classic way past a prefix
/// test. The parser therefore rejects the control character first.
#[test]
fn a_scheme_hidden_behind_a_control_character_is_refused() {
    for typed in ["java\nscript:alert(1)", "java\tscript:alert(1)"] {
        assert!(
            Validated::<WebAddress>::parse(typed).is_err(),
            "{typed:?} must not be accepted"
        );
    }
    // The parser strips leading control characters, then reads the scheme
    // beneath them for what it is.
    assert_eq!(
        Validated::<WebAddress>::parse("\u{0}\njavascript:alert(1)"),
        Err(AddressError::NotHttps)
    );
}

/// The parser refuses plain http rather than silently upgrading it. The
/// browser blocks an http frame inside a page served over TLS as mixed
/// content. Accepting one would put a box on the board that never paints.
#[test]
fn plain_http_is_refused_and_not_upgraded() {
    assert_eq!(
        Validated::<WebAddress>::parse("http://example.com"),
        Err(AddressError::NotHttps)
    );
}

/// `TOILE-087`: an address that names no site is refused before it is placed.
#[test]
fn an_address_with_no_site_in_it_is_refused() {
    assert_eq!(Validated::<WebAddress>::parse(""), Err(AddressError::Empty));
    assert_eq!(
        Validated::<WebAddress>::parse("   "),
        Err(AddressError::Empty)
    );
    assert_eq!(
        Validated::<WebAddress>::parse("https://"),
        Err(AddressError::NoHost)
    );
    assert_eq!(
        Validated::<WebAddress>::parse("https:///a"),
        Err(AddressError::NoHost)
    );
    assert_eq!(
        Validated::<WebAddress>::parse("https://@/a"),
        Err(AddressError::NoHost)
    );
    assert_eq!(
        Validated::<WebAddress>::parse("https://:8080/a"),
        Err(AddressError::NoHost)
    );
    assert_eq!(
        Validated::<WebAddress>::parse("example .com"),
        Err(AddressError::NoHost)
    );
}

/// `TOILE-087`: every refusal has a sentence, and none of them is empty.
#[test]
fn every_refusal_says_what_to_do() {
    for e in [
        AddressError::Empty,
        AddressError::NotHttps,
        AddressError::NoHost,
    ] {
        assert!(!e.message().is_empty(), "{e:?}");
    }
}

/// `TOILE-318`, audit `W443`: an address with a backslash is refused. A
/// browser ends the authority at it, so the host the frame loads would not
/// be the site the consent names. The user part still reads as the browser
/// reads it, the host after the last `@`.
#[test]
fn an_address_the_browser_reads_another_way_is_refused() {
    for text in [
        "https://evil.example\\@trusted.example/x",
        "https://trusted.example\\x",
        "evil.example\\@trusted.example",
    ] {
        assert_eq!(
            Validated::<WebAddress>::parse(text),
            Err(AddressError::NoHost),
            "{text}"
        );
    }
    let kept =
        Validated::<WebAddress>::parse("https://user@trusted.example/x").expect("an address");
    assert_eq!(
        crate::ui::embed::site_of(&kept).map(|site| site.as_str().to_owned()),
        Some("trusted.example".to_owned())
    );
}
