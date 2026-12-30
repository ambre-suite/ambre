//! What a version of a document is made of (`ambre-spec-versions.md section 3`):
//! why it was marked, its name, and the point of the history it names.

use serde::{Deserialize, Serialize};

use crate::id::{self, Id, User};
use crate::{Authored, DisplayName, Instant, PayloadKind, Rule, Validated};

/// The longest name of a version, in characters (`ambre-spec-budgets.md
/// section 6`).
pub const DOC_VERSION_NAME_MAX_CHARS: usize = 80;

/// Why a version was marked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DocVersionKind {
    /// The first change after an hour with no version marked the state before
    /// it.
    Automatic,
    /// A member saved it.
    Saved,
    /// A restore marked the state it replaced.
    BeforeRestore,
}

impl DocVersionKind {
    /// The code the document stores.
    #[must_use]
    pub const fn code(self) -> i64 {
        match self {
            Self::Automatic => 0,
            Self::Saved => 1,
            Self::BeforeRestore => 2,
        }
    }

    /// The kind a stored code names, `None` for one this build does not know.
    #[must_use]
    pub const fn from_code(code: i64) -> Option<Self> {
        match code {
            0 => Some(Self::Automatic),
            1 => Some(Self::Saved),
            2 => Some(Self::BeforeRestore),
            _ => None,
        }
    }
}

/// A text refused as the name of a version: blank, or past
/// [`DOC_VERSION_NAME_MAX_CHARS`] characters once trimmed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the name of a version is blank or longer than {DOC_VERSION_NAME_MAX_CHARS} characters")]
pub struct InvalidDocVersionName;

/// The rule of the name a member gives a version. It is trimmed, never blank,
/// and at most [`DOC_VERSION_NAME_MAX_CHARS`] characters. `Debug` prints the
/// length alone, so a log carries none of the text.
pub enum DocVersionName {}

impl Rule for DocVersionName {
    type Error = InvalidDocVersionName;

    fn admit(text: String) -> Result<String, InvalidDocVersionName> {
        let trimmed = text.trim();
        if trimmed.is_empty() || trimmed.chars().count() > DOC_VERSION_NAME_MAX_CHARS {
            Err(InvalidDocVersionName)
        } else if trimmed.len() == text.len() {
            Ok(text)
        } else {
            Ok(trimmed.to_owned())
        }
    }
}

/// The version name `text` gives once trimmed and cut to fit, `None` when
/// only blanks remain. It serves a name a peer wrote, which no form checked.
#[must_use]
pub fn cut_doc_version_name_to_fit(text: &str) -> Option<Validated<DocVersionName>> {
    let cut: String = text
        .trim()
        .chars()
        .take(DOC_VERSION_NAME_MAX_CHARS)
        .collect();
    Validated::parse(cut).ok()
}

/// One version, as a reader lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocVersion {
    /// Its identity in the list.
    pub id: Id<id::DocVersion>,
    /// When it was marked, by the clock of its author.
    pub at: Instant<Authored>,
    /// Why it was marked.
    pub kind: DocVersionKind,
    /// The name a member gave it.
    pub name: Option<Validated<DocVersionName>>,
    /// The member whose session marked it, `None` when nothing resolves it.
    pub by: Option<Id<User>>,
    /// The name that member showed then, `None` with no member to bind it to.
    pub author: Option<Validated<DisplayName>>,
}

/// The role of the frontier a version names, in the encoding of the CRDT
/// engine. The threads that carry it link no engine. `Payload<FrontierBytes>`.
pub enum FrontierBytes {}

impl PayloadKind for FrontierBytes {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("FrontierBytes");
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "doc_version_tests.rs"]
mod tests;
