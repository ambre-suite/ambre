//! The case a command gives the letters of a text
//! (`features/ambre-spec-prose-letter-case.md section 3`).

/// The four cases of a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LetterCase {
    /// One capital at the start of each sentence.
    Sentence,
    Lower,
    Upper,
    /// One capital at the start of each word.
    Words,
}

impl LetterCase {
    /// The four, in the order of the menu.
    pub const ALL: [Self; 4] = [Self::Sentence, Self::Lower, Self::Upper, Self::Words];
}

/// The case a command asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseStep {
    /// This one, from the menu.
    To(LetterCase),
    /// The one after the case the text is in, from the keys.
    Next,
}
