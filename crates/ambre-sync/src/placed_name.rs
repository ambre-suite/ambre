//! The name sealed beside a document, and the category a private channel shows
//! in after it (`SYNC-422`).
//!
//! The category follows the name in the one sealed text, behind a separator no
//! keyboard types. The relay so stores one opaque value, as for any document.
//! Its length is not padded, neither for the name nor for the category.

use ambre_core::id::{Category, Document, Id};
use ambre_core::{Confidential, Name, Plaintext, SealedName, Validated};
use ambre_crypto::DocumentKey;
use ed25519_dalek::SigningKey;

use crate::pipeline;

/// What separates a name from its category. A name typed in a field holds none.
const SEPARATOR: char = '\u{1f}';

/// A name with the category of its channel, if any.
pub(crate) type Placed = (Validated<Name>, Option<Id<Category>>);

/// Seal `name` and `category` for the relay beside `document`, under `key`.
pub(crate) fn seal(
    document: Id<Document>,
    key: &DocumentKey,
    signing_key: &SigningKey,
    name: &Validated<Name>,
    category: Option<Id<Category>>,
) -> Result<ambre_core::Encoded<SealedName>, pipeline::PipelineError> {
    let sealed = pipeline::seal_object(
        &plaintext(name, category),
        &pipeline::name_aad(document),
        key,
        signing_key,
    )?;
    Ok(sealed.into_name())
}

/// The text the seal takes. A name that leaves no room for a category goes
/// alone: the relay refuses a longer value (`SRV-230`). The channel then shows
/// in its category once it opens.
fn plaintext(name: &Validated<Name>, category: Option<Id<Category>>) -> Confidential<Plaintext> {
    let alone = || ambre_core::name_plaintext(name);
    let Some(category) = category else {
        return alone();
    };
    let text = format!("{}{SEPARATOR}{category}", name.as_str());
    if text.len() > 4 * ambre_core::NAME_MAX_CHARS {
        return alone();
    }
    Confidential::new(text.into_bytes())
}

/// Read back what [`seal`] took. A text with no category reads as a name.
pub(crate) fn read(text: &str) -> Option<Placed> {
    let (name, category) = text
        .rsplit_once(SEPARATOR)
        .and_then(|(name, id)| Some((name, Id::<Category>::parse_str(id).ok()?)))
        .map_or((text, None), |(name, id)| (name, Some(id)));
    if !ambre_core::name_fits(name) {
        return None;
    }
    Some((Validated::<Name>::parse(name).ok()?, category))
}

/// The unit tests of this module.
#[cfg(test)]
mod tests {
    use super::*;
    use ambre_crypto::MasterSeed;

    fn name(text: &str) -> Validated<Name> {
        Validated::<Name>::parse(text).expect("a name")
    }

    fn text_of(name: &Validated<Name>, category: Option<Id<Category>>) -> String {
        plaintext(name, category)
            .with_plaintext(|bytes| String::from_utf8(bytes.to_vec()).expect("a text"))
    }

    /// `SYNC-422`: a name reads back with its category, and one with none reads
    /// as it always did.
    #[test]
    fn a_name_reads_back_with_its_category() {
        let category = Id::<Category>::mint();
        for typed in ["leadership", "", "R\u{e9}union \u{1f600}"] {
            for placed in [None, Some(category)] {
                let read = read(&text_of(&name(typed), placed));
                assert_eq!(read, Some((name(typed), placed)));
            }
        }
        assert_eq!(text_of(&name("leadership"), None), "leadership");
        let odd = "a\u{1f}b";
        assert_eq!(read(odd), Some((name(odd), None)), "no category after it");
    }

    /// The longest name goes alone, so the relay never refuses the seal.
    #[test]
    fn a_name_that_leaves_no_room_goes_alone() {
        let signing = MasterSeed::from_array([5; 32]).derive_signing_key();
        let longest = name(&"\u{1f600}".repeat(ambre_core::NAME_MAX_CHARS));
        let category = Some(Id::<Category>::mint());
        assert_eq!(text_of(&longest, category), longest.as_str());
        let room = name(&"a".repeat(ambre_core::NAME_MAX_CHARS));
        for shown in [&longest, &room] {
            let sealed = seal(
                Id::<Document>::mint(),
                &DocumentKey::generate(),
                &signing,
                shown,
                category,
            )
            .expect("sealed");
            assert!(sealed.as_bytes().len() <= ambre_core::Encoded::<SealedName>::MAX_LEN);
        }
        assert_eq!(read(&text_of(&room, category)), Some((room, category)));
    }
}
