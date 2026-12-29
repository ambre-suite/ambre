//! The trash of the instance (`SRV-453` to `SRV-463`, `SRV-500` to `SRV-502`).
//! A deleted Prose, Trame or Toile document waits there, whole, and so do a
//! Murmure channel and a space. An owner restores it, or the relay erases it.
//! A channel is named by its `meta`.
//!
//! The erasure is the delete path of [`crate::deletion`]: this module only
//! chooses what enters it, and tells the members.

use ambre_core::id::{Document, Id, User};
use ambre_core::trash::TRASH_DELAY;
use ambre_core::{Encoded, Instant, RefusalCode, Relayed, SealedName, Sec, TimeSpan, UnixSec};
use ambre_protocol::ws::WsServerMsg;
use futures_util::StreamExt as _;

use crate::db::{Erasure, Restore};
use crate::error::AppError;
use crate::state::AppState;

/// How many overdue documents one pass erases. A pass runs once per cycle of
/// the flusher, so a backlog drains over a few cycles.
const PASS_LIMIT: ambre_core::Bounded<crate::db::QueryLimit> =
    ambre_core::Bounded::<crate::db::QueryLimit>::of::<100>();

/// How many documents one request empties at once. Each one holds a listing
/// of the object store, which the other requests share.
const ERASED_AT_ONCE: usize = 8;

/// How long the fence of a document in the trash lives. A socket trusts the
/// access it read for 30 seconds, and the register refuses it after that. So
/// the fence covers that age twice, and needs no renewal (`SRV-454`).
const FENCE_TTL: TimeSpan<Sec> = TimeSpan::<Sec>::new(60);

/// How long a client may write one copy (`SRV-463`,
/// `ambre-spec-budgets.md` section 8). A copy of a full account on a slow link
/// ends within it.
const DRAFT_DELAY: TimeSpan<Sec> = TimeSpan::<Sec>::new(24 * 3600);

/// When the relay erases a document deleted at `trashed`.
#[must_use]
pub fn erased_at(trashed: Instant<Relayed>) -> Instant<Relayed> {
    trashed.plus(TRASH_DELAY.to_floor::<ambre_core::Ms>())
}

/// Puts `document` in the trash, fences its writes and tells each member. The
/// register is the state: a fence or a notice that fails is logged, and the
/// next access check refuses all the same. A `name` takes the place of the one
/// the relay holds: a public channel has none before (`SRV-506`).
///
/// # Errors
///
/// [`AppError::Database`] when the register cannot be written.
pub async fn put(
    state: &AppState,
    document: &Id<Document>,
    name: Option<&Encoded<SealedName>>,
) -> Result<(), AppError> {
    // Read before the write, while a channel of the space that waits alone
    // still differs from the others.
    let reach = crate::db::trash_reach(&state.db, document).await?;
    crate::db::trash_document(&state.db, document, name).await?;
    each(&reach.documents, |one| async move {
        if let Err(e) = crate::redis_ops::mark_document_gone(&state.redis, &one, FENCE_TTL).await {
            tracing::warn!(error = %e, "the fence of a trashed document failed");
        }
    })
    .await;
    each(&reach.told, |one| async move {
        let notice = WsServerMsg::Error {
            document_id: Some(one),
            code: RefusalCode::InTrash,
        };
        tell_members(state, &one, &notice).await;
    })
    .await;
    Ok(())
}

/// Takes `document` out of the trash for `owner`, and tells each member.
///
/// # Errors
///
/// [`AppError::NotFound`] for a document the caller does not own or whose
/// erasure began, and [`AppError::Database`] when the register fails.
pub async fn restore(
    state: &AppState,
    document: &Id<Document>,
    owner: &Id<User>,
) -> Result<(), AppError> {
    if crate::db::restore_document(&state.db, document, owner).await? == Restore::Absent {
        return Err(AppError::NotFound {
            resource: crate::error::Resource::Document,
        });
    }
    let reach = crate::db::trash_reach(&state.db, document).await?;
    each(&reach.documents, |one| async move {
        if let Err(e) = crate::redis_ops::lift_fence(&state.redis, &one).await {
            tracing::warn!(error = %e, "the fence of a restored document stays until it expires");
        }
    })
    .await;
    each(&reach.told, |one| async move {
        let notice = WsServerMsg::DocumentRestored { document_id: one };
        tell_members(state, &one, &notice).await;
    })
    .await;
    Ok(())
}

/// Runs `act` on each of `documents`, a few at once.
async fn each<F: Future<Output = ()>>(documents: &[Id<Document>], act: impl Fn(Id<Document>) -> F) {
    futures_util::stream::iter(documents.iter().copied())
        .for_each_concurrent(ERASED_AT_ONCE, act)
        .await;
}

/// Erases what `erasure` takes, through the delete path. One transaction
/// marks every document first. A document whose emptying then fails keeps its
/// mark, and the pass finishes it, so the caller reads a success (`SRV-458`).
/// Answers what it took.
///
/// # Errors
///
/// [`AppError::Database`] when the register cannot be written. Nothing is
/// erased then.
pub async fn erase(state: &AppState, erasure: Erasure) -> Result<Vec<crate::db::Erased>, AppError> {
    let sweep_due = crate::deletion::sweep_due(state);
    let taken = crate::db::begin_erasure(&state.db, erasure, sweep_due).await?;
    futures_util::stream::iter(&taken)
        .for_each_concurrent(ERASED_AT_ONCE, |erased| async move {
            let notice = WsServerMsg::DocumentRevoked {
                document_id: erased.told,
            };
            tell_members(state, &erased.told, &notice).await;
            crate::deletion::empty_marked(state, &erased.documents, sweep_due).await;
        })
        .await;
    Ok(taken)
}

/// Erases every document whose delay ended (`SRV-459`), and every copy given
/// up in the making (`SRV-463`). A pass that fails leaves its documents to the
/// next one.
pub async fn erase_overdue(state: &AppState) {
    let now = crate::s3::unix_now();
    let before = |delay| Instant::<UnixSec>::after_epoch(now.since(Instant::EPOCH.plus(delay)));
    for erasure in [
        Erasure::Overdue(before(TRASH_DELAY), PASS_LIMIT),
        Erasure::Stale(before(DRAFT_DELAY), PASS_LIMIT),
    ] {
        if let Err(e) = erase(state, erasure).await {
            tracing::error!("the pass over the trash failed: {e}");
        }
    }
}

/// Sends `notice` to every connection of each member of `document`, on the
/// topic of the member: a page of the home watches no document. Best effort,
/// as every broadcast is: the next request of a member reads the register.
pub(crate) async fn tell_members(state: &AppState, document: &Id<Document>, notice: &WsServerMsg) {
    let members = match crate::db::members_of(&state.db, document).await {
        Ok(members) => members,
        Err(e) => {
            tracing::warn!("the members of a document in the trash: {e}");
            return;
        }
    };
    let payload = crate::payload::StoredPayload::server_msg(notice);
    for member in &members {
        let _ = crate::redis_ops::user_broadcast(&state.redis, member, &payload).await;
    }
}

/// The tests of this module against the stores.
#[cfg(test)]
#[path = "trash_db_tests.rs"]
mod db_tests;
