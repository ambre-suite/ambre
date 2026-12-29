//! The deletion of an account against the database tier. The tests hold what
//! it waits for, what it takes, its races and what the members who stay read.

use super::*;
use ambre_core::DeletionStanding;
use ambre_protocol::account_deletion::DeletionPlan;

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use ed25519_dalek::{Signer as _, SigningKey};
use serde_json::{Value, json};

use ambre_core::id::{Channel, Document, Meta, Org, Segment, Session, Space};
use ambre_core::{Encoded, FixedBytes, Instant, MasterKeySalt, Role, UnixSec, Visibility};

use crate::sessions::tests::Device;
use crate::test_helpers::{
    S3Stub, create_test_document, create_test_user, deletion_marked, make_sweeps_due, offline_s3,
    test_app_state, with_s3,
};

/// The salt every test account is sealed under.
const SALT: [u8; 32] = [2; 32];

/// One person: their account, their signing key and a device signed in.
struct Person {
    id: Id<User>,
    signing: SigningKey,
    device: Device,
}

impl Person {
    async fn new(state: &Arc<AppState>, email: &str) -> Self {
        let id = create_test_user(&state.db, email).await;
        let signing = SigningKey::from_bytes(&[id.as_bytes()[0]; 32]);
        let public = FixedBytes::from_array(signing.verifying_key().to_bytes());
        let device = Device::signed_in_under(state, id, public).await;
        Self {
            id,
            signing,
            device,
        }
    }

    fn proof(&self, salt: [u8; 32]) -> Value {
        let salt = FixedBytes::<MasterKeySalt>::from_array(salt);
        let signature = self
            .signing
            .sign(deletion_transcript(&self.id, &salt).as_bytes());
        let deletion = AccountDeletion {
            sealed_under: salt,
            signature: FixedBytes::from_array(signature.to_bytes()),
        };
        serde_json::to_value(deletion).unwrap()
    }

    async fn delete(&self) -> StatusCode {
        let body = Some(self.proof(SALT));
        let uri = "/api/account/deletion";
        self.device.send(Method::POST, uri, body).await.0
    }

    async fn plan(&self) -> DeletionPlan {
        let uri = "/api/account/deletion";
        let (status, plan) = self.device.send_raw(Method::GET, uri, None).await;
        assert_eq!(status, StatusCode::OK);
        postcard::from_bytes(&plan).unwrap()
    }

    /// The standing the plan gives `document`, or none.
    async fn standing(&self, document: Id<Document>) -> Option<DeletionStanding> {
        let plan = self.plan().await;
        let listed = plan.documents.iter().find(|held| held.id == document);
        listed.map(|held| held.standing)
    }
}

async fn world(pool: sqlx::PgPool) -> (Arc<AppState>, S3Stub, Person, Person) {
    let stub = S3Stub::spawn([]).await;
    let state = with_s3(
        test_app_state(pool).await.as_ref(),
        offline_s3(Some(&stub.endpoint)),
    );
    let alice = Person::new(&state, "alice@ambre.app").await;
    let bob = Person::new(&state, "bob@ambre.app").await;
    (state, stub, alice, bob)
}

/// Adds `member` to `document`, under a key copy `by` wrapped.
async fn add(
    state: &AppState,
    document: Id<Document>,
    member: Id<User>,
    role: Role,
    by: Id<User>,
) -> Result<(), AppError> {
    let row = db::NewMember {
        user_id: &member,
        role,
        doc_key_enc: &Encoded::new([6; 32].to_vec()),
        invited_by: &by,
    };
    db::add_document_member(&state.db, &document, &row, &[]).await
}

async fn leave(
    state: &AppState,
    document: Id<Document>,
    member: Id<User>,
) -> Result<db::Removed, AppError> {
    let entries = db::RemovalEntries::default();
    let due = crate::deletion::sweep_due(state);
    db::remove_document_member(&state.db, &document, &member, &entries, due).await
}

/// A space `owner` holds, with one channel.
struct SpaceOf {
    space: Id<Document>,
    meta: Id<Document>,
    segment: Id<Document>,
}

async fn space(state: &AppState, owner: Id<User>, visibility: Visibility) -> SpaceOf {
    let space = create_test_document(&state.db, owner, "murmure").await;
    db::register_space(&state.db, &Id::<Space>::from_document(space))
        .await
        .unwrap();
    let meta = create_test_document(&state.db, owner, "murmure").await;
    let segment = create_test_document(&state.db, owner, "murmure").await;
    let new = db::NewChannel {
        channel_id: Id::<Channel>::mint(),
        space_id: Id::<Space>::from_document(space),
        visibility,
        meta_id: Id::<Meta>::from_document(meta),
        segment_id: Id::<Segment>::from_document(segment),
    };
    db::register_channel(&state.db, &new).await.unwrap();
    SpaceOf {
        space,
        meta,
        segment,
    }
}

async fn owner_of(state: &AppState, document: Id<Document>) -> Id<User> {
    let row = db::get_document(&state.db, &document).await.unwrap();
    row.unwrap().owner_id
}

async fn is_deleted(state: &AppState, user: Id<User>) -> bool {
    db::account_deleted(&state.db, &user).await.unwrap()
}

/// `SRV-474`: a document held alone goes, one shared with no other owner
/// waits, and one with another owner is left. A trashed one goes, shared or
/// not. The channel of a space the user holds follows the space.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_plan_says_what_the_deletion_asks_of_each_document(pool: sqlx::PgPool) {
    let (state, _stub, alice, bob) = world(pool).await;
    let alone = create_test_document(&state.db, alice.id, "prose").await;
    let shared = create_test_document(&state.db, alice.id, "trame").await;
    add(&state, shared, bob.id, Role::Editor, alice.id)
        .await
        .unwrap();
    let joint = create_test_document(&state.db, alice.id, "toile").await;
    add(&state, joint, bob.id, Role::Owner, alice.id)
        .await
        .unwrap();
    let foreign = create_test_document(&state.db, bob.id, "prose").await;
    add(&state, foreign, alice.id, Role::Editor, bob.id)
        .await
        .unwrap();
    let trashed = create_test_document(&state.db, alice.id, "prose").await;
    add(&state, trashed, bob.id, Role::Editor, alice.id)
        .await
        .unwrap();
    db::trash_document(&state.db, &trashed, None).await.unwrap();
    let held = space(&state, alice.id, Visibility::Private).await;
    add(&state, held.space, bob.id, Role::Editor, alice.id)
        .await
        .unwrap();

    for (document, standing) in [
        (alone, Some(DeletionStanding::Goes)),
        (shared, Some(DeletionStanding::Settle)),
        (joint, Some(DeletionStanding::Leave)),
        (foreign, Some(DeletionStanding::Leave)),
        (trashed, Some(DeletionStanding::Goes)),
        (held.space, Some(DeletionStanding::Settle)),
        (held.meta, None),
        (held.segment, None),
    ] {
        assert_eq!(alice.standing(document).await, standing);
    }
    assert_eq!(
        bob.standing(alone).await,
        None,
        "another account's document"
    );
}

/// `SRV-474`: a shared space and a shared private channel wait, and the
/// delete the dialog sends settles each one. Both then wait in the trash, and
/// go with the account.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_delete_settles_a_shared_space_and_a_shared_channel(pool: sqlx::PgPool) {
    let (state, _stub, alice, bob) = world(pool).await;
    let own = space(&state, alice.id, Visibility::Private).await;
    add(&state, own.space, bob.id, Role::Editor, alice.id)
        .await
        .unwrap();
    // A private channel Alice alone owns, in a space that is not hers.
    let of_bob = space(&state, bob.id, Visibility::Private).await;
    let other = space(&state, alice.id, Visibility::Private).await;
    let channel = db::channel_of_document(&state.db, &other.meta)
        .await
        .unwrap()
        .unwrap();
    sqlx::query("UPDATE channels SET space_id = $1 WHERE id = $2")
        .bind(db::id_to_uuid(of_bob.space))
        .bind(db::id_to_uuid(channel))
        .execute(&state.db)
        .await
        .unwrap();
    add(&state, other.meta, bob.id, Role::Editor, alice.id)
        .await
        .unwrap();

    for (document, uri) in [
        (own.space, format!("/api/documents/{}", own.space)),
        (other.meta, format!("/api/channels/{channel}")),
    ] {
        assert_eq!(
            alice.standing(document).await,
            Some(DeletionStanding::Settle)
        );
        let (status, _) = alice.device.send(Method::DELETE, &uri, None).await;
        assert!(status.is_success(), "{uri}: {status}");
        assert_eq!(alice.standing(document).await, Some(DeletionStanding::Goes));
    }
    assert_eq!(alice.delete().await, StatusCode::OK);
    for document in [own.space, own.meta, other.meta, other.segment] {
        let begun = crate::test_helpers::deletion_marked(&state.db, document).await;
        assert!(begun);
    }
}

/// `SRV-475`: while a document waits for its transfer, or for the departure
/// of the user, the deletion is refused and writes nothing. So is it while an
/// organization has no other owner.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_deletion_waits_until_everything_shared_is_settled(pool: sqlx::PgPool) {
    let (state, _stub, alice, bob) = world(pool).await;
    let alone = create_test_document(&state.db, alice.id, "prose").await;
    let shared = create_test_document(&state.db, alice.id, "prose").await;
    add(&state, shared, bob.id, Role::Editor, alice.id)
        .await
        .unwrap();
    assert_eq!(alice.delete().await, StatusCode::CONFLICT, "to transfer");
    add(&state, shared, bob.id, Role::Owner, alice.id)
        .await
        .unwrap();
    assert_eq!(alice.delete().await, StatusCode::CONFLICT, "to leave");
    leave(&state, shared, alice.id).await.unwrap();
    let org = Id::<Org>::mint();
    for sql in [
        "INSERT INTO organizations (id, name, org_pubkey) VALUES ($1, 'Acme', '\\x00')",
        "INSERT INTO organization_members (org_id, user_id, role) \
         SELECT $1, id, 'owner' FROM users WHERE email = 'alice@ambre.app'",
    ] {
        let q = sqlx::query(sql).bind(db::id_to_uuid(org));
        q.execute(&state.db).await.unwrap();
    }
    assert_eq!(alice.plan().await.organizations, ["Acme"]);
    assert_eq!(alice.delete().await, StatusCode::CONFLICT, "one owner");
    assert!(!is_deleted(&state, alice.id).await);
    assert!(!deletion_marked(&state.db, alone).await);

    sqlx::query("DELETE FROM organizations")
        .execute(&state.db)
        .await
        .unwrap();
    assert_eq!(alice.delete().await, StatusCode::OK);
    assert!(deletion_marked(&state.db, alone).await);
    assert!(!deletion_marked(&state.db, shared).await);
}

/// `SRV-476`: a session alone deletes nothing, nor does a proof of another
/// key, nor one made over a seal the account no longer holds.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_deletion_without_the_proof_of_the_account_is_refused(pool: sqlx::PgPool) {
    let (state, _stub, alice, bob) = world(pool).await;
    let mut forged = alice.proof(SALT);
    forged["signature"] = bob.proof(SALT)["signature"].clone();
    for (body, refused) in [
        (forged, StatusCode::UNPROCESSABLE_ENTITY),
        (alice.proof([9; 32]), StatusCode::CONFLICT),
    ] {
        let uri = "/api/account/deletion";
        let (status, _) = alice.device.send(Method::POST, uri, Some(body)).await;
        assert_eq!(status, refused);
    }
    assert!(!is_deleted(&state, alice.id).await);
}

/// `SRV-477`, `ZK-073`: the row keeps the public keys, and nothing else of
/// the person. A member who stays still reads the key that wrapped their copy.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_deleted_account_keeps_its_public_keys_alone(pool: sqlx::PgPool) {
    let (state, _stub, alice, bob) = world(pool).await;
    let shared = create_test_document(&state.db, alice.id, "prose").await;
    add(&state, shared, bob.id, Role::Owner, alice.id)
        .await
        .unwrap();
    leave(&state, shared, alice.id).await.unwrap();
    let keys = "SELECT signing_pubkey || exchange_pubkey || xwing_pubkey || mldsa_pubkey \
                FROM users WHERE id = $1";
    let public = async || -> Vec<u8> {
        let q = sqlx::query_scalar(keys).bind(db::id_to_uuid(alice.id));
        q.fetch_one(&state.db).await.unwrap()
    };
    let before = public().await;
    assert_eq!(alice.delete().await, StatusCode::OK);
    assert_eq!(public().await, before);

    let members = db::list_document_members(&state.db, &shared).await.unwrap();
    assert_eq!(members.len(), 1);
    assert_eq!(members[0].user_id, bob.id);
    assert_eq!(
        members[0].wrapper_exchange_pubkey,
        Some(FixedBytes::from_array([4; 32])),
        "the copy Alice wrapped still opens"
    );

    let row: Value = sqlx::query_scalar(
        "SELECT to_jsonb(u) - ARRAY['id', 'signing_pubkey', 'exchange_pubkey', 'xwing_pubkey', \
         'mldsa_pubkey', 'deleted_at'] FROM users u WHERE id = $1",
    )
    .bind(db::id_to_uuid(alice.id))
    .fetch_one(&state.db)
    .await
    .unwrap();
    for (column, value) in row.as_object().unwrap() {
        let kept = match column.as_str() {
            "email" => json!(format!("deleted-{}@invalid.local", alice.id)),
            "display_name" => json!("Deleted account"),
            "email_verified" => json!(false),
            _ => Value::Null,
        };
        assert_eq!(*value, kept, "{column}");
    }
}

/// `SRV-478`: each document held alone, one in the trash and a space with its
/// channels are marked by the deletion itself. The pass then erases their
/// objects and rows, even when the store failed the first time.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_documents_of_a_deleted_account_go_without_waiting(pool: sqlx::PgPool) {
    let (state, stub, alice, _bob) = world(pool).await;
    let alone = create_test_document(&state.db, alice.id, "prose").await;
    let trashed = create_test_document(&state.db, alice.id, "prose").await;
    db::trash_document(&state.db, &trashed, None).await.unwrap();
    let held = space(&state, alice.id, Visibility::Private).await;
    let all = [alone, trashed, held.space, held.meta, held.segment];
    for doc in all {
        stub.put(format!(
            "{}/documents/{doc}/media/m1",
            state.config.s3_env_prefix
        ));
    }
    assert_eq!(alice.delete().await, StatusCode::OK);
    for doc in all {
        assert!(deletion_marked(&state.db, doc).await);
    }

    // The relay stopped here: another one, whose store answers nothing, then
    // one whose store is back.
    let down = with_s3(&state, offline_s3(Some("http://127.0.0.1:1")));
    crate::deletion::finish_deletions(&down).await;
    assert_eq!(stub.keys().len(), all.len());
    crate::deletion::finish_deletions(&state).await;
    assert_eq!(stub.keys(), Vec::<String>::new());
    for doc in all {
        assert!(db::get_document(&state.db, &doc).await.unwrap().is_none());
    }
}

/// `SRV-479`: every device of the account is signed out, and its renewal says
/// that the account is deleted. The device of another account is not.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn every_device_of_a_deleted_account_learns_it(pool: sqlx::PgPool) {
    let (state, _stub, mut alice, mut bob) = world(pool).await;
    let key = FixedBytes::from_array(alice.signing.verifying_key().to_bytes());
    let mut away = Device::signed_in_under(&state, alice.id, key).await;
    assert_eq!(alice.delete().await, StatusCode::OK);
    for device in [&mut alice.device, &mut away] {
        let (status, code) = device.renew().await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(code, "ACCOUNT_DELETED");
    }
    assert_eq!(bob.device.renew().await.0, StatusCode::OK);
    let live: i64 = sqlx::query_scalar("SELECT count(*) FROM sessions WHERE user_id = $1")
        .bind(db::id_to_uuid(alice.id))
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(live, 0);
}

/// `SRV-480`: a token minted before the deletion writes nothing for the
/// account after it: no document, no picture, no session.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_late_token_gives_a_deleted_account_nothing(pool: sqlx::PgPool) {
    let (state, _stub, alice, _bob) = world(pool).await;
    assert_eq!(alice.delete().await, StatusCode::OK);

    let kind = ambre_core::DocType::Prose;
    let draft = ambre_core::Draft::Whole;
    let created = db::create_document(&state.db, &alice.id, kind, None, None, draft).await;
    assert!(matches!(created, Err(AppError::NotFound { .. })));
    let avatar = Id::<ambre_core::id::Avatar>::mint();
    let pictured = db::set_avatar(&state.db, &alice.id, Some(&avatar)).await;
    assert!(matches!(pictured, Err(AppError::NotFound { .. })));
    let opened: Result<Id<Session>, _> =
        db::open_session(&state.db, &alice.id, db::SignedIn::Now).await;
    assert!(matches!(opened, Err(AppError::AccountDeleted)));
    assert_eq!(alice.delete().await, StatusCode::UNAUTHORIZED, "once");
}

/// `SRV-480`: an invitation that races the deletion either stops it, or finds
/// no such account. A deleted account never holds a row.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_invitation_that_races_the_deletion_leaves_no_row(pool: sqlx::PgPool) {
    let (state, _stub, _alice, bob) = world(pool).await;
    let document = create_test_document(&state.db, bob.id, "prose").await;
    for round in 0..20 {
        let carol = create_test_user(&state.db, &format!("carol{round}@ambre.app")).await;
        let salt = FixedBytes::<MasterKeySalt>::from_array(SALT);
        let due = Instant::<UnixSec>::new(0);
        let (invited, deleted) = tokio::join!(
            add(&state, document, carol, Role::Editor, bob.id),
            db::delete_account(&state.db, &carol, db::Asked::Owner(&salt), due),
        );
        let row = db::member_role(&state.db, &document, &carol).await.unwrap();
        assert_eq!(row.is_some(), invited.is_ok(), "round {round}");
        assert_eq!(deleted.is_ok(), invited.is_err(), "round {round}");
        if let Err(e) = invited {
            assert!(matches!(e, AppError::NotFound { .. }), "{e}");
        }
    }
}

/// `SRV-475`: two owners who delete their accounts at once each leave a
/// document they share. One of them leaves, and the other must settle it.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn two_owners_who_go_at_once_leave_one_to_settle(pool: sqlx::PgPool) {
    let (state, _stub, alice, bob) = world(pool).await;
    let carol = create_test_user(&state.db, "carol@ambre.app").await;
    let shared = create_test_document(&state.db, alice.id, "prose").await;
    add(&state, shared, bob.id, Role::Owner, alice.id)
        .await
        .unwrap();
    add(&state, shared, carol, Role::Editor, alice.id)
        .await
        .unwrap();
    let (a, b) = tokio::join!(
        leave(&state, shared, alice.id),
        leave(&state, shared, bob.id)
    );
    assert_ne!(a.is_ok(), b.is_ok());
    let (gone, stays) = if a.is_ok() {
        (alice, bob)
    } else {
        (bob, alice)
    };
    assert_eq!(gone.delete().await, StatusCode::OK);
    assert_eq!(stays.standing(shared).await, Some(DeletionStanding::Settle));
    assert_eq!(stays.delete().await, StatusCode::CONFLICT);
}

/// `SRV-481`: a picture put after the deletion, through a link handed out
/// before it, goes once that link can write no more.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_pictures_of_a_deleted_account_are_swept_twice(pool: sqlx::PgPool) {
    let (state, stub, alice, bob) = world(pool).await;
    let picture = |user: Id<User>| {
        let branch = s3::format_s3_avatar_prefix(&state.config.s3_env_prefix, &user);
        format!(
            "{}{}",
            branch.as_str(),
            Id::<ambre_core::id::Avatar>::mint()
        )
    };
    let kept = picture(bob.id);
    stub.put(kept.clone());
    stub.put(picture(alice.id));
    assert_eq!(alice.delete().await, StatusCode::OK);
    assert_eq!(stub.keys(), vec![kept.clone()]);

    stub.put(picture(alice.id));
    finish_erasures(&state).await;
    assert_eq!(stub.keys().len(), 2, "a link can still write");
    sqlx::query("UPDATE account_erasures SET sweep_due = 0")
        .execute(&state.db)
        .await
        .unwrap();
    finish_erasures(&state).await;
    assert_eq!(stub.keys(), vec![kept]);
    let due = db::due_account_erasures(&state.db, s3::unix_now(), PASS_LIMIT).await;
    assert_eq!(due.unwrap(), Vec::new());
}

/// `SRV-482`: what the account created and left counts against an owner who
/// stays: the owner of the document, or of the space of a channel.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn what_a_deleted_account_created_moves_to_an_owner_who_stays(pool: sqlx::PgPool) {
    let (state, _stub, alice, bob) = world(pool).await;
    let shared = create_test_document(&state.db, alice.id, "prose").await;
    let held = space(&state, alice.id, Visibility::Public).await;
    for document in [shared, held.space] {
        add(&state, document, bob.id, Role::Owner, alice.id)
            .await
            .unwrap();
        leave(&state, document, alice.id).await.unwrap();
    }
    // A direct message Alice began: its creator is what tells whom it
    // answers for (`SRV-430`).
    let direct = create_test_document(&state.db, alice.id, "murmure").await;
    let channel = uuid::Uuid::new_v4();
    for sql in [
        "INSERT INTO channels (id, space_id, is_public) VALUES ($1, NULL, false)",
        "INSERT INTO channel_documents (document_id, channel_id, kind) \
         SELECT m.document_id, $1, 'meta' FROM document_members m \
         JOIN documents d ON d.id = m.document_id \
         WHERE d.doc_type = 'murmure' AND NOT EXISTS \
           (SELECT 1 FROM channel_documents k WHERE k.document_id = d.id) \
           AND NOT EXISTS (SELECT 1 FROM spaces s WHERE s.id = d.id)",
    ] {
        let q = sqlx::query(sql).bind(channel);
        q.execute(&state.db).await.unwrap();
    }
    add(&state, direct, bob.id, Role::Editor, alice.id)
        .await
        .unwrap();
    sqlx::query("UPDATE document_members SET role = 'editor' WHERE document_id = $1")
        .bind(db::id_to_uuid(direct))
        .execute(&state.db)
        .await
        .unwrap();
    leave(&state, direct, alice.id).await.unwrap();

    assert_eq!(alice.delete().await, StatusCode::OK);
    for document in [shared, held.space, held.meta, held.segment] {
        assert_eq!(owner_of(&state, document).await, bob.id);
    }
    assert_eq!(owner_of(&state, direct).await, alice.id);
    make_sweeps_due(&state.db).await;
    crate::deletion::finish_deletions(&state).await;
    for document in [shared, held.space, held.meta, held.segment, direct] {
        let row = db::get_document(&state.db, &document).await.unwrap();
        assert!(row.is_some(), "what others hold stays");
    }
}

/// `SRV-483`: a member leaves a document in the trash of another, whose owner
/// alone could otherwise free them. They still read nothing of it.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_member_leaves_a_document_in_the_trash(pool: sqlx::PgPool) {
    let (state, _stub, alice, bob) = world(pool).await;
    let document = create_test_document(&state.db, bob.id, "prose").await;
    add(&state, document, alice.id, Role::Editor, bob.id)
        .await
        .unwrap();
    db::trash_document(&state.db, &document, None)
        .await
        .unwrap();
    assert_eq!(
        alice.standing(document).await,
        Some(DeletionStanding::Leave)
    );

    let head = format!("/api/documents/{document}/departure");
    let (status, answer) = alice.device.send(Method::GET, &head, None).await;
    assert_eq!(
        (status, &answer["role"]),
        (StatusCode::OK, &json!("editor"))
    );
    let share = |user: Id<User>| format!("/api/documents/{document}/share/{user}");
    let (status, refusal) = alice
        .device
        .send(Method::DELETE, &share(bob.id), Some(json!({})))
        .await;
    assert_eq!(
        status,
        StatusCode::LOCKED,
        "the trash refuses any other act: {refusal}"
    );
    let (status, _) = alice
        .device
        .send(Method::DELETE, &share(alice.id), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = alice.device.send(Method::GET, &head, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(alice.delete().await, StatusCode::OK);
}

/// `SRV-484`: the person signs up again under the same identity and address,
/// and gets another account, which holds nothing.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_same_address_signs_up_again_to_an_empty_account(pool: sqlx::PgPool) {
    let (state, _stub, alice, _bob) = world(pool).await;
    let issuer = openidconnect::IssuerUrl::new("https://id.example".into()).unwrap();
    sqlx::query(
        "UPDATE users SET oidc_provider = 'oidc', oidc_issuer = $2, oidc_subject = 'alice', \
         email_verified = true WHERE id = $1",
    )
    .bind(db::id_to_uuid(alice.id))
    .bind(issuer.as_str())
    .execute(&state.db)
    .await
    .unwrap();
    assert_eq!(alice.delete().await, StatusCode::OK);

    let again = db::sign_in_from_oidc(
        &state.db,
        ambre_core::OidcProvider::Oidc,
        &issuer,
        &openidconnect::SubjectIdentifier::new("alice".into()),
        &ambre_core::Email::from("alice@ambre.app"),
        &ambre_core::Validated::<ambre_core::DisplayName>::parse("Alice").unwrap(),
    )
    .await
    .unwrap();
    assert_ne!(again.user.id, alice.id);
    assert!(again.user.master_key_enc.is_none());
    assert!(is_deleted(&state, alice.id).await);
}
