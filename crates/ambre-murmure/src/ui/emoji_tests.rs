use super::*;

/// Every emoji of the table is one a reaction takes, and no two entries
/// repeat one. The table is compiled in, so the picker asks nothing of the
/// network (`MURMURE-141`).
#[test]
fn every_emoji_of_the_table_is_one_reaction_key() {
    let mut seen = std::collections::HashSet::new();
    for EmojiEntry { emoji, name } in EMOJI {
        let glyph = emoji.as_str();
        assert!(crate::logic::reaction::is_emoji(emoji), "{glyph} ({name})");
        assert!(seen.insert(glyph), "{glyph} repeats");
        assert_eq!(*name, name.to_lowercase(), "{name}");
    }
}

/// A query keeps the emoji whose name holds each of its words, whatever
/// their case, and a blank one keeps them all.
#[test]
fn a_query_keeps_the_emoji_whose_name_holds_its_words() {
    assert_eq!(search("  ").len(), EMOJI.len());
    let glyphs = |query| -> Vec<&str> { search(query).iter().map(|e| e.emoji.as_str()).collect() };
    assert_eq!(glyphs("Thumbs"), ["\u{1F44D}", "\u{1F44E}"]);
    assert_eq!(glyphs("heart broken"), ["\u{1F494}"]);
    assert!(search("no such emoji").is_empty());
    assert_eq!(name_of(&Emoji::from("\u{1F680}")), Some("rocket"));
    assert_eq!(name_of(&Emoji::from("a")), None);
}
