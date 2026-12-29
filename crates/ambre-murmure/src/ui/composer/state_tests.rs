use super::super::history::History;
use super::super::sending::kept_mentions;
use super::*;
use crate::message::Mention;
use crate::ui::markers::DraftEdit;
use ambre_core::index::Span;
use ambre_core::{Char, HistoryStep};

/// `MURMURE-787`: an empty composer of a channel names it as a
/// sentence does, in the language of the page. With no name known, it reads
/// the words of old.
#[test]
fn an_empty_channel_reads_message_and_its_name() {
    assert_eq!(channel_hint(Some("#design")), "Message #design");
    assert_eq!(channel_hint(Some("leadership")), "Message leadership");
    assert_eq!(channel_hint(None), "Write a message");
    ambre_commands::show_locale(ambre_commands::Locale::Fr);
    let french = channel_hint(Some("#design"));
    ambre_commands::show_locale(ambre_commands::Locale::En);
    assert_eq!(french, "\u{c9}crire \u{e0} #design");
}

/// `MURMURE-1004`: the words of an empty composer stay on one line, since the
/// controls sit under it. A name longer than the field ends on an ellipsis.
#[test]
fn the_name_of_a_long_channel_is_cut_in_an_empty_composer() {
    use super::super::painting::one_line;
    let (mut fonts, mut cache) = (
        crate::ui::paint::tests::fonts(),
        ambre_canvas::TextCache::new(),
    );
    let width = Px::<View>::new(260.0);
    let mut cut = |words: &str| one_line(&mut fonts, &mut cache, words, width).into_owned();
    assert_eq!(cut("Message #design"), "Message #design");
    let long = "Message #website-launch-press-kit-photos-texts-and-translations";
    let shown = cut(long);
    let kept = shown.strip_suffix('\u{2026}').expect("an ellipsis");
    assert!(long.starts_with(kept) && kept.len() > 15, "{shown}");
}

/// One or two names read in full, more read as a count of no one, and
/// nobody typing shows no line (`MURMURE-517`).
#[test]
fn the_typing_line_names_one_or_two_and_counts_no_more() {
    let names = |list: &[&str]| {
        list.iter()
            .map(|n| ambre_core::Validated::<ambre_core::DisplayName>::parse(*n).ok())
            .collect::<Vec<_>>()
    };
    assert_eq!(typing_line(&[]), None);
    assert_eq!(
        typing_line(&names(&["Ada"])).as_deref(),
        Some("Ada is typing")
    );
    let two = typing_line(&names(&["Ada", "Bob"]));
    assert_eq!(two.as_deref(), Some("Ada and Bob are typing"));
    let three = typing_line(&names(&["Ada", "Bob", "Cy"]));
    assert_eq!(three.as_deref(), Some("Several people are typing"));
}

/// A mention before the change keeps its range, one after it moves with
/// the text, and one the change touches goes (`MURMURE-203`).
#[test]
fn an_edit_keeps_the_mentions_it_leaves_whole() {
    let at = |range: std::ops::Range<usize>| Mention {
        target: crate::message::MentionTarget::Channel,
        range: Span::<Char>::from_usize_range(range),
    };
    // "@a hi @b": "hi" becomes "hello".
    let mentions = [at(0..2), at(6..8)];
    let edit = |before, after| DraftEdit { before, after };
    let kept = kept_mentions(edit("@a hi @b", "@a hello @b"), &mentions);
    assert_eq!(kept, [at(0..2), at(9..11)]);
    let kept = kept_mentions(edit("@a hi @b", "@x hi @b"), &mentions);
    assert_eq!(kept, [at(6..8)], "the first one was edited");
    let same = kept_mentions(edit("@a hi @b", "@a hi @b"), &mentions);
    assert_eq!(same, mentions, "no change keeps them all");
    let wide = kept_mentions(edit("é @b", "éé @b"), &[at(2..4)]);
    assert_eq!(wide, [at(3..5)], "ranges count chars, not bytes");
}

/// A seal with no edit waiting starts the next step, and does not close
/// it on its first key. A seal with an edit waiting closes the step that
/// edit joins (`MURMURE-433`).
#[test]
fn a_seal_closes_the_waiting_edit_and_never_the_next_one() {
    let mut history = History::default();
    history.seal();
    for text in ["h", "hi"] {
        history.edit();
        history.record(text);
    }
    history.edit();
    history.seal();
    history.record("hi!");
    history.edit();
    history.record("hi!?");
    assert_eq!(history.step(HistoryStep::Undo).as_deref(), Some("hi!"));
    assert_eq!(history.step(HistoryStep::Undo).as_deref(), Some(""));
    assert_eq!(
        history.step(HistoryStep::Undo),
        None,
        "nothing left to walk"
    );
    assert_eq!(history.step(HistoryStep::Redo).as_deref(), Some("hi!"));
}
