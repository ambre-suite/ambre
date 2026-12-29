//! The REST calls the Sync worker makes on the Logic thread's behalf, as a
//! failure or an answer names them.

use super::*;
use std::fmt;

/// The request an [`LogicEvent::ApiError`] or a [`crate::UiEvent::ApiError`]
/// reports the failure of. A closed set, so a consumer matches the request
/// and never its spelling. [`fmt::Display`] writes the name a log reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ApiRequest {
    /// Creating a space.
    CreateSpace,
    /// Adding a category to a space.
    AddCategory,
    /// Creating a public channel.
    CreatePublicChannel,
    /// Creating a private channel.
    CreatePrivateChannel,
    /// Renaming a channel.
    NameChannel,
    /// Giving a channel its topic and its category.
    PlaceChannel,
    /// Marking every channel read.
    MarkAllRead,
    /// Inviting a member to a document.
    InviteToDocument,
    /// Revoking a member of a document.
    RevokeFromDocument,
    /// Leaving a document.
    LeaveDocument,
    /// Changing the role of a member of a document.
    UpdateDocumentMemberRole,
    /// Fetching the keys of the user an invitation names.
    FetchInviteeKey,
    /// Fetching the keys of a member.
    FetchMemberKey,
    /// Listing the user's documents.
    ListDocuments,
    /// Listing the members of a document.
    ListDocumentMembers,
    /// Uploading a media blob.
    UploadMedia,
    /// Downloading a media blob.
    DownloadMedia,
    /// Erasing a media blob.
    EraseMedia,
    /// Setting or removing the avatar picture of the user.
    SetAvatar,
    /// Fetching the avatar picture of a user.
    FetchAvatar,
    /// The socket, for a refusal it carried.
    Websocket,
    /// A request of the service plane.
    Rest,
}

impl ApiRequest {
    /// The name a log and a toast read.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CreateSpace => "CreateSpace",
            Self::AddCategory => "AddCategory",
            Self::CreatePublicChannel => "CreatePublicChannel",
            Self::CreatePrivateChannel => "CreatePrivateChannel",
            Self::NameChannel => "NameChannel",
            Self::PlaceChannel => "PlaceChannel",
            Self::MarkAllRead => "MarkAllRead",
            Self::InviteToDocument => "InviteToDocument",
            Self::RevokeFromDocument => "RevokeFromDocument",
            Self::LeaveDocument => "LeaveDocument",
            Self::UpdateDocumentMemberRole => "UpdateDocumentMemberRole",
            Self::FetchInviteeKey => "FetchInviteeKey",
            Self::FetchMemberKey => "FetchMemberKey",
            Self::ListDocuments => "ListDocuments",
            Self::ListDocumentMembers => "ListDocumentMembers",
            Self::UploadMedia => "UploadMedia",
            Self::DownloadMedia => "DownloadMedia",
            Self::EraseMedia => "EraseMedia",
            Self::SetAvatar => "SetAvatar",
            Self::FetchAvatar => "FetchAvatar",
            Self::Websocket => "websocket",
            Self::Rest => "rest",
        }
    }
}

impl fmt::Display for ApiRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
