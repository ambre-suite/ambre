use super::*;

fn opens(text: &str, address: &str) -> Option<(String, String)> {
    check(text, &LinkUrl::from(address))
        .map(|c| (c.reads.as_str().to_owned(), c.opens.as_str().to_owned()))
}

/// `MURMURE-898`: a text that reads as an address on another host asks
/// first, and names both hosts. The scheme, a path, a user before `@`, a port
/// and the letter case change nothing of the host.
#[test]
fn a_text_that_names_another_host_asks_first() {
    let pair = |a: &str, b: &str| Some((a.to_owned(), b.to_owned()));
    assert_eq!(
        opens("https://bank.example", "https://attacker.example/login"),
        pair("bank.example", "attacker.example")
    );
    assert_eq!(
        opens("bank.example/account", "http://attacker.example"),
        pair("bank.example", "attacker.example")
    );
    assert_eq!(
        opens("www.bank.example", "https://bank.example"),
        pair("www.bank.example", "bank.example")
    );
    assert_eq!(
        opens(
            "https://bank.example",
            "https://bank.example@attacker.example:8443/"
        ),
        pair("bank.example", "attacker.example")
    );
}

/// `MURMURE-898`: an ordinary link opens at once. Its text reads as no
/// address, or as an address of the host it opens.
#[test]
fn an_ordinary_link_opens_at_once() {
    for (text, address) in [
        ("see the site", "https://attacker.example"),
        ("here", "https://bank.example"),
        ("https://BANK.example/a", "https://bank.example./b"),
        ("bank.example", "https://Bank.Example:443/path"),
        ("v1.2", "https://bank.example"),
        ("a.b c.d", "https://bank.example"),
    ] {
        assert_eq!(opens(text, address), None, "{text}");
    }
}

/// The host of a target: none for another scheme or an empty host.
#[test]
fn a_host_reads_from_a_web_address_alone() {
    assert_eq!(host_of("https://a.example/x").as_deref(), Some("a.example"));
    assert_eq!(host_of("HTTP://[::1]:80/").as_deref(), Some("::1"));
    assert_eq!(host_of("mailto:a@b.example"), None);
    assert_eq!(host_of("https:///path"), None);
}
