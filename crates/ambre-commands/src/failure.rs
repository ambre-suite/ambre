//! The words a person reads for a failure, rendered once in the interface
//! language (`BUS-046`, `SETTINGS-054`).
//!
//! `ambre-core`, `ambre-client-core` and `ambre-bus` carry each failure as a
//! typed value, and their `Debug` form is a technical text for the logs. The
//! UI renders the words here. A refusal detail a converter names stays in
//! English: only its kind is translated.

use ambre_client_core::failure::{AuthFailure, FatalCause, OpenFailure};
use ambre_core::{
    ApiFailure, LocalFailure, PassphraseWeakness, RecoveryWordsRefusal, SchemaRefusal, StopCause,
    UnreadableCause,
};

use crate::{tr, trf};

/// The words of a local failure: a step of this client that could not run.
#[must_use]
pub fn local(failure: &LocalFailure) -> String {
    match failure {
        LocalFailure::NotSignedIn => tr!("you are not signed in").to_owned(),
        LocalFailure::SessionLocked => tr!("the session is locked").to_owned(),
        LocalFailure::NoRelay => tr!("no relay is reachable from this session").to_owned(),
        LocalFailure::DocumentNotOpen => tr!("the document is not open").to_owned(),
        LocalFailure::NotOnRelay => tr!("the document is not on the relay yet").to_owned(),
        LocalFailure::OwnRowMissing => tr!("your member entry was not found").to_owned(),
        LocalFailure::Malformed => tr!("the relay served a key that does not decode").to_owned(),
        LocalFailure::KeyOutOfReach => tr!("the bytes name a key this device does not hold").to_owned(),
        LocalFailure::Unanchored => tr!("the channel entry carries no anchor").to_owned(),
        LocalFailure::NoDigest => tr!("an entry of the log does not encode").to_owned(),
        LocalFailure::TooManyMembers => tr!("a direct message holds too many members").to_owned(),
        LocalFailure::MemberUnsigned => tr!("a member has no signing key").to_owned(),
        LocalFailure::NoPostQuantumKeys => tr!("this person cannot be added until they open Ambre again, which sets up their encryption keys").to_owned(),
        LocalFailure::WrongDocument => tr!("the relay created another document").to_owned(),
        LocalFailure::BlobMismatch => tr!("the file is not the one its address names").to_owned(),
        LocalFailure::NoMetaDocument => tr!("the channel names no meta document").to_owned(),
        LocalFailure::EditPending => tr!("an edit still waits for the relay").to_owned(),
        LocalFailure::UserNotFound => tr!("no user has that email").to_owned(),
        LocalFailure::InviteeChanged => tr!("the invitee changed since you confirmed them").to_owned(),
        LocalFailure::MemberGone => tr!("the member is no longer in the document").to_owned(),
        LocalFailure::ChannelNotOpen => tr!("the channel is not open").to_owned(),
        LocalFailure::AlreadyMember => tr!("they are already a member of the channel").to_owned(),
        LocalFailure::NoticeFailed => tr!("the notice of the new member did not write").to_owned(),
        LocalFailure::NameRefused => tr!("the name could not be changed").to_owned(),
        LocalFailure::PlacingRefused => tr!("the topic and the category could not be changed").to_owned(),
        LocalFailure::LogUnsettled => tr!("the members of the channel are being checked").to_owned(),
        LocalFailure::EditRefused => tr!("the relay refused an edit of this copy").to_owned(),
        LocalFailure::Crypto => tr!("a key operation failed").to_owned(),
        LocalFailure::Encode => tr!("the request did not encode").to_owned(),
        LocalFailure::UnexpectedAnswer => tr!("the relay answered something unexpected").to_owned(),
        LocalFailure::LogDiverged => tr!("the relay served members that do not extend the ones you checked").to_owned(),
        LocalFailure::TooManyChannelDocuments => tr!("the channel holds more documents than one removal can cap").to_owned(),
        LocalFailure::TooManySpaceChannels(over) => trf!("you are in too many channels of this space to leave it at once: leave {count} of them first", count = over.get()),
        LocalFailure::ChannelDocumentHidden => tr!("the relay hid a document of the channel").to_owned(),
        LocalFailure::PinMismatch(user) => trf!("the key of {user} is not the one you verified", user = user),
        LocalFailure::KeyReplaced(user) => trf!("the relay served another key for {user} than the members signed", user = user),
        LocalFailure::PictureUnreadable => tr!("the file is not a picture Ambre can read").to_owned(),
        LocalFailure::PictureTooLarge => tr!("the picture stays too large once reduced").to_owned(),
        LocalFailure::ThreadsUnproven => tr!("a thread of the channel has no proof: confirm its erasure first").to_owned(),
    }
}

/// The words of a failed request to the relay.
#[must_use]
pub fn api(failure: &ApiFailure) -> String {
    match failure {
        ApiFailure::Relay {
            code: Some(code), ..
        } => trf!("the relay refused the request ({code})", code = code),
        ApiFailure::Relay { status, code: None } => trf!(
            "the relay refused the request (HTTP {status})",
            status = status
        ),
        ApiFailure::NoAnswer => tr!("the relay did not answer").to_owned(),
        ApiFailure::Unreadable {
            cause: UnreadableCause::Malformed,
        } => tr!("the relay's answer did not read").to_owned(),
        ApiFailure::Unreadable {
            cause: UnreadableCause::UnknownWord,
        } => tr!("the relay is newer than this build").to_owned(),
        ApiFailure::Local(cause) => local(cause),
    }
}

/// The words of a conversion that stopped. A converter's own refusal stays
/// in English, after its translated kind.
#[must_use]
pub fn stop(cause: &StopCause) -> String {
    match cause {
        StopCause::ConverterUnavailable => tr!("the converter is not loaded").to_owned(),
        StopCause::ConverterBusy => {
            tr!("the converter is still loading: try again in a moment").to_owned()
        }
        StopCause::ConverterStopped => tr!("the converter stopped").to_owned(),
        StopCause::ConverterAnswered => tr!("the converter answered no file").to_owned(),
        StopCause::OtherFamily => tr!("the converter loaded serves another format").to_owned(),
        StopCause::Misrouted => tr!("this file is converted elsewhere").to_owned(),
        StopCause::NotInBuild => tr!("this build cannot write that format").to_owned(),
        StopCause::NotAvailable => tr!("that format is not available yet").to_owned(),
        StopCause::FontsLoading => tr!("the fonts are still loading").to_owned(),
        StopCause::NothingToConvert => tr!("there is nothing to convert").to_owned(),
        StopCause::SourceGone => tr!("what was to be converted no longer exists").to_owned(),
        StopCause::DocumentUnreadable => tr!("the document could not be read").to_owned(),
        StopCause::FormUnreadable => {
            tr!("the document did not encode for the converter").to_owned()
        }
        StopCause::SealFailed => tr!("the file could not be encrypted").to_owned(),
        StopCause::PastBound => tr!("the file passes a safety limit").to_owned(),
        StopCause::WriteRefused => {
            tr!("the document refused the import, and nothing of it was kept").to_owned()
        }
        StopCause::ConverterRefused(refusal) => {
            trf!("the converter did not arrive: {refusal}", refusal = refusal)
        }
        StopCause::FileRefused(refusal) => trf!(
            "the converter refused the file: {refusal}",
            refusal = refusal
        ),
        StopCause::UploadFailed(failure) => trf!("a media upload failed: {}", api(failure)),
    }
}

/// The words of a document the schema gate refused.
#[must_use]
pub fn schema(refusal: &SchemaRefusal) -> String {
    match refusal {
        SchemaRefusal::DocumentTooNew { document, binary } => trf!(
            "this document was written by a newer client (schema {document}, this build reads {binary}); update to open it",
            binary = binary,
            document = document
        ),
        SchemaRefusal::NoMigrationPath { from } => {
            trf!("no migration path from schema version {from}", from = from)
        }
        SchemaRefusal::MigrationFailed { from, to } => trf!(
            "migrating schema {from} -> {to} failed",
            from = from,
            to = to
        ),
        SchemaRefusal::VersionUnreadable => {
            tr!("the schema version register holds a value this build cannot read").to_owned()
        }
        SchemaRefusal::PayloadRejected => {
            tr!("the snapshot was rejected by the CRDT engine").to_owned()
        }
    }
}

/// The words a person reads for a passphrase under the strength floor: what
/// to change, and what resists a guess (`ZK-036`).
#[must_use]
pub fn weakness(weakness: PassphraseWeakness) -> &'static str {
    match weakness {
        PassphraseWeakness::CommonPassword => tr!(
            "Choose a stronger passphrase: it is a common password, which a guess tries first. Four or more random words resist one."
        ),
        PassphraseWeakness::Repetition => tr!(
            "Choose a stronger passphrase: it repeats itself. Four or more random words resist one."
        ),
        PassphraseWeakness::Sequence => tr!(
            "Choose a stronger passphrase: it follows the alphabet, the digits or a keyboard row. Four or more random words resist one."
        ),
        PassphraseWeakness::TooShort => tr!(
            "Choose a stronger passphrase: it is too short to resist an offline guess. Four or more random words resist one."
        ),
    }
}

/// The words of a sign-in, an unlock or a key setup that failed.
#[must_use]
pub fn auth(failure: &AuthFailure) -> String {
    match failure {
        // A wrong passphrase names the passphrase alone: a corrupt account
        // has a refusal of its own (`CHROME-568`).
        AuthFailure::BadPassphrase => tr!("Unlock failed: incorrect passphrase").to_owned(),
        AuthFailure::CorruptAccount => tr!("Unlock failed: account data is corrupted").to_owned(),
        AuthFailure::SessionEnded => tr!("Unlock failed: the session ended").to_owned(),
        AuthFailure::SeedNotWrapped => {
            tr!("Sign-in failed: the account key did not seal").to_owned()
        }
        AuthFailure::Api(failure) => trf!("Sign-in failed: {}", api(failure)),
        AuthFailure::WeakPassphrase(why) => weakness(*why).to_owned(),
        AuthFailure::BadRecoveryWords(refusal) => {
            // An unknown word is named by its place, never by its letters: a
            // screen reader speaks the line aloud (`CHROME-569`).
            let why = match refusal {
                RecoveryWordsRefusal::WrongWordCount => {
                    tr!("the recovery phrase holds 24 words.").to_owned()
                }
                RecoveryWordsRefusal::UnknownWord(place) => trf!(
                    "word {} is not one of the recovery words. Check its spelling.",
                    place
                ),
                RecoveryWordsRefusal::BadChecksum => {
                    tr!("the words do not match each other. Check each word and its order.")
                        .to_owned()
                }
            };
            trf!("Recovery failed: {why}", why = why)
        }
        AuthFailure::ForeignRecoveryWords => {
            tr!("Recovery failed: these recovery words belong to another account.").to_owned()
        }
        AuthFailure::NoDevSignIn => {
            tr!("Sign-in failed: this build holds no development sign-in.").to_owned()
        }
        AuthFailure::StaleReseal => tr!(
            "Nothing changed: the account keys changed on another device while this ran. Try again."
        )
        .to_owned(),
    }
}

/// The words of a document that could not open (`SYNC-173`).
#[must_use]
pub fn open(failure: &OpenFailure) -> String {
    match failure {
        OpenFailure::KeyNotReceived => {
            tr!("the key of the document has not reached this device").to_owned()
        }
        OpenFailure::Transient => tr!("the relay could not be reached; try again").to_owned(),
        OpenFailure::Refused { code: Some(code) } => {
            trf!("the relay refused the open ({code})", code = code)
        }
        OpenFailure::Refused { code: None } => tr!("the relay refused the open").to_owned(),
        OpenFailure::KeyUnsigned => {
            tr!("the relay served a key no member signed; the relay may be compromised").to_owned()
        }
        OpenFailure::RootOutsideSpace => {
            tr!("no member of the space created this channel").to_owned()
        }
    }
}

/// The words of the terminal screen of a worker that cannot continue.
#[must_use]
pub fn fatal(cause: FatalCause) -> &'static str {
    match cause {
        FatalCause::DoorbellTaken => tr!("the Logic thread could not start"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Locale, show_locale};

    /// `SETTINGS-054`: a failure reads in the interface language of the page,
    /// and in English otherwise.
    #[test]
    fn a_failure_reads_the_interface_language() {
        show_locale(Locale::Fr);
        let auth_fr = auth(&AuthFailure::SessionEnded);
        let local_fr = api(&ApiFailure::Local(LocalFailure::NotSignedIn));
        let weak_fr = weakness(PassphraseWeakness::TooShort);
        show_locale(Locale::En);
        assert!(
            auth_fr.starts_with("\u{c9}chec du d\u{e9}verrouillage"),
            "{auth_fr}"
        );
        assert_eq!(local_fr, "vous n'\u{ea}tes pas connect\u{e9}");
        assert!(weak_fr.starts_with("Choisissez"), "{weak_fr}");
        assert_eq!(
            auth(&AuthFailure::SessionEnded),
            "Unlock failed: the session ended"
        );
        assert!(auth(&AuthFailure::StaleReseal).contains("Try again"));
    }

    /// `CHROME-568`: the words of a wrong passphrase name the passphrase and
    /// no other cause, while a corrupt account keeps a refusal of its own.
    #[test]
    fn a_wrong_passphrase_names_the_passphrase_alone() {
        show_locale(Locale::En);
        let wrong = auth(&AuthFailure::BadPassphrase);
        assert_eq!(wrong, "Unlock failed: incorrect passphrase");
        assert!(!wrong.contains("corrupt"), "{wrong}");
        assert_ne!(auth(&AuthFailure::CorruptAccount), wrong);
    }

    /// `CHROME-569`: an unknown recovery word reads by its place, in each
    /// language.
    #[test]
    fn an_unknown_recovery_word_reads_by_its_place() {
        let refusal = AuthFailure::BadRecoveryWords(RecoveryWordsRefusal::UnknownWord(
            ambre_core::Ordinal::from_position(5),
        ));
        show_locale(Locale::Fr);
        let fr = auth(&refusal);
        show_locale(Locale::En);
        assert_eq!(
            auth(&refusal),
            "Recovery failed: word 6 is not one of the recovery words. Check its spelling."
        );
        assert!(fr.contains("le mot 6 "), "{fr}");
    }
}
