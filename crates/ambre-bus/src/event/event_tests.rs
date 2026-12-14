use super::*;

/// `CHROME-136`: a wrong passphrase and each weakness refuse the
/// passphrase. No other failure does, so no toast doubles its face.
#[test]
fn only_a_wrong_or_weak_passphrase_refuses_the_passphrase() {
    use ambre_core::PassphraseWeakness as Weak;
    let refusing = [
        AuthFailure::BadPassphrase,
        AuthFailure::WeakPassphrase(Weak::CommonPassword),
        AuthFailure::WeakPassphrase(Weak::Repetition),
        AuthFailure::WeakPassphrase(Weak::Sequence),
        AuthFailure::WeakPassphrase(Weak::TooShort),
    ];
    assert!(
        refusing
            .iter()
            .all(|cause| cause.passphrase_verdict() == PassphraseVerdict::Refused)
    );
    let others = [
        AuthFailure::CorruptAccount,
        AuthFailure::SessionEnded,
        AuthFailure::SeedNotWrapped,
        AuthFailure::Api(ApiFailure::Local(ambre_core::LocalFailure::NoRelay)),
        AuthFailure::BadRecoveryWords(ambre_core::RecoveryWordsRefusal::BadChecksum),
        AuthFailure::ForeignRecoveryWords,
    ];
    assert!(
        others
            .iter()
            .all(|cause| cause.passphrase_verdict() == PassphraseVerdict::Other)
    );
}
