//! The target of a link, as a document stores it.

use crate::Redacted;
use serde::{Deserialize, Serialize};

/// The target of a link as a document stores it: a web or a mail address,
/// or any other text a peer wrote. Nothing checks a target when a peer
/// writes it, so it is untrusted. Each application checks it by its own
/// rule before the host opens it. A distinct type keeps it apart from the
/// text the link covers. A peer typed the target, so `Debug` prints its
/// length alone, and a log carries none of it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LinkUrl(Redacted<String>);

impl LinkUrl {
    /// The target spelled as `text`.
    pub fn new(text: String) -> Self {
        Self(Redacted::new(text))
    }

    /// The target's text, for the check that rules on it and the call that
    /// opens it.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// The size of the target, in UTF-8 bytes, for the cap a writer holds
    /// it to.
    #[must_use]
    pub fn size(&self) -> crate::Count<crate::Octets> {
        crate::Count::of(self.0.as_str().len())
    }
}

impl From<&str> for LinkUrl {
    fn from(text: &str) -> Self {
        Self(Redacted::new(text.to_owned()))
    }
}

impl From<String> for LinkUrl {
    fn from(text: String) -> Self {
        Self(Redacted::new(text))
    }
}

impl std::fmt::Display for LinkUrl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0.as_str())
    }
}

/// Whether `text` is a web address a tab may open: `http` or `https`, with a
/// host, and no blank or control character anywhere in it. The host opens
/// nothing else. An application that draws a link reads the same rule, so
/// what reads as a link is what the host opens (`UI-THREAD-017`).
#[must_use]
pub fn is_web_address(text: &str) -> bool {
    let rest = ["https://", "http://"].iter().find_map(|scheme| {
        let (head, rest) = text.split_at_checked(scheme.len())?;
        head.eq_ignore_ascii_case(scheme).then_some(rest)
    });
    rest.is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/'))
        && !text.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "link_tests.rs"]
mod tests;
