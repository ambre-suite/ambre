use super::*;
use ambre_core::RefusalCode;
use ambre_protocol::ws::{WsServerMsg, decode_server_msg};
use futures_util::StreamExt as _;
use rustis::commands::PubSubCommands as _;

async fn restore(state: &Arc<AppState>, who: Id<User>, document: Id<Document>) -> StatusCode {
    status(
        crate::routes::restore_document(State(state.clone()), session(who), PathId::new(document))
            .await,
    )
}

/// What the trash of `who` lists: each document, with the channel it stands
/// for and the space of that channel.
async fn trash_of(
    state: &AppState,
    who: Id<User>,
) -> Vec<(Id<Document>, Option<Id<id::Channel>>, Option<Id<Space>>)> {
    let rows = db::list_documents_for_user(&state.db, &who, db::Shelf::Trash)
        .await
        .expect("the trash");
    rows.into_iter()
        .map(|row| {
            let channel = row.channel.map(|at| at.channel);
            (row.id, channel, row.channel.and_then(|at| at.space))
        })
        .collect()
}

/// The listing of a user's channels, as the client reads it.
async fn home_of(state: &Arc<AppState>, who: Id<User>) -> serde_json::Value {
    let listed = list_member_channels(State(state.clone()), session(who)).await;
    serde_json::to_value(listed.expect("listed").0).expect("encodes")
}

/// The public channels of `space`, live then in the trash.
async fn shelves(
    state: &Arc<AppState>,
    who: Id<User>,
    space: Id<Space>,
) -> (Vec<Id<id::Channel>>, Vec<Id<id::Channel>>) {
    let listed = list_space_channels(State(state.clone()), session(who), OpaquePathId::new(space))
        .await
        .expect("listed")
        .0;
    (listed.channels, listed.trashed)
}

async fn refused(state: &AppState, who: Id<User>, document: Id<Document>) -> bool {
    matches!(
        db::get_document_member(&state.db, &document, &who).await,
        Err(AppError::InTrash)
    )
}

/// Moves the delete of `document` `days` into the past.
async fn age(state: &AppState, document: Id<Document>, days: i32) {
    sqlx::query(
        "UPDATE documents SET trashed_at = trashed_at - make_interval(days => $2) WHERE id = $1",
    )
    .bind(db::id_to_uuid(document))
    .bind(days)
    .execute(&state.db)
    .await
    .expect("aged");
}

/// `SRV-453`, `SRV-454`, `SRV-457`, `SRV-502`: a deleted channel keeps its
/// documents, and refuses its members on each of them. No listing shows it, no
/// one joins it, and no call reads a member of it. A restore gives back the
/// listing as it was, and lifts the fence of each document.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_deleted_channel_waits_whole_and_comes_back(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor), (carol, Role::Editor)]).await;
    let kept = public_channel(&state, alice, space).await;
    let gone = public_channel(&state, alice, space).await;
    let meta = gone.meta.document_id();
    assert_eq!(join(&state, bob, gone.id, 9).await, StatusCode::NO_CONTENT);
    let before = home_of(&state, bob).await;

    for _ in 0..2 {
        let deleted = delete(&state, alice, gone.id).await;
        assert_eq!(deleted, StatusCode::NO_CONTENT, "a delete repeats");
    }
    for document in documents_of(&gone) {
        assert!(exists(&state, document).await);
        assert!(refused(&state, bob, document).await);
        assert!(gone_mark(&state, &document).await);
    }
    assert_eq!(
        home_of(&state, bob).await["channels"],
        serde_json::json!([])
    );
    assert_eq!(
        shelves(&state, bob, space).await,
        (vec![kept.id], vec![gone.id])
    );
    assert_eq!(join(&state, carol, gone.id, 9).await, StatusCode::LOCKED);
    assert!(
        !db::is_channel_member(&state.db, &gone.id, &bob)
            .await
            .expect("read")
    );
    let activity = db::channel_activity(&state.db, &bob).await.expect("read");
    assert!(activity.is_empty(), "{activity:?}");
    let row = (meta, Some(gone.id), Some(space));
    assert_eq!(trash_of(&state, alice).await, [row]);
    assert_eq!(trash_of(&state, bob).await, []);

    assert_eq!(restore(&state, bob, meta).await, StatusCode::NOT_FOUND);
    assert_eq!(restore(&state, alice, meta).await, StatusCode::OK);
    assert_eq!(home_of(&state, bob).await, before);
    for document in documents_of(&gone) {
        assert!(!refused(&state, bob, document).await);
        assert!(!gone_mark(&state, &document).await);
    }
    assert_eq!(
        join(&state, carol, gone.id, 9).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(trash_of(&state, alice).await, []);
}

/// Whether the writes of `document` are fenced.
async fn gone_mark(state: &AppState, document: &Id<Document>) -> bool {
    use rustis::commands::GenericCommands as _;
    let key = crate::redis_keys::DocKey::<crate::redis_keys::Gone>::of(document);
    let n: usize = state.redis.exists([key.as_str()]).await.expect("redis");
    n == 1
}

/// `SRV-500`, `SRV-501`: an owner of the space decides on its public channels,
/// even one they never joined. Their row carries the key of the space. A private
/// channel is its owner's, until it holds none.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_channel_in_the_trash_shows_to_who_may_delete_it(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor), (carol, Role::Editor)]).await;
    let public = public_channel(&state, bob, space).await;
    let private = private_channel(&state, bob, space).await;
    let (open, sealed) = (public.meta.document_id(), private.meta.document_id());
    grant(&state, sealed, carol, Role::Editor).await;
    assert_eq!(delete(&state, bob, public.id).await, StatusCode::FORBIDDEN);
    assert_eq!(
        delete(&state, alice, public.id).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        delete(&state, bob, private.id).await,
        StatusCode::NO_CONTENT
    );

    let listed = |who: Id<User>| {
        let state = state.clone();
        async move {
            let rows = trash_of(&state, who).await;
            rows.into_iter().map(|(id, ..)| id).collect::<Vec<_>>()
        }
    };
    assert_eq!(listed(alice).await, [open]);
    assert_eq!(listed(bob).await, [sealed]);
    assert_eq!(listed(carol).await, []);
    let rows = db::list_documents_for_user(&state.db, &alice, db::Shelf::Trash)
        .await
        .expect("the trash");
    let own = db::get_document_member(&state.db, &space.document_id(), &alice)
        .await
        .expect("read")
        .expect("a member");
    assert_eq!(rows[0].doc_key_enc, own.doc_key_enc, "the key of the space");
    assert_eq!(
        erase_trashed(&state, alice, sealed).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        erase_trashed(&state, bob, open).await,
        StatusCode::NOT_FOUND
    );

    assert_eq!(leave_space(&state, bob, space).await, StatusCode::OK);
    let mut both = vec![open, sealed];
    let mut now = listed(alice).await;
    both.sort_by_key(|id| *id.as_bytes());
    now.sort_by_key(|id| *id.as_bytes());
    assert_eq!(now, both, "nobody owns the private one any more");
}

/// `SRV-506`: the name a delete seals for a public channel shows in the trash
/// and stays with a second delete. A private channel keeps the one it has.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_public_channel_takes_its_name_to_the_trash(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let space = space(&state, alice, &[]).await;
    let sealed = |byte: u8| ambre_core::Encoded::<ambre_core::SealedName>::new(vec![byte; 60]);
    let names = || async {
        let rows = db::list_documents_for_user(&state.db, &alice, db::Shelf::Trash)
            .await
            .expect("the trash");
        let names: Vec<_> = rows.into_iter().map(|row| (row.id, row.name_enc)).collect();
        names
    };
    let public = public_channel(&state, alice, space).await;
    for name in [sealed(1), sealed(2)] {
        let deleted = delete_named(&state, alice, public.id, Some(&name)).await;
        assert_eq!(deleted, StatusCode::NO_CONTENT);
    }
    let open = public.meta.document_id();
    assert_eq!(names().await, [(open, Some(sealed(1)))]);

    assert_eq!(restore(&state, alice, open).await, StatusCode::OK);
    let private = private_channel(&state, alice, space).await;
    let own = private.meta.document_id();
    db::rename_document(&state.db, &own, &sealed(3))
        .await
        .expect("a name");
    let deleted = delete_named(&state, alice, private.id, Some(&sealed(4))).await;
    assert_eq!(deleted, StatusCode::NO_CONTENT);
    assert_eq!(names().await, [(own, Some(sealed(3)))]);
}

/// `SRV-457`: a space in the trash takes each of its channels off
/// every listing. A restore brings back those that were live. The channel
/// deleted before its space keeps waiting, under its own date. A direct message
/// of the members never moves.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_space_in_the_trash_takes_its_channels_along(pool: sqlx::PgPool) {
    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let [public, shared, own] = bobs_channels(&state, alice, bob, space).await;
    let early = public_channel(&state, alice, space).await;
    let direct = direct_request(alice, &[bob]);
    let direct_id = direct.channel_id;
    open_accepted(&state, alice, direct).await;
    assert_eq!(
        delete(&state, alice, early.id).await,
        StatusCode::NO_CONTENT
    );
    let before = home_of(&state, bob).await;

    assert_eq!(delete_space(&state, alice, space).await, StatusCode::OK);
    let home = home_of(&state, bob).await;
    assert_eq!(home["spaces"], serde_json::json!([]));
    let left: Vec<_> = home["channels"].as_array().expect("rows").iter().collect();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0]["channel_id"], direct_id.to_string());
    for channel in [&public, &shared, &own, &early] {
        for document in documents_of(channel) {
            assert!(exists(&state, document).await);
            assert!(gone_mark(&state, &document).await);
        }
        assert!(
            refused(&state, bob, channel.segment.document_id()).await || channel.id == early.id
        );
        assert!(in_trash(&state, channel.id).await);
    }
    assert_eq!(delete(&state, bob, own.id).await, StatusCode::NO_CONTENT);
    let space_row = (space.document_id(), None, None);
    assert_eq!(
        trash_of(&state, alice).await,
        [space_row],
        "one row for all"
    );
    assert_eq!(trash_of(&state, bob).await, []);

    let restored = restore(&state, alice, space.document_id()).await;
    assert_eq!(restored, StatusCode::OK);
    assert_eq!(home_of(&state, bob).await, before);
    assert!(in_trash(&state, early.id).await);
    assert!(!gone_mark(&state, &shared.segment.document_id()).await);
    let segment = early.segment.document_id();
    assert!(gone_mark(&state, &segment).await, "its writes stay fenced");
    let early_row = (early.meta.document_id(), Some(early.id), Some(space));
    assert_eq!(trash_of(&state, alice).await, [early_row]);
}

/// `SRV-459`, `SRV-142`: the pass erases a channel and a space that
/// waited the whole delay, with every document they group.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_pass_erases_a_channel_and_a_space_whole(pool: sqlx::PgPool) {
    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let gone = space(&state, alice, &[]).await;
    let within = [
        public_channel(&state, alice, gone).await,
        private_channel(&state, alice, gone).await,
    ];
    let home = space(&state, alice, &[]).await;
    let old = public_channel(&state, alice, home).await;
    let recent = public_channel(&state, alice, home).await;
    let live = public_channel(&state, alice, home).await;
    assert_eq!(
        delete(&state, alice, within[0].id).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(delete_space(&state, alice, gone).await, StatusCode::OK);
    for channel in [&old, &recent] {
        assert_eq!(
            delete(&state, alice, channel.id).await,
            StatusCode::NO_CONTENT
        );
    }
    let first = within[0].meta.document_id();
    for (document, days) in [
        (gone.document_id(), 31),
        (first, 32),
        (old.meta.document_id(), 31),
        (recent.meta.document_id(), 29),
    ] {
        age(&state, document, days).await;
    }

    let listener = crate::test_helpers::connect_test_redis()
        .await
        .expect("redis");
    let topic = format!("user:{{{alice}}}");
    let mut heard = listener.ssubscribe(topic).await.expect("subscribe");
    crate::trash::erase_overdue(&state).await;
    let mut notices = 0;
    let wait = std::time::Duration::from_millis(500);
    while tokio::time::timeout(wait, heard.next()).await.is_ok() {
        notices += 1;
    }
    assert_eq!(notices, 4, "one for each channel and space, never two");
    assert!(!exists(&state, gone.document_id()).await);
    for channel in within.iter().chain([&old]) {
        let row = db::get_channel(&state.db, &channel.id)
            .await
            .expect("query");
        assert!(row.is_none());
        for document in documents_of(channel) {
            assert!(!exists(&state, document).await);
        }
    }
    for channel in [&recent, &live] {
        for document in documents_of(channel) {
            assert!(exists(&state, document).await);
        }
    }
    let (channels, trashed) = shelves(&state, alice, home).await;
    assert_eq!((channels, trashed), (vec![live.id], vec![recent.id]));
}

/// `SRV-459`: emptying the trash takes a space before its channels. The one
/// deleted before its space goes with it, and is erased and told once.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn emptying_the_trash_erases_a_channel_once(pool: sqlx::PgPool) {
    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let gone = space(&state, alice, &[]).await;
    let early = public_channel(&state, alice, gone).await;
    assert_eq!(
        delete(&state, alice, early.id).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(delete_space(&state, alice, gone).await, StatusCode::OK);

    let sweep_due = crate::deletion::sweep_due(&state);
    let taken = db::begin_erasure(&state.db, db::Erasure::All(alice), sweep_due)
        .await
        .expect("erased");
    let mut told: Vec<_> = taken.iter().map(|erased| erased.told).collect();
    told.sort_unstable_by_key(|id| *id.as_bytes());
    let mut each_once = vec![early.meta.document_id(), gone.document_id()];
    each_once.sort_unstable_by_key(|id| *id.as_bytes());
    assert_eq!(told, each_once);
}

/// `SRV-503`: Bob leaves the space while two channels of it wait. He holds a
/// signs his departure of each, and a departure that leaves one out is refused.
/// Their restore gives him nothing back. The private one
/// still owes its rotation after the restore.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_leave_of_the_space_reaches_a_channel_in_the_trash(pool: sqlx::PgPool) {
    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let (space, [public, shared, own]) = logged_channels(&state, alice, bob).await;
    for channel in [&public, &shared] {
        assert_eq!(
            delete(&state, alice, channel.id).await,
            StatusCode::NO_CONTENT
        );
    }
    let short = channel_removals(&state, &[&own], bob, bob).await;
    let refused = remove_signed(&state, bob, bob, space, short).await;
    assert_eq!(refused, StatusCode::CONFLICT, "the trash is no way round");
    let all = channel_removals(&state, &[&public, &shared, &own], bob, bob).await;
    let left = remove_signed(&state, bob, bob, space, all).await;
    assert_eq!(left, StatusCode::OK);
    for channel in [&public, &shared] {
        let meta = channel.meta.document_id();
        assert_eq!(restore(&state, alice, meta).await, StatusCode::OK);
        assert_eq!(role_on(&state, meta, bob).await, None);
    }
    assert!(owes(&state, &shared).await);
    assert!(!owes(&state, &public).await);
}

/// `SRV-455`: the delete, the restore and the erasure of a space each reach a
/// member, for the space and for the channel they are in.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_space_in_the_trash_tells_the_members_of_its_channels(pool: sqlx::PgPool) {
    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let channel = public_channel(&state, alice, space).await;
    assert_eq!(
        join(&state, bob, channel.id, 9).await,
        StatusCode::NO_CONTENT
    );
    let both = [space.document_id(), channel.meta.document_id()];
    let listener = crate::test_helpers::connect_test_redis()
        .await
        .expect("redis");
    let topic = format!("user:{{{bob}}}");
    let mut heard = listener.ssubscribe(topic).await.expect("subscribe");

    assert_eq!(delete_space(&state, alice, space).await, StatusCode::OK);
    assert_eq!(restore(&state, alice, both[0]).await, StatusCode::OK);
    assert_eq!(delete_space(&state, alice, space).await, StatusCode::OK);
    assert_eq!(erase_trashed(&state, alice, both[0]).await, StatusCode::OK);

    for word in ["trash", "restored", "trash", "revoked"] {
        let mut told = Vec::new();
        for _ in both {
            let wait = std::time::Duration::from_secs(5);
            let message = tokio::time::timeout(wait, heard.next())
                .await
                .expect("a notice");
            let bytes = message
                .expect("a message")
                .expect("readable")
                .payload()
                .to_vec();
            told.push(
                match decode_server_msg(&ambre_core::Payload::new(bytes)).expect("decodes") {
                    WsServerMsg::Error {
                        document_id: Some(document),
                        code: RefusalCode::InTrash,
                    } => ("trash", document),
                    WsServerMsg::DocumentRestored { document_id } => ("restored", document_id),
                    WsServerMsg::DocumentRevoked { document_id } => ("revoked", document_id),
                    other => panic!("heard {other:?}"),
                },
            );
        }
        for document in both {
            assert!(told.contains(&(word, document)), "{word}: {told:?}");
        }
    }
}
