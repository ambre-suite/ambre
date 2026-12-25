use super::*;

use std::sync::Arc;

use ambre_core::id::Document;
use ambre_core::{Encoded, Role};

use crate::test_helpers::{
    S3Stub, create_test_document, create_test_user, deletion_marked, offline_s3, test_app_state,
    with_s3,
};

fn command(line: &str) -> Result<Option<Command>, String> {
    Command::of(line.split_whitespace().map(str::to_owned))
}

/// `SRV-486`: no word starts the relay, and a word no command reads never
/// does.
#[test]
fn a_mistyped_command_prints_the_usage() {
    assert_eq!(command(""), Ok(None));
    let id = Id::<User>::mint();
    let line = format!("delete-account alice@ambre.app --with-shared --confirm {id}");
    assert_eq!(
        command(&line),
        Ok(Some(Command::DeleteAccount {
            account: "alice@ambre.app".to_owned(),
            shared: SharedDocuments::Delete,
            confirmed: Some(id),
        }))
    );
    for wrong in [
        "serve",
        "delete-account",
        "delete-account --with-shared",
        "delete-account alice@ambre.app --force",
        "delete-account alice@ambre.app --confirm",
        "delete-account alice@ambre.app --confirm yes",
    ] {
        assert_eq!(command(wrong), Err(USAGE.to_owned()), "{wrong}");
    }
}

/// A document of `owner` that `other` uses as `role`.
async fn shared(state: &AppState, owner: Id<User>, other: Id<User>, role: Role) -> Id<Document> {
    let document = create_test_document(&state.db, owner, "prose").await;
    let row = db::NewMember {
        user_id: &other,
        role,
        doc_key_enc: &Encoded::new([6; 32].to_vec()),
        invited_by: &owner,
    };
    db::add_document_member(&state.db, &document, &row, &[])
        .await
        .unwrap();
    document
}

async fn world(pool: sqlx::PgPool) -> (Arc<AppState>, S3Stub, Id<User>, Id<User>) {
    let stub = S3Stub::spawn([]).await;
    let state = with_s3(
        test_app_state(pool).await.as_ref(),
        offline_s3(Some(&stub.endpoint)),
    );
    let alice = create_test_user(&state.db, "alice@ambre.app").await;
    let bob = create_test_user(&state.db, "bob@ambre.app").await;
    (state, stub, alice, bob)
}

async fn say(state: &AppState, line: &str) -> Result<String, String> {
    run(state, command(line).unwrap().unwrap()).await
}

/// `SRV-485`: the first run changes nothing. A document others use refuses
/// the second, until the operator says to delete it.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_operator_deletes_an_account_in_two_runs(pool: sqlx::PgPool) {
    let (state, _stub, alice, bob) = world(pool).await;
    let alone = create_test_document(&state.db, alice, "prose").await;
    let used = shared(&state, alice, bob, Role::Editor).await;
    let deleted = || async { db::account_deleted(&state.db, &alice).await.unwrap() };

    let plan = say(&state, "delete-account Alice@ambre.app").await.unwrap();
    assert!(plan.contains(&format!("--confirm {alice}")), "{plan}");
    assert!(plan.contains("--with-shared"), "{plan}");
    let other = format!("delete-account alice@ambre.app --with-shared --confirm {bob}");
    say(&state, &other).await.unwrap_err();
    let refused = format!("delete-account alice@ambre.app --confirm {alice}");
    say(&state, &refused).await.unwrap_err();
    assert!(!deleted().await);
    assert!(!deletion_marked(&state.db, alone).await);

    let done = format!("delete-account {alice} --with-shared --confirm {alice}");
    say(&state, &done).await.unwrap();
    assert!(deleted().await);
    assert!(deletion_marked(&state.db, alone).await);
    assert!(deletion_marked(&state.db, used).await);
    let again = say(&state, &done).await.unwrap_err();
    assert!(again.contains("already"), "{again}");
}

/// `SRV-485`: the relay signs no departure, so the row stays on the document
/// of another owner, who signs its removal. It counts as no owner: the other
/// owner still has the document to settle.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_row_an_operator_left_counts_as_no_owner(pool: sqlx::PgPool) {
    let (state, _stub, alice, bob) = world(pool).await;
    let carol = create_test_user(&state.db, "carol@ambre.app").await;
    let joint = shared(&state, bob, alice, Role::Owner).await;
    let row = db::NewMember {
        user_id: &carol,
        role: Role::Editor,
        doc_key_enc: &Encoded::new([6; 32].to_vec()),
        invited_by: &bob,
    };
    db::add_document_member(&state.db, &joint, &row, &[])
        .await
        .unwrap();
    let line = format!("delete-account {alice} --confirm {alice}");
    say(&state, &line).await.unwrap();

    let role = db::member_role(&state.db, &joint, &alice).await.unwrap();
    assert_eq!(
        role,
        Some(Role::Owner),
        "the row waits for a signed removal"
    );
    let mut conn = state.db.acquire().await.unwrap();
    let held = db::holdings(&mut conn, &bob).await.unwrap();
    assert_eq!(held[0].standing, DeletionStanding::Settle);
    drop(conn);
    let entries = db::RemovalEntries::default();
    let due = crate::deletion::sweep_due(&state);
    let left = db::remove_document_member(&state.db, &joint, &bob, &entries, due).await;
    assert!(matches!(left, Err(AppError::Conflict { .. })));
    db::remove_document_member(&state.db, &joint, &alice, &entries, due)
        .await
        .expect("the owner who stays removes the row");
}
