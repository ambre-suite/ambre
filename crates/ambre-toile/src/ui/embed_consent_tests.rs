use super::{FrameLoad, LoadOnce, SiteChoice, SiteHost, WebAddress, frame_load, site_of};
use ambre_core::Validated;

fn site(url: &str) -> Option<String> {
    let address = Validated::<WebAddress>::parse(url).expect("a safe address");
    site_of(&address).map(|site| site.as_str().to_owned())
}

/// `TOILE-299`: only an answer of the user loads a page. A site with no
/// choice asks, whatever pass shows the embed; a load once or an
/// "Always" loads it.
#[test]
fn only_an_answer_loads_a_page() {
    assert_eq!(
        frame_load(SiteChoice::Ask, LoadOnce::NotGiven),
        FrameLoad::Ask
    );
    assert_eq!(
        frame_load(SiteChoice::Ask, LoadOnce::Given),
        FrameLoad::Load
    );
    assert_eq!(
        frame_load(SiteChoice::Always, LoadOnce::NotGiven),
        FrameLoad::Load
    );
    assert_eq!(
        frame_load(SiteChoice::Always, LoadOnce::Given),
        FrameLoad::Load
    );
}

/// `TOILE-303`: a refused site loads nothing, even for an embed the user
/// loaded once before refusing it.
#[test]
fn a_refused_site_loads_nothing() {
    assert_eq!(
        frame_load(SiteChoice::Never, LoadOnce::NotGiven),
        FrameLoad::Refused
    );
    assert_eq!(
        frame_load(SiteChoice::Never, LoadOnce::Given),
        FrameLoad::Refused
    );
}

/// `TOILE-301`: a choice is keyed by the host alone. Two pages of one
/// site share it. The path, the port, the user part and the case do not
/// split it. Another host does not share it.
#[test]
fn a_choice_is_keyed_by_the_host_alone() {
    assert_eq!(
        site("https://Example.com/a?b#c").as_deref(),
        Some("example.com")
    );
    assert_eq!(
        site("https://example.com:8443/x").as_deref(),
        Some("example.com")
    );
    assert_eq!(
        site("https://user@example.com/").as_deref(),
        Some("example.com")
    );
    assert_eq!(site("example.com").as_deref(), Some("example.com"));
    assert_eq!(site("https://[::1]:8443/").as_deref(), Some("[::1]"));
    assert_ne!(site("https://example.org"), site("https://example.com"));
    assert!(Validated::<SiteHost>::parse("").is_err());
    assert!(Validated::<SiteHost>::parse("a/b").is_err());
}

/// `TOILE-302`: a word the store does not hold, or holds unknown, reads
/// as asking. Each choice reads back as itself, and asking is the
/// absence of a word.
#[test]
fn an_unreadable_choice_asks() {
    assert_eq!(SiteChoice::from_stored(None), SiteChoice::Ask);
    assert_eq!(SiteChoice::from_stored(Some("")), SiteChoice::Ask);
    assert_eq!(SiteChoice::from_stored(Some("ALWAYS")), SiteChoice::Ask);
    for choice in [SiteChoice::Ask, SiteChoice::Always, SiteChoice::Never] {
        assert_eq!(SiteChoice::from_stored(choice.stored()), choice);
    }
    assert_eq!(SiteChoice::Ask.stored(), None);
}
