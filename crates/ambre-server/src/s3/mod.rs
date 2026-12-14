//! S3 utilities -- presigned URLs, object keys, delta flusher.
//!
//! ## S3 Lifecycle Policies
//!
//! Recommended lifecycle rules for messaging segments (> 12 months):
//!
//! ```json
//! {
//!   "Rules": [
//!     {
//!       "Id": "expire-old-messaging-segments",
//!       "Filter": { "Prefix": "<s3_env_prefix>/documents/*/deltas/" },
//!       "Status": "Enabled",
//!       "Expiration": { "Days": 365 }
//!     },
//!     {
//!       "Id": "expire-old-snapshots",
//!       "Filter": { "Prefix": "<s3_env_prefix>/documents/*/snapshots/" },
//!       "Status": "Enabled",
//!       "Expiration": { "Days": 365 }
//!     }
//!   ]
//! }
//! ```
//!
//! These are applied at the S3 bucket level (AWS Console / Terraform / Pulumi).
//! They complement the server-side snapshot compaction which keeps at most
//! 10 snapshots per document in PostgreSQL.
//!
//! ## S3 CORS
//!
//! The browser puts and fetches media through the presigned links itself.
//! So the bucket must allow `PUT` and `GET` from the application's origin.
//! Without that rule, every picture upload fails in the browser. Neither
//! Garage nor AWS S3 allows an origin by default; the local stack sets the
//! rule in `scripts/garage_init.py`.
//!
//! ## The public endpoint
//!
//! A client may reach object storage at another address than the relay does,
//! through a reverse proxy under the origin of the page. `S3_PUBLIC_ENDPOINT`
//! names that address. The relay still signs for the address of `S3_ENDPOINT`,
//! then moves the link under the public one (`SRV-265`). The proxy forwards
//! each request with the path after its base, and the host of `S3_ENDPOINT`,
//! which the signature covers. The dev container stack serves the store so,
//! under `/s3/` of its HTTPS origin (`Trunk.toml`).

use ambre_core::Count;

use aws_sdk_s3::Client as S3Client;

use aws_sdk_s3::presigning::{PresignedRequest, PresigningConfig};

use axum::http::Uri;

use axum::http::uri::PathAndQuery;

use rustis::commands::ScanOptions;

use rustis::commands::{GenericCommands, ListCommands};

use std::marker::PhantomData;

use std::time::Duration;

use ambre_core::id::{Document, Id, Snapshot};

use crate::error::AppError;

use crate::payload::StoredPayload;

use crate::redis_keys::{DocKey, FlushLock, PendingKey};

use ambre_core::{Instant, Sec, TimeSpan, UnixSec};

pub use flusher::*;

/// The background flush of the pending deltas into batch objects.
mod flusher;
/// The object names, the store texts, the public endpoint, the presigning and the object calls.
mod store;
pub use store::*;
/// The unit tests of the object store: the texts, the names and the flush sweep.
#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
