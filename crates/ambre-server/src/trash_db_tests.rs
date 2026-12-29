use super::*;
use crate::auth::AuthSession;
use crate::extract::PathId;
use crate::routes;
use crate::state::Config;
use crate::test_helpers::{
    S3Stub, connect_test_redis, create_test_document, create_test_user, deletion_marked,
    make_sweeps_due, offline_s3, test_app_state, with_s3,
};
use ambre_core::Role;
use ambre_protocol::ws::decode_server_msg;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use rustis::commands::{GenericCommands, PubSubCommands};
use std::sync::Arc;

/// A relay whose object store is `stub`, an owner, an editor and a Prose
/// document they share, which holds one object.
struct Shared {
    state: Arc<AppState>,
    stub: S3Stub,
    owner: Id<User>,
    editor: Id<User>,
    doc: Id<Document>,
}

async fn shared(pool: sqlx::PgPool) -> Shared {
    let stub = S3Stub::spawn([]).await;
    let state = with_s3(
        test_app_state(pool).await.as_ref(),
        offline_s3(Some(&stub.endpoint)),
    );
    let owner = create_test_user(&state.db, "owner@ambre.app").await;
    let editor = create_test_user(&state.db, "editor@ambre.app").await;
    let doc = create_test_document(&state.db, owner, "prose").await;
    grant(&state, doc, editor, Role::Editor).await;
    stub.put(object(&state, &doc));
    Shared {
        state,
        stub,
        owner,
        editor,
        doc,
    }
}

/// The key of one object of `doc`.
fn object(state: &AppState, doc: &Id<Document>) -> String {
    format!("{}/documents/{doc}/media/m1", state.config.s3_env_prefix)
}

async fn grant(state: &AppState, doc: Id<Document>, member: Id<User>, role: Role) {
    let row = crate::db::NewMember {
        user_id: &member,
        role,
        doc_key_enc: &ambre_core::Encoded::new([6; 32].to_vec()),
        invited_by: &member,
    };
    crate::db::add_document_member(&state.db, &doc, &row, &[])
        .await
        .expect("grant");
}

fn session(user_id: Id<User>) -> AuthSession {
    AuthSession {
        user_id,
        session: None,
        signing_pubkey: ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array([7; 32]),
    }
}

fn status<T: IntoResponse>(answer: Result<T, AppError>) -> StatusCode {
    match answer {
        Ok(r) => r.into_response().status(),
        Err(e) => e.into_response().status(),
    }
}

async fn delete(state: &Arc<AppState>, who: Id<User>, doc: Id<Document>) -> StatusCode {
    status(routes::delete_document(State(state.clone()), session(who), PathId::new(doc)).await)
}

async fn restore_as(state: &Arc<AppState>, who: Id<User>, doc: Id<Document>) -> StatusCode {
    status(routes::restore_document(State(state.clone()), session(who), PathId::new(doc)).await)
}

async fn erase_as(state: &Arc<AppState>, who: Id<User>, doc: Id<Document>) -> StatusCode {
    status(routes::erase_document(State(state.clone()), session(who), PathId::new(doc)).await)
}

/// The rows a listing route answered.
async fn rows<T: IntoResponse>(answer: Result<T, AppError>) -> Vec<serde_json::Value> {
    let body = answer.expect("a listing").into_response().into_body();
    let bytes = axum::body::to_bytes(body, usize::MAX).await.unwrap();
    let mut listed: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    serde_json::from_value(listed["documents"].take()).unwrap()
}

async fn trash_of(state: &Arc<AppState>, who: Id<User>) -> Vec<serde_json::Value> {
    rows(routes::list_trash(State(state.clone()), session(who)).await).await
}

async fn home_of(state: &Arc<AppState>, who: Id<User>) -> Vec<serde_json::Value> {
    rows(routes::list_documents(State(state.clone()), session(who)).await).await
}

async fn held(state: &AppState, doc: &Id<Document>) -> bool {
    crate::db::get_document(&state.db, doc)
        .await
        .unwrap()
        .is_some()
}

/// Moves the delete of `doc` `days` into the past.
async fn age(state: &AppState, doc: Id<Document>, days: i32) {
    sqlx::query(
        "UPDATE documents SET trashed_at = trashed_at - make_interval(days => $2) WHERE id = $1",
    )
    .bind(crate::db::id_to_uuid(doc))
    .bind(days)
    .execute(&state.db)
    .await
    .unwrap();
}

async fn fenced(state: &AppState, doc: &Id<Document>) -> bool {
    let key = crate::redis_keys::DocKey::<crate::redis_keys::Gone>::of(doc);
    let n: usize = state.redis.exists([key.as_str()]).await.unwrap();
    n == 1
}

/// `SRV-453`, `SRV-456`: a delete keeps the row and the objects, and takes the
/// document off the home of each member. The trash of its owner lists it with
/// its date and the date of its erasure. An editor lists nothing.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_deleted_document_waits_whole_in_the_trash_of_its_owner(pool: sqlx::PgPool) {
    let s = shared(pool).await;
    assert_eq!(
        delete(&s.state, s.editor, s.doc).await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(home_of(&s.state, s.editor).await.len(), 1);

    assert_eq!(delete(&s.state, s.owner, s.doc).await, StatusCode::OK);

    assert!(held(&s.state, &s.doc).await);
    assert_eq!(s.stub.keys(), [object(&s.state, &s.doc)]);
    assert!(!deletion_marked(&s.state.db, s.doc).await);
    assert!(home_of(&s.state, s.owner).await.is_empty());
    assert!(home_of(&s.state, s.editor).await.is_empty());
    assert!(trash_of(&s.state, s.editor).await.is_empty());
    let listed = trash_of(&s.state, s.owner).await;
    let [row] = listed.as_slice() else {
        panic!("one row, got {listed:?}")
    };
    assert_eq!(row["id"], s.doc.to_string());
    let trashed = row["trashed_at"].as_u64().unwrap();
    let erased = row["expires_at"].as_u64().unwrap();
    assert_eq!(erased - trashed, 30 * 24 * 3600 * 1000);

    // A second delete, whose first answer was lost, moves no date.
    age(&s.state, s.doc, 3).await;
    let before = trash_of(&s.state, s.owner).await;
    assert_eq!(delete(&s.state, s.owner, s.doc).await, StatusCode::OK);
    assert_eq!(trash_of(&s.state, s.owner).await, before);
}

/// `SRV-454`: the one membership read every route and the socket share
/// refuses a member by the code of the trash, and tells a stranger nothing.
/// The fence refuses a delta at once.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_document_in_the_trash_refuses_its_members_and_hides_from_a_stranger(pool: sqlx::PgPool) {
    let s = shared(pool).await;
    let stranger = create_test_user(&s.state.db, "stranger@ambre.app").await;
    delete(&s.state, s.owner, s.doc).await;

    for member in [s.owner, s.editor] {
        let read = crate::db::get_document_member(&s.state.db, &s.doc, &member).await;
        assert!(matches!(read, Err(AppError::InTrash)), "{read:?}");
        let opened = status(
            routes::get_document(State(s.state.clone()), session(member), PathId::new(s.doc)).await,
        );
        assert_eq!(opened, StatusCode::LOCKED);
    }
    let read = crate::db::get_document_member(&s.state.db, &s.doc, &stranger).await;
    assert!(matches!(read, Ok(None)), "{read:?}");
    for who in [stranger, s.editor] {
        assert_eq!(
            restore_as(&s.state, who, s.doc).await,
            StatusCode::NOT_FOUND
        );
        assert_eq!(erase_as(&s.state, who, s.doc).await, StatusCode::NOT_FOUND);
    }
    let late = crate::redis_ops::verify_clock_and_assign_seq(
        &s.state.redis,
        &s.doc,
        &ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array([9; 32]),
        ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::new(1),
    )
    .await;
    assert!(matches!(late, Err(AppError::NotFound { .. })), "{late:?}");
}

/// `SRV-455`: a delete, a restore and an erasure each reach the topic of
/// every member, whom no open document has to tell.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn each_change_of_the_trash_reaches_every_member(pool: sqlx::PgPool) {
    let s = shared(pool).await;
    let mut heard = Vec::new();
    for member in [s.owner, s.editor] {
        let listener = connect_test_redis().await.unwrap();
        heard.push(
            listener
                .ssubscribe(format!("user:{{{member}}}"))
                .await
                .unwrap(),
        );
    }

    delete(&s.state, s.owner, s.doc).await;
    restore_as(&s.state, s.owner, s.doc).await;
    delete(&s.state, s.owner, s.doc).await;
    erase_as(&s.state, s.owner, s.doc).await;

    for stream in &mut heard {
        let mut notices = Vec::new();
        for _ in 0..4 {
            let frame = tokio::time::timeout(std::time::Duration::from_secs(5), stream.next())
                .await
                .expect("a notice")
                .unwrap()
                .unwrap();
            let wire = ambre_core::Payload::new(frame.payload().to_vec());
            notices.push(decode_server_msg(&wire).unwrap());
        }
        assert!(
            matches!(
                notices.as_slice(),
                [
                    WsServerMsg::Error { document_id: Some(a), code: RefusalCode::InTrash },
                    WsServerMsg::DocumentRestored { document_id: b },
                    WsServerMsg::Error { code: RefusalCode::InTrash, .. },
                    WsServerMsg::DocumentRevoked { document_id: c },
                ] if [a, b, c] == [&s.doc; 3]
            ),
            "{notices:?}"
        );
    }
}

/// `SRV-457`: a restore brings back each member at their role, the objects
/// and the writes, at once. A second restore changes nothing and answers the
/// same.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_restore_brings_back_the_document_as_the_delete_left_it(pool: sqlx::PgPool) {
    let s = shared(pool).await;
    let before = home_of(&s.state, s.editor).await;
    delete(&s.state, s.owner, s.doc).await;
    assert!(fenced(&s.state, &s.doc).await);

    for _ in 0..2 {
        assert_eq!(restore_as(&s.state, s.owner, s.doc).await, StatusCode::OK);
    }

    assert!(!fenced(&s.state, &s.doc).await);
    assert_eq!(home_of(&s.state, s.editor).await, before);
    assert!(trash_of(&s.state, s.owner).await.is_empty());
    assert_eq!(s.stub.keys(), [object(&s.state, &s.doc)]);
    let role = |who| {
        let state = s.state.clone();
        async move {
            crate::db::get_document_member(&state.db, &s.doc, &who)
                .await
                .unwrap()
                .unwrap()
                .role
        }
    };
    assert_eq!(role(s.owner).await, Role::Owner);
    assert_eq!(role(s.editor).await, Role::Editor);
}

/// `SRV-458`: an erasure takes a document of the trash alone. One the object
/// store stops keeps its mark, leaves the trash, refuses a restore, and the
/// pass completes it.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_erasure_the_store_stops_completes_and_never_comes_back(pool: sqlx::PgPool) {
    let s = shared(pool).await;
    assert_eq!(
        erase_as(&s.state, s.owner, s.doc).await,
        StatusCode::NOT_FOUND,
        "a live document is not erased"
    );
    delete(&s.state, s.owner, s.doc).await;

    let down = with_s3(&s.state, offline_s3(Some("http://127.0.0.1:1")));
    assert_eq!(erase_as(&down, s.owner, s.doc).await, StatusCode::OK);
    assert!(held(&s.state, &s.doc).await);
    assert!(deletion_marked(&s.state.db, s.doc).await);
    assert!(trash_of(&s.state, s.owner).await.is_empty());
    assert_eq!(
        restore_as(&s.state, s.owner, s.doc).await,
        StatusCode::NOT_FOUND
    );

    crate::deletion::finish_deletions(&s.state).await;
    assert!(!held(&s.state, &s.doc).await);
    assert!(s.stub.keys().is_empty());

    // An object a presigned link put late goes with the second sweep.
    s.stub.put(object(&s.state, &s.doc));
    make_sweeps_due(&s.state.db).await;
    crate::deletion::finish_deletions(&s.state).await;
    assert!(s.stub.keys().is_empty());
    assert!(!deletion_marked(&s.state.db, s.doc).await);
}

/// `SRV-458`: a restore and an erasure at the same time leave the document
/// live and unmarked, or marked for good. Never both.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_restore_and_an_erasure_at_once_never_both_win(pool: sqlx::PgPool) {
    let s = shared(pool).await;
    for _ in 0..20 {
        let doc = create_test_document(&s.state.db, s.owner, "trame").await;
        crate::db::trash_document(&s.state.db, &doc, None)
            .await
            .unwrap();
        let (restored, erased) = tokio::join!(
            crate::db::restore_document(&s.state.db, &doc, &s.owner),
            crate::db::begin_erasure(
                &s.state.db,
                Erasure::One(s.owner, doc),
                Instant::<UnixSec>::new(0)
            ),
        );
        let restored = restored.unwrap() == Restore::Live;
        let erased = !erased.unwrap().is_empty();
        assert!(restored != erased, "restored {restored}, erased {erased}");
        assert_eq!(deletion_marked(&s.state.db, doc).await, erased);
    }
}

/// `SRV-458`: emptying the trash takes every document of the caller there,
/// and neither a live one nor one of another owner.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn emptying_the_trash_takes_the_trash_of_the_caller_alone(pool: sqlx::PgPool) {
    let s = shared(pool).await;
    let second = create_test_document(&s.state.db, s.owner, "toile").await;
    let live = create_test_document(&s.state.db, s.owner, "trame").await;
    let foreign = create_test_document(&s.state.db, s.editor, "prose").await;
    for (who, doc) in [(s.owner, s.doc), (s.owner, second), (s.editor, foreign)] {
        delete(&s.state, who, doc).await;
    }

    for _ in 0..2 {
        let emptied = routes::empty_trash(State(s.state.clone()), session(s.owner)).await;
        assert_eq!(status(emptied), StatusCode::OK);
    }

    assert!(!held(&s.state, &s.doc).await);
    assert!(!held(&s.state, &second).await);
    assert!(held(&s.state, &live).await);
    assert_eq!(trash_of(&s.state, s.editor).await.len(), 1);
}

/// `SRV-459`: the pass erases a document whose delay ended and keeps one a
/// day short of it, and a live one of any age.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_pass_erases_what_waited_the_whole_delay(pool: sqlx::PgPool) {
    let s = shared(pool).await;
    let young = create_test_document(&s.state.db, s.owner, "trame").await;
    let live = create_test_document(&s.state.db, s.owner, "toile").await;
    for (doc, days) in [(s.doc, 31), (young, 29)] {
        delete(&s.state, s.owner, doc).await;
        age(&s.state, doc, days).await;
    }

    erase_overdue(&s.state).await;

    assert!(!held(&s.state, &s.doc).await);
    assert!(s.stub.keys().is_empty());
    assert!(held(&s.state, &young).await);
    assert!(held(&s.state, &live).await);
}

/// `SRV-459`: the retention still erases a document in the trash, and the
/// trash names the earlier of the two dates.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_retention_reaches_into_the_trash(pool: sqlx::PgPool) {
    use crate::retention::Retention;
    let mut s = shared(pool).await;
    let keep = Retention::Keep(TimeSpan::<Sec>::new(20 * 24 * 3600));
    let config = Config {
        retention: keep,
        ..(*s.state.config).clone()
    };
    Arc::get_mut(&mut s.state).expect("one owner").config = Arc::new(config);
    crate::retention::record(&s.state.db, keep).await.unwrap();
    sqlx::query("UPDATE instance_retention SET set_at = set_at - 864000")
        .execute(&s.state.db)
        .await
        .unwrap();
    delete(&s.state, s.owner, s.doc).await;
    let row = trash_of(&s.state, s.owner).await.remove(0);
    let left = row["expires_at"].as_u64().unwrap() - row["trashed_at"].as_u64().unwrap();
    assert!(left <= 20 * 24 * 3600 * 1000, "the retention ends first");

    sqlx::query("UPDATE documents SET created_at = created_at - interval '40 days'")
        .execute(&s.state.db)
        .await
        .unwrap();
    crate::retention::delete_expired(&s.state).await;
    assert!(!held(&s.state, &s.doc).await);
}

/// `SRV-460`: a document in the trash still counts against the cap, its row
/// names the bytes, and its erasure gives them back.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_trash_counts_against_the_cap_until_its_erasure(pool: sqlx::PgPool) {
    let mut s = shared(pool).await;
    let cap = ambre_core::Count::<ambre_core::Octets>::new(1000);
    let config = Config {
        storage_cap: crate::storage_cap::StorageCap::Bytes(cap),
        ..(*s.state.config).clone()
    };
    Arc::get_mut(&mut s.state).expect("one owner").config = Arc::new(config);
    crate::db::insert_update(
        &s.state.db,
        &crate::db::NewUpdate {
            document_id: &s.doc,
            author_pubkey: &ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array([1; 32]),
            snapshot_id: &Id::<ambre_core::id::Snapshot>::mint(),
            clock: ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::new(1),
            seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
        },
        &ambre_core::ObjectKey::new("updates/1".to_owned()),
        ambre_core::Count::<ambre_core::Octets>::new(640),
    )
    .await
    .unwrap();
    let counted = || async {
        crate::db::stored_bytes_of_user(&s.state.db, &s.owner)
            .await
            .unwrap()
            .get()
    };

    delete(&s.state, s.owner, s.doc).await;
    assert_eq!(counted().await, 640);
    assert_eq!(trash_of(&s.state, s.owner).await[0]["stored_bytes"], 640);

    erase_as(&s.state, s.owner, s.doc).await;
    assert_eq!(counted().await, 0);
}

/// `SRV-453`: the migration runs on a relay that holds documents, and leaves
/// each of them live.
#[sqlx::test(migrations = false)]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_migration_leaves_every_document_of_a_relay_live(pool: sqlx::PgPool) {
    const TRASH: i64 = 20_261_225_040_000;
    let all = sqlx::migrate!("./migrations");
    let part = |new: bool| sqlx::migrate::Migrator {
        migrations: all
            .iter()
            .filter(|m| new || m.version < TRASH)
            .cloned()
            .collect(),
        ..sqlx::migrate::Migrator::DEFAULT
    };
    part(false).run(&pool).await.unwrap();
    let owner = create_test_user(&pool, "before@ambre.app").await;
    let doc = create_test_document(&pool, owner, "prose").await;

    part(true).run(&pool).await.unwrap();

    let listed = crate::db::list_documents_for_user(&pool, &owner, crate::db::Shelf::Live)
        .await
        .unwrap();
    assert_eq!(listed.iter().map(|d| d.id).collect::<Vec<_>>(), [doc]);
}

/// `ZK-071`: a delete changes the date of the document row, and no other
/// column of it, no member row, no log entry and no mark.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_trash_adds_one_date_to_a_document(pool: sqlx::PgPool) {
    let s = shared(pool).await;
    let snapshot = || async {
        let whole: serde_json::Value = sqlx::query_scalar(
            "SELECT jsonb_build_object( \
               'documents', (SELECT jsonb_agg(to_jsonb(d) - 'trashed_at') FROM documents d), \
               'members', (SELECT jsonb_agg(to_jsonb(m)) FROM document_members m), \
               'log', (SELECT count(*) FROM document_membership_log), \
               'marks', (SELECT count(*) FROM document_deletions))",
        )
        .fetch_one(&s.state.db)
        .await
        .unwrap();
        whole
    };
    let before = snapshot().await;
    delete(&s.state, s.owner, s.doc).await;
    assert_eq!(snapshot().await, before);
}

/// Begins a copy as `owner` through the create route.
async fn draft(state: &Arc<AppState>, owner: Id<User>) -> Id<Document> {
    let doc = Id::<Document>::mint();
    let body = crate::extract::Json::new(routes::CreateDocumentRequest {
        doc_type: ambre_core::DocType::Prose,
        name_enc: None,
        doc_key_enc: ambre_core::Encoded::new([6; 32].to_vec()),
        document_id: Some(doc),
        entry: None,
        seal: None,
        space: ambre_core::DocumentScope::Personal,
        draft: ambre_core::Draft::InTheMaking,
    });
    let made = routes::create_document(State(state.clone()), session(owner), body).await;
    assert_eq!(status(made), StatusCode::OK);
    doc
}

fn lists(rows: &[serde_json::Value], doc: Id<Document>) -> bool {
    let id = doc.to_string();
    rows.iter()
        .any(|row| row.as_object().unwrap().values().any(|v| v == &id))
}

/// `SRV-462`: a copy in the making is in no list, and its name puts it at the
/// home of its owner.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_copy_shows_once_it_has_its_name(pool: sqlx::PgPool) {
    let s = shared(pool).await;
    let copy = draft(&s.state, s.owner).await;
    assert!(lists(&home_of(&s.state, s.owner).await, s.doc));
    assert!(!lists(&home_of(&s.state, s.owner).await, copy));
    assert!(!lists(&trash_of(&s.state, s.owner).await, copy));

    let name = crate::extract::Json::new(routes::RenameDocumentRequest {
        name_enc: ambre_core::Encoded::new(vec![1; 48]),
    });
    let named = routes::rename_document(
        State(s.state.clone()),
        session(s.owner),
        PathId::new(copy),
        name,
    )
    .await;
    assert_eq!(status(named), StatusCode::OK);
    assert!(lists(&home_of(&s.state, s.owner).await, copy));
}

/// `SRV-463`: the delete of a copy in the making erases it at once, with its
/// objects, and it never enters the trash. A stranger changes nothing.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_failed_copy_leaves_no_document_and_no_object(pool: sqlx::PgPool) {
    let s = shared(pool).await;
    let copy = draft(&s.state, s.owner).await;
    s.stub.put(object(&s.state, &copy));

    let refused = delete(&s.state, s.editor, copy).await;
    assert!(refused.is_client_error());
    assert!(held(&s.state, &copy).await);

    assert_eq!(delete(&s.state, s.owner, copy).await, StatusCode::OK);
    assert!(!held(&s.state, &copy).await);
    assert_eq!(
        s.stub.keys(),
        [object(&s.state, &s.doc)],
        "only the source keeps its object"
    );
    assert!(!lists(&trash_of(&s.state, s.owner).await, copy));
}

/// `SRV-463`, `SRV-464`: the pass erases a copy given up a day ago. It leaves
/// the one a client may still write, and one as old that has its name.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_pass_erases_a_copy_given_up(pool: sqlx::PgPool) {
    let s = shared(pool).await;
    let old = draft(&s.state, s.owner).await;
    let young = draft(&s.state, s.owner).await;
    let named = draft(&s.state, s.owner).await;
    for (doc, hours) in [(old, 25), (young, 23), (named, 25)] {
        sqlx::query(
            "UPDATE documents SET draft_since = draft_since - make_interval(hours => $2) WHERE id = $1",
        )
        .bind(crate::db::id_to_uuid(doc))
        .bind(hours)
        .execute(&s.state.db)
        .await
        .unwrap();
    }
    let name = crate::extract::Json::new(routes::RenameDocumentRequest {
        name_enc: ambre_core::Encoded::new(vec![1; 48]),
    });
    let renamed = routes::rename_document(
        State(s.state.clone()),
        session(s.owner),
        PathId::new(named),
        name,
    )
    .await;
    assert_eq!(status(renamed), StatusCode::OK);

    erase_overdue(&s.state).await;

    assert!(!held(&s.state, &old).await);
    assert!(held(&s.state, &young).await);
    assert!(held(&s.state, &named).await);
    assert!(held(&s.state, &s.doc).await);
}
