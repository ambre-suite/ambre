//! The avatar picture of the user, and the pictures of the users this one
//! shares a document with (`ambre-spec-profile.md section 3`).
//!
//! The picture is the one object the relay holds in the clear (`ZK-018`), so
//! it takes none of the seals of a document. Its own request helpers take a
//! [`ambre_core::AvatarJpeg`] and nothing else.

use super::*;
use crate::http::{AuthContext, HttpError, Transport};
use ambre_core::id::Avatar;
use serde::{Deserialize, Serialize};

/// The size of the picture a link is asked for.
#[derive(Serialize)]
struct LinkRequest {
    #[serde(rename = "size_bytes")]
    size: ambre_core::Count<ambre_core::Octets>,
}

/// An upload link and the id it names.
#[derive(Deserialize)]
struct LinkResponse {
    upload_url: ambre_core::Credential<ambre_core::PresignedUrl>,
    #[serde(with = "ambre_core::serde_id::text")]
    avatar: Id<Avatar>,
}

/// The picture a confirmation names.
#[derive(Serialize)]
struct ConfirmRequest {
    #[serde(with = "ambre_core::serde_id::text")]
    avatar: Id<Avatar>,
}

/// The id of a user's picture and a link to read it.
#[derive(Deserialize)]
struct ReadResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    avatar: Id<Avatar>,
    download_url: ambre_core::Credential<ambre_core::PresignedUrl>,
}

/// Asks a link, puts `picture` through it, and confirms it (`PROFILE-003`).
/// Answers the id the account now shows: the one the link named, which the
/// confirmation points the account at. A picture the relay refuses leaves the
/// previous one (`PROFILE-005`).
pub(crate) async fn set_avatar_via(
    transport: &impl Transport,
    api: &http::Url<http::ApiRoot>,
    auth: &AuthContext,
    picture: ambre_core::Payload<ambre_core::AvatarJpeg>,
) -> Result<Id<Avatar>, HttpError> {
    let link: LinkResponse = http::post_json_auth_via(
        transport,
        &api.route("/profile/avatar/upload-url"),
        &LinkRequest {
            size: picture.len(),
        },
        auth,
    )
    .await?;
    http::put_avatar_via(transport, &link.upload_url, picture).await?;
    http::send_json_auth_via(
        transport,
        http::Method::Post,
        &api.route("/profile/avatar"),
        &ConfirmRequest {
            avatar: link.avatar,
        },
        auth,
    )
    .await?;
    Ok(link.avatar)
}

/// Removes the picture: the account shows its initials again
/// (`PROFILE-006`).
pub(crate) async fn remove_avatar_via(
    transport: &impl Transport,
    api: &http::Url<http::ApiRoot>,
    auth: &AuthContext,
) -> Result<(), HttpError> {
    http::delete_auth_via(transport, &api.route("/profile/avatar"), auth).await
}

/// The picture of `user`, or `None` when the relay serves none: no picture,
/// or no document shared with it (`PROFILE-009`).
pub(crate) async fn fetch_avatar_via(
    transport: &impl Transport,
    api: &http::Url<http::ApiRoot>,
    auth: &AuthContext,
    user: Id<User>,
) -> Result<Option<ambre_bus::FetchedAvatar>, HttpError> {
    let read: Option<ReadResponse> =
        http::get_json_opt_via(transport, &api.route(format!("/users/{user}/avatar")), auth)
            .await?;
    let Some(read) = read else {
        return Ok(None);
    };
    let bytes = http::fetch_avatar_via(transport, &read.download_url).await?;
    Ok(Some(ambre_bus::FetchedAvatar {
        avatar: read.avatar,
        bytes,
    }))
}

/// One avatar request of the Logic thread.
pub(crate) enum AvatarAsk {
    /// Make the picture of this file the avatar of the user.
    Set(ambre_core::Payload<ambre_core::PictureFile>),
    /// Show the initials of the user again.
    Remove,
    /// Fetch the picture of this user.
    Fetch(Id<User>),
}

impl SyncState {
    /// Answers one avatar request: `AvatarSet` for a set or a removal,
    /// `AvatarFetched` for a fetch. A set crops, scales and encodes the file
    /// first (`PROFILE-012`). The three share one task, so the worker carries
    /// one spawn for them.
    pub(crate) fn handle_avatar(&self, id: Seq<Request>, ask: AvatarAsk) {
        let api = http::Url::<http::ApiRoot>::of(self.url_scheme, &self.api_base);
        let auth = self.auth_context();
        let logic_tx = self.logic_tx.clone();
        crate::spawn(async move {
            let transport = &http::Fetch;
            let (request, answer) =
                match ask {
                    AvatarAsk::Set(file) => (
                        ApiRequest::SetAvatar,
                        match crate::avatar_picture::encode_avatar(&file).await {
                            Ok(picture) => set_avatar_via(transport, &api, &auth, picture)
                                .await
                                .map(|avatar| RestEvent::AvatarSet {
                                    avatar: Some(avatar),
                                }),
                            Err(cause) => Err(HttpError::Local(cause)),
                        },
                    ),
                    AvatarAsk::Remove => (
                        ApiRequest::SetAvatar,
                        remove_avatar_via(transport, &api, &auth)
                            .await
                            .map(|()| RestEvent::AvatarSet { avatar: None }),
                    ),
                    AvatarAsk::Fetch(user_id) => (
                        ApiRequest::FetchAvatar,
                        fetch_avatar_via(transport, &api, &auth, user_id)
                            .await
                            .map(|picture| RestEvent::AvatarFetched { user_id, picture }),
                    ),
                };
            answer_avatar(&logic_tx, id, request, answer);
        });
    }
}

/// Answers the caller of an avatar request: the event, or the failure.
fn answer_avatar(
    logic_tx: &LogicSink,
    id: Seq<Request>,
    request: ApiRequest,
    answer: Result<RestEvent, HttpError>,
) {
    let event = match answer {
        Ok(evt) => LogicEvent::Rest { id: Some(id), evt },
        Err(error) => {
            crate::log::warning!("Sync: {} {id} failed: {error}", request.as_str());
            LogicEvent::ApiError {
                id: Some(id),
                request,
                failure: error.failure(),
            }
        }
    };
    let _ = logic_tx.send(event);
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "avatar_tests.rs"]
mod tests;
