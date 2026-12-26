//! The link and the reactions a surface shows of the selection.

use super::*;
use crate::ui::menu::{REACT_HEART, REACT_PARTY, VOTE};
use crate::ui::menu_bar::LINK_SET;

fn own(emoji: &'static str) -> OwnReactions {
    OwnReactions {
        emoji: Some(ambre_bus::Emoji::from_static(emoji)),
        vote: Voted::No,
    }
}

/// `TOILE-UI-571`: the entry of the emoji the user has reads pressed, and no
/// other one. The entry of the link reads pressed over an element that has one.
#[test]
fn an_entry_reads_pressed_when_the_selection_holds_it() {
    let marks = Marks {
        link: None,
        own: own("\u{2764}\u{FE0F}"),
        votable: Votable::Yes,
    };
    assert!(!marks.holds(VOTE), "the user has not voted");
    assert!(marks.holds(REACT_HEART));
    assert!(!marks.holds(REACT_PARTY));
    assert!(!marks.holds(LINK_SET));
    let linked = Marks {
        link: Some(LinkTarget::Frame(Id::<Element>::from_text("f".to_owned()))),
        own: OwnReactions {
            emoji: None,
            vote: Voted::Yes,
        },
        votable: Votable::Yes,
    };
    assert!(linked.holds(VOTE));
    assert!(linked.holds(LINK_SET));
    assert!(!linked.holds(REACT_HEART));
}
