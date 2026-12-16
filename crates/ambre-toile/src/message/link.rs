//! The links on an element (`toile-links`).

use ambre_core::id::{Document, Element, Id};
use ambre_core::{DocType, Rule, Validated};
use serde::{Deserialize, Serialize};

/// Where a link on an element goes. Three navigations and no more: an address,
/// a place on this board, and another document. Anything else is a command, and
/// a command belongs to a menu (`toile-links` section 5).
///
/// The document arm carries its type beside its id, like an embed's does.
/// Without the type no route builds, and asking the server for it turns a
/// follow into a round trip that can fail.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinkTarget {
    /// A web address, opened by the shell in a sandboxed tab. The board never
    /// fetches it (`TOILE-110`).
    Url(ambre_core::LinkUrl),
    /// A frame on this board: the camera fits to it (`TOILE-113`).
    Frame(Id<Element>),
    /// Another Ambre document, opened by the shell (`TOILE-114`).
    Document {
        document_id: Id<Document>,
        doc_type: DocType,
    },
}

impl LinkTarget {
    /// Encode for the `"link"` register.
    pub fn to_bytes(&self) -> Vec<u8> {
        postcard::to_allocvec(self).unwrap_or_default()
    }

    /// Decode a `"link"` register. A malformed blob reads as no link rather
    /// than as a link nobody can follow.
    ///
    /// A peer writes the register, and only the local entry checks what it
    /// types. So a web address passes the rule of [`WebAddress`] here too, at
    /// the one read, and an address that fails it reads as no link. A
    /// `javascript:` or a `file:` address, or the scheme of an external
    /// handler, then never reaches the shell (`TOILE-308`).
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        match postcard::from_bytes(bytes).ok()? {
            Self::Url(url) => Validated::<WebAddress>::parse(url.as_str())
                .ok()
                .map(|address| Self::Url(link_url(address))),
            other => Some(other),
        }
    }
}

/// The rule of the address of a web page that an embed frames
/// (`toile-embeds`): an `https` address with a host. A
/// `Validated<WebAddress>` holds one, with its scheme written out.
///
/// The rule is the only way in, for a typed address and a stored one alike.
/// Deserialisation goes through it too. A peer's `javascript:` or `data:`
/// text therefore never becomes an address, and never reaches a frame
/// (`TOILE-088`, `TOILE-267`). A user typed the address, so `Debug` prints
/// its length alone.
///
/// **Only `https` survives.** A bare `example.com` reads as
/// `https://example.com`, and every explicit scheme other than `https` gets
/// a refusal, `http` included. Two reasons, and neither is taste.
///
/// * A `javascript:`, `data:` or `blob:` frame executes with the embedder's
///   own origin as its opener: the attack `TOILE-088` names.
/// * The browser blocks a plain-`http` frame inside a page served over TLS
///   as mixed content. Accepting one would put a box on the board that never
///   paints.
///
/// The rule parses by hand rather than through a URL crate. The board needs
/// the scheme and a non-empty host and nothing else. A conforming parser
/// would carry the IDNA tables into the wasm bundle for the rest. A parsed
/// address parses again to itself, so a stored address reads back as it was
/// written.
///
/// # Errors
///
/// * [`AddressError::Empty`] on an empty text.
/// * [`AddressError::NotHttps`] on any scheme other than `https`.
/// * [`AddressError::NoHost`] on a missing host, or a host holding a
///   character no host may carry.
pub enum WebAddress {}

impl Rule for WebAddress {
    type Error = AddressError;

    fn admit(text: String) -> Result<String, AddressError> {
        // A control character or a space inside an address is never legitimate.
        // It is a paste accident, or an attempt to hide a scheme from a naive
        // prefix test (`java\nscript:`). Strip the ends, and refuse the middle.
        let trimmed = text.trim_matches(|c: char| c.is_whitespace() || c.is_control());
        if trimmed.is_empty() {
            return Err(AddressError::Empty);
        }
        if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(AddressError::NoHost);
        }
        // A browser reads a backslash of an `https` address as a slash, so it
        // would end the authority where this rule does not. The site a choice
        // is kept under would then differ from the host the frame loads
        // (`TOILE-318`, audit `W443`). No real address holds one.
        if trimmed.contains('\\') {
            return Err(AddressError::NoHost);
        }

        let rest = match split_scheme(trimmed) {
            // An explicit scheme: `https` and nothing else.
            Some((scheme, rest)) => {
                if !scheme.eq_ignore_ascii_case("https") {
                    return Err(AddressError::NotHttps);
                }
                rest.strip_prefix("//").unwrap_or(rest)
            }
            // No scheme at all: the user typed a host, and https is what they get.
            None => trimmed,
        };

        // The authority ends at the first `/`, `?` or `#`; what is left must be
        // a host. A leading `@` would make the host the part after it
        // (userinfo), so an empty one there is as empty as no host at all.
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let host = authority.rsplit('@').next().unwrap_or_default();
        if host.is_empty() || host.starts_with(':') {
            return Err(AddressError::NoHost);
        }

        Ok(format!("https://{rest}"))
    }
}

/// Why a text is not an address a frame may load. One variant per message
/// the user reads, so the wording lives with the rule rather than at the
/// dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddressError {
    /// The text is empty.
    Empty,
    /// A scheme other than `https`. This is the security-bearing refusal: a
    /// `javascript:` or a `data:` address in a frame runs in the embedder's
    /// stead, which is exactly what `TOILE-088` forbids.
    NotHttps,
    /// `https://` with nothing after it, or a host carrying a character no host
    /// may hold.
    NoHost,
}

impl AddressError {
    /// What the dialog shows. Says what to do, not what went wrong.
    pub fn message(self) -> &'static str {
        match self {
            Self::Empty => ambre_commands::tr!("Type a web address", "Saisissez une adresse web"),
            Self::NotHttps => ambre_commands::tr!(
                "Only https addresses can be embedded",
                "Seules les adresses https peuvent \u{ea}tre int\u{e9}gr\u{e9}es"
            ),
            Self::NoHost => ambre_commands::tr!(
                "That address has no site in it",
                "Cette adresse ne contient aucun site"
            ),
        }
    }
}

impl std::fmt::Display for AddressError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

/// Split `s` at an explicit URL scheme, returning it and the remainder. `None`
/// when the text carries no scheme. A `host:port` deliberately carries none:
/// what follows its colon is a port rather than a path.
fn split_scheme(s: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = s.split_once(':')?;
    // RFC 3986: a scheme starts with a letter and holds letters, digits and
    // `+ - .`. A `host:8080` matches that shape too, so the digits after the
    // colon are what tells the two apart.
    let shaped = scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    let is_port = {
        let digits = rest.split(['/', '?', '#']).next().unwrap_or_default();
        !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
    };
    (shaped && !is_port).then_some((scheme, rest))
}

/// The link target of a web page, once its address passed the rule of a
/// [`WebAddress`].
#[must_use]
pub fn link_url(address: Validated<WebAddress>) -> ambre_core::LinkUrl {
    ambre_core::LinkUrl::new(address.into_string())
}
