use super::*;
use crate::state::Config;
use crate::test_helpers::{
    S3Stub, create_test_document, create_test_user, offline_s3, test_app_state, with_s3,
};
use ambre_core::id::{Document, Id, Snapshot};
use std::sync::Arc;

/// The state of the tests under `retention`, its objects in `stub`.
async fn state_keeping(pool: sqlx::PgPool, stub: &S3Stub, retention: Retention) -> Arc<AppState> {
    let base = test_app_state(pool).await;
    let mut state = with_s3(&base, offline_s3(Some(&stub.endpoint)));
    let config = Config {
        retention,
        ..(*state.config).clone()
    };
    Arc::get_mut(&mut state).expect("one owner").config = Arc::new(config);
    state
}

/// A document of `kind`, created `age_days` ago, with one object.
async fn aged(state: &AppState, stub: &S3Stub, kind: &str, age_days: i32) -> Id<Document> {
    let owner = create_test_user(&state.db, &format!("{kind}{age_days}@ambre.app")).await;
    let doc = create_test_document(&state.db, owner, kind).await;
    sqlx::query(
        "UPDATE documents SET created_at = now() - make_interval(days => $2) WHERE id = $1",
    )
    .bind(crate::db::id_to_uuid(doc))
    .bind(age_days)
    .execute(&state.db)
    .await
    .unwrap();
    let key = crate::s3::format_s3_snapshot_key(
        &state.config.s3_env_prefix,
        &doc,
        &Id::<Snapshot>::mint(),
    );
    stub.put(key.as_str().to_owned());
    doc
}

async fn held(state: &AppState, doc: &Id<Document>) -> bool {
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM documents WHERE id = $1")
        .bind(crate::db::id_to_uuid(*doc))
        .fetch_one(&state.db)
        .await
        .unwrap();
    n == 1
}

fn objects_of(stub: &S3Stub, doc: &Id<Document>) -> usize {
    stub.keys()
        .iter()
        .filter(|k| k.contains(&doc.to_string()))
        .count()
}

/// Backdates the record of the retention past the warning window.
async fn window_passed(state: &AppState) {
    sqlx::query("UPDATE instance_retention SET set_at = set_at - $1")
        .bind(i64::try_from(ONE_DAY.times(8).get()).unwrap())
        .execute(&state.db)
        .await
        .unwrap();
}

/// `SRV-387`: a Prose document created before the retention goes, its
/// objects with it, through the delete path. A younger one stays.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_expired_document_goes_with_its_objects(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let keep = Retention::Keep(ONE_DAY.times(30));
    let state = state_keeping(pool, &stub, keep).await;
    record(&state.db, keep).await.unwrap();
    window_passed(&state).await;
    let old = aged(&state, &stub, "prose", 40).await;
    let young = aged(&state, &stub, "trame", 10).await;

    delete_expired(&state).await;

    assert!(!held(&state, &old).await);
    assert_eq!(objects_of(&stub, &old), 0);
    assert!(held(&state, &young).await);
    assert_eq!(objects_of(&stub, &young), 1);
}

/// `SRV-382`: a Murmure document and a settings document older than the
/// retention stay, while a Toile document of the same age goes.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn only_prose_trame_and_toile_documents_expire(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let keep = Retention::Keep(ONE_DAY.times(30));
    let state = state_keeping(pool, &stub, keep).await;
    record(&state.db, keep).await.unwrap();
    window_passed(&state).await;
    let channel = aged(&state, &stub, "murmure", 400).await;
    let settings = aged(&state, &stub, "settings", 401).await;
    let board = aged(&state, &stub, "toile", 402).await;

    delete_expired(&state).await;

    assert!(held(&state, &channel).await);
    assert!(held(&state, &settings).await);
    assert!(!held(&state, &board).await);
}

/// `SRV-388`: a retention set on a running instance deletes nothing
/// before the warning window has passed since it took its value. A start
/// with the same value keeps that time, and a new value moves it.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_retention_set_on_a_running_instance_waits_out_the_warning_window(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let keep = Retention::Keep(ONE_DAY.times(30));
    let state = state_keeping(pool, &stub, keep).await;
    record(&state.db, keep).await.unwrap();
    let old = aged(&state, &stub, "prose", 400).await;

    delete_expired(&state).await;
    assert!(held(&state, &old).await, "the window holds the delete");

    window_passed(&state).await;
    let dated = crate::db::retention_set_at(&state.db).await.unwrap();
    record(&state.db, keep).await.unwrap();
    assert_eq!(crate::db::retention_set_at(&state.db).await.unwrap(), dated);
    let shorter = Retention::Keep(ONE_DAY.times(20));
    record(&state.db, shorter).await.unwrap();
    assert_ne!(crate::db::retention_set_at(&state.db).await.unwrap(), dated);

    record(&state.db, keep).await.unwrap();
    window_passed(&state).await;
    delete_expired(&state).await;
    assert!(!held(&state, &old).await, "past the window it goes");
}

/// `SRV-389`: with no retention, the record is cleared and a document of
/// any age stays.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_unset_retention_deletes_nothing(pool: sqlx::PgPool) {
    let stub = S3Stub::spawn([]).await;
    let state = state_keeping(pool, &stub, Retention::Unset).await;
    let keep = Retention::Keep(ONE_DAY.times(30));
    record(&state.db, keep).await.unwrap();
    window_passed(&state).await;
    record(&state.db, Retention::Unset).await.unwrap();
    assert_eq!(crate::db::retention_set_at(&state.db).await.unwrap(), None);
    let old = aged(&state, &stub, "prose", 4000).await;

    delete_expired(&state).await;

    assert!(held(&state, &old).await);
    assert_eq!(objects_of(&stub, &old), 1);
}
