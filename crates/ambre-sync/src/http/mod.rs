use std::cell::RefCell;
use std::marker::PhantomData;
use std::rc::Rc;

use ambre_core::id::{Channel, Document, Id, Lease, Message, Meta, Segment, Snapshot, Space, User};
/// The two session tokens, each wiped on drop and redacted in `Debug`
/// (`SYNC-100`, `SYNC-061`). Their roles keep them apart: only the access
/// token presents itself as a bearer.
pub(crate) use ambre_core::{AccessToken, Credential, RefreshToken};
use ambre_core::{
    ApiFailure, FixedRole, HttpStatus, LocalFailure, Payload, RefusalCode, Relay, Seq,
    UnreadableCause,
};
use ambre_core::{Ms, Sec, TimeSpan};
pub(crate) use ambre_protocol::snapshot_confirm::SignedConfirmation;
use serde::{Deserialize, Serialize};

pub(crate) use failure::{Failed, HttpError, Reported, is_capped};
#[cfg(test)]
use request::fetch_bytes_via;
#[cfg(test)]
pub(crate) use request::{decode_links, put_sealed_via};
pub(crate) use request::{
    delete_auth, delete_auth_via, delete_json_auth, delete_status_auth, download_snapshot,
    encode_link, fetch_avatar_via, fetch_bytes, get_json, get_json_auth, get_json_auth_via,
    get_json_bearer_via, get_json_opt_auth, get_json_opt_via, get_wire_auth_via, patch_json_auth,
    post_json, post_json_auth, post_json_auth_ok, post_json_auth_via, post_json_via,
    put_avatar_via, put_checked_via, put_json_auth, put_sealed, send_json_auth_read_via,
    send_json_auth_via, try_fetch_key_links, try_fetch_key_links_via,
};
use request::{exchange, expect_ok};
pub(crate) use session::{AuthContext, redeem_via};
#[cfg(test)]
use transport::REQUEST_TIMEOUT;
#[cfg(target_arch = "wasm32")]
pub use transport::metered_body_len;
pub(crate) use transport::{
    BodyMeter, ContentType, HttpBody, Incoming, Method, Outgoing, Transport, TransportError,
};
use transport::{OBJECT_CEILING, read_body};
pub(crate) use url::{ApiRoot, QueryKey, Route, RoutePath, UrlScheme};
#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) use url::{CallSocket, Socket};
pub use url::{RelayHost, Url, UrlKind};

/// Why a request failed: the relay's refusal, or a cause on this device.
mod failure;
/// The address a presigned link may name.
mod object_link;
/// The request helpers: one exchange with the relay per call, read as JSON or as bytes.
mod request;
/// The relay's rows, the token pair, the targets and the two session-token sinks.
mod rows;
pub(super) use rows::{
    ActivityEntry, ActivityResponse, AmendmentsResponse, AuthMeResponse, CatalogueRemovalEntry,
    ChannelDocumentEntry, ChannelDocumentsResponse, ChannelRemovalRequest, CloseSegmentRequest,
    ClosedSegmentResponse, ConfirmSnapshotRequest, ConfirmSnapshotResponse, ConfirmUploadRequest,
    CreateChannelRequest, CreateDirectMessageRequest, CreateDocumentRequest,
    CreateDocumentResponse, CreateSnapshotRequest, CreateSnapshotResponse, DeleteChannelRequest,
    DepartureChannels, DirectMemberJson, DirectMessageResponse, DocumentListResponse,
    DocumentMemberEntry, DocumentMembersResponse, DocumentTypeResponse, DownloadUrlRequest,
    DownloadUrlResponse, EmptyBody, Fetch, FinalizeLeaseResponse, FinalizeSegmentRequest,
    FoldLeaseResponse, FoldSegmentRequest, InviteRequest, InviteResponse, JoinChannelRequest,
    JoinHeadResponse, KeyLinksResponse, KeysStoredResponse, LeaveRequest, LimitsResponse,
    MarkReadRequest, MasterKeyResponse, MemberChannelsResponse, MemberEntry, MembersResponse,
    ProviderCallbackRequest, ProviderCallbackResponse, ProviderCallbackWire, ProviderLoginResponse,
    PubkeysResponse, ReadCursorRequest, RegisterAmendmentsRequest, RegisterThreadRequest,
    RenameDocumentRequest, ReportSnapshotRequest, RevokeRequest, RoleChangeRequest, RotateKeyEntry,
    RotateKeyRequest, RotateKeyResponse, ShownTarget, SnapshotDownloadUrlRequest,
    SnapshotDownloadUrlResponse, SnapshotMetadataResponse, SnapshotUploadIdRequest,
    SnapshotUploadIdResponse, SnapshotUploadUrlRequest, SnapshotUploadUrlResponse,
    SpaceChannelsResponse, StoreMasterKeysRequest, Target, ThreadResponse, TokenPair, TokenStore,
    UploadUrlRequest, UploadUrlResponse, UserSearchResult, WriteAnswer, served_member_keys,
};
#[cfg(feature = "dev-login")]
pub(super) use rows::{DevLoginRequest, DevLoginResponse};
#[cfg(test)]
pub(super) use rows::{MemberChannelEntry, ReferenceSnapshot, ServedKey};
pub(super) use rows::{PostQuantumStoredResponse, StorePostQuantumKeysRequest};
use rows::{RefreshRequest, RefusalBody};
/// A scripted transport that keeps each request, for the host tests of the request policy.
#[cfg(test)]
pub(crate) mod scripted;
/// The context an authenticated request carries: the tokens, their renewal and their revoke.
mod session;
/// The unit tests of the rows, the targets and the requests.
#[cfg(test)]
#[path = "rows_tests.rs"]
mod tests;
/// The transport of a request: its method, its body, its answer and the metered read of that answer.
mod transport;
/// The typed URLs of the worker: the relay host, its API root, its routes and its sockets.
mod url;
