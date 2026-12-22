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
        LocalFailure::NotSignedIn => tr!("you are not signed in", "vous n'\u{ea}tes pas connect\u{e9}").to_owned(),
        LocalFailure::SessionLocked => tr!("the session is locked", "la session est verrouill\u{e9}e").to_owned(),
        LocalFailure::NoRelay => tr!("no relay is reachable from this session", "aucun relais n'est joignable depuis cette session").to_owned(),
        LocalFailure::DocumentNotOpen => tr!("the document is not open", "le document n'est pas ouvert").to_owned(),
        LocalFailure::NotOnRelay => tr!("the document is not on the relay yet", "le document n'est pas encore sur le relais").to_owned(),
        LocalFailure::OwnRowMissing => tr!("your member entry was not found", "votre entr\u{e9}e de membre est introuvable").to_owned(),
        LocalFailure::Malformed => tr!("the relay served a key that does not decode", "le relais a servi une cl\u{e9} illisible").to_owned(),
        LocalFailure::KeyOutOfReach => tr!("the bytes name a key this device does not hold", "les octets d\u{e9}signent une cl\u{e9} que cet appareil n'a pas").to_owned(),
        LocalFailure::Unanchored => tr!("the channel entry carries no anchor", "l'entr\u{e9}e du canal ne porte aucune ancre").to_owned(),
        LocalFailure::NoDigest => tr!("an entry of the log does not encode", "une entr\u{e9}e du journal ne s'encode pas").to_owned(),
        LocalFailure::TooManyMembers => tr!("a direct message holds too many members", "un message direct compte trop de membres").to_owned(),
        LocalFailure::MemberUnsigned => tr!("a member has no signing key", "un membre n'a pas de cl\u{e9} de signature").to_owned(),
        LocalFailure::NoPostQuantumKeys => tr!("this person cannot be added until they open Ambre again, which sets up their encryption keys", "cette personne ne peut pas \u{ea}tre ajout\u{e9}e avant d'avoir rouvert Ambre, ce qui installe ses cl\u{e9}s de chiffrement").to_owned(),
        LocalFailure::WrongDocument => tr!("the relay created another document", "le relais a cr\u{e9}\u{e9} un autre document").to_owned(),
        LocalFailure::BlobMismatch => tr!("the file is not the one its address names", "le fichier n'est pas celui que d\u{e9}signe son adresse").to_owned(),
        LocalFailure::NoMetaDocument => tr!("the channel names no meta document", "le canal ne d\u{e9}signe aucun document m\u{e9}ta").to_owned(),
        LocalFailure::EditPending => tr!("an edit still waits for the relay", "une modification attend encore le relais").to_owned(),
        LocalFailure::UserNotFound => tr!("no user has that email", "aucun utilisateur n'a cette adresse e-mail").to_owned(),
        LocalFailure::InviteeChanged => tr!("the invitee changed since you confirmed them", "la personne invit\u{e9}e a chang\u{e9} depuis votre confirmation").to_owned(),
        LocalFailure::MemberGone => tr!("the member is no longer in the document", "le membre n'est plus dans le document").to_owned(),
        LocalFailure::ChannelNotOpen => tr!("the channel is not open", "le canal n'est pas ouvert").to_owned(),
        LocalFailure::AlreadyMember => tr!("they are already a member of the channel", "cette personne est d\u{e9}j\u{e0} membre du canal").to_owned(),
        LocalFailure::NoticeFailed => tr!("the notice of the new member did not write", "l'avis du nouveau membre ne s'est pas \u{e9}crit").to_owned(),
        LocalFailure::NameRefused => tr!("the name could not be changed", "le nom n'a pas pu \u{ea}tre modifi\u{e9}").to_owned(),
        LocalFailure::LogUnsettled => tr!("the members of the channel are being checked", "les membres du canal sont en cours de v\u{e9}rification").to_owned(),
        LocalFailure::EditRefused => tr!("the relay refused an edit of this copy", "le relais a refus\u{e9} une modification de cette copie").to_owned(),
        LocalFailure::Crypto => tr!("a key operation failed", "une op\u{e9}ration de cl\u{e9} a \u{e9}chou\u{e9}").to_owned(),
        LocalFailure::Encode => tr!("the request did not encode", "la requ\u{ea}te ne s'est pas encod\u{e9}e").to_owned(),
        LocalFailure::UnexpectedAnswer => tr!("the relay answered something unexpected", "le relais a r\u{e9}pondu quelque chose d'inattendu").to_owned(),
        LocalFailure::LogDiverged => tr!("the relay served members that do not extend the ones you checked", "le relais a servi des membres qui ne prolongent pas ceux que vous avez v\u{e9}rifi\u{e9}s").to_owned(),
        LocalFailure::TooManyChannelDocuments => tr!("the channel holds more documents than one removal can cap", "le canal contient plus de documents qu'un retrait ne peut en couvrir").to_owned(),
        LocalFailure::ChannelDocumentHidden => tr!("the relay hid a document of the channel", "le relais a cach\u{e9} un document du canal").to_owned(),
        LocalFailure::PinMismatch(user) => trf!("the key of {user} is not the one you verified", "la cl\u{e9} de {user} n'est pas celle que vous avez v\u{e9}rifi\u{e9}e"),
        LocalFailure::KeyReplaced(user) => trf!("the relay served another key for {user} than the members signed", "le relais a servi pour {user} une autre cl\u{e9} que celle sign\u{e9}e par les membres"),
        LocalFailure::PictureUnreadable => tr!("the file is not a picture Ambre can read", "Ambre ne sait pas lire ce fichier comme une image").to_owned(),
        LocalFailure::PictureTooLarge => tr!("the picture stays too large once reduced", "l'image reste trop lourde une fois r\u{e9}duite").to_owned(),
        LocalFailure::ThreadsUnproven => tr!("a thread of the channel has no proof: confirm its erasure first", "un fil du canal n'a pas de preuve\u{a0}: confirmez d'abord son effacement").to_owned(),
    }
}

/// The words of a failed request to the relay.
#[must_use]
pub fn api(failure: &ApiFailure) -> String {
    match failure {
        ApiFailure::Relay {
            code: Some(code), ..
        } => trf!(
            "the relay refused the request ({code})",
            "le relais a refus\u{e9} la requ\u{ea}te ({code})"
        ),
        ApiFailure::Relay { status, code: None } => trf!(
            "the relay refused the request (HTTP {status})",
            "le relais a refus\u{e9} la requ\u{ea}te (HTTP {status})"
        ),
        ApiFailure::NoAnswer => {
            tr!("the relay did not answer", "le relais n'a pas r\u{e9}pondu").to_owned()
        }
        ApiFailure::Unreadable {
            cause: UnreadableCause::Malformed,
        } => tr!(
            "the relay's answer did not read",
            "la r\u{e9}ponse du relais est illisible"
        )
        .to_owned(),
        ApiFailure::Unreadable {
            cause: UnreadableCause::UnknownWord,
        } => tr!(
            "the relay is newer than this build",
            "le relais est plus r\u{e9}cent que cette version"
        )
        .to_owned(),
        ApiFailure::Local(cause) => local(cause),
    }
}

/// The words of a conversion that stopped. A converter's own refusal stays
/// in English, after its translated kind.
#[must_use]
pub fn stop(cause: &StopCause) -> String {
    match cause {
        StopCause::ConverterUnavailable => tr!(
            "the converter is not loaded",
            "le convertisseur n'est pas charg\u{e9}"
        )
        .to_owned(),
        StopCause::ConverterBusy => tr!(
            "the converter is still loading: try again in a moment",
            "le convertisseur est encore en chargement\u{a0}: r\u{e9}essayez dans un instant"
        )
        .to_owned(),
        StopCause::ConverterStopped => tr!(
            "the converter stopped",
            "le convertisseur s'est arr\u{ea}t\u{e9}"
        )
        .to_owned(),
        StopCause::ConverterAnswered => tr!(
            "the converter answered no file",
            "le convertisseur n'a rendu aucun fichier"
        )
        .to_owned(),
        StopCause::OtherFamily => tr!(
            "the converter loaded serves another format",
            "le convertisseur charg\u{e9} sert un autre format"
        )
        .to_owned(),
        StopCause::Misrouted => tr!(
            "this file is converted elsewhere",
            "ce fichier est converti ailleurs"
        )
        .to_owned(),
        StopCause::NotInBuild => tr!(
            "this build cannot write that format",
            "cette version ne peut pas \u{e9}crire ce format"
        )
        .to_owned(),
        StopCause::NotAvailable => tr!(
            "that format is not available yet",
            "ce format n'est pas encore disponible"
        )
        .to_owned(),
        StopCause::FontsLoading => tr!(
            "the fonts are still loading",
            "les polices sont encore en chargement"
        )
        .to_owned(),
        StopCause::NothingToConvert => tr!(
            "there is nothing to convert",
            "il n'y a rien \u{e0} convertir"
        )
        .to_owned(),
        StopCause::SourceGone => tr!(
            "what was to be converted no longer exists",
            "ce qui devait \u{ea}tre converti n'existe plus"
        )
        .to_owned(),
        StopCause::DocumentUnreadable => tr!(
            "the document could not be read",
            "le document n'a pas pu \u{ea}tre lu"
        )
        .to_owned(),
        StopCause::FormUnreadable => tr!(
            "the document did not encode for the converter",
            "le document ne s'est pas encod\u{e9} pour le convertisseur"
        )
        .to_owned(),
        StopCause::SealFailed => tr!(
            "the file could not be encrypted",
            "le fichier n'a pas pu \u{ea}tre chiffr\u{e9}"
        )
        .to_owned(),
        StopCause::PastBound => tr!(
            "the file passes a safety limit",
            "le fichier d\u{e9}passe une limite de s\u{e9}curit\u{e9}"
        )
        .to_owned(),
        StopCause::WriteRefused => tr!(
            "the document refused the import, and nothing of it was kept",
            "le document a refus\u{e9} l'import, et rien n'en a \u{e9}t\u{e9} gard\u{e9}"
        )
        .to_owned(),
        StopCause::ConverterRefused(refusal) => trf!(
            "the converter did not arrive: {refusal}",
            "le convertisseur n'est pas arriv\u{e9}\u{a0}: {refusal}"
        ),
        StopCause::FileRefused(refusal) => trf!(
            "the converter refused the file: {refusal}",
            "le convertisseur a refus\u{e9} le fichier\u{a0}: {refusal}"
        ),
        StopCause::UploadFailed(failure) => trf!(
            "a media upload failed: {}",
            "l'envoi d'un m\u{e9}dia a \u{e9}chou\u{e9}\u{a0}: {}",
            api(failure)
        ),
    }
}

/// The words of a document the schema gate refused.
#[must_use]
pub fn schema(refusal: &SchemaRefusal) -> String {
    match refusal {
        SchemaRefusal::DocumentTooNew { document, binary } => trf!(
            "this document was written by a newer client (schema {document}, this build reads {binary}); update to open it",
            "ce document a \u{e9}t\u{e9} \u{e9}crit par un client plus r\u{e9}cent (sch\u{e9}ma {document}, cette version lit {binary})\u{a0}; mettez \u{e0} jour pour l'ouvrir"
        ),
        SchemaRefusal::NoMigrationPath { from } => trf!(
            "no migration path from schema version {from}",
            "aucun chemin de migration depuis la version de sch\u{e9}ma {from}"
        ),
        SchemaRefusal::MigrationFailed { from, to } => trf!(
            "migrating schema {from} -> {to} failed",
            "la migration du sch\u{e9}ma {from} vers {to} a \u{e9}chou\u{e9}"
        ),
        SchemaRefusal::VersionUnreadable => tr!(
            "the schema version register holds a value this build cannot read",
            "le registre de version du sch\u{e9}ma contient une valeur que cette version ne lit pas"
        )
        .to_owned(),
        SchemaRefusal::PayloadRejected => tr!(
            "the snapshot was rejected by the CRDT engine",
            "l'instantan\u{e9} a \u{e9}t\u{e9} rejet\u{e9} par le moteur CRDT"
        )
        .to_owned(),
    }
}

/// The words a person reads for a passphrase under the strength floor: what
/// to change, and what resists a guess (`ZK-036`).
#[must_use]
pub fn weakness(weakness: PassphraseWeakness) -> &'static str {
    match weakness {
        PassphraseWeakness::CommonPassword => tr!(
            "Choose a stronger passphrase: it is a common password, which a guess tries first. Four or more random words resist one.",
            "Choisissez une phrase de passe plus solide\u{a0}: c'est un mot de passe courant, qu'une attaque essaie en premier. Quatre mots al\u{e9}atoires ou plus y r\u{e9}sistent."
        ),
        PassphraseWeakness::Repetition => tr!(
            "Choose a stronger passphrase: it repeats itself. Four or more random words resist one.",
            "Choisissez une phrase de passe plus solide\u{a0}: elle se r\u{e9}p\u{e8}te. Quatre mots al\u{e9}atoires ou plus y r\u{e9}sistent."
        ),
        PassphraseWeakness::Sequence => tr!(
            "Choose a stronger passphrase: it follows the alphabet, the digits or a keyboard row. Four or more random words resist one.",
            "Choisissez une phrase de passe plus solide\u{a0}: elle suit l'alphabet, les chiffres ou une rang\u{e9}e du clavier. Quatre mots al\u{e9}atoires ou plus y r\u{e9}sistent."
        ),
        PassphraseWeakness::TooShort => tr!(
            "Choose a stronger passphrase: it is too short to resist an offline guess. Four or more random words resist one.",
            "Choisissez une phrase de passe plus solide\u{a0}: elle est trop courte pour r\u{e9}sister \u{e0} une attaque hors ligne. Quatre mots al\u{e9}atoires ou plus y r\u{e9}sistent."
        ),
    }
}

/// The words of a sign-in, an unlock or a key setup that failed.
#[must_use]
pub fn auth(failure: &AuthFailure) -> String {
    match failure {
        // A wrong passphrase names the passphrase alone: a corrupt account
        // has a refusal of its own (`CHROME-568`).
        AuthFailure::BadPassphrase => tr!("Unlock failed: incorrect passphrase", "\u{c9}chec du d\u{e9}verrouillage\u{a0}: phrase de passe incorrecte").to_owned(),
        AuthFailure::CorruptAccount => tr!("Unlock failed: account data is corrupted", "\u{c9}chec du d\u{e9}verrouillage\u{a0}: les donn\u{e9}es du compte sont corrompues").to_owned(),
        AuthFailure::SessionEnded => tr!("Unlock failed: the session ended", "\u{c9}chec du d\u{e9}verrouillage\u{a0}: la session a pris fin").to_owned(),
        AuthFailure::SeedNotWrapped => tr!("Sign-in failed: the account key did not seal", "\u{c9}chec de la connexion\u{a0}: la cl\u{e9} du compte ne s'est pas scell\u{e9}e").to_owned(),
        AuthFailure::Api(failure) => trf!("Sign-in failed: {}", "\u{c9}chec de la connexion\u{a0}: {}", api(failure)),
        AuthFailure::WeakPassphrase(why) => weakness(*why).to_owned(),
        AuthFailure::BadRecoveryWords(refusal) => {
            // An unknown word is named by its place, never by its letters: a
            // screen reader speaks the line aloud (`CHROME-569`).
            let why = match refusal {
                RecoveryWordsRefusal::WrongWordCount => tr!("the recovery phrase holds 24 words.", "la phrase de r\u{e9}cup\u{e9}ration compte 24 mots.").to_owned(),
                RecoveryWordsRefusal::UnknownWord(place) => trf!("word {} is not one of the recovery words. Check its spelling.", "le mot {} ne fait pas partie des mots de r\u{e9}cup\u{e9}ration. V\u{e9}rifiez son orthographe.", place),
                RecoveryWordsRefusal::BadChecksum => tr!("the words do not match each other. Check each word and its order.", "les mots ne concordent pas entre eux. V\u{e9}rifiez chaque mot et leur ordre.").to_owned(),
            };
            trf!("Recovery failed: {why}", "\u{c9}chec de la r\u{e9}cup\u{e9}ration\u{a0}: {why}")
        }
        AuthFailure::ForeignRecoveryWords => tr!("Recovery failed: these recovery words belong to another account.", "\u{c9}chec de la r\u{e9}cup\u{e9}ration\u{a0}: ces mots de r\u{e9}cup\u{e9}ration appartiennent \u{e0} un autre compte.").to_owned(),
        AuthFailure::NoDevSignIn => tr!("Sign-in failed: this build holds no development sign-in.", "\u{c9}chec de la connexion\u{a0}: cette version ne contient aucune connexion de d\u{e9}veloppement.").to_owned(),
        AuthFailure::StaleReseal => tr!("Nothing changed: the account keys changed on another device while this ran. Try again.", "Rien n'a chang\u{e9}\u{a0}: les cl\u{e9}s du compte ont chang\u{e9} sur un autre appareil pendant l'op\u{e9}ration. R\u{e9}essayez.").to_owned(),
    }
}

/// The words of a document that could not open (`SYNC-173`).
#[must_use]
pub fn open(failure: &OpenFailure) -> String {
    match failure {
        OpenFailure::KeyNotReceived => tr!("the key of the document has not reached this device", "la cl\u{e9} du document n'est pas encore arriv\u{e9}e sur cet appareil").to_owned(),
        OpenFailure::Transient => tr!("the relay could not be reached; try again", "le relais est injoignable\u{a0}; r\u{e9}essayez").to_owned(),
        OpenFailure::Refused { code: Some(code) } => trf!("the relay refused the open ({code})", "le relais a refus\u{e9} l'ouverture ({code})"),
        OpenFailure::Refused { code: None } => tr!("the relay refused the open", "le relais a refus\u{e9} l'ouverture").to_owned(),
        OpenFailure::KeyUnsigned => tr!("the relay served a key no member signed; the relay may be compromised", "le relais a servi une cl\u{e9} qu'aucun membre n'a sign\u{e9}e\u{a0}; le relais est peut-\u{ea}tre compromis").to_owned(),
        OpenFailure::RootOutsideSpace => tr!("no member of the space created this channel", "aucun membre de l'espace n'a cr\u{e9}\u{e9} ce canal").to_owned(),
    }
}

/// The words of the terminal screen of a worker that cannot continue.
#[must_use]
pub fn fatal(cause: FatalCause) -> &'static str {
    match cause {
        FatalCause::DoorbellTaken => tr!(
            "the Logic thread could not start",
            "le fil logique n'a pas pu d\u{e9}marrer"
        ),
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
