use std::marker::PhantomData;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use subtle::ConstantTimeEq;
use zeroize::{Zeroize, ZeroizeOnDrop};

use super::{
    AccessToken, Confidential, ConfidentialKind, Credential, OidcCode, OidcState, Passphrase,
    Plaintext, PresignedUrl, RecoveryWords, RefreshToken, Secret, WireConfidential, WireCredential,
};

/// `CHROME-555`: a typed word matches the word at its place, letter case
/// and outer blanks aside, and no other word, place or prefix matches.
#[test]
fn a_typed_word_matches_the_word_at_its_place_alone() {
    let words = Confidential::<RecoveryWords>::new(
        "orbit maple velvet canyon tumble harbor lizard".to_owned(),
    );
    let typed = |text: &str| Confidential::<RecoveryWords>::new(text.to_owned());
    let at = |n: u32| crate::Ordinal::<super::RecoveryWordPlaces>::new(n).unwrap();
    assert!(words.word_matches(at(7), &typed("lizard")));
    assert!(words.word_matches(at(1), &typed(" Orbit ")));
    assert!(!words.word_matches(at(6), &typed("lizard")));
    assert!(!words.word_matches(at(7), &typed("lizar")));
    assert!(!words.word_matches(at(7), &typed("")));
    assert!(!words.word_matches(at(8), &typed("lizard")));
}

/// `CHROME-565`: a draw asks for two distinct places among the 24, in
/// reading order, and the draws cover more than one pair.
#[test]
fn a_check_draws_two_distinct_places_among_the_24() {
    let draws: Vec<super::WordCheck> = (0..200).map(|_| super::WordCheck::draw()).collect();
    for draw in &draws {
        assert!(draw.first < draw.second, "{draw:?}");
        assert!(draw.second.get() <= 24, "{draw:?}");
    }
    assert!(draws.iter().any(|draw| *draw != draws[0]), "one pair alone");
}

/// A value that counts the wipes it receives, so a test sees the drop
/// wipe it without reading freed memory.
#[derive(Default)]
struct Spy(Arc<AtomicU32>);

impl Zeroize for Spy {
    fn zeroize(&mut self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

/// Reads which traits `T` implements: the inherent constant applies when
/// the bound holds, the trait constant otherwise.
struct Probe<T>(PhantomData<T>);

trait Lacks {
    const DISPLAY: bool = false;
    const CLONE: bool = false;
    const SERIALIZE: bool = false;
    const PARTIAL_EQ: bool = false;
    const DEFAULT: bool = false;
}

impl<T> Lacks for Probe<T> {}

impl<T: std::fmt::Display> Probe<T> {
    const DISPLAY: bool = true;
}

impl<T: Clone> Probe<T> {
    const CLONE: bool = true;
}

impl<T: serde::Serialize> Probe<T> {
    const SERIALIZE: bool = true;
}

impl<T: PartialEq> Probe<T> {
    const PARTIAL_EQ: bool = true;
}

impl<T: Default> Probe<T> {
    const DEFAULT: bool = true;
}

type Key = Secret<[u8; 32]>;

#[test]
fn a_secret_prints_neither_its_bytes_nor_its_length() {
    let secret = Secret::new("abandon ability".to_owned());
    assert_eq!(format!("{secret:?}"), "Secret([REDACTED])");
    let words = Confidential::<RecoveryWords>::new("abandon ability".to_owned());
    assert_eq!(format!("{words:?}"), "RecoveryWords(Secret([REDACTED]))");
    let typed = Confidential::<Passphrase>::new("correct horse".to_owned());
    assert_eq!(format!("{typed:?}"), "Passphrase(Secret([REDACTED]))");
    let plain = Confidential::<Plaintext>::new(b"plain".to_vec());
    assert_eq!(format!("{plain:?}"), "Plaintext(Secret([REDACTED]))");
}

#[test]
fn a_secret_wipes_its_value_once_when_it_drops() {
    let wipes = Arc::new(AtomicU32::new(0));
    let secret = Secret::new(Spy(Arc::clone(&wipes)));
    assert_eq!(wipes.load(Ordering::Relaxed), 0);
    drop(secret);
    assert_eq!(wipes.load(Ordering::Relaxed), 1);
}

#[test]
fn a_shared_secret_wipes_when_its_last_owner_drops() {
    let wipes = Arc::new(AtomicU32::new(0));
    let first = Arc::new(Secret::new(Spy(Arc::clone(&wipes))));
    let second = Arc::clone(&first);
    drop(first);
    assert_eq!(wipes.load(Ordering::Relaxed), 0);
    drop(second);
    assert_eq!(wipes.load(Ordering::Relaxed), 1);
}

#[test]
fn a_failed_fill_wipes_the_partial_value() {
    let wipes = Arc::new(AtomicU32::new(0));
    let seen = Arc::clone(&wipes);
    let failed = Secret::<Spy>::try_filled(|spy| {
        spy.0 = seen;
        Err("refused")
    });
    assert!(failed.is_err());
    assert_eq!(wipes.load(Ordering::Relaxed), 1);
}

#[test]
fn a_secret_is_zeroize_on_drop() {
    fn wiped_on_drop<T: ZeroizeOnDrop>(_: &T) {}
    wiped_on_drop(&Key::default());
    wiped_on_drop(&Secret::new(String::new()));
}

#[test]
fn equality_is_constant_time_and_reads_every_byte() {
    let a = Key::new([7; 32]);
    let mut last = [7; 32];
    last[31] = 8;
    assert!(bool::from(a.ct_eq(&Key::new([7; 32]))));
    assert!(!bool::from(a.ct_eq(&Key::new(last))));
    let typed = Confidential::<Passphrase>::new("correct horse".to_owned());
    assert!(typed.matches(&Confidential::<Passphrase>::new("correct horse".to_owned())));
    assert!(!typed.matches(&Confidential::<Passphrase>::new("correct horsf".to_owned())));
    assert!(!typed.matches(&Confidential::<Passphrase>::new("correct".to_owned())));
}

#[test]
fn expose_reads_the_value_and_clone_secret_copies_it() {
    let secret = Secret::filled(|key: &mut [u8; 32]| key[0] = 9);
    assert_eq!(secret.expose()[0], 9);
    let copy = secret.clone_secret();
    drop(secret);
    assert_eq!(copy.expose()[0], 9);
}

#[test]
fn a_secret_has_no_display_clone_serialize_or_partial_eq() {
    // The probe answers true for a type that has each trait.
    assert_eq!(
        [
            Probe::<String>::DISPLAY,
            Probe::<String>::CLONE,
            Probe::<String>::SERIALIZE,
            Probe::<String>::PARTIAL_EQ,
        ],
        [true; 4]
    );
    assert_eq!(
        [
            Probe::<Secret<String>>::DISPLAY,
            Probe::<Secret<String>>::CLONE,
            Probe::<Secret<String>>::SERIALIZE,
            Probe::<Secret<String>>::PARTIAL_EQ,
        ],
        [false; 4]
    );
    assert_eq!(
        [
            Probe::<Confidential<Passphrase>>::DISPLAY,
            Probe::<Confidential<Passphrase>>::PARTIAL_EQ
        ],
        [false; 2]
    );
}

#[test]
fn a_secret_newtype_travels_as_its_text_or_its_bytes() {
    let words = Confidential::<RecoveryWords>::new("words".to_owned());
    let bytes = postcard::to_allocvec(&words).unwrap();
    assert_eq!(bytes, postcard::to_allocvec("words").unwrap());
    let back: Confidential<RecoveryWords> = postcard::from_bytes(&bytes).unwrap();
    assert_eq!(back.secret().expose(), "words");

    let typed = Confidential::<Passphrase>::new("correct horse".to_owned());
    let wire = serde_json::to_string(&typed).unwrap();
    assert_eq!(wire, "\"correct horse\"");
    let back: Confidential<Passphrase> = serde_json::from_str(&wire).unwrap();
    assert!(back.matches(&typed));

    let plain = Confidential::<Plaintext>::new(b"plain".to_vec());
    let bytes = postcard::to_allocvec(&plain).unwrap();
    assert_eq!(bytes, postcard::to_allocvec(b"plain".as_slice()).unwrap());
    let back: Confidential<Plaintext> = postcard::from_bytes(&bytes).unwrap();
    assert_eq!(back.into_plaintext(), b"plain");
}

#[test]
fn opened_bytes_are_lent_with_no_copy() {
    let plain = Confidential::<Plaintext>::new(b"plain".to_vec());
    let held = plain.secret().expose().as_ptr();
    let (lent, read) = plain.with_plaintext(|bytes| (bytes.as_ptr(), bytes.to_vec()));
    assert_eq!(lent, held);
    assert_eq!(read, b"plain");
}

#[test]
fn opened_bytes_move_out_with_no_copy() {
    let plain = Confidential::<Plaintext>::new(b"plain".to_vec());
    let held = plain.secret().expose().as_ptr();
    let moved = plain.into_plaintext();
    assert_eq!(moved.as_ptr(), held);
    assert_eq!(moved, b"plain");
}

#[test]
fn shared_opened_bytes_move_out_as_a_copy_and_stay_with_the_other_owner() {
    let plain = Confidential::<Plaintext>::new(b"plain".to_vec());
    let other = plain.clone();
    let held = other.secret().expose().as_ptr();
    let copy = plain.into_plaintext();
    assert_ne!(copy.as_ptr(), held);
    assert_eq!(copy, b"plain");
    assert_eq!(other.secret().expose().as_ptr(), held);
    assert_eq!(other.secret().expose(), b"plain");
}

/// A role of the tests: its value counts its wipes.
enum Counted {}

impl ConfidentialKind for Counted {
    type Inner = Spy;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Counted");
}

/// The wipe waits for the last owner of a confidential value, then runs
/// once: a clone shares the value and copies none of it.
#[test]
fn a_confidential_value_wipes_once_when_its_last_owner_drops() {
    let wipes = Arc::new(AtomicU32::new(0));
    let first = Confidential::<Counted>::new(Spy(Arc::clone(&wipes)));
    let second = first.clone();
    assert!(std::ptr::eq(first.secret(), second.secret()));
    drop(first);
    assert_eq!(wipes.load(Ordering::Relaxed), 0);
    drop(second);
    assert_eq!(wipes.load(Ordering::Relaxed), 1);
    assert_eq!(
        format!("{:?}", Confidential::<Counted>::new(Spy::default())),
        "Counted(Secret([REDACTED]))"
    );
}

/// The form each confidential value had on the wire before the generic:
/// the bare text through `as_str`, or the bare bytes through `as_slice`.
fn travels_as<K: WireConfidential, T: serde::Serialize + ?Sized>(value: K::Inner, before: &T)
where
    K::Inner: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
    Confidential<K>: serde::Serialize + serde::de::DeserializeOwned,
{
    let json = serde_json::to_string(before).unwrap();
    let bytes = postcard::to_allocvec(before).unwrap();
    let wrapped = Confidential::<K>::new(value);
    assert_eq!(serde_json::to_string(&wrapped).unwrap(), json);
    assert_eq!(postcard::to_allocvec(&wrapped).unwrap(), bytes);
    let back: Confidential<K> = serde_json::from_str(&json).unwrap();
    assert_eq!(back.secret().expose(), wrapped.secret().expose());
    let back: Confidential<K> = postcard::from_bytes(&bytes).unwrap();
    assert_eq!(back.secret().expose(), wrapped.secret().expose());
}

#[test]
fn a_confidential_value_travels_as_it_did_before_the_generic() {
    travels_as::<RecoveryWords, str>("abandon ability".to_owned(), "abandon ability");
    travels_as::<Passphrase, str>("correct horse".to_owned(), "correct horse");
    travels_as::<Plaintext, [u8]>(b"plain".to_vec(), b"plain".as_slice());
    let plain = Confidential::<Plaintext>::new(vec![1, 2]);
    assert_eq!(serde_json::to_string(&plain).unwrap(), "[1,2]");
}

#[test]
fn a_value_handed_to_wipe_is_wiped_once() {
    let wipes = Arc::new(AtomicU32::new(0));
    Secret::wipe(Spy(Arc::clone(&wipes)));
    assert_eq!(wipes.load(Ordering::Relaxed), 1);
}

/// The form each credential had on the wire before its wrapper: a
/// newtype over the bare text, as serde derived it.
#[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
struct Before(String);

/// One role's credential crosses JSON and postcard as the bare text of
/// [`Before`], and reads back from it.
fn round_trip<K: WireCredential>(text: &str) {
    let before = Before(text.to_owned());
    let json = serde_json::to_string(&before).unwrap();
    let bytes = postcard::to_allocvec(&before).unwrap();
    let value = Credential::<K>::new(text.to_owned());
    assert_eq!(serde_json::to_string(&value).unwrap(), json);
    assert_eq!(postcard::to_allocvec(&value).unwrap(), bytes);
    let back: Credential<K> = serde_json::from_str(&json).unwrap();
    assert!(back.matches(&value));
    let back: Credential<K> = postcard::from_bytes(&bytes).unwrap();
    assert_eq!(back.secret().expose(), text);
    assert_eq!(
        serde_json::from_str::<Before>(&serde_json::to_string(&back).unwrap()).unwrap(),
        before
    );
}

#[test]
fn a_credential_travels_as_the_text_it_had_before_its_wrapper() {
    let text = "https://store.test/o?sig=s3cr3t";
    round_trip::<AccessToken>(text);
    round_trip::<RefreshToken>(text);
    round_trip::<PresignedUrl>(text);
    round_trip::<OidcCode>(text);
    round_trip::<OidcState>(text);
}

#[test]
fn a_credential_prints_no_byte_and_compares_in_constant_time() {
    let url = Credential::<PresignedUrl>::new("https://store.test/o?sig=s3cr3t".to_owned());
    assert_eq!(format!("{url:?}"), "PresignedUrl(Secret([REDACTED]))");
    assert_eq!(url.object_address(), "https://store.test/o");
    assert_eq!(
        url.present_link(str::to_owned),
        "https://store.test/o?sig=s3cr3t"
    );
    let state = Credential::<OidcState>::new("st4te".to_owned());
    assert!(state.matches(&Credential::new("st4te".to_owned())));
    assert!(!state.matches(&Credential::new("st4tf".to_owned())));
    assert_eq!(state.present_state(str::to_owned), "st4te");
    assert_eq!(
        [
            Probe::<Credential<AccessToken>>::PARTIAL_EQ,
            Probe::<Credential<RefreshToken>>::PARTIAL_EQ,
            Probe::<Credential<PresignedUrl>>::PARTIAL_EQ,
            Probe::<Credential<OidcCode>>::PARTIAL_EQ,
            Probe::<Credential<OidcState>>::PARTIAL_EQ,
            Probe::<Credential<AccessToken>>::DISPLAY,
        ],
        [false; 6]
    );
}

/// A session token prints no byte, presents itself as a bearer header,
/// and travels as the bare string the relay exchanged before the fold
/// (`SYNC-061`).
#[test]
fn a_session_token_prints_nothing_and_travels_as_its_text() {
    let access = Credential::<AccessToken>::new("acc-s3cr3t".to_owned());
    assert_eq!(format!("{access:?}"), "AccessToken(Secret([REDACTED]))");
    assert_eq!(access.present_bearer(str::to_owned), "Bearer acc-s3cr3t");
    let wire = serde_json::to_string(&access).unwrap();
    assert_eq!(wire, "\"acc-s3cr3t\"");
    let back: Credential<AccessToken> = serde_json::from_str(&wire).unwrap();
    assert!(back.matches(&access));
    let refresh = Credential::<RefreshToken>::new("ref-s3cr3t".to_owned());
    assert_eq!(format!("{refresh:?}"), "RefreshToken(Secret([REDACTED]))");
    let wire = serde_json::to_string(&refresh).unwrap();
    assert_eq!(wire, "\"ref-s3cr3t\"");
    let back: Credential<RefreshToken> = serde_json::from_str(&wire).unwrap();
    assert!(back.matches(&refresh));
}

/// No credential has a `Default`, so no empty token can reach a header.
/// The bare `String` shows the probe reads the bound.
#[test]
fn a_session_token_has_no_default() {
    assert_eq!(
        [
            Probe::<Credential<AccessToken>>::DEFAULT,
            Probe::<Credential<RefreshToken>>::DEFAULT,
            Probe::<String>::DEFAULT,
        ],
        [false, false, true]
    );
}

/// A clone shares the wrapper: no copy of the text is made.
#[test]
fn a_cloned_access_token_is_the_same_wrapper() {
    let token = Credential::<AccessToken>::new("acc".to_owned());
    let copy = token.clone();
    assert!(std::ptr::eq(token.secret(), copy.secret()));
}
