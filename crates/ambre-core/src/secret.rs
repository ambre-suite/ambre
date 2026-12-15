//! The one wrapper under every secret of the workspace, and the secret
//! newtypes that cross a thread.
//!
//! [`Secret`] carries the hygiene, and a domain newtype keeps the name and
//! the meaning: `pub struct DocumentKey(Arc<Secret<[u8; 32]>>)`. The wrapper
//! holds its value on the heap, so a move copies no byte of it. It wipes the
//! value when it drops, the heap buffer of a `String` or a `Vec` too. Its
//! `Debug` prints no byte and no length, and it has no `Display`.
//!
//! It derives no `Clone`, `Serialize`, `Deserialize`, `PartialEq`, `Hash` or
//! `Ord`. So a type that holds one cannot derive them either. Equality is
//! constant-time through [`subtle::ConstantTimeEq`]. A copy is the explicit
//! [`Secret::clone_secret`]. A type shared by several owners holds an
//! `Arc<Secret<T>>` and derives `Clone` on the `Arc`.
//!
//! [`Secret::expose`] is the one way to the value. The primitive gate refuses
//! a call of it, or of [`Secret::clone_secret`], outside `ambre-crypto` and
//! this module (`ARCH-045`). It refuses `zeroize` named anywhere outside this
//! module too (`ARCH-046`).
//!
//! The newtypes below live here, not in `ambre-crypto`. The bus, the
//! interface, the wire and the relay carry them, and none of these may depend
//! on `ambre-crypto`. Their serde form is written here by hand, for the same
//! reason. Each serde form is a door to the value, and `ARCH-047` names it.
//!
//! Three of them carry what a person types or reads, or a plaintext on its
//! way to a seal. They are one generic [`Confidential`] over a role marker,
//! and its one serde form serves each role that admits it by an
//! `impl WireConfidential` line. Five carry a bearer credential: a session
//! token, a presigned link, an OIDC code and state. The five are one generic
//! [`Credential`] over a role marker. Its one serde form serves each role
//! that admits it by an `impl WireCredential` line.
//!
//! A type that holds a [`Secret`] derives `Debug`, because the wrapper's own
//! form is redacted. It cannot derive `Clone`, `Serialize` or `PartialEq`:
//!
//! ```compile_fail
//! #[derive(Clone)]
//! struct Holder(ambre_core::Secret<[u8; 32]>);
//! ```
//!
//! ```compile_fail
//! #[derive(serde::Serialize)]
//! struct Holder(ambre_core::Secret<[u8; 32]>);
//! ```
//!
//! ```compile_fail
//! #[derive(PartialEq)]
//! struct Holder(ambre_core::Secret<[u8; 32]>);
//! ```
//!
//! The same derives compile on a holder of the bare array, so each refusal
//! above comes from the wrapper and from nothing else:
//!
//! ```
//! #[derive(Clone, Debug, PartialEq, serde::Serialize)]
//! struct Plain([u8; 32]);
//!
//! #[derive(Debug)]
//! struct Holder(ambre_core::Secret<[u8; 32]>);
//! ```

use std::fmt;
use std::marker::PhantomData;
use std::sync::Arc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use subtle::{Choice, ConstantTimeEq};
use zeroize::{Zeroize, ZeroizeOnDrop};

/// A secret value: on the heap, wiped on drop, redacted in `Debug`.
///
/// The value is read through [`Secret::expose`] alone, which the primitive
/// gate admits in `ambre-crypto` and in this module only (`ARCH-045`).
pub struct Secret<T: Zeroize>(Box<T>);

impl<T: Zeroize> Secret<T> {
    /// Moves `value` onto the heap, under the wrapper.
    ///
    /// The place `value` came from is the caller's, and this call does not
    /// wipe it. A value built in place goes through [`Secret::filled`].
    #[must_use]
    pub fn new(value: T) -> Self {
        Self(Box::new(value))
    }

    /// The value, for the one call that reads it.
    #[must_use]
    pub fn expose(&self) -> &T {
        &self.0
    }

    /// Wipes `value` now: a plaintext that no wrapper holds and that its
    /// owner drops, such as the bytes a refused parse hands back. Code
    /// outside this module wipes a value through this call alone
    /// (`ARCH-046`). A copy `value` left elsewhere is out of its reach.
    pub fn wipe(mut value: T) {
        value.zeroize();
    }
}

impl<T: Zeroize + Default> Secret<T> {
    /// A default value on the heap, then written in place by `fill`. No copy
    /// of the result stays on the stack.
    #[must_use]
    pub fn filled(fill: impl FnOnce(&mut T)) -> Self {
        let mut secret = Self::default();
        fill(&mut secret.0);
        secret
    }

    /// As [`Secret::filled`], for a `fill` that may fail. On a failure, the
    /// partial value is wiped as the wrapper drops.
    ///
    /// # Errors
    ///
    /// The error of `fill`, unchanged.
    pub fn try_filled<E>(fill: impl FnOnce(&mut T) -> Result<(), E>) -> Result<Self, E> {
        let mut secret = Self::default();
        fill(&mut secret.0)?;
        Ok(secret)
    }
}

impl<T: Zeroize + Clone> Secret<T> {
    /// An independent copy of the value, on a heap of its own. It is the one
    /// way to copy a secret, and the gate admits it where it admits
    /// [`Secret::expose`] (`ARCH-045`). A type with several owners shares an
    /// `Arc<Secret<T>>` instead. The copy passes through one stack temporary
    /// before it is boxed, and nothing wipes that temporary.
    #[must_use]
    pub fn clone_secret(&self) -> Self {
        Self::new(T::clone(&self.0))
    }
}

impl<T: Zeroize + Default> Default for Secret<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

impl<T: Zeroize> Drop for Secret<T> {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl<T: Zeroize> ZeroizeOnDrop for Secret<T> {}

impl<T: Zeroize> fmt::Debug for Secret<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret([REDACTED])")
    }
}

/// Equality in a time that depends on the length alone, never on where the
/// first difference sits.
impl<T: Zeroize + AsRef<[u8]>> ConstantTimeEq for Secret<T> {
    fn ct_eq(&self, other: &Self) -> Choice {
        self.0.as_ref().as_ref().ct_eq(other.0.as_ref().as_ref())
    }
}

/// The role of a [`Confidential`] value: what a person types or reads, or a
/// plaintext on its way to or from a seal. A role is an empty `enum`.
///
/// The trait is open, so the relay names a role of its own,
/// `Confidential<OidcSecret>`, which this crate cannot see. An open role
/// grants no read: the value stays behind [`Secret::expose`], which the gate
/// keeps to its three places (`ARCH-045`). The serde door is
/// [`WireConfidential`], and that trait is sealed.
pub trait ConfidentialKind: 'static {
    /// The value the role holds: a `String` or a `Vec<u8>`.
    type Inner: Zeroize;
    /// The name the debug form prints.
    const NAME: crate::StaticKey<crate::DebugNames>;
}

mod wire_confidential {
    /// Closes [`super::WireConfidential`] to the roles this module admits, so
    /// no crate downstream opens a serde door of its own (`ARCH-047`).
    pub trait Sealed {}
    impl Sealed for super::RecoveryWords {}
    impl Sealed for super::Plaintext {}
    impl Sealed for super::Passphrase {}
}

/// The serde door of `ARCH-047`: a role whose value crosses the client bus
/// as its bare text or bytes. Each role opts in by one `impl` line in this
/// module, which a review reads. A role without it has no serde form.
///
/// A role declared downstream, as the relay's is, cannot open the door:
///
/// ```compile_fail,E0277
/// use ambre_core::{ConfidentialKind, WireConfidential};
/// enum Mine {}
/// impl ConfidentialKind for Mine {
///     type Inner = String;
///     const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Mine");
/// }
/// impl WireConfidential for Mine {}
/// ```
pub trait WireConfidential: ConfidentialKind + wire_confidential::Sealed {}

/// One secret value of the role `K` that several owners share. The value
/// sits in one shared [`Secret`], so a clone copies the pointer, never the
/// value. The value is wiped when the last owner drops it. `Debug` prints
/// `K::NAME` and no byte of the value.
pub struct Confidential<K: ConfidentialKind> {
    secret: Arc<Secret<K::Inner>>,
    kind: PhantomData<fn() -> K>,
}

impl<K: ConfidentialKind> Confidential<K> {
    /// Wraps an owned value.
    #[must_use]
    pub fn new(value: K::Inner) -> Self {
        Self {
            secret: Arc::new(Secret::new(value)),
            kind: PhantomData,
        }
    }

    /// The wrapper, for the code the gate admits to read the value.
    #[must_use]
    pub fn secret(&self) -> &Secret<K::Inner> {
        &self.secret
    }
}

impl<K: ConfidentialKind> Clone for Confidential<K> {
    fn clone(&self) -> Self {
        Self {
            secret: Arc::clone(&self.secret),
            kind: PhantomData,
        }
    }
}

impl<K: ConfidentialKind> Default for Confidential<K>
where
    K::Inner: Default,
{
    fn default() -> Self {
        Self::new(K::Inner::default())
    }
}

impl<K: ConfidentialKind> fmt::Debug for Confidential<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        crate::debug_named::tuple(K::NAME, &self.secret, f)
    }
}

impl<K: ConfidentialKind<Inner = String>> From<String> for Confidential<K> {
    fn from(text: String) -> Self {
        Self::new(text)
    }
}

impl<K: ConfidentialKind<Inner = Vec<u8>>> From<Vec<u8>> for Confidential<K> {
    fn from(bytes: Vec<u8>) -> Self {
        Self::new(bytes)
    }
}

/// The one serde door of every confidential value that travels
/// (`ARCH-047`). The form is the inner value's own: a string for the text, a
/// sequence of bytes for the bytes.
impl<K: WireConfidential> Serialize for Confidential<K>
where
    K::Inner: Serialize,
{
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.secret.expose().serialize(serializer)
    }
}

impl<'de, K: WireConfidential> Deserialize<'de> for Confidential<K>
where
    K::Inner: Deserialize<'de>,
{
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Self::new(K::Inner::deserialize(deserializer)?))
    }
}

/// The role of the recovery words of a new account. They cross from the
/// Sync worker to the screen that shows them once.
/// `Confidential<RecoveryWords>`.
pub enum RecoveryWords {}

impl ConfidentialKind for RecoveryWords {
    type Inner = String;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("RecoveryWords");
}

impl WireConfidential for RecoveryWords {}

impl Confidential<RecoveryWords> {
    /// Lends the words to `show`, the one call that writes them on the setup
    /// screen, once (`ambre-spec-launcher.md`, `CHROME-099`). The words stay
    /// under the wrapper, which wipes them when the last copy drops. The
    /// primitive gate admits this name in that one file (`ARCH-049`).
    pub fn present_words<R>(&self, show: impl FnOnce(&str) -> R) -> R {
        show(self.secret.expose())
    }

    /// Whether `typed` spells the word at `place` of these words, letter case
    /// aside (`CHROME-555`). The check of a copy on paper reads the words the
    /// face holds, on the device. The letters compare in constant time.
    #[must_use]
    pub fn word_matches(
        &self,
        place: crate::Ordinal<RecoveryWordPlaces>,
        typed: &Confidential<RecoveryWords>,
    ) -> bool {
        let skip = usize::try_from(place.position()).unwrap_or(usize::MAX);
        let (Some(held), typed) = (
            self.secret.expose().split_whitespace().nth(skip),
            typed.secret.expose().trim(),
        ) else {
            return false;
        };
        held.len() == typed.len()
            && held
                .bytes()
                .zip(typed.bytes())
                .fold(0_u8, |gap, (a, b)| {
                    gap | (a.to_ascii_lowercase() ^ b.to_ascii_lowercase())
                })
                .ct_eq(&0)
                .into()
    }
}

/// The places of the 24 recovery words: `Ordinal<RecoveryWordPlaces>` names
/// one by the number a reader sees, from 1 to 24 (`CHROME-553`).
pub enum RecoveryWordPlaces {}

impl crate::OrdinalKind for RecoveryWordPlaces {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("RecoveryWordPlace");
}

/// The two places the check of a copy asks for, drawn at random among the 24
/// and in reading order (`CHROME-565`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WordCheck {
    /// The place read first.
    pub first: crate::Ordinal<RecoveryWordPlaces>,
    /// The place read second, past the first.
    pub second: crate::Ordinal<RecoveryWordPlaces>,
}

impl WordCheck {
    /// Two distinct places drawn from the entropy source: the first among
    /// the 24, the second among the 23 left. A failed source still yields two
    /// distinct places, the first two, and never panics.
    #[must_use]
    pub fn draw() -> Self {
        let mut bytes = [0_u8; 2];
        if getrandom::fill(&mut bytes).is_err() {
            bytes = [0, 0];
        }
        let [a, b] = bytes;
        let one = a % 24;
        let other = (one + 1 + b % 23) % 24;
        let place = |position: u8| crate::Ordinal::from_position(usize::from(position));
        Self {
            first: place(one.min(other)),
            second: place(one.max(other)),
        }
    }
}

/// The role of a plaintext on its way to or from a seal. It crosses the
/// interface, the Logic worker and the Sync worker. `Confidential<Plaintext>`.
///
/// A `Vec<u8>` would relay the same bytes, print them in a `Debug` line, and
/// leave its copy on the heap after the hop. The bytes are wiped when the last
/// copy drops, in a handler that only binds and drops it too.
pub enum Plaintext {}

impl ConfidentialKind for Plaintext {
    type Inner = Vec<u8>;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Plaintext");
}

impl WireConfidential for Plaintext {}

impl Confidential<Plaintext> {
    /// Lends the opened bytes to `read`, with no copy, for the code that
    /// reads them on the way to another form. The bytes stay under the
    /// wrapper, which wipes them when the last copy drops, on every path out
    /// of `read`. What `read` builds from them is its own.
    pub fn with_plaintext<R>(&self, read: impl FnOnce(&[u8]) -> R) -> R {
        read(self.secret.expose())
    }

    /// Moves the opened bytes out, with no copy, into a role that keeps them
    /// in the clear by design. A media file and a CRDT state are such roles.
    /// The receiver owns the bytes from here: it keeps them clear by
    /// its role, or it wipes them itself. The wrapper is left empty, so its
    /// own wipe finds nothing. A wrapper that another owner still shares
    /// hands out a copy instead, and that owner keeps and wipes the original.
    ///
    /// A text role has no such door:
    ///
    /// ```compile_fail,E0599
    /// use ambre_core::{Confidential, Passphrase};
    /// let typed = Confidential::<Passphrase>::new("pass".to_owned());
    /// let _ = typed.into_plaintext();
    /// ```
    #[must_use]
    pub fn into_plaintext(self) -> Vec<u8> {
        match Arc::try_unwrap(self.secret) {
            Ok(mut alone) => std::mem::take(&mut *alone.0),
            Err(shared) => shared.expose().clone(),
        }
    }
}

/// The role of the text a person types to derive a key: the account
/// passphrase, or the passphrase of one sealed `.ambre` file.
/// `Confidential<Passphrase>`.
///
/// It travels from the prompt that reads it to the worker that derives a key
/// from it, and no further. Along that path it is a type of its own, not a
/// `String` or a `&[u8]` beside a salt of the same shape.
pub enum Passphrase {}

impl ConfidentialKind for Passphrase {
    type Inner = String;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Passphrase");
}

impl WireConfidential for Passphrase {}

impl Confidential<Passphrase> {
    /// Lends the passphrase the Sync worker offered to `show`, the one call
    /// that writes it into the fields of the form shown
    /// (`ambre-spec-launcher.md`, `CHROME-594`). The text stays under the
    /// wrapper, which wipes it when the last copy drops. The primitive gate
    /// admits this name in that one file (`ARCH-049`).
    pub fn present_offer<R>(&self, show: impl FnOnce(&str) -> R) -> R {
        show(self.secret.expose())
    }

    /// Whether nothing was typed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.secret.expose().is_empty()
    }

    /// Whether `other` holds the same text, in constant time: the check a
    /// sealing prompt makes against its confirmation field.
    ///
    /// A passphrase and the recovery words never stand in for each other:
    ///
    /// ```compile_fail,E0308
    /// use ambre_core::{Confidential, Passphrase, RecoveryWords};
    /// let words = Confidential::<RecoveryWords>::new("words".to_owned());
    /// let typed: Confidential<Passphrase> = words;
    /// ```
    #[must_use]
    pub fn matches(&self, other: &Self) -> bool {
        self.secret.ct_eq(&other.secret).into()
    }
}

/// Why the client refuses a new passphrase: its strength falls under the
/// floor of an offline guess (`ambre-spec-zero-knowledge.md`, `ZK-036`).
///
/// The variant names the weakness that dominated the estimate, so the view
/// can tell the person what to change. It carries no figure: the estimate
/// itself stays in the Sync worker. The order of the variants is the order a
/// refusal prefers when the estimate met several.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum PassphraseWeakness {
    /// The passphrase is, or builds on, a password that every guess list
    /// tries first.
    CommonPassword,
    /// The passphrase repeats one part of itself.
    Repetition,
    /// The passphrase follows the alphabet, the digits or a keyboard row.
    Sequence,
    /// The passphrase holds too few words or characters for the floor.
    TooShort,
}

/// Why the client refuses the recovery words it was handed
/// (`ambre-spec-zero-knowledge.md`, `ZK-043`).
///
/// The refusal names the defect and nothing of the words. The client refuses
/// before it derives any key from them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum RecoveryWordsRefusal {
    /// The phrase does not hold exactly 24 words.
    WrongWordCount,
    /// The word at this place is not on the BIP39 English list. The place
    /// names no letter of the word (`CHROME-569`).
    UnknownWord(crate::Ordinal<RecoveryWordPlaces>),
    /// Every word is on the list, but the checksum the last word carries does
    /// not match the others.
    BadChecksum,
}

mod credential_kind {
    /// Closes [`super::CredentialKind`] to the roles this module declares, so
    /// no crate downstream builds a credential of its own, nor admits one to
    /// the wire.
    pub trait Sealed {}
    impl Sealed for super::AccessToken {}
    impl Sealed for super::RefreshToken {}
    impl Sealed for super::PresignedUrl {}
    impl Sealed for super::OidcCode {}
    impl Sealed for super::OidcState {}
    impl Sealed for super::CallAdmission {}
    impl Sealed for super::TurnPassword {}
    impl Sealed for super::ScrapeToken {}
}

/// The role of a bearer credential: a text that grants access to whoever
/// holds it. A role is an empty `enum`, and [`Credential`] holds the text.
pub trait CredentialKind: credential_kind::Sealed + 'static {
    /// The name the debug form prints.
    const NAME: crate::StaticKey<crate::DebugNames>;
}

/// The serde door of `ARCH-047`: a role whose credential travels as its bare
/// text. Each role opts in by one `impl` line in this module, which a review
/// reads. A role without it has no serde form at all.
pub trait WireCredential: CredentialKind {}

/// One bearer credential of the role `K`. The text sits in one shared
/// [`Secret`], so a clone copies the pointer, never the text. Equality is
/// constant-time, through [`Credential::matches`]. The serde form is the bare
/// text, as the wire carried it before the wrapper.
pub struct Credential<K: CredentialKind> {
    secret: Arc<Secret<String>>,
    kind: PhantomData<fn() -> K>,
}

impl<K: CredentialKind> Credential<K> {
    /// Wraps the credential text.
    #[must_use]
    pub fn new(text: String) -> Self {
        Self {
            secret: Arc::new(Secret::new(text)),
            kind: PhantomData,
        }
    }

    /// The wrapper, for the code the gate admits to read the text.
    #[must_use]
    pub fn secret(&self) -> &Secret<String> {
        &self.secret
    }

    /// Whether `other` holds the same text, in constant time.
    #[must_use]
    pub fn matches(&self, other: &Self) -> bool {
        self.secret.ct_eq(&other.secret).into()
    }
}

impl<K: CredentialKind> Clone for Credential<K> {
    fn clone(&self) -> Self {
        Self {
            secret: Arc::clone(&self.secret),
            kind: PhantomData,
        }
    }
}

impl<K: CredentialKind> fmt::Debug for Credential<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple(K::NAME.as_str()).field(&self.secret).finish()
    }
}

/// The one serde door of every credential that travels (`ARCH-047`).
impl<K: WireCredential> Serialize for Credential<K> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.secret.expose().as_str().serialize(serializer)
    }
}

impl<'de, K: WireCredential> Deserialize<'de> for Credential<K> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(Self::new(String::deserialize(deserializer)?))
    }
}

/// The role of an access token: the short-lived credential the relay mints,
/// which a request header and the first frame of the socket present
/// (`SRV-031`). `Credential<AccessToken>`.
pub enum AccessToken {}

impl CredentialKind for AccessToken {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("AccessToken");
}

impl WireCredential for AccessToken {}

impl Credential<AccessToken> {
    /// Hands the `Authorization` header value, `Bearer` and the token, to
    /// `read`, the one call that sets the header. The value is wiped once
    /// `read` returns. A refresh token has no such sink: the type refuses it
    /// here, and the primitive gate admits this name in the transport alone
    /// (`ARCH-049`).
    ///
    /// ```compile_fail,E0599
    /// use ambre_core::{Credential, RefreshToken};
    /// let refresh = Credential::<RefreshToken>::new("ref".to_owned());
    /// refresh.present_bearer(str::to_owned);
    /// ```
    ///
    /// An access token and a refresh token never stand in for each other:
    ///
    /// ```compile_fail,E0308
    /// use ambre_core::{AccessToken, Credential, RefreshToken};
    /// let refresh = Credential::<RefreshToken>::new("ref".to_owned());
    /// let access: Credential<AccessToken> = refresh;
    /// ```
    pub fn present_bearer<R>(&self, read: impl FnOnce(&str) -> R) -> R {
        const SCHEME: &str = "Bearer ";
        let token = self.secret.expose();
        let header = Secret::filled(|header: &mut String| {
            header.reserve_exact(SCHEME.len() + token.len());
            header.push_str(SCHEME);
            header.push_str(token);
        });
        read(header.expose())
    }
}

/// The role of a refresh token: the opaque credential `/auth/refresh` trades
/// for a new pair. `Credential<RefreshToken>`.
pub enum RefreshToken {}

impl CredentialKind for RefreshToken {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("RefreshToken");
}

impl WireCredential for RefreshToken {}

/// The role of a presigned object-store URL: it reads or writes one object
/// until it expires. `Credential<PresignedUrl>`.
pub enum PresignedUrl {}

impl CredentialKind for PresignedUrl {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("PresignedUrl");
}

impl WireCredential for PresignedUrl {}

impl Credential<PresignedUrl> {
    /// Lends the full URL to `send`, the one call that sends the request.
    /// Nothing of the text outlives the call but what `send` copies. The
    /// primitive gate admits this name in the transport alone (`ARCH-049`).
    pub fn present_link<R>(&self, send: impl FnOnce(&str) -> R) -> R {
        send(self.secret.expose())
    }

    /// The address without its query, which holds the signature. A log and
    /// an error show this part alone.
    #[must_use]
    pub fn object_address(&self) -> &str {
        let text = self.secret.expose();
        text.split_once('?')
            .map_or(text.as_str(), |(address, _)| address)
    }
}

/// The role of the authorization code an identity provider hands back to
/// the client. `Credential<OidcCode>`.
pub enum OidcCode {}

impl CredentialKind for OidcCode {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("OidcCode");
}

impl WireCredential for OidcCode {}

/// The role of the CSRF state that binds a sign-in callback to the sign-in
/// it began. `Credential<OidcState>`.
pub enum OidcState {}

impl CredentialKind for OidcState {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("OidcState");
}

impl WireCredential for OidcState {}

impl Credential<OidcState> {
    /// Lends the state to `store`, the one call that keeps it until the
    /// callback: the page's session storage. The primitive gate admits this
    /// name in that one file (`ARCH-049`).
    pub fn present_state<R>(&self, store: impl FnOnce(&str) -> R) -> R {
        store(self.secret.expose())
    }
}

/// The role of the token that admits one participant to the SFU for one call. The relay
/// signs it, and it expires within a minute. The client hands it to the SFU as the first
/// frame of the signalling socket (`ambre-spec-call-media.md` section 3).
/// `Credential<CallAdmission>`.
pub enum CallAdmission {}

impl CredentialKind for CallAdmission {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("CallAdmission");
}

impl WireCredential for CallAdmission {}

/// The role of the password of a TURN credential, which the SFU mints for one participant
/// and the TURN server checks (`CALL-014`). `Credential<TurnPassword>`.
pub enum TurnPassword {}

impl CredentialKind for TurnPassword {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("TurnPassword");
}

impl WireCredential for TurnPassword {}

/// The role of the token a scrape of the metrics presents, which the operator
/// sets for a listener off the loopback. `Credential<ScrapeToken>`. It never
/// travels in a frame of the workspace, so it has no serde form.
pub enum ScrapeToken {}

impl CredentialKind for ScrapeToken {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("ScrapeToken");
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "secret_tests.rs"]
mod tests;
