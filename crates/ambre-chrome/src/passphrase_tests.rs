use super::*;

fn vetted(first: &str, second: &str, intent: PassphraseIntent) -> Result<(), PassphraseRefusal> {
    vet(
        &Confidential::<Passphrase>::new(first.to_owned()),
        &Confidential::<Passphrase>::new(second.to_owned()),
        intent,
    )
}

#[test]
fn sealing_needs_the_two_fields_to_agree() {
    assert_eq!(
        vetted("correct horse", "correct horse", PassphraseIntent::Seal),
        Ok(())
    );
    assert_eq!(
        vetted("correct horse", "correct hors", PassphraseIntent::Seal),
        Err(PassphraseRefusal::Mismatch)
    );
    // The confirmation left empty is a mismatch, not a second empty-field
    // case: a submission on the first field alone would seal the file.
    assert_eq!(
        vetted("correct horse", "", PassphraseIntent::Seal),
        Err(PassphraseRefusal::Mismatch)
    );
}

#[test]
fn opening_asks_once_and_ignores_the_second_field() {
    // Opening renders no confirmation field, so its signal keeps whatever
    // the last seal left in it. The rule must not read it.
    assert_eq!(vetted("correct horse", "", PassphraseIntent::Open), Ok(()));
    assert_eq!(
        vetted("correct horse", "stale", PassphraseIntent::Open),
        Ok(())
    );
}

/// `DOCFILE-022`: the weakness the Sync worker named reads on the prompt
/// in the words of the floor, its reason included. The prompt's own
/// refusal of what is typed now comes first.
#[test]
fn the_prompt_shows_the_weakness_the_worker_named() {
    use ambre_core::PassphraseWeakness::{CommonPassword, TooShort};
    assert_eq!(prompt_line(None, None), "");
    assert_eq!(
        prompt_line(None, Some(TooShort)),
        ambre_commands::failure::weakness(TooShort)
    );
    assert!(prompt_line(None, Some(CommonPassword)).contains("common password"));
    assert_eq!(
        prompt_line(Some(PassphraseRefusal::Mismatch), Some(TooShort)),
        PassphraseRefusal::Mismatch.message()
    );
}

#[test]
fn nothing_is_submitted_from_an_empty_prompt() {
    // Sealing under an empty passphrase derives a key like any other, so
    // the refusal is here rather than in the worker.
    assert_eq!(
        vetted("", "", PassphraseIntent::Seal),
        Err(PassphraseRefusal::Empty)
    );
    assert_eq!(
        vetted("", "", PassphraseIntent::Open),
        Err(PassphraseRefusal::Empty)
    );
}
