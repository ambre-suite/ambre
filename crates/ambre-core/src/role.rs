//! Role enumeration for document, channel, and organization memberships.
//!
//! Defines the allowed values for the `role` field in `document_members`,
//! `channel_members`, and `organization_members` tables.
//!
//! The variants are serialized as lowercase strings (for example, `"owner"`, `"editor"`)
//! for JSON REST APIs and as `u8` discriminants for binary serialization (postcard).

use crate::error::RoleError;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// All possible roles across Ambre.
///
/// The discriminant values are stable across serialization.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Owner of a document, channel, or organization.
    /// Full permissions, can delete, invite, revoke, and change roles.
    Owner = 0,
    /// Editor of a document (write access).
    Editor = 1,
    /// Viewer of a document (read-only access).
    Viewer = 2,
    /// Administrator of a channel or organization.
    /// Can manage members but cannot delete the entity.
    Admin = 3,
    /// Member of a channel or organization (basic participation).
    Member = 4,
}

impl Role {
    /// Converts a `u8` to a `Role`, returning `None` if the value is invalid.
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Owner),
            1 => Some(Self::Editor),
            2 => Some(Self::Viewer),
            3 => Some(Self::Admin),
            4 => Some(Self::Member),
            _ => None,
        }
    }

    /// Returns the `u8` discriminant of this role.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Returns the lowercase string representation used in JSON APIs and SQL CHECK constraints.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Editor => "editor",
            Self::Viewer => "viewer",
            Self::Admin => "admin",
            Self::Member => "member",
        }
    }

    /// Returns `true` if this role is allowed for documents.
    pub const fn is_valid_for_document(self) -> bool {
        matches!(self, Self::Owner | Self::Editor | Self::Viewer)
    }

    /// Returns `true` if this role may write to a document.
    ///
    /// `Viewer` is a legitimate document role but read-only, and the channel /
    /// organization roles carry no document write access at all. The client uses
    /// this to gate its own UI (`architecture`); the server checks
    /// write access independently and remains the authority.
    pub const fn can_write_document(self) -> bool {
        matches!(self, Self::Owner | Self::Editor)
    }

    /// Returns `true` if this role is allowed for channels.
    pub const fn is_valid_for_channel(self) -> bool {
        matches!(self, Self::Owner | Self::Admin | Self::Member)
    }

    /// Returns `true` if this role is allowed for organizations.
    pub const fn is_valid_for_organization(self) -> bool {
        matches!(self, Self::Owner | Self::Admin | Self::Member)
    }

    /// This role's place in the grant order of a document, `None` for a role
    /// no document holds. A role that has no rank can never be granted.
    pub const fn document_rank(self) -> Option<DocumentRank> {
        match self {
            Self::Owner => Some(DocumentRank::Owner),
            Self::Editor => Some(DocumentRank::Editor),
            Self::Viewer => Some(DocumentRank::Viewer),
            Self::Admin | Self::Member => None,
        }
    }

    /// This role's place in the grant order of an organization, `None` for a
    /// role no organization holds.
    pub const fn organization_rank(self) -> Option<OrganizationRank> {
        match self {
            Self::Owner => Some(OrganizationRank::Owner),
            Self::Admin => Some(OrganizationRank::Admin),
            Self::Member => Some(OrganizationRank::Member),
            Self::Editor | Self::Viewer => None,
        }
    }

    /// Returns the default role for a new document member (viewer).
    pub const fn default_document() -> Self {
        Self::Viewer
    }

    /// Returns the default role for a new channel member (member).
    pub const fn default_channel() -> Self {
        Self::Member
    }

    /// Returns the default role for a new organization member (member).
    pub const fn default_organization() -> Self {
        Self::Member
    }
}

/// Where a role sits in the grant order of a document: a higher rank grants
/// more. A member grants a role at or below their own rank, and touches no
/// member above it.
///
/// Each scope has its own rank type, so a document rank compared with an
/// organization rank does not compile. Only [`Role::document_rank`] builds
/// one, so a rank always comes from a role a document holds.
///
/// ```compile_fail
/// use ambre_core::Role;
/// let _ = Role::Owner.document_rank() > Role::Owner.organization_rank();
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DocumentRank {
    /// A viewer, who reads.
    Viewer,
    /// An editor, who writes and invites.
    Editor,
    /// The owner.
    Owner,
}

/// Where a role sits in the grant order of an organization, with the order
/// and the grant rule of [`DocumentRank`]. Only [`Role::organization_rank`]
/// builds one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OrganizationRank {
    /// A member, the base role.
    Member,
    /// An admin, who manages members.
    Admin,
    /// The owner.
    Owner,
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl std::convert::TryFrom<u8> for Role {
    type Error = RoleError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::from_u8(value).ok_or(RoleError::InvalidDiscriminant(value))
    }
}

/// Parses an owned role word, as a database row or a request body holds it.
impl TryFrom<String> for Role {
    type Error = RoleError;

    fn try_from(word: String) -> Result<Self, Self::Error> {
        word.parse()
    }
}

/// Parses a role from its lowercase word, exactly as `as_str` writes it.
///
/// The match is strict: `"OWNER"` or `" owner"` is refused, so a database row
/// or a request body holds one spelling. Returns `RoleError::InvalidString`
/// for any other string.
impl FromStr for Role {
    type Err = RoleError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "owner" => Ok(Self::Owner),
            "editor" => Ok(Self::Editor),
            "viewer" => Ok(Self::Viewer),
            "admin" => Ok(Self::Admin),
            "member" => Ok(Self::Member),
            _ => Err(RoleError::InvalidString(s.to_string())),
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "role_tests.rs"]
mod tests;
