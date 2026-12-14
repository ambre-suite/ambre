// ambre-server/src/routes/channels/mod.rs

use ambre_core::Role;

use ambre_core::id::{self, Document, Id, Lease, Message, Meta, Segment, Snapshot, Space, User};

use axum::extract::State;

use axum::http::StatusCode;

use axum::response::IntoResponse;

use std::sync::Arc;

use crate::auth;

use crate::db;

use crate::error::{AppError, Resource};

use crate::extract::{Json, OpaquePathId};

use crate::routes::share::{Expected, checked_entry};

use crate::state::AppState;

use ambre_core::Flag as _;

use ambre_core::{Ms, TimeSpan};

use ambre_protocol::MembershipAct;

pub use segments::*;

pub use threads::*;

/// The channel routes: list, create, join, close a segment, delete, and the direct messages.
mod handlers;
pub use handlers::*;
/// The routes of a closed segment: its finalize and its fold.
mod segments;
/// The unit tests of the channel routes.
#[cfg(test)]
#[path = "handlers_tests.rs"]
mod tests;
/// The routes of a thread and the erasure of its name.
mod threads;
