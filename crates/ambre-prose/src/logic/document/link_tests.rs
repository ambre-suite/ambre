use crate::logic::ProseState;
use crate::message::DocChar;
use crate::message::{BlockInit, LinkSpan, ProseCommand, ProseEvent};
use crate::ui::tests::append;
use ambre_core::index::{Pos, Span};

fn mark(
    state: &mut ProseState,
    block: crate::message::BlockId,
    range: (u32, u32),
    key: &str,
    value: &str,
) -> Vec<ProseEvent> {
    state
        .handle_command(ProseCommand::ApplyMark {
            block_id: block,
            range: Span::<DocChar>::new(Pos::<DocChar>::new(range.0), Pos::<DocChar>::new(range.1)),
            key: key.into(),
            value: Some(crate::logic::document::mark::test_value(value)),
        })
        .display
}

#[test]
fn a_link_is_listed_whole_across_the_marks_inside_it() {
    let mut state = ProseState::with_peer(ambre_core::PeerId::new(1)).expect("a document is built");
    let block = append(&mut state, BlockInit::Paragraph, "see the site now");
    let events = mark(&mut state, block, (4, 12), "a", "https://example.org/");
    let expected = vec![LinkSpan {
        block_id: block,
        start: Pos::<DocChar>::new(4),
        end: Pos::<DocChar>::new(12),
        url: "https://example.org/".into(),
    }];
    assert!(events.contains(&ProseEvent::LinksUpdated {
        links: expected.clone()
    }));
    // Bold over part of it splits the text's runs, and not the link.
    let events = mark(&mut state, block, (6, 9), "b", "true");
    assert!(
        events
            .iter()
            .all(|e| !matches!(e, ProseEvent::LinksUpdated { .. }))
    );
    assert_eq!(super::links(state.document(), state.roots()), expected);
}

#[test]
fn only_a_web_or_mail_target_may_be_opened() {
    for url in [
        "https://example.org/",
        "http://example.org/",
        "HTTPS://example.org/",
        "mailto:someone@example.org",
    ] {
        assert!(super::openable(&url.into()), "{url}");
    }
    for url in [
        "javascript:alert(1)",
        "JavaScript:alert(1)",
        " \u{1}javascript:alert(1)",
        "java\tscript:alert(1)",
        "java\nscript:alert(1)",
        "data:text/html,<script>alert(1)</script>",
        "vbscript:msgbox(1)",
        "file:///etc/passwd",
        "blob:https://example.org/id",
        "about:blank",
        "example.org",
        "",
    ] {
        assert!(!super::openable(&url.into()), "{url}");
    }
}
