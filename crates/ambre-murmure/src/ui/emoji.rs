//! The emoji the picker offers
//! (`specs/5-Murmure/features/ambre-spec-murmure-emoji.md`).
//!
//! A table compiled into the client, searched by name. Nothing is fetched to
//! show it or to search it, so the picker sends no request outside the client
//! (`MURMURE-141`). Each emoji is one grapheme, which a reaction takes as its
//! key (`MURMURE-092`). The source spells each one by its code points, since
//! the tree is printable ASCII.

use ambre_bus::Emoji;

/// One emoji the picker offers, with the name a screen reader hears for its
/// button and a search matches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmojiEntry {
    pub emoji: Emoji,
    /// The name in every interface language, from the catalogue
    /// (`SETTINGS-053`, `SETTINGS-068`).
    pub name: ambre_commands::TitleWords,
}

impl EmojiEntry {
    /// The name in the interface language of the page.
    #[must_use]
    pub fn shown_name(&self) -> &'static str {
        ambre_commands::shown(&self.name)
    }
}

/// The entry of `emoji`, named `name`.
const fn entry(emoji: Emoji, name: ambre_commands::TitleWords) -> EmojiEntry {
    EmojiEntry { emoji, name }
}

/// Every emoji the picker offers, with its name, in the order it shows them.
pub const EMOJI: &[EmojiEntry] = &[
    entry(
        Emoji::from_static("\u{1F44D}"),
        ambre_commands::words!(ctxt = "emoji", "thumbs up"),
    ),
    entry(
        Emoji::from_static("\u{1F44E}"),
        ambre_commands::words!(ctxt = "emoji", "thumbs down"),
    ),
    entry(
        Emoji::from_static("\u{2764}\u{FE0F}"),
        ambre_commands::words!(ctxt = "emoji", "red heart"),
    ),
    entry(
        Emoji::from_static("\u{1F602}"),
        ambre_commands::words!(ctxt = "emoji", "face with tears of joy"),
    ),
    entry(
        Emoji::from_static("\u{1F389}"),
        ambre_commands::words!(ctxt = "emoji", "party popper"),
    ),
    entry(
        Emoji::from_static("\u{1F440}"),
        ambre_commands::words!(ctxt = "emoji", "eyes"),
    ),
    entry(
        Emoji::from_static("\u{1F64F}"),
        ambre_commands::words!(ctxt = "emoji", "folded hands"),
    ),
    entry(
        Emoji::from_static("\u{2705}"),
        ambre_commands::words!(ctxt = "emoji", "check mark button"),
    ),
    entry(
        Emoji::from_static("\u{1F525}"),
        ambre_commands::words!(ctxt = "emoji", "fire"),
    ),
    entry(
        Emoji::from_static("\u{1F680}"),
        ambre_commands::words!(ctxt = "emoji", "rocket"),
    ),
    entry(
        Emoji::from_static("\u{1F600}"),
        ambre_commands::words!(ctxt = "emoji", "grinning face"),
    ),
    entry(
        Emoji::from_static("\u{1F603}"),
        ambre_commands::words!(ctxt = "emoji", "grinning face with big eyes"),
    ),
    entry(
        Emoji::from_static("\u{1F604}"),
        ambre_commands::words!(ctxt = "emoji", "grinning face with smiling eyes"),
    ),
    entry(
        Emoji::from_static("\u{1F601}"),
        ambre_commands::words!(ctxt = "emoji", "beaming face with smiling eyes"),
    ),
    entry(
        Emoji::from_static("\u{1F606}"),
        ambre_commands::words!(ctxt = "emoji", "grinning squinting face"),
    ),
    entry(
        Emoji::from_static("\u{1F605}"),
        ambre_commands::words!(ctxt = "emoji", "grinning face with sweat"),
    ),
    entry(
        Emoji::from_static("\u{1F923}"),
        ambre_commands::words!(ctxt = "emoji", "rolling on the floor laughing"),
    ),
    entry(
        Emoji::from_static("\u{1F642}"),
        ambre_commands::words!(ctxt = "emoji", "slightly smiling face"),
    ),
    entry(
        Emoji::from_static("\u{1F643}"),
        ambre_commands::words!(ctxt = "emoji", "upside down face"),
    ),
    entry(
        Emoji::from_static("\u{1F609}"),
        ambre_commands::words!(ctxt = "emoji", "winking face"),
    ),
    entry(
        Emoji::from_static("\u{1F60A}"),
        ambre_commands::words!(ctxt = "emoji", "smiling face with smiling eyes"),
    ),
    entry(
        Emoji::from_static("\u{1F607}"),
        ambre_commands::words!(ctxt = "emoji", "smiling face with halo"),
    ),
    entry(
        Emoji::from_static("\u{1F970}"),
        ambre_commands::words!(ctxt = "emoji", "smiling face with hearts"),
    ),
    entry(
        Emoji::from_static("\u{1F60D}"),
        ambre_commands::words!(ctxt = "emoji", "smiling face with heart eyes"),
    ),
    entry(
        Emoji::from_static("\u{1F929}"),
        ambre_commands::words!(ctxt = "emoji", "star struck"),
    ),
    entry(
        Emoji::from_static("\u{1F618}"),
        ambre_commands::words!(ctxt = "emoji", "face blowing a kiss"),
    ),
    entry(
        Emoji::from_static("\u{1F60B}"),
        ambre_commands::words!(ctxt = "emoji", "face savoring food"),
    ),
    entry(
        Emoji::from_static("\u{1F61B}"),
        ambre_commands::words!(ctxt = "emoji", "face with tongue"),
    ),
    entry(
        Emoji::from_static("\u{1F61C}"),
        ambre_commands::words!(ctxt = "emoji", "winking face with tongue"),
    ),
    entry(
        Emoji::from_static("\u{1F92A}"),
        ambre_commands::words!(ctxt = "emoji", "zany face"),
    ),
    entry(
        Emoji::from_static("\u{1F917}"),
        ambre_commands::words!(ctxt = "emoji", "smiling face with open hands"),
    ),
    entry(
        Emoji::from_static("\u{1F914}"),
        ambre_commands::words!(ctxt = "emoji", "thinking face"),
    ),
    entry(
        Emoji::from_static("\u{1F92B}"),
        ambre_commands::words!(ctxt = "emoji", "shushing face"),
    ),
    entry(
        Emoji::from_static("\u{1F910}"),
        ambre_commands::words!(ctxt = "emoji", "zipper mouth face"),
    ),
    entry(
        Emoji::from_static("\u{1F610}"),
        ambre_commands::words!(ctxt = "emoji", "neutral face"),
    ),
    entry(
        Emoji::from_static("\u{1F611}"),
        ambre_commands::words!(ctxt = "emoji", "expressionless face"),
    ),
    entry(
        Emoji::from_static("\u{1F636}"),
        ambre_commands::words!(ctxt = "emoji", "face without mouth"),
    ),
    entry(
        Emoji::from_static("\u{1F60F}"),
        ambre_commands::words!(ctxt = "emoji", "smirking face"),
    ),
    entry(
        Emoji::from_static("\u{1F612}"),
        ambre_commands::words!(ctxt = "emoji", "unamused face"),
    ),
    entry(
        Emoji::from_static("\u{1F644}"),
        ambre_commands::words!(ctxt = "emoji", "face with rolling eyes"),
    ),
    entry(
        Emoji::from_static("\u{1F62C}"),
        ambre_commands::words!(ctxt = "emoji", "grimacing face"),
    ),
    entry(
        Emoji::from_static("\u{1F60C}"),
        ambre_commands::words!(ctxt = "emoji", "relieved face"),
    ),
    entry(
        Emoji::from_static("\u{1F614}"),
        ambre_commands::words!(ctxt = "emoji", "pensive face"),
    ),
    entry(
        Emoji::from_static("\u{1F62A}"),
        ambre_commands::words!(ctxt = "emoji", "sleepy face"),
    ),
    entry(
        Emoji::from_static("\u{1F634}"),
        ambre_commands::words!(ctxt = "emoji", "sleeping face"),
    ),
    entry(
        Emoji::from_static("\u{1F637}"),
        ambre_commands::words!(ctxt = "emoji", "face with medical mask"),
    ),
    entry(
        Emoji::from_static("\u{1F912}"),
        ambre_commands::words!(ctxt = "emoji", "face with thermometer"),
    ),
    entry(
        Emoji::from_static("\u{1F92F}"),
        ambre_commands::words!(ctxt = "emoji", "exploding head"),
    ),
    entry(
        Emoji::from_static("\u{1F973}"),
        ambre_commands::words!(ctxt = "emoji", "partying face"),
    ),
    entry(
        Emoji::from_static("\u{1F60E}"),
        ambre_commands::words!(ctxt = "emoji", "smiling face with sunglasses"),
    ),
    entry(
        Emoji::from_static("\u{1F913}"),
        ambre_commands::words!(ctxt = "emoji", "nerd face"),
    ),
    entry(
        Emoji::from_static("\u{1F615}"),
        ambre_commands::words!(ctxt = "emoji", "confused face"),
    ),
    entry(
        Emoji::from_static("\u{1F61F}"),
        ambre_commands::words!(ctxt = "emoji", "worried face"),
    ),
    entry(
        Emoji::from_static("\u{1F62E}"),
        ambre_commands::words!(ctxt = "emoji", "face with open mouth"),
    ),
    entry(
        Emoji::from_static("\u{1F632}"),
        ambre_commands::words!(ctxt = "emoji", "astonished face"),
    ),
    entry(
        Emoji::from_static("\u{1F633}"),
        ambre_commands::words!(ctxt = "emoji", "flushed face"),
    ),
    entry(
        Emoji::from_static("\u{1F97A}"),
        ambre_commands::words!(ctxt = "emoji", "pleading face"),
    ),
    entry(
        Emoji::from_static("\u{1F622}"),
        ambre_commands::words!(ctxt = "emoji", "crying face"),
    ),
    entry(
        Emoji::from_static("\u{1F62D}"),
        ambre_commands::words!(ctxt = "emoji", "loudly crying face"),
    ),
    entry(
        Emoji::from_static("\u{1F631}"),
        ambre_commands::words!(ctxt = "emoji", "face screaming in fear"),
    ),
    entry(
        Emoji::from_static("\u{1F624}"),
        ambre_commands::words!(ctxt = "emoji", "face with steam from nose"),
    ),
    entry(
        Emoji::from_static("\u{1F621}"),
        ambre_commands::words!(ctxt = "emoji", "enraged face"),
    ),
    entry(
        Emoji::from_static("\u{1F620}"),
        ambre_commands::words!(ctxt = "emoji", "angry face"),
    ),
    entry(
        Emoji::from_static("\u{1F480}"),
        ambre_commands::words!(ctxt = "emoji", "skull"),
    ),
    entry(
        Emoji::from_static("\u{1F4A9}"),
        ambre_commands::words!(ctxt = "emoji", "pile of poo"),
    ),
    entry(
        Emoji::from_static("\u{1F921}"),
        ambre_commands::words!(ctxt = "emoji", "clown face"),
    ),
    entry(
        Emoji::from_static("\u{1F47B}"),
        ambre_commands::words!(ctxt = "emoji", "ghost"),
    ),
    entry(
        Emoji::from_static("\u{1F47D}"),
        ambre_commands::words!(ctxt = "emoji", "alien"),
    ),
    entry(
        Emoji::from_static("\u{1F916}"),
        ambre_commands::words!(ctxt = "emoji", "robot"),
    ),
    entry(
        Emoji::from_static("\u{1F63A}"),
        ambre_commands::words!(ctxt = "emoji", "grinning cat"),
    ),
    entry(
        Emoji::from_static("\u{1F44B}"),
        ambre_commands::words!(ctxt = "emoji", "waving hand"),
    ),
    entry(
        Emoji::from_static("\u{270B}"),
        ambre_commands::words!(ctxt = "emoji", "raised hand"),
    ),
    entry(
        Emoji::from_static("\u{1F44C}"),
        ambre_commands::words!(ctxt = "emoji", "ok hand"),
    ),
    entry(
        Emoji::from_static("\u{270C}\u{FE0F}"),
        ambre_commands::words!(ctxt = "emoji", "victory hand"),
    ),
    entry(
        Emoji::from_static("\u{1F91E}"),
        ambre_commands::words!(ctxt = "emoji", "crossed fingers"),
    ),
    entry(
        Emoji::from_static("\u{1F91D}"),
        ambre_commands::words!(ctxt = "emoji", "handshake"),
    ),
    entry(
        Emoji::from_static("\u{1F44F}"),
        ambre_commands::words!(ctxt = "emoji", "clapping hands"),
    ),
    entry(
        Emoji::from_static("\u{1F64C}"),
        ambre_commands::words!(ctxt = "emoji", "raising hands"),
    ),
    entry(
        Emoji::from_static("\u{1F4AA}"),
        ambre_commands::words!(ctxt = "emoji", "flexed biceps"),
    ),
    entry(
        Emoji::from_static("\u{1F449}"),
        ambre_commands::words!(ctxt = "emoji", "backhand index pointing right"),
    ),
    entry(
        Emoji::from_static("\u{1F448}"),
        ambre_commands::words!(ctxt = "emoji", "backhand index pointing left"),
    ),
    entry(
        Emoji::from_static("\u{1F446}"),
        ambre_commands::words!(ctxt = "emoji", "backhand index pointing up"),
    ),
    entry(
        Emoji::from_static("\u{1F447}"),
        ambre_commands::words!(ctxt = "emoji", "backhand index pointing down"),
    ),
    entry(
        Emoji::from_static("\u{1FAE1}"),
        ambre_commands::words!(ctxt = "emoji", "saluting face"),
    ),
    entry(
        Emoji::from_static("\u{1F9E1}"),
        ambre_commands::words!(ctxt = "emoji", "orange heart"),
    ),
    entry(
        Emoji::from_static("\u{1F49B}"),
        ambre_commands::words!(ctxt = "emoji", "yellow heart"),
    ),
    entry(
        Emoji::from_static("\u{1F49A}"),
        ambre_commands::words!(ctxt = "emoji", "green heart"),
    ),
    entry(
        Emoji::from_static("\u{1F499}"),
        ambre_commands::words!(ctxt = "emoji", "blue heart"),
    ),
    entry(
        Emoji::from_static("\u{1F49C}"),
        ambre_commands::words!(ctxt = "emoji", "purple heart"),
    ),
    entry(
        Emoji::from_static("\u{1F5A4}"),
        ambre_commands::words!(ctxt = "emoji", "black heart"),
    ),
    entry(
        Emoji::from_static("\u{1F494}"),
        ambre_commands::words!(ctxt = "emoji", "broken heart"),
    ),
    entry(
        Emoji::from_static("\u{1F4AF}"),
        ambre_commands::words!(ctxt = "emoji", "hundred points"),
    ),
    entry(
        Emoji::from_static("\u{2728}"),
        ambre_commands::words!(ctxt = "emoji", "sparkles"),
    ),
    entry(
        Emoji::from_static("\u{2B50}"),
        ambre_commands::words!(ctxt = "emoji", "star"),
    ),
    entry(
        Emoji::from_static("\u{1F31F}"),
        ambre_commands::words!(ctxt = "emoji", "glowing star"),
    ),
    entry(
        Emoji::from_static("\u{26A1}"),
        ambre_commands::words!(ctxt = "emoji", "high voltage"),
    ),
    entry(
        Emoji::from_static("\u{1F4A1}"),
        ambre_commands::words!(ctxt = "emoji", "light bulb"),
    ),
    entry(
        Emoji::from_static("\u{1F4CC}"),
        ambre_commands::words!(ctxt = "emoji", "pushpin"),
    ),
    entry(
        Emoji::from_static("\u{1F4CE}"),
        ambre_commands::words!(ctxt = "emoji", "paperclip"),
    ),
    entry(
        Emoji::from_static("\u{1F4DD}"),
        ambre_commands::words!(ctxt = "emoji", "memo"),
    ),
    entry(
        Emoji::from_static("\u{1F4C5}"),
        ambre_commands::words!(ctxt = "emoji", "calendar"),
    ),
    entry(
        Emoji::from_static("\u{23F0}"),
        ambre_commands::words!(ctxt = "emoji", "alarm clock"),
    ),
    entry(
        Emoji::from_static("\u{23F3}"),
        ambre_commands::words!(ctxt = "emoji", "hourglass not done"),
    ),
    entry(
        Emoji::from_static("\u{1F512}"),
        ambre_commands::words!(ctxt = "emoji", "locked"),
    ),
    entry(
        Emoji::from_static("\u{1F511}"),
        ambre_commands::words!(ctxt = "emoji", "key"),
    ),
    entry(
        Emoji::from_static("\u{1F41B}"),
        ambre_commands::words!(ctxt = "emoji", "bug"),
    ),
    entry(
        Emoji::from_static("\u{1F6E0}\u{FE0F}"),
        ambre_commands::words!(ctxt = "emoji", "hammer and wrench"),
    ),
    entry(
        Emoji::from_static("\u{2699}\u{FE0F}"),
        ambre_commands::words!(ctxt = "emoji", "gear"),
    ),
    entry(
        Emoji::from_static("\u{1F4E6}"),
        ambre_commands::words!(ctxt = "emoji", "package"),
    ),
    entry(
        Emoji::from_static("\u{1F4BB}"),
        ambre_commands::words!(ctxt = "emoji", "laptop"),
    ),
    entry(
        Emoji::from_static("\u{1F4F1}"),
        ambre_commands::words!(ctxt = "emoji", "mobile phone"),
    ),
    entry(
        Emoji::from_static("\u{2615}"),
        ambre_commands::words!(ctxt = "emoji", "hot beverage"),
    ),
    entry(
        Emoji::from_static("\u{1F355}"),
        ambre_commands::words!(ctxt = "emoji", "pizza"),
    ),
    entry(
        Emoji::from_static("\u{1F370}"),
        ambre_commands::words!(ctxt = "emoji", "shortcake"),
    ),
    entry(
        Emoji::from_static("\u{1F37A}"),
        ambre_commands::words!(ctxt = "emoji", "beer mug"),
    ),
    entry(
        Emoji::from_static("\u{1F382}"),
        ambre_commands::words!(ctxt = "emoji", "birthday cake"),
    ),
    entry(
        Emoji::from_static("\u{1F381}"),
        ambre_commands::words!(ctxt = "emoji", "wrapped gift"),
    ),
    entry(
        Emoji::from_static("\u{1F3C6}"),
        ambre_commands::words!(ctxt = "emoji", "trophy"),
    ),
    entry(
        Emoji::from_static("\u{1F3AF}"),
        ambre_commands::words!(ctxt = "emoji", "direct hit"),
    ),
    entry(
        Emoji::from_static("\u{1F308}"),
        ambre_commands::words!(ctxt = "emoji", "rainbow"),
    ),
    entry(
        Emoji::from_static("\u{2600}\u{FE0F}"),
        ambre_commands::words!(ctxt = "emoji", "sun"),
    ),
    entry(
        Emoji::from_static("\u{1F319}"),
        ambre_commands::words!(ctxt = "emoji", "crescent moon"),
    ),
    entry(
        Emoji::from_static("\u{2744}\u{FE0F}"),
        ambre_commands::words!(ctxt = "emoji", "snowflake"),
    ),
    entry(
        Emoji::from_static("\u{1F331}"),
        ambre_commands::words!(ctxt = "emoji", "seedling"),
    ),
    entry(
        Emoji::from_static("\u{1F338}"),
        ambre_commands::words!(ctxt = "emoji", "cherry blossom"),
    ),
    entry(
        Emoji::from_static("\u{1F436}"),
        ambre_commands::words!(ctxt = "emoji", "dog face"),
    ),
    entry(
        Emoji::from_static("\u{1F431}"),
        ambre_commands::words!(ctxt = "emoji", "cat face"),
    ),
    entry(
        Emoji::from_static("\u{1F98A}"),
        ambre_commands::words!(ctxt = "emoji", "fox"),
    ),
    entry(
        Emoji::from_static("\u{1F43C}"),
        ambre_commands::words!(ctxt = "emoji", "panda"),
    ),
    entry(
        Emoji::from_static("\u{1F984}"),
        ambre_commands::words!(ctxt = "emoji", "unicorn"),
    ),
    entry(
        Emoji::from_static("\u{1F422}"),
        ambre_commands::words!(ctxt = "emoji", "turtle"),
    ),
    entry(
        Emoji::from_static("\u{274C}"),
        ambre_commands::words!(ctxt = "emoji", "cross mark"),
    ),
    entry(
        Emoji::from_static("\u{26A0}\u{FE0F}"),
        ambre_commands::words!(ctxt = "emoji", "warning"),
    ),
    entry(
        Emoji::from_static("\u{2753}"),
        ambre_commands::words!(ctxt = "emoji", "red question mark"),
    ),
    entry(
        Emoji::from_static("\u{2757}"),
        ambre_commands::words!(ctxt = "emoji", "red exclamation mark"),
    ),
    entry(
        Emoji::from_static("\u{2795}"),
        ambre_commands::words!(ctxt = "emoji", "plus"),
    ),
    entry(
        Emoji::from_static("\u{2796}"),
        ambre_commands::words!(ctxt = "emoji", "minus"),
    ),
    entry(
        Emoji::from_static("\u{1F197}"),
        ambre_commands::words!(ctxt = "emoji", "ok button"),
    ),
    entry(
        Emoji::from_static("\u{1F534}"),
        ambre_commands::words!(ctxt = "emoji", "red circle"),
    ),
    entry(
        Emoji::from_static("\u{1F7E2}"),
        ambre_commands::words!(ctxt = "emoji", "green circle"),
    ),
    entry(
        Emoji::from_static("\u{1F535}"),
        ambre_commands::words!(ctxt = "emoji", "blue circle"),
    ),
];

/// The emoji whose name holds every word of `query`, in table order: the
/// name in the interface language, or in English. A query with no word
/// offers the whole table. The search is the table's alone, so it
/// asks nothing of anyone (`MURMURE-141`).
pub fn search(query: &str) -> Vec<&'static EmojiEntry> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    EMOJI
        .iter()
        .filter(|entry| {
            let shown = entry.shown_name().to_lowercase();
            words
                .iter()
                .all(|word| shown.contains(word.as_str()) || entry.name.en.contains(word.as_str()))
        })
        .collect()
}

/// The name of `emoji`, which a screen reader hears for its button. `None`
/// for an emoji the table does not hold.
pub fn name_of(emoji: &Emoji) -> Option<&'static str> {
    EMOJI
        .iter()
        .find(|entry| entry.emoji == *emoji)
        .map(EmojiEntry::shown_name)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "emoji_tests.rs"]
mod tests;
