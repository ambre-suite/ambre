//! The host a link opens, and the check of a link whose text names another
//! (`MURMURE-898`, audit `W475`).
//!
//! A link carries a text and a target, and a member writes both. A text that
//! reads `https://bank.example` over a target on another host passes for the
//! bank. So a click on such a link asks first, and names the host it opens.
//! A link whose text reads as no address, or as the address of its own host,
//! opens at once.

use ambre_core::{LinkUrl, Redacted};

/// A link whose text names another host than its target: what the question
/// before it opens shows. `Debug` prints neither host: a member wrote both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkCheck {
    /// The target, which opens once the user confirms.
    pub address: LinkUrl,
    /// The host the target opens.
    pub opens: Redacted<String>,
    /// The host the text of the link reads as.
    pub reads: Redacted<String>,
}

/// The question a click on the link of `address`, shown as `text`, asks
/// first. `None` for a text that reads as no address, or as an address of
/// the host of `address`: that link opens at once.
pub fn check(text: &str, address: &LinkUrl) -> Option<LinkCheck> {
    let reads = read_host(text)?;
    let opens = host_of(address.as_str())?;
    (reads != opens).then(|| LinkCheck {
        address: address.clone(),
        opens: Redacted::new(opens),
        reads: Redacted::new(reads),
    })
}

/// The host of a web address, lowercased, with no user, port or final dot.
/// `None` for an address with no `http` or `https` scheme.
pub fn host_of(address: &str) -> Option<String> {
    let rest = strip_scheme(address.trim())?;
    host_in(rest)
}

/// The host `text` reads as, when the whole text is an address. A web
/// address with its scheme is one. So is a name of dotted labels whose last
/// label is alphabetic, with a path after it or none.
fn read_host(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.chars().any(char::is_whitespace) {
        return None;
    }
    if let Some(rest) = strip_scheme(text) {
        return host_in(rest);
    }
    let host = host_in(text)?;
    let labels: Vec<&str> = host.split('.').collect();
    let named = labels.len() >= 2
        && labels.iter().all(|label| {
            !label.is_empty() && label.chars().all(|c| c.is_alphanumeric() || c == '-')
        })
        && labels
            .last()
            .is_some_and(|last| last.chars().count() >= 2 && last.chars().all(char::is_alphabetic));
    named.then_some(host)
}

/// `address` past an `http` or `https` scheme, in any letter case.
fn strip_scheme(address: &str) -> Option<&str> {
    ["https://", "http://"].iter().find_map(|scheme| {
        address
            .get(..scheme.len())
            .filter(|head| head.eq_ignore_ascii_case(scheme))
            .map(|_| &address[scheme.len()..])
    })
}

/// The host at the head of `rest`, the address past its scheme.
fn host_in(rest: &str) -> Option<String> {
    let authority = rest.split(['/', '?', '#', '\\']).next().unwrap_or_default();
    // A user before `@` names no host: `bank.example@other.example` opens
    // `other.example`.
    let hostport = authority.rsplit('@').next().unwrap_or_default();
    let host = if let Some(bracketed) = hostport.strip_prefix('[') {
        bracketed.split(']').next().unwrap_or_default()
    } else {
        hostport.split(':').next().unwrap_or_default()
    };
    let host = host.trim_end_matches('.').to_lowercase();
    (!host.is_empty()).then_some(host)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "links_tests.rs"]
mod tests;
