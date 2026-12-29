use super::handlers::DeleteChannelRequest;
use super::*;
use crate::extract::PathId;
use ambre_core::Creation;
use ambre_core::{Ms, TimeSpan};

/// The signing key `user` registers, so an entry it signs checks against
/// the row and the session alike. One account holds one key (`SRV-293`),
/// so the key derives from the id, which a session alone carries.
fn signing_key_of(user: Id<User>) -> ed25519_dalek::SigningKey {
    use sha2::Digest as _;
    let seed: [u8; 32] = sha2::Sha256::digest(user.as_bytes()).into();
    ed25519_dalek::SigningKey::from_bytes(&seed)
}

/// A [`Creation`] answers as the JSON `bool` the field was: the four
/// answers keep their shape for every client that reads them.
#[test]
fn a_creation_answers_as_the_bool_it_was() {
    let segment = Id::<Segment>::from_document(Id::<Document>::from_bytes([1; 16]));
    let document = Id::<Document>::from_bytes([2; 16]);
    let channel = Id::<id::Channel>::from_bytes([3; 16]);
    let json = |value: serde_json::Result<String>| value.expect("json");
    assert_eq!(
        json(serde_json::to_string(&ClosedSegmentJson {
            active: segment,
            created: Creation::Created,
        })),
        format!(r#"{{"active":"{segment}","created":true}}"#)
    );
    assert_eq!(
        json(serde_json::to_string(&AmendmentsJson {
            amendments: document,
            created: Creation::Existing,
        })),
        format!(r#"{{"amendments":"{document}","created":false}}"#)
    );
    assert_eq!(
        json(serde_json::to_string(&ThreadJson {
            thread: document,
            created: Creation::Created,
            receipt: None,
        })),
        format!(r#"{{"thread":"{document}","created":true}}"#)
    );
    assert_eq!(
        json(serde_json::to_string(&DirectMessageJson {
            channel_id: channel,
            created: Creation::Existing,
        })),
        format!(r#"{{"channel_id":"{channel}","created":false}}"#)
    );
}

fn session(user_id: Id<User>) -> auth::AuthSession {
    auth::AuthSession {
        session: None,
        user_id,
        signing_pubkey: ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array(
            signing_key_of(user_id).verifying_key().to_bytes(),
        ),
    }
}

/// The entry `who` signs about themselves at `position` of `document`'s
/// log, in the form a request carries it. The relay walks no digest, so
/// the previous one is filler.
fn signed_entry(
    document: Id<Document>,
    position: u64,
    who: Id<User>,
    act: MembershipAct,
    role: Role,
) -> ambre_core::Encoded<ambre_core::EncodedLogEntry> {
    shaped_entry(document, position, who, act, role, |_| {})
}

/// The entry [`signed_entry`] writes, with `shape` applied to it before
/// `who` signs it.
fn shaped_entry(
    document: Id<Document>,
    position: u64,
    who: Id<User>,
    act: MembershipAct,
    role: Role,
    shape: crate::routes::tests::handler_tests::SlotPart,
) -> ambre_core::Encoded<ambre_core::EncodedLogEntry> {
    use ed25519_dalek::Signer;
    let key = signing_key_of(who);
    let mut entry = ambre_protocol::MembershipEntry {
        document,
        position: ambre_core::Seq::<ambre_protocol::LogPlaces>::new(position),
        member: who,
        member_key: ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array(
            key.verifying_key().to_bytes(),
        ),
        member_keys: crate::test_helpers::fixture_member_keys([4; 32]),
        // A seal commits to a copy of the key it names (`SYNC-376`).
        wrap: (act == MembershipAct::Seal)
            .then(|| ambre_core::FixedBytes::<ambre_core::WrapDigest>::from_array([3; 32])),
        act,
        role,
        key: (act == MembershipAct::Seal)
            .then(|| ambre_core::FixedBytes::<ambre_core::KeyId>::from_array([2; 16])),
        previous: (position > 0)
            .then_some(ambre_core::FixedBytes::<ambre_protocol::EntryDigest>::from_array([1; 32])),
        author: who,
        cap: None,
        document_caps: Vec::new(),
        elsewhere: ambre_protocol::Elsewhere::Uncapped,
        standing: Vec::new(),
        signature: ambre_core::FixedBytes::<ambre_protocol::Signature>::from_array([0; 64]),
    };
    shape(&mut entry);
    entry.signature = ambre_core::FixedBytes::<ambre_protocol::Signature>::from_array(
        key.sign(entry.signed_bytes().expect("signed bytes").as_bytes())
            .to_bytes(),
    );
    entry.encode().expect("encode")
}

/// The length of `document`'s log.
async fn log_length(state: &AppState, document: Id<Document>) -> u64 {
    let log = db::membership_log(&state.db, &document).await.expect("log");
    u64::try_from(log.len()).expect("length")
}

/// Opens `meta`'s log with a `Create` entry of `creator`, as Sync does
/// when it creates a channel.
async fn open_log(state: &AppState, meta: Id<Document>, creator: Id<User>) {
    let text = signed_entry(meta, 0, creator, MembershipAct::Create, Role::Owner);
    let entry = db::LogEntry {
        position: ambre_core::Seq::<ambre_protocol::LogPlaces>::ZERO,
        bytes: text,
    };
    db::add_document_member(
        &state.db,
        &meta,
        &db::NewMember {
            user_id: &creator,
            role: Role::Owner,
            doc_key_enc: &ambre_core::Encoded::new([6; 32].to_vec()),
            invited_by: &creator,
        },
        std::slice::from_ref(&entry),
    )
    .await
    .expect("open the log");
}

fn status<T: IntoResponse>(answer: Result<T, AppError>) -> StatusCode {
    match answer {
        Ok(r) => r.into_response().status(),
        Err(e) => e.into_response().status(),
    }
}

async fn user(state: &AppState, email: &str) -> Id<User> {
    named_user(state, email, "Test User").await
}

async fn named_user(state: &AppState, email: &str, display_name: &str) -> Id<User> {
    use sha2::Digest as _;
    // A placeholder of its own until the id is known: the index refuses
    // two accounts under one key.
    let signing = ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array(
        sha2::Sha256::digest(email.as_bytes()).into(),
    );
    let row = db::create_user(
        &state.db,
        &ambre_core::Email::from(email),
        &ambre_core::Validated::<ambre_core::DisplayName>::parse(display_name).unwrap(),
        &ambre_core::Encoded::new([1; 32].to_vec()),
        &ambre_core::FixedBytes::<ambre_core::MasterKeySalt>::from_array([2; 32]),
        &signing,
        &ambre_core::FixedBytes::<ambre_core::ExchangePublicKey>::from_array([4; 32]),
    )
    .await
    .expect("user");
    crate::test_helpers::register_fixture_post_quantum_keys(&state.db, row.id, [4; 32]).await;
    sqlx::query("UPDATE users SET signing_pubkey = $2 WHERE id = $1")
        .bind(uuid::Uuid::from_bytes(*row.id.as_bytes()))
        .bind(signing_key_of(row.id).verifying_key().to_bytes().to_vec())
        .execute(&state.db)
        .await
        .expect("key");
    row.id
}

async fn document(state: &AppState, owner: Id<User>) -> Id<Document> {
    crate::test_helpers::create_test_document(&state.db, owner, "murmure").await
}

async fn grant(state: &AppState, document: Id<Document>, member: Id<User>, role: Role) {
    db::add_document_member(
        &state.db,
        &document,
        &db::NewMember {
            user_id: &member,
            role,
            doc_key_enc: &ambre_core::Encoded::new([6; 32].to_vec()),
            invited_by: &member,
        },
        &[],
    )
    .await
    .expect("grant");
}

/// A space of `owner`, with `members` at the given roles.
async fn space(state: &AppState, owner: Id<User>, members: &[(Id<User>, Role)]) -> Id<Space> {
    let space = document(state, owner).await;
    for &(member, role) in members {
        grant(state, space, member, role).await;
    }
    // A space created through the routes is held as one, which the consent
    // of a direct message reads (`SRV-437`).
    let space = Id::<Space>::from_document(space);
    db::register_space(&state.db, &space)
        .await
        .expect("a space");
    space
}

struct Channel {
    id: Id<id::Channel>,
    meta: Id<Meta>,
    segment: Id<Segment>,
}

async fn register(
    state: &Arc<AppState>,
    who: Id<User>,
    space: Id<Space>,
    channel: &Channel,
) -> StatusCode {
    register_as(state, who, space, channel, ambre_core::Visibility::Public).await
}

async fn register_as(
    state: &Arc<AppState>,
    who: Id<User>,
    space: Id<Space>,
    channel: &Channel,
    visibility: ambre_core::Visibility,
) -> StatusCode {
    status(
        create_channel(
            State(state.clone()),
            session(who),
            Json::new(CreateChannelRequest {
                visibility,
                channel_id: channel.id,
                space_id: space,
                meta_id: channel.meta,
                segment_id: channel.segment,
            }),
        )
        .await,
    )
}

/// Two documents of `creator`, not yet a channel.
async fn new_channel(state: &AppState, creator: Id<User>) -> Channel {
    Channel {
        id: Id::<id::Channel>::mint(),
        meta: Id::<Meta>::from_document(document(state, creator).await),
        segment: Id::<Segment>::from_document(document(state, creator).await),
    }
}

/// A public channel of `space`, registered by `creator`.
async fn public_channel(state: &Arc<AppState>, creator: Id<User>, space: Id<Space>) -> Channel {
    let channel = new_channel(state, creator).await;
    assert_eq!(
        register(state, creator, space, &channel).await,
        StatusCode::NO_CONTENT
    );
    channel
}

/// A self-join entry of `who`, extending the log of the channel's `meta`.
/// A `meta` whose log is empty predates it, and its self-join carries
/// none. A channel the caller may not join gets none either: the route
/// refuses before it reads one.
async fn join_entry(
    state: &AppState,
    who: Id<User>,
    channel: Id<id::Channel>,
) -> Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>> {
    let Joinable {
        meta_id: meta,
        role,
        ..
    } = joinable(state, &session(who), &channel).await.ok()?;
    let position = log_length(state, meta.document_id()).await;
    (position > 0).then(|| {
        signed_entry(
            meta.document_id(),
            position,
            who,
            MembershipAct::SelfJoin,
            role,
        )
    })
}

async fn join(
    state: &Arc<AppState>,
    who: Id<User>,
    channel: Id<id::Channel>,
    key: u8,
) -> StatusCode {
    let entry = join_entry(state, who, channel).await;
    status(
        join_channel(
            State(state.clone()),
            session(who),
            OpaquePathId::new(channel),
            Json::new(JoinChannelRequest {
                doc_key_enc: ambre_core::Encoded::new([key; 48].to_vec()),
                entry,
            }),
        )
        .await,
    )
}

async fn role_on(state: &AppState, document: Id<Document>, who: Id<User>) -> Option<Role> {
    db::member_role(&state.db, &document, &who)
        .await
        .expect("query")
}

async fn member_ids(state: &AppState, document: Id<Document>) -> Vec<Id<User>> {
    let mut ids: Vec<Id<User>> = db::list_document_members(&state.db, &document)
        .await
        .expect("query")
        .into_iter()
        .map(|m| m.user_id)
        .collect();
    ids.sort_by_key(|id| *id.as_bytes());
    ids
}

// --- The Murmure spaces spec: a space is a document, its creator the owner ---

/// Creating a space is creating a Murmure document: its creator is its
/// owner, and its one member.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_new_space_has_its_creator_as_its_one_owner(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let space = Id::<Document>::mint();
    let answer = create_as(
        &state,
        alice,
        space,
        ambre_core::DocType::Murmure,
        ambre_core::DocumentScope::Space,
    )
    .await;
    assert_eq!(answer, StatusCode::OK);
    assert_eq!(role_on(&state, space, alice).await, Some(Role::Owner));
    assert_eq!(member_ids(&state, space).await, [alice]);
}

/// `who` creates `document` of `doc_type`, marked a space or not.
async fn create_as(
    state: &Arc<AppState>,
    who: Id<User>,
    document: Id<Document>,
    doc_type: ambre_core::DocType,
    space: ambre_core::DocumentScope,
) -> StatusCode {
    let answer = crate::routes::create_document(
        State(state.clone()),
        session(who),
        Json::new(crate::routes::CreateDocumentRequest {
            doc_type,
            name_enc: None,
            doc_key_enc: ambre_core::Encoded::new([1u8; 48].to_vec()),
            document_id: Some(document),
            entry: Some(signed_entry(
                document,
                0,
                who,
                MembershipAct::Create,
                Role::Owner,
            )),
            seal: Some(signed_entry(
                document,
                1,
                who,
                MembershipAct::Seal,
                Role::Owner,
            )),
            space,
            draft: ambre_core::Draft::Whole,
        }),
    )
    .await;
    status(answer)
}

/// The spaces `who` lists.
async fn spaces_of(state: &Arc<AppState>, who: Id<User>) -> Vec<Id<Space>> {
    list_member_channels(State(state.clone()), session(who))
        .await
        .expect("listed")
        .0
        .spaces
}

/// `SRV-216`: a member of a space lists it, with no channel of theirs in
/// it. A Murmure document not created as a space is never listed, and a
/// stranger lists nothing.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_user_lists_every_space_they_are_a_member_of(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    let (space, other) = (Id::<Document>::mint(), Id::<Document>::mint());
    let murmure = ambre_core::DocType::Murmure;
    assert_eq!(
        create_as(
            &state,
            alice,
            space,
            murmure,
            ambre_core::DocumentScope::Space
        )
        .await,
        StatusCode::OK
    );
    assert_eq!(
        create_as(
            &state,
            alice,
            other,
            murmure,
            ambre_core::DocumentScope::Personal
        )
        .await,
        StatusCode::OK
    );
    grant(&state, space, bob, Role::Viewer).await;
    grant(&state, other, bob, Role::Viewer).await;

    let space = Id::<Space>::from_document(space);
    assert_eq!(spaces_of(&state, alice).await, [space]);
    assert_eq!(spaces_of(&state, bob).await, [space]);
    assert_eq!(spaces_of(&state, carol).await, []);
}

/// `SRV-217`: a document of another kind marked a space is refused, and
/// neither created nor listed.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn only_a_murmure_document_is_a_space(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let prose = Id::<Document>::mint();
    let answer = create_as(
        &state,
        alice,
        prose,
        ambre_core::DocType::Prose,
        ambre_core::DocumentScope::Space,
    )
    .await;
    assert_eq!(answer, StatusCode::BAD_REQUEST);
    assert_eq!(member_ids(&state, prose).await, []);
    assert_eq!(spaces_of(&state, alice).await, []);
}

// --- Registering a public channel ---

/// An editor of the space registers a channel: its documents are listed,
/// the relay holds it public in the space, and no membership moves.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_editor_of_the_space_registers_a_public_channel(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let space_members = member_ids(&state, space.document_id()).await;
    let channel = public_channel(&state, bob, space).await;

    let held = db::get_channel(&state.db, &channel.id)
        .await
        .expect("query")
        .expect("registered");
    assert_eq!(held.visibility, ambre_core::Visibility::Public);
    assert_eq!(held.space_id, Some(space));
    assert_eq!(held.meta_id, Some(channel.meta));
    let listed = db::list_channel_documents(&state.db, &channel.id)
        .await
        .expect("query");
    assert_eq!(listed.len(), 2);
    assert_eq!(member_ids(&state, space.document_id()).await, space_members);
    assert_eq!(member_ids(&state, channel.meta.document_id()).await, [bob]);
    assert_eq!(
        register(&state, bob, space, &channel).await,
        StatusCode::NO_CONTENT,
        "a retry answers the same"
    );
}

fn uuid_of_doc(id: Id<Document>) -> uuid::Uuid {
    uuid::Uuid::from_bytes(*id.uuid().as_bytes())
}

fn uuid_of_snap(id: Id<Snapshot>) -> uuid::Uuid {
    uuid::Uuid::from_bytes(*id.uuid().as_bytes())
}

/// A viewer of the space changes no catalogue, so it registers no public
/// channel, and neither does a stranger to the space.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_viewer_or_a_stranger_registers_no_channel(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let vera = user(&state, "vera@test.dev").await;
    let eve = user(&state, "eve@test.dev").await;
    let space = space(&state, alice, &[(vera, Role::Viewer)]).await;
    for who in [vera, eve] {
        let channel = new_channel(&state, who).await;
        assert_eq!(
            register(&state, who, space, &channel).await,
            StatusCode::FORBIDDEN
        );
        assert!(
            db::get_channel(&state.db, &channel.id)
                .await
                .expect("query")
                .is_none()
        );
    }
}

/// `SRV-448`: a `meta` that holds a user outside the space registers no
/// channel, and neither does a space the relay does not hold as one. The
/// same channel lands once the outsider leaves the `meta`.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_channel_registers_only_members_of_a_space_it_holds(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let mallory = user(&state, "mallory@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let channel = new_channel(&state, bob).await;
    grant(&state, channel.meta.document_id(), mallory, Role::Viewer).await;
    assert_eq!(
        register(&state, bob, space, &channel).await,
        StatusCode::CONFLICT
    );
    assert!(
        db::get_channel(&state.db, &channel.id)
            .await
            .expect("query")
            .is_none()
    );

    // A Murmure document Bob joined, which the relay holds as no space.
    let not_a_space = document(&state, alice).await;
    grant(&state, not_a_space, bob, Role::Editor).await;
    let clean = new_channel(&state, bob).await;
    assert_eq!(
        register(&state, bob, Id::<Space>::from_document(not_a_space), &clean).await,
        StatusCode::FORBIDDEN
    );
    assert!(
        db::get_channel(&state.db, &clean.id)
            .await
            .expect("query")
            .is_none()
    );

    sqlx::query("DELETE FROM document_members WHERE document_id = $1 AND user_id = $2")
        .bind(uuid_of_doc(channel.meta.document_id()))
        .bind(uuid::Uuid::from_bytes(*mallory.uuid().as_bytes()))
        .execute(&state.db)
        .await
        .expect("delete");
    assert_eq!(
        register(&state, bob, space, &channel).await,
        StatusCode::NO_CONTENT
    );
}

/// A caller registers only documents it owns, and a document of one
/// channel never enters another.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_channel_takes_only_free_documents_of_its_creator(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let of_alice = new_channel(&state, alice).await;
    assert_eq!(
        register(&state, bob, space, &of_alice).await,
        StatusCode::FORBIDDEN,
        "Bob owns neither document"
    );
    let first = public_channel(&state, bob, space).await;
    let reused = Channel {
        id: Id::<id::Channel>::mint(),
        meta: first.meta,
        segment: Id::<Segment>::from_document(document(&state, bob).await),
    };
    assert_eq!(
        register(&state, bob, space, &reused).await,
        StatusCode::FORBIDDEN
    );
    let into_a_channel = new_channel(&state, bob).await;
    assert_eq!(
        register(
            &state,
            bob,
            Id::<Space>::from_document(first.segment.document_id()),
            &into_a_channel
        )
        .await,
        StatusCode::FORBIDDEN,
        "a channel document is no space"
    );
}

// --- A self-join ---

/// A member of the space joins a public channel alone, and reaches its
/// segment with the key it wrapped for itself.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_member_of_the_space_joins_a_public_channel_alone(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let channel = public_channel(&state, alice, space).await;
    assert_eq!(
        join(&state, bob, channel.id, 9).await,
        StatusCode::NO_CONTENT
    );
    let row = db::get_document_member(&state.db, &channel.segment.document_id(), &bob)
        .await
        .expect("query")
        .expect("the join reaches the segment");
    assert_eq!(row.doc_key_enc, ambre_core::Encoded::new([9; 48].to_vec()));
    assert_eq!(row.invited_by, Some(bob));
}

/// `SRV-177`: a self-join tells the connections subscribed to `meta`, and
/// those subscribed to its segment, that the members changed: `meta`
/// decides the access to both. A caller already a member changes no row,
/// and nothing is said.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_self_join_tells_the_subscribers_of_every_channel_document(pool: sqlx::PgPool) {
    use futures_util::StreamExt;
    use rustis::commands::PubSubCommands;
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let channel = public_channel(&state, alice, space).await;
    let meta = channel.meta.document_id();
    // A connection of its own: a subscriber sharing the relay's client
    // would desynchronise its replies (see `PubSubHub`).
    let subscriber = crate::test_helpers::connect_test_redis()
        .await
        .expect("redis");
    let segment = channel.segment.document_id();
    // A cluster takes one sharded subscription per slot, so each topic
    // joins the stream on its own.
    let mut stream = subscriber
        .ssubscribe(format!("doc:{{{meta}}}"))
        .await
        .expect("a subscription");
    stream
        .ssubscribe(format!("doc:{{{segment}}}"))
        .await
        .expect("a subscription");
    let wait = std::time::Duration::from_millis(500);

    assert_eq!(
        join(&state, bob, channel.id, 9).await,
        StatusCode::NO_CONTENT
    );
    let mut told = Vec::new();
    for _ in 0..2 {
        let msg = tokio::time::timeout(wait, stream.next())
            .await
            .expect("a broadcast")
            .expect("an open stream")
            .expect("a message");
        match ambre_protocol::ws::decode_server_msg(&ambre_core::Payload::new(
            msg.payload().to_vec(),
        )) {
            Ok(ambre_protocol::ws::WsServerMsg::MembersChanged { document_id }) => {
                told.push(document_id);
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(
        told.contains(&meta) && told.contains(&segment),
        "meta and its segment, once each: {told:?}"
    );

    assert_eq!(
        join(&state, bob, channel.id, 9).await,
        StatusCode::NO_CONTENT
    );
    assert!(
        tokio::time::timeout(wait, stream.next()).await.is_err(),
        "a join that adds no row says nothing"
    );
}

/// `SRV-105`: a caller outside the space is refused, a guest of another
/// channel of the space included. A guest holds a row on a channel, never
/// on the space document.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_self_join_from_outside_the_space_is_refused(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let eve = user(&state, "eve@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    let space = space(&state, alice, &[]).await;
    let general = public_channel(&state, alice, space).await;
    let budget = public_channel(&state, alice, space).await;
    grant(&state, budget.meta.document_id(), carol, Role::Editor).await;
    assert_eq!(
        role_on(&state, space.document_id(), carol).await,
        None,
        "a guest"
    );

    for who in [eve, carol] {
        assert_eq!(
            join(&state, who, general.id, 9).await,
            StatusCode::FORBIDDEN
        );
        assert_eq!(role_on(&state, general.meta.document_id(), who).await, None);
    }
}

/// `SRV-106`: a channel the relay does not hold as public is refused, a
/// direct message and an unknown channel alike, with the same answer.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_self_join_of_a_channel_not_held_public_is_refused(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let mut closed = Vec::new();
    for space_id in [Some(uuid_of_doc(space.document_id())), None] {
        let channel = new_channel(&state, alice).await;
        sqlx::query("INSERT INTO channels (id, space_id, is_public) VALUES ($1, $2, false)")
            .bind(uuid::Uuid::from_bytes(*channel.id.uuid().as_bytes()))
            .bind(space_id)
            .execute(&state.db)
            .await
            .expect("channel");
        closed.push(channel);
    }
    for channel in &closed {
        assert_eq!(
            join(&state, bob, channel.id, 9).await,
            StatusCode::FORBIDDEN
        );
    }
    assert_eq!(
        join(&state, bob, Id::<id::Channel>::mint(), 9).await,
        StatusCode::FORBIDDEN
    );
}

/// An accepted self-join records the entry the joining member signed,
/// beside its row, and the log of `meta` ends with it (`SRV-107`). A
/// member already there records nothing.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_accepted_self_join_stores_the_entry_the_member_signed(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let channel = public_channel(&state, bob, space).await;
    let meta = channel.meta.document_id();
    open_log(&state, meta, bob).await;

    let entry = join_entry(&state, alice, channel.id).await;
    assert!(entry.is_some(), "a logged meta takes the self-join's entry");
    let answer = join_channel(
        State(state.clone()),
        session(alice),
        OpaquePathId::new(channel.id),
        Json::new(JoinChannelRequest {
            doc_key_enc: ambre_core::Encoded::new([1; 48].to_vec()),
            entry: entry.clone(),
        }),
    )
    .await;
    assert_eq!(status(answer), StatusCode::NO_CONTENT);
    let log = db::membership_log(&state.db, &meta).await.expect("log");
    assert_eq!(log.len(), 2);
    assert_eq!(log.last(), entry.as_ref());

    assert_eq!(
        join(&state, bob, channel.id, 2).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(log_length(&state, meta).await, 2);
}

/// A self-join of a logged `meta` that carries no entry adds no member.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_self_join_of_a_logged_meta_without_an_entry_adds_no_member(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let channel = public_channel(&state, bob, space).await;
    let meta = channel.meta.document_id();
    open_log(&state, meta, bob).await;

    let answer = join_channel(
        State(state.clone()),
        session(alice),
        OpaquePathId::new(channel.id),
        Json::new(JoinChannelRequest {
            doc_key_enc: ambre_core::Encoded::new([1; 48].to_vec()),
            entry: None,
        }),
    )
    .await;
    assert_eq!(status(answer), StatusCode::BAD_REQUEST);
    assert_eq!(role_on(&state, meta, alice).await, None);
    assert_eq!(log_length(&state, meta).await, 1);
}

/// A self-join whose entry names another role than the one the relay
/// grants adds no member.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_self_join_whose_entry_claims_another_role_adds_no_member(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let channel = public_channel(&state, bob, space).await;
    let meta = channel.meta.document_id();
    open_log(&state, meta, bob).await;

    let entry = signed_entry(meta, 1, alice, MembershipAct::SelfJoin, Role::Owner);
    let answer = join_channel(
        State(state.clone()),
        session(alice),
        OpaquePathId::new(channel.id),
        Json::new(JoinChannelRequest {
            doc_key_enc: ambre_core::Encoded::new([1; 48].to_vec()),
            entry: Some(entry),
        }),
    )
    .await;
    assert_eq!(status(answer), StatusCode::BAD_REQUEST);
    assert_eq!(role_on(&state, meta, alice).await, None);
}

/// Holds `SRV-360` at the self-join. A self-join with any part of the
/// slot of the cap adds no member and no entry. The same entry with no
/// cap lands.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_self_join_with_a_cap_adds_no_member(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let channel = public_channel(&state, bob, space).await;
    let meta = channel.meta.document_id();
    open_log(&state, meta, bob).await;
    let Joinable { role, .. } = joinable(&state, &session(alice), &channel.id)
        .await
        .expect("joinable");
    let request = |entry| {
        Json::new(JoinChannelRequest {
            doc_key_enc: ambre_core::Encoded::new([1; 48].to_vec()),
            entry: Some(entry),
        })
    };

    for (name, part) in crate::routes::tests::handler_tests::CAP_SLOT {
        let entry = shaped_entry(meta, 1, alice, MembershipAct::SelfJoin, role, part);
        let answer = join_channel(
            State(state.clone()),
            session(alice),
            OpaquePathId::new(channel.id),
            request(entry),
        )
        .await;
        assert_eq!(
            status(answer),
            StatusCode::BAD_REQUEST,
            "a self-join with {name}"
        );
        assert_eq!(role_on(&state, meta, alice).await, None, "{name}");
        assert_eq!(log_length(&state, meta).await, 1, "{name}");
    }
    let entry = signed_entry(meta, 1, alice, MembershipAct::SelfJoin, role);
    let answer = join_channel(
        State(state.clone()),
        session(alice),
        OpaquePathId::new(channel.id),
        request(entry),
    )
    .await;
    assert_eq!(status(answer), StatusCode::NO_CONTENT);
    assert_eq!(log_length(&state, meta).await, 2);
}

/// The head of the log of `meta` reaches a caller the self-join would
/// admit, and a stranger to the space gets the self-join's 403.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_head_of_the_log_reaches_a_caller_the_self_join_would_admit(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let eve = user(&state, "eve@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let channel = public_channel(&state, bob, space).await;
    open_log(&state, channel.meta.document_id(), bob).await;

    let head = |who| {
        join_channel_head(
            State(state.clone()),
            session(who),
            OpaquePathId::new(channel.id),
        )
    };
    assert_eq!(status(head(eve).await), StatusCode::FORBIDDEN);
    // The head names the log and the role the entry must carry: the
    // space owner joins as an editor, after the channel's `Create`.
    let axum::Json(answer) = head(alice).await.expect("head");
    assert_eq!(answer.meta_id, channel.meta);
    assert_eq!(answer.role, Role::Editor);
    assert_eq!(
        answer.length,
        ambre_core::Seq::<ambre_protocol::LogPlaces>::new(1)
    );
    assert!(answer.last.is_some());
}

/// `SRV-108`: a self-join grants the role held on the space, capped at
/// editor. An owner of the space joins as an editor, a viewer as a
/// viewer, and a member already there keeps its row.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_self_join_grants_no_role_above_editor(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let vera = user(&state, "vera@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor), (vera, Role::Viewer)]).await;
    let channel = public_channel(&state, bob, space).await;

    assert_eq!(
        join(&state, alice, channel.id, 1).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        join(&state, vera, channel.id, 2).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        join(&state, bob, channel.id, 3).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        role_on(&state, channel.meta.document_id(), alice).await,
        Some(Role::Editor)
    );
    assert_eq!(
        role_on(&state, channel.meta.document_id(), vera).await,
        Some(Role::Viewer)
    );
    assert_eq!(
        role_on(&state, channel.meta.document_id(), bob).await,
        Some(Role::Owner),
        "a join never lowers a member"
    );
    let creator = db::get_document_member(&state.db, &channel.meta.document_id(), &bob)
        .await
        .expect("query")
        .expect("the creator");
    assert_eq!(
        creator.doc_key_enc,
        ambre_core::Encoded::new([5; 32].to_vec()),
        "nor swaps its key"
    );
}

/// A self-join writes the channel's `meta` alone: the space document
/// keeps its members.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_self_join_changes_no_member_of_the_space(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Viewer)]).await;
    let before = member_ids(&state, space.document_id()).await;
    let channel = public_channel(&state, alice, space).await;
    assert_eq!(
        join(&state, bob, channel.id, 9).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(member_ids(&state, space.document_id()).await, before);
    assert_eq!(
        role_on(&state, space.document_id(), bob).await,
        Some(Role::Viewer)
    );
}

/// The links of a channel live under its `meta` document, and a segment
/// reads them from there. The bytes stand for an encoded link: the
/// relay stores them and opens none.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_channel_link_is_kept_under_meta_and_served_for_a_segment(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let space = space(&state, alice, &[]).await;
    let channel = public_channel(&state, alice, space).await;
    sqlx::query(
        "INSERT INTO document_key_links (document_id, key_id, previous_key_id, link) \
         VALUES ($1, $2, $3, $4)",
    )
    .bind(uuid_of_doc(channel.meta.document_id()))
    .bind([2u8; 16].as_slice())
    .bind([1u8; 16].as_slice())
    .bind(b"link".as_slice())
    .execute(&state.db)
    .await
    .expect("insert a link");
    let served = db::document_key_links(&state.db, &channel.segment.document_id())
        .await
        .expect("links");
    assert_eq!(served, vec![ambre_core::Encoded::new(b"link".to_vec())]);
    let alone = document(&state, alice).await;
    assert!(
        db::document_key_links(&state.db, &alone)
            .await
            .expect("links")
            .is_empty(),
        "a document outside the channel reads its own links"
    );
}

/// `SRV-272`: a segment serves the log of its `meta`, and a document
/// outside a channel serves its own.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_segment_serves_the_log_of_its_meta(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let space = space(&state, alice, &[]).await;
    let channel = public_channel(&state, alice, space).await;
    let mut meta_log = db::membership_log(&state.db, &channel.meta.document_id())
        .await
        .expect("log");
    let entry = |document: Id<Document>, place: usize, entry: &'static [u8]| {
        sqlx::query(
            "INSERT INTO document_membership_log (document_id, position, entry) \
             VALUES ($1, $2, $3)",
        )
        .bind(uuid_of_doc(document))
        .bind(i64::try_from(place).expect("a place"))
        .bind(entry)
        .execute(&state.db)
    };
    entry(
        channel.meta.document_id(),
        meta_log.len(),
        b"the meta's entry",
    )
    .await
    .expect("insert an entry");
    meta_log.push(ambre_core::Encoded::new(b"the meta's entry".to_vec()));
    entry(
        channel.segment.document_id(),
        1000,
        b"the segment's own entry",
    )
    .await
    .expect("insert an entry");
    let served = db::membership_log(&state.db, &channel.segment.document_id())
        .await
        .expect("log");
    assert_eq!(served, meta_log);
    let alone = document(&state, alice).await;
    let mut own = db::membership_log(&state.db, &alone).await.expect("log");
    entry(alone, own.len(), b"its own entry")
        .await
        .expect("insert an entry");
    own.push(ambre_core::Encoded::new(b"its own entry".to_vec()));
    assert_eq!(
        db::membership_log(&state.db, &alone).await.expect("log"),
        own
    );
}

// --- The Murmure channels spec: private channels, leaves and deletes ---

/// A private channel of `space`, registered by `creator`.
async fn private_channel(state: &Arc<AppState>, creator: Id<User>, space: Id<Space>) -> Channel {
    let channel = new_channel(state, creator).await;
    assert_eq!(
        register_as(
            state,
            creator,
            space,
            &channel,
            ambre_core::Visibility::Private
        )
        .await,
        StatusCode::NO_CONTENT
    );
    channel
}

/// `who` invites `invitee` into `document` as an editor, with a copy of
/// the key `key` names.
async fn invite(
    state: &Arc<AppState>,
    who: Id<User>,
    document: Id<Document>,
    invitee: &str,
    key: [u8; 16],
) -> StatusCode {
    // A document that keeps a membership log takes the invite with its
    // entry, signed by whoever invites, at the next place (`SRV-104`).
    let log = db::membership_log(&state.db, &document).await.expect("log");
    let invitee_id = db::get_user_by_email(&state.db, &ambre_core::Email::new(invitee.to_owned()))
        .await
        .expect("query")
        .map(|found| found.id);
    let entry = match invitee_id {
        Some(invitee_id) if !log.is_empty() => {
            let place = u64::try_from(log.len()).expect("a place");
            Some(invite_entry(document, place, who, invitee_id, key))
        }
        _ => None,
    };
    status(
        crate::routes::share::invite_to_document(
            State(state.clone()),
            session(who),
            PathId::new(document),
            Json::new(crate::routes::share::InviteRequest {
                invitee_email: Some(invitee.into()),
                invitee_id: None,
                role: Role::Editor,
                doc_key_enc: ambre_core::Encoded::new([9u8; 48].to_vec()),
                key_id: ambre_core::FixedBytes::<ambre_core::KeyId>::from_array(key),
                entry,
            }),
        )
        .await,
    )
}

/// The entry `author` signs to invite `member` at `position` of
/// `document`'s log, as an editor, under the key `key`.
fn invite_entry(
    document: Id<Document>,
    position: u64,
    author: Id<User>,
    member: Id<User>,
    key: [u8; 16],
) -> ambre_core::Encoded<ambre_core::EncodedLogEntry> {
    use ed25519_dalek::Signer;
    let signer = signing_key_of(author);
    let mut entry = ambre_protocol::MembershipEntry {
        document,
        position: ambre_core::Seq::<ambre_protocol::LogPlaces>::new(position),
        member,
        member_key: ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array(
            signing_key_of(member).verifying_key().to_bytes(),
        ),
        member_keys: crate::test_helpers::fixture_member_keys([4; 32]),
        wrap: None,
        act: MembershipAct::Invite,
        role: Role::Editor,
        key: Some(ambre_core::FixedBytes::<ambre_core::KeyId>::from_array(key)),
        previous: (position > 0)
            .then_some(ambre_core::FixedBytes::<ambre_protocol::EntryDigest>::from_array([1; 32])),
        author,
        cap: None,
        document_caps: Vec::new(),
        elsewhere: ambre_protocol::Elsewhere::Uncapped,
        standing: Vec::new(),
        signature: ambre_core::FixedBytes::<ambre_protocol::Signature>::from_array([0; 64]),
    };
    entry.signature = ambre_core::FixedBytes::<ambre_protocol::Signature>::from_array(
        signer
            .sign(entry.signed_bytes().expect("signed bytes").as_bytes())
            .to_bytes(),
    );
    entry.encode().expect("encode")
}

/// An invite on a private channel's `meta` opens every document of the
/// channel to the invitee, with the key links kept under `meta`. One on
/// the segment is refused, and adds no row anywhere.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_invite_on_meta_opens_every_document_of_the_channel(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    let space = space(&state, alice, &[(carol, Role::Editor)]).await;
    let channel = private_channel(&state, alice, space).await;
    let meta = channel.meta.document_id();
    let segment = channel.segment.document_id();
    sqlx::query(
        "INSERT INTO document_key_links (document_id, key_id, previous_key_id, link) \
         VALUES ($1, $2, $3, $4)",
    )
    .bind(uuid_of_doc(meta))
    .bind([2u8; 16].as_slice())
    .bind([1u8; 16].as_slice())
    .bind(b"link".as_slice())
    .execute(&state.db)
    .await
    .expect("insert a link");

    assert_eq!(
        invite(&state, alice, segment, "carol@test.dev", [2; 16]).await,
        StatusCode::CONFLICT
    );
    let rows: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM document_members WHERE user_id = $1 AND document_id <> $2",
    )
    .bind(uuid::Uuid::from_bytes(*carol.as_bytes()))
    .bind(uuid_of_doc(space.document_id()))
    .fetch_one(&state.db)
    .await
    .expect("count");
    assert_eq!(rows, 0, "the refused invite adds no row past the space");

    assert_eq!(
        invite(&state, alice, meta, "carol@test.dev", [2; 16]).await,
        StatusCode::OK
    );
    let row = db::get_document_member(&state.db, &segment, &carol)
        .await
        .expect("query")
        .expect("carol reaches the segment");
    assert_eq!(row.doc_key_enc.as_bytes(), [9u8; 48]);
    assert_eq!(
        db::document_key_links(&state.db, &segment)
            .await
            .expect("links"),
        vec![ambre_core::Encoded::new(b"link".to_vec())],
        "the chain under meta serves the segment"
    );
}

/// `SRV-225`: a channel of a space, private or public, admits the members
/// of that space alone. An invite of an account outside it is refused and
/// adds no row; once the account joins the space, the same invite lands.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_invite_into_a_channel_of_a_space_needs_a_member_of_it(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    let space = space(&state, alice, &[]).await;
    let private = private_channel(&state, alice, space).await;
    let public = public_channel(&state, alice, space).await;
    let rows = || async {
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM document_members WHERE user_id = $1")
            .bind(uuid::Uuid::from_bytes(*carol.as_bytes()))
            .fetch_one(&state.db)
            .await
            .expect("count")
    };
    for channel in [&private, &public] {
        assert_eq!(
            invite(
                &state,
                alice,
                channel.meta.document_id(),
                "carol@test.dev",
                [2; 16]
            )
            .await,
            StatusCode::CONFLICT
        );
    }
    assert_eq!(rows().await, 0, "a refused invite adds no row");

    grant(&state, space.document_id(), carol, Role::Viewer).await;
    assert_eq!(
        invite(
            &state,
            alice,
            private.meta.document_id(),
            "carol@test.dev",
            [2; 16]
        )
        .await,
        StatusCode::OK
    );
}

/// A member of a space lists the channels the relay holds public in it.
/// A private one, a deleted one and one of another space stay out. A
/// stranger to the space, and a malformed id, get a 403.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_member_of_a_space_lists_the_public_channels_it_holds(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let mallory = user(&state, "mallory@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Viewer)]).await;
    let other = self::space(&state, alice, &[]).await;
    let mut held = vec![
        public_channel(&state, alice, space).await.id,
        public_channel(&state, alice, space).await.id,
    ];
    held.sort_by_key(|id| *id.as_bytes());
    private_channel(&state, alice, space).await;
    public_channel(&state, alice, other).await;
    let gone = public_channel(&state, alice, space).await;
    assert_eq!(delete(&state, alice, gone.id).await, StatusCode::NO_CONTENT);

    let list = |who: Id<User>, id: Id<Space>| {
        list_space_channels(State(state.clone()), session(who), OpaquePathId::new(id))
    };
    let listed = list(bob, space).await.expect("listed").0;
    assert_eq!(listed.channels, held);
    assert_eq!(status(list(mallory, space).await), StatusCode::FORBIDDEN);
}

/// `who` deletes `channel`, which then waits in the trash.
async fn delete(state: &Arc<AppState>, who: Id<User>, channel: Id<id::Channel>) -> StatusCode {
    delete_named(state, who, channel, None).await
}

/// `who` deletes `channel` with `name` sealed for the trash.
async fn delete_named(
    state: &Arc<AppState>,
    who: Id<User>,
    channel: Id<id::Channel>,
    name: Option<&ambre_core::Encoded<ambre_core::SealedName>>,
) -> StatusCode {
    status(
        delete_channel(
            State(state.clone()),
            session(who),
            OpaquePathId::new(channel),
            name.map(|name| {
                Json::new(DeleteChannelRequest {
                    name_enc: name.clone(),
                })
            }),
        )
        .await,
    )
}

/// Whether the relay holds `channel` in the trash, alone or with its space.
async fn in_trash(state: &AppState, channel: Id<id::Channel>) -> bool {
    let held = db::get_channel(&state.db, &channel).await.expect("query");
    held.expect("the channel stays").shelf == db::Shelf::Trash
}

/// `who` erases a channel or a space from the trash, by its document.
async fn erase_trashed(state: &Arc<AppState>, who: Id<User>, document: Id<Document>) -> StatusCode {
    status(
        crate::routes::erase_document(State(state.clone()), session(who), PathId::new(document))
            .await,
    )
}

/// `who` leaves the channel, posting no rotation.
async fn leave(
    state: &AppState,
    who: Id<User>,
    channel: &Channel,
) -> Result<db::Removed, AppError> {
    db::remove_document_member(
        &state.db,
        &channel.meta.document_id(),
        &who,
        &db::RemovalEntries::default(),
        crate::deletion::sweep_due(state),
    )
    .await
}

async fn exists(state: &AppState, document: Id<Document>) -> bool {
    db::get_document(&state.db, &document)
        .await
        .expect("query")
        .is_some()
}

async fn owes(state: &AppState, channel: &Channel) -> bool {
    db::rotation_owed(&state.db, &channel.meta.document_id())
        .await
        .expect("query")
}

/// A viewer of the space creates a private channel. The relay holds it
/// in that space and not public, with its creator as its one member and
/// owner. The space document keeps its members.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_private_channel_has_its_creator_alone_and_names_its_space(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let vera = user(&state, "vera@test.dev").await;
    let space = space(&state, alice, &[(vera, Role::Viewer)]).await;
    let before = member_ids(&state, space.document_id()).await;

    let channel = private_channel(&state, vera, space).await;

    let held = db::get_channel(&state.db, &channel.id)
        .await
        .expect("query")
        .expect("the channel");
    assert_eq!(held.space_id, Some(space));
    assert_eq!(held.visibility, ambre_core::Visibility::Private);
    assert_eq!(held.meta_id, Some(channel.meta));
    assert_eq!(member_ids(&state, channel.meta.document_id()).await, [vera]);
    assert_eq!(
        role_on(&state, channel.meta.document_id(), vera).await,
        Some(Role::Owner)
    );
    assert_eq!(member_ids(&state, space.document_id()).await, before);
}

/// A private channel names a space its creator belongs to, and nobody
/// joins it alone.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_private_channel_needs_a_member_of_its_space_and_admits_no_self_join(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let mallory = user(&state, "mallory@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;

    let stranger = new_channel(&state, mallory).await;
    assert_eq!(
        register_as(
            &state,
            mallory,
            space,
            &stranger,
            ambre_core::Visibility::Private
        )
        .await,
        StatusCode::FORBIDDEN
    );
    let channel = private_channel(&state, alice, space).await;
    assert_eq!(
        join(&state, bob, channel.id, 9).await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(role_on(&state, channel.meta.document_id(), bob).await, None);
}

/// The owner erases a deleted channel: every document it groups goes, with
/// every object under each. Another channel keeps its documents and objects.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn deleting_a_channel_deletes_its_documents_and_their_objects(pool: sqlx::PgPool) {
    let stub = crate::test_helpers::S3Stub::spawn([]).await;
    let base = crate::test_helpers::test_app_state(pool).await;
    let state =
        crate::test_helpers::with_s3(&base, crate::test_helpers::offline_s3(Some(&stub.endpoint)));
    let alice = user(&state, "alice@test.dev").await;
    let space = space(&state, alice, &[]).await;
    let gone = private_channel(&state, alice, space).await;
    let kept = public_channel(&state, alice, space).await;
    let env = &state.config.s3_env_prefix;
    let documents = |c: &Channel| [c.meta.document_id(), c.segment.document_id()];
    for document in documents(&gone).into_iter().chain(documents(&kept)) {
        stub.put(
            crate::s3::format_s3_delta_key(
                env,
                &document,
                ambre_core::Seq::<ambre_core::Relay>::new(1),
            )
            .into_inner(),
        );
    }

    assert_eq!(delete(&state, alice, gone.id).await, StatusCode::NO_CONTENT);
    let meta = gone.meta.document_id();
    assert_eq!(erase_trashed(&state, alice, meta).await, StatusCode::OK);

    assert!(
        db::get_channel(&state.db, &gone.id)
            .await
            .expect("query")
            .is_none()
    );
    for document in documents(&gone) {
        assert!(!exists(&state, document).await);
        assert!(crate::test_helpers::deletion_marked(&state.db, document).await);
    }
    crate::test_helpers::make_sweeps_due(&state.db).await;
    crate::deletion::finish_deletions(&state).await;
    for document in documents(&gone) {
        assert!(!crate::test_helpers::deletion_marked(&state.db, document).await);
    }
    let mut left = stub.keys();
    left.sort();
    let mut expected: Vec<String> = documents(&kept)
        .iter()
        .map(|d| {
            crate::s3::format_s3_delta_key(env, d, ambre_core::Seq::<ambre_core::Relay>::new(1))
                .into_inner()
        })
        .collect();
    expected.sort();
    assert_eq!(left, expected);
    for document in documents(&kept) {
        assert!(exists(&state, document).await);
    }
    assert_eq!(
        db::list_channel_documents(&state.db, &kept.id)
            .await
            .expect("query")
            .len(),
        2
    );
}

/// Only an owner of the channel deletes it. An editor, a stranger and an
/// unknown channel get the same 403, and nothing goes.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_delete_from_anyone_but_an_owner_is_refused(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let mallory = user(&state, "mallory@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let channel = public_channel(&state, alice, space).await;
    assert_eq!(
        join(&state, bob, channel.id, 9).await,
        StatusCode::NO_CONTENT
    );

    assert_eq!(delete(&state, bob, channel.id).await, StatusCode::FORBIDDEN);
    assert_eq!(
        delete(&state, mallory, channel.id).await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        delete(&state, alice, Id::<id::Channel>::mint()).await,
        StatusCode::FORBIDDEN
    );
    assert!(exists(&state, channel.meta.document_id()).await);
    assert!(exists(&state, channel.segment.document_id()).await);
}

/// The last owner of a public channel leaves it while a member stays.
/// From then on an owner of the space deletes it, and an editor of the
/// space does not. An owner of the space deletes no private channel.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_owner_of_the_space_deletes_a_public_channel_its_last_owner_left(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor), (carol, Role::Editor)]).await;
    let channel = public_channel(&state, bob, space).await;
    let meta = channel.meta.document_id();
    assert_eq!(
        join(&state, carol, channel.id, 9).await,
        StatusCode::NO_CONTENT
    );

    assert_eq!(
        leave(&state, bob, &channel).await.expect("leave"),
        db::Removed::Kept
    );
    assert_eq!(member_ids(&state, meta).await, [carol]);
    assert_eq!(
        delete(&state, carol, channel.id).await,
        StatusCode::FORBIDDEN
    );
    let private = private_channel(&state, bob, space).await;
    assert_eq!(
        delete(&state, alice, private.id).await,
        StatusCode::FORBIDDEN
    );
    assert!(exists(&state, private.meta.document_id()).await);

    assert_eq!(
        delete(&state, alice, channel.id).await,
        StatusCode::NO_CONTENT
    );
    assert!(in_trash(&state, channel.id).await);
}

/// `SRV-429`: the sole owner of a private channel leaves its space while
/// an editor stays. An owner of the space then deletes the channel, and an
/// editor of the space does not.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_owner_of_the_space_deletes_a_private_channel_with_no_owner(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor), (carol, Role::Editor)]).await;
    let private = private_channel(&state, bob, space).await;
    let meta = private.meta.document_id();
    grant(&state, meta, carol, Role::Editor).await;
    assert_eq!(
        delete(&state, alice, private.id).await,
        StatusCode::FORBIDDEN,
        "its owner stays"
    );

    assert_eq!(leave_space(&state, bob, space).await, StatusCode::OK);
    assert!(!db::holds_owner(&state.db, &meta).await.expect("query"));
    assert_eq!(
        delete(&state, carol, private.id).await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        delete(&state, alice, private.id).await,
        StatusCode::NO_CONTENT
    );
    assert!(in_trash(&state, private.id).await);
}

/// A member who leaves a private channel leaves its key owed. A member
/// who leaves a public channel leaves it as it was.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_leave_owes_a_rotation_on_a_private_channel_only(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let private = private_channel(&state, alice, space).await;
    grant(&state, private.meta.document_id(), bob, Role::Editor).await;
    let public = public_channel(&state, alice, space).await;
    assert_eq!(
        join(&state, bob, public.id, 9).await,
        StatusCode::NO_CONTENT
    );

    assert_eq!(
        leave(&state, bob, &private).await.expect("leave"),
        db::Removed::Owed
    );
    assert!(owes(&state, &private).await);
    assert_eq!(
        leave(&state, bob, &public).await.expect("leave"),
        db::Removed::Kept
    );
    assert!(!owes(&state, &public).await);
}

/// The last member of a private channel leaves, its owner included, and
/// the channel goes with every document. Another channel stays.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_last_member_leaving_a_private_channel_deletes_it(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let space = space(&state, alice, &[]).await;
    let channel = private_channel(&state, alice, space).await;
    let other = private_channel(&state, alice, space).await;

    let removed = leave(&state, alice, &channel).await.expect("leave");

    let mut expected = vec![channel.meta.document_id(), channel.segment.document_id()];
    expected.sort_by_key(|d| *d.as_bytes());
    let db::Removed::ChannelDeleted(mut deleted) = removed else {
        panic!("the channel stays: {removed:?}");
    };
    deleted.sort_by_key(|d| *d.as_bytes());
    assert_eq!(deleted, expected);
    assert!(
        db::get_channel(&state.db, &channel.id)
            .await
            .expect("query")
            .is_none()
    );
    // The removal marks the documents, and the route empties them: the
    // rows stay until then (`SRV-165`).
    for document in expected {
        assert!(crate::test_helpers::deletion_marked(&state.db, document).await);
    }
    assert!(exists(&state, other.meta.document_id()).await);
    assert_eq!(
        role_on(&state, other.meta.document_id(), alice).await,
        Some(Role::Owner)
    );
}

/// `SRV-187`: the last member of a private channel leaves through the
/// removal route, which deletes it. Their own topic still hears that they
/// left, so their other clients drop the channel.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_leave_that_deletes_its_channel_still_reaches_its_member(pool: sqlx::PgPool) {
    use ambre_protocol::ws::{WsServerMsg, decode_server_msg};
    use futures_util::StreamExt;
    use rustis::commands::PubSubCommands;

    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let space = space(&state, alice, &[]).await;
    let channel = private_channel(&state, alice, space).await;
    let meta = channel.meta.document_id();

    let listener = crate::test_helpers::connect_test_redis()
        .await
        .expect("redis");
    let mut stream = listener
        .ssubscribe(format!("user:{{{alice}}}"))
        .await
        .expect("subscribe");
    let answer = crate::routes::share::revoke_from_document(
        State(state.clone()),
        session(alice),
        PathId::new((meta, alice)),
        None,
    )
    .await;
    assert_eq!(status(answer), StatusCode::OK);
    let held = db::get_channel(&state.db, &channel.id)
        .await
        .expect("query");
    assert!(held.is_none(), "the channel stayed");

    let heard = tokio::time::timeout(std::time::Duration::from_secs(5), stream.next())
        .await
        .expect("the notice arrives")
        .expect("a message")
        .expect("readable");
    let notice =
        decode_server_msg(&ambre_core::Payload::new(heard.payload().to_vec())).expect("decodes");
    assert!(
        matches!(notice, WsServerMsg::DocumentRevoked { document_id } if document_id == meta),
        "heard {notice:?}"
    );
}

/// `SRV-188`: a delete reaches the topic of each member of the channel,
/// the owner who asked it included. A member of the space outside the
/// channel hears nothing.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_delete_reaches_every_member_of_its_channel(pool: sqlx::PgPool) {
    use ambre_protocol::ws::{WsServerMsg, decode_server_msg};
    use futures_util::StreamExt;
    use rustis::commands::PubSubCommands;

    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor), (carol, Role::Editor)]).await;
    let channel = public_channel(&state, alice, space).await;
    let meta = channel.meta.document_id();
    assert_eq!(
        join(&state, bob, channel.id, 9).await,
        StatusCode::NO_CONTENT
    );

    let mut topics = Vec::new();
    for member in [alice, bob, carol] {
        let listener = crate::test_helpers::connect_test_redis()
            .await
            .expect("redis");
        topics.push(
            listener
                .ssubscribe(format!("user:{{{member}}}"))
                .await
                .expect("subscribe"),
        );
    }
    assert_eq!(
        delete(&state, alice, channel.id).await,
        StatusCode::NO_CONTENT
    );

    let mut outside = topics.pop().expect("carol's topic");
    for mut stream in topics {
        let heard = tokio::time::timeout(std::time::Duration::from_secs(5), stream.next())
            .await
            .expect("the notice arrives")
            .expect("a message")
            .expect("readable");
        let notice = decode_server_msg(&ambre_core::Payload::new(heard.payload().to_vec()))
            .expect("decodes");
        assert!(
            matches!(notice, WsServerMsg::Error { document_id: Some(document_id), code }
                if document_id == meta && code == ambre_core::RefusalCode::InTrash),
            "heard {notice:?}"
        );
    }
    let silent = tokio::time::timeout(std::time::Duration::from_millis(300), outside.next()).await;
    assert!(silent.is_err(), "a member outside the channel heard it");
}

/// An editor leaves a public channel, then its owner, the last member.
/// Neither is refused, and the channel stays with its documents and
/// owes no rotation. Another member of the space then joins it alone.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_last_member_leaves_a_public_channel_for_the_next_to_join(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor), (carol, Role::Editor)]).await;
    let channel = public_channel(&state, alice, space).await;
    assert_eq!(
        join(&state, bob, channel.id, 9).await,
        StatusCode::NO_CONTENT
    );
    let meta = channel.meta.document_id();

    assert_eq!(
        leave(&state, bob, &channel).await.expect("leave"),
        db::Removed::Kept
    );
    assert_eq!(
        leave(&state, alice, &channel)
            .await
            .expect("the owner leaves last"),
        db::Removed::Kept
    );

    assert!(member_ids(&state, meta).await.is_empty());
    assert!(!owes(&state, &channel).await);
    assert!(
        db::get_channel(&state.db, &channel.id)
            .await
            .expect("query")
            .is_some_and(|c| c.visibility == ambre_core::Visibility::Public)
    );
    for document in [meta, channel.segment.document_id()] {
        assert!(exists(&state, document).await);
        assert!(!crate::test_helpers::deletion_marked(&state.db, document).await);
    }
    assert_eq!(
        join(&state, carol, channel.id, 7).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(role_on(&state, meta, carol).await, Some(Role::Editor));
}

/// The last owner of a private channel that keeps other members is
/// refused the leave, and stays. Once the role is handed on, the leave
/// goes through.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_last_owner_hands_the_role_on_before_leaving(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let channel = private_channel(&state, alice, space).await;
    let meta = channel.meta.document_id();
    grant(&state, meta, bob, Role::Editor).await;

    let refused = leave(&state, alice, &channel).await;
    assert!(
        matches!(refused, Err(AppError::Conflict { .. })),
        "{refused:?}"
    );
    assert_eq!(role_on(&state, meta, alice).await, Some(Role::Owner));

    db::update_document_member_role(&state.db, &meta, &bob, Role::Owner, None)
        .await
        .expect("hand on");
    assert_eq!(
        leave(&state, alice, &channel).await.expect("leave"),
        db::Removed::Owed
    );
    assert!(exists(&state, meta).await);
    assert_eq!(member_ids(&state, meta).await, [bob]);
}

// --- Direct messages (`SRV-175`, `SRV-176`) ---

/// The request of `creator` for a direct message with `others`, under
/// fresh ids. Its log creates `meta`, seals the creator's copy, invites each
/// member as an editor, then sets the creator's own role to editor. Each member's key is
/// filled with a byte of its own, so a test tells the wraps apart.
fn direct_request(creator: Id<User>, others: &[Id<User>]) -> CreateDirectMessageRequest {
    let meta = Id::<Meta>::from_document(Id::<Document>::mint());
    let entries = ambre_protocol::ownerless_log(creator, others)
        .zip(0u64..)
        .map(|((member, act, role), position)| {
            let key = (act != MembershipAct::ChangeRole).then_some(DIRECT_KEY);
            authored_entry(
                meta.document_id(),
                position,
                member,
                act,
                role,
                key,
                creator,
            )
        })
        .collect();
    let key = |byte: u8| ambre_core::Encoded::new([byte; 48].to_vec());
    CreateDirectMessageRequest {
        channel_id: Id::<id::Channel>::mint(),
        meta_id: meta,
        segment_id: Id::<Segment>::from_document(Id::<Document>::mint()),
        members: others
            .iter()
            .zip(2u8..)
            .map(|(&user_id, byte)| DirectMemberJson {
                user_id,
                doc_key_enc: key(byte),
            })
            .collect(),
        doc_key_enc: key(1),
        key_id: DIRECT_KEY,
        entries,
    }
}

/// The channel key every test direct message names.
const DIRECT_KEY: ambre_core::FixedBytes<ambre_core::KeyId> =
    ambre_core::FixedBytes::<ambre_core::KeyId>::from_array([8; 16]);

/// The entry `author` signs about `member` at `position` of `document`'s
/// log, in the form a request carries it. The relay walks no digest, so
/// the previous one is filler.
fn authored_entry(
    document: Id<Document>,
    position: u64,
    member: Id<User>,
    act: MembershipAct,
    role: Role,
    key: Option<ambre_core::FixedBytes<ambre_core::KeyId>>,
    author: Id<User>,
) -> ambre_core::Encoded<ambre_core::EncodedLogEntry> {
    use ed25519_dalek::Signer;
    let signing = signing_key_of(author);
    let mut entry = ambre_protocol::MembershipEntry {
        document,
        position: ambre_core::Seq::<ambre_protocol::LogPlaces>::new(position),
        member,
        member_key: ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array(
            signing_key_of(member).verifying_key().to_bytes(),
        ),
        member_keys: crate::test_helpers::fixture_member_keys([4; 32]),
        // A seal commits to a copy of the key it names (`SYNC-376`).
        wrap: (act == MembershipAct::Seal)
            .then(|| ambre_core::FixedBytes::<ambre_core::WrapDigest>::from_array([3; 32])),
        act,
        role,
        key,
        previous: (position > 0)
            .then_some(ambre_core::FixedBytes::<ambre_protocol::EntryDigest>::from_array([1; 32])),
        author,
        cap: None,
        document_caps: Vec::new(),
        elsewhere: ambre_protocol::Elsewhere::Uncapped,
        standing: Vec::new(),
        signature: ambre_core::FixedBytes::<ambre_protocol::Signature>::from_array([0; 64]),
    };
    entry.signature = ambre_core::FixedBytes::<ambre_protocol::Signature>::from_array(
        signing
            .sign(entry.signed_bytes().expect("signed bytes").as_bytes())
            .to_bytes(),
    );
    entry.encode().expect("encode")
}

async fn open_direct(
    state: &Arc<AppState>,
    who: Id<User>,
    req: CreateDirectMessageRequest,
) -> Result<DirectMessageJson, AppError> {
    create_direct_message(State(state.clone()), session(who), Json::new(req))
        .await
        .map(|axum::Json(json)| json)
}

/// Opens `req` as `who`, then accepts it for each member it asked, as
/// members who share a space hold it at once (`SRV-437`).
async fn open_accepted(
    state: &Arc<AppState>,
    who: Id<User>,
    req: CreateDirectMessageRequest,
) -> DirectMessageJson {
    let members: Vec<Id<User>> = req.members.iter().map(|m| m.user_id).collect();
    let answer = open_direct(state, who, req).await.expect("create");
    for member in members {
        db::accept_direct_request(&state.db, &answer.channel_id, &member)
            .await
            .expect("accept");
    }
    answer
}

async fn direct_messages(state: &AppState) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM channels WHERE space_id IS NULL")
        .fetch_one(&state.db)
        .await
        .expect("count")
}

/// `SRV-175`: a direct message belongs to no space and is not public.
/// Every member is an editor of its `meta`, the creator included, so it
/// has no owner, and nobody deletes it for the others.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_direct_message_has_no_space_and_no_owner(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    let req = direct_request(alice, &[bob, carol]);
    let (channel_id, meta) = (req.channel_id, req.meta_id.document_id());

    let answer = open_accepted(&state, alice, req).await;
    assert_eq!(
        (answer.channel_id, answer.created),
        (channel_id, Creation::Created)
    );

    let channel = db::get_channel(&state.db, &channel_id)
        .await
        .expect("query")
        .expect("the channel exists");
    assert_eq!(channel.space_id, None);
    assert_eq!(channel.visibility, ambre_core::Visibility::Private);
    for who in [alice, bob, carol] {
        assert_eq!(role_on(&state, meta, who).await, Some(Role::Editor));
    }
    let log = db::membership_log(&state.db, &meta).await.expect("log");
    assert_eq!(
        log.len(),
        5,
        "create, seal, two invites, the creator's role"
    );
    assert_eq!(
        delete(&state, alice, channel_id).await,
        StatusCode::FORBIDDEN
    );
    assert!(exists(&state, meta).await);
}

/// `SRV-175`: the relay stores, for each member, the key wrapped for
/// that member, and reads none of them.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn each_member_holds_the_key_wrapped_for_them(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let req = direct_request(alice, &[bob]);
    let meta = req.meta_id.document_id();
    open_accepted(&state, alice, req).await;

    for (who, byte) in [(alice, 1u8), (bob, 2)] {
        let row = db::get_document_member(&state.db, &meta, &who)
            .await
            .expect("query")
            .expect("a member");
        assert_eq!(
            row.doc_key_enc,
            ambre_core::Encoded::new([byte; 48].to_vec())
        );
    }
}

/// `SRV-191`: a user lists each channel whose `meta` holds a row of
/// theirs. Here that is a public and a private channel of a space, and a
/// direct message with no space. A channel of someone else stays out.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_user_lists_every_channel_they_are_a_member_of(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    let space = space(&state, alice, &[(carol, Role::Editor)]).await;
    let public = public_channel(&state, alice, space).await;
    let private = private_channel(&state, alice, space).await;
    private_channel(&state, carol, space).await;
    let req = direct_request(alice, &[bob]);
    let direct = req.channel_id;
    open_accepted(&state, alice, req).await;

    let listed = |who: Id<User>| list_member_channels(State(state.clone()), session(who));
    let mut want = vec![
        (public.id, Some(space), ambre_core::Visibility::Public),
        (private.id, Some(space), ambre_core::Visibility::Private),
        (direct, None, ambre_core::Visibility::Private),
    ];
    want.sort_by_key(|(id, ..)| *id.as_bytes());
    let got: Vec<_> = listed(alice)
        .await
        .expect("listed")
        .0
        .channels
        .into_iter()
        .map(|c| (c.channel_id, c.space_id, c.visibility))
        .collect();
    assert_eq!(got, want);
    let bobs: Vec<_> = listed(bob)
        .await
        .expect("listed")
        .0
        .channels
        .into_iter()
        .map(|c| (c.channel_id, c.space_id, c.visibility))
        .collect();
    assert_eq!(bobs, vec![(direct, None, ambre_core::Visibility::Private)]);
}

/// `SRV-219`: the listing carries the name sealed beside each channel's
/// `meta`, untouched, and the caller's own copy of the key. The exchange
/// key of whoever wrapped it comes too. A channel never named has none.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_listed_channel_carries_its_sealed_name_and_the_callers_key(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let req = direct_request(alice, &[bob]);
    let meta = req.meta_id.document_id();
    open_accepted(&state, alice, req).await;
    let listed = |who: Id<User>| list_member_channels(State(state.clone()), session(who));
    let first = listed(bob).await.expect("listed").0.channels;
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].meta_id.document_id(), meta);
    assert_eq!(first[0].name_enc, None, "never named");

    let sealed = [9u8; 40].to_vec();
    let renamed = crate::routes::rename_document(
        State(state.clone()),
        session(bob),
        PathId::new(meta),
        Json::new(crate::routes::RenameDocumentRequest {
            name_enc: ambre_core::Encoded::new(sealed.clone()),
        }),
    )
    .await;
    assert_eq!(status(renamed), StatusCode::OK);
    let bobs = listed(bob).await.expect("listed").0.channels;
    assert_eq!(
        bobs[0].name_enc.as_ref().map(ambre_core::Encoded::as_bytes),
        Some(sealed.as_slice())
    );
    assert_eq!(
        bobs[0].doc_key_enc,
        ambre_core::Encoded::new([2u8; 48].to_vec())
    );
    assert_eq!(
        bobs[0].wrapper_exchange_pub_key,
        Some(ambre_core::FixedBytes::from_array([4u8; 32]))
    );
    let alices = listed(alice).await.expect("listed").0.channels;
    assert_eq!(
        alices[0]
            .name_enc
            .as_ref()
            .map(ambre_core::Encoded::as_bytes),
        Some(sealed.as_slice())
    );
    assert_eq!(
        alices[0].doc_key_enc,
        ambre_core::Encoded::new([1u8; 48].to_vec())
    );
}

/// `SRV-346`: a viewer of a channel's `meta` cannot seal a name beside
/// it, nor can a user outside the channel. The refusal leaves the
/// sealed name as it was, and an owner of the same `meta` still renames.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_rename_of_a_channel_from_a_reader_is_refused(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let vera = user(&state, "vera@test.dev").await;
    let mallory = user(&state, "mallory@test.dev").await;
    let req = direct_request(alice, &[bob]);
    let meta = req.meta_id.document_id();
    open_direct(&state, alice, req).await.expect("create");
    grant(&state, meta, vera, Role::Viewer).await;
    let rename = |who: Id<User>, sealed: u8| {
        crate::routes::rename_document(
            State(state.clone()),
            session(who),
            PathId::new(meta),
            Json::new(crate::routes::RenameDocumentRequest {
                name_enc: ambre_core::Encoded::new([sealed; 40].to_vec()),
            }),
        )
    };
    let sealed_name = || async {
        list_member_channels(State(state.clone()), session(alice))
            .await
            .expect("listed")
            .0
            .channels[0]
            .name_enc
            .as_ref()
            .map(|name| name.as_bytes().to_vec())
    };

    assert_eq!(status(rename(vera, 7).await), StatusCode::FORBIDDEN);
    assert_eq!(status(rename(mallory, 7).await), StatusCode::FORBIDDEN);
    assert_eq!(sealed_name().await, None, "no reader names the channel");

    assert_eq!(status(rename(alice, 9).await), StatusCode::OK);
    assert_eq!(status(rename(vera, 7).await), StatusCode::FORBIDDEN);
    assert_eq!(sealed_name().await, Some([9u8; 40].to_vec()), "kept");
}

/// `SRV-220`: a direct message lists the display names of its other
/// members, by name, the caller left out. A channel of a space lists
/// none, whoever its members are.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_listed_direct_message_names_its_other_members(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = named_user(&state, "alice@test.dev", "Alice").await;
    let bob = named_user(&state, "bob@test.dev", "Bob").await;
    let carol = named_user(&state, "carol@test.dev", "Carol").await;
    let space = space(&state, alice, &[(carol, Role::Editor)]).await;
    let public = public_channel(&state, alice, space).await;
    let req = direct_request(alice, &[carol, bob]);
    let direct = req.channel_id;
    open_accepted(&state, alice, req).await;

    let peers = |who: Id<User>| {
        let state = state.clone();
        async move {
            list_member_channels(State(state), session(who))
                .await
                .expect("listed")
                .0
                .channels
                .into_iter()
                .map(|c| {
                    let names: Vec<String> =
                        c.peers.iter().map(|p| p.as_str().to_owned()).collect();
                    (c.channel_id, names)
                })
                .collect::<std::collections::HashMap<_, _>>()
        }
    };
    let alices = peers(alice).await;
    assert_eq!(alices[&direct], ["Bob", "Carol"]);
    assert!(alices[&public.id].is_empty(), "a channel of a space");
    assert_eq!(peers(carol).await[&direct], ["Alice", "Bob"]);
    assert_eq!(peers(bob).await[&direct], ["Alice", "Carol"]);
}

/// `SRV-504`: once a user is alone in a direct message, the listing names those
/// its log says were in it, by name. While someone else stays, it names none of
/// those who left. No channel of a space names any.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_direct_message_everybody_left_names_who_was_in_it(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = named_user(&state, "alice@test.dev", "Alice").await;
    let bob = named_user(&state, "bob@test.dev", "Bob").await;
    let carol = named_user(&state, "carol@test.dev", "Carol").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let private = private_channel(&state, alice, space).await;
    grant(&state, private.meta.document_id(), bob, Role::Editor).await;
    leave(&state, bob, &private).await.expect("leave");
    let req = direct_request(alice, &[carol, bob]);
    let (direct, meta) = (req.channel_id, req.meta_id.document_id());
    open_accepted(&state, alice, req).await;

    let listed = async || {
        let answer = list_member_channels(State(state.clone()), session(alice)).await;
        let channels = answer.expect("listed").0.channels;
        assert!(
            channels
                .iter()
                .all(|c| c.channel_id == direct || c.left.is_empty()),
            "a channel of a space names nobody"
        );
        let row = channels.into_iter().find(|c| c.channel_id == direct);
        let row = row.expect("the direct message");
        let left: Vec<_> = row
            .left
            .iter()
            .map(|m| (m.user_id, m.display_name.as_str().to_owned()))
            .collect();
        (row.peers.len(), left)
    };
    let out = async |who: Id<User>| {
        let entries = db::RemovalEntries {
            entry: Some(db::LogEntry {
                position: ambre_core::Seq::<ambre_protocol::LogPlaces>::new(
                    log_length(&state, meta).await,
                ),
                bytes: revoke_at_end(&state, meta, who, who).await,
            }),
            ..Default::default()
        };
        let due = crate::deletion::sweep_due(&state);
        db::remove_document_member(&state.db, &meta, &who, &entries, due)
            .await
            .expect("leave");
    };
    assert_eq!(listed().await, (2, Vec::new()));
    out(carol).await;
    assert_eq!(listed().await, (1, Vec::new()), "Bob is still there");
    out(bob).await;
    assert_eq!(
        listed().await,
        (
            0,
            vec![(bob, "Bob".to_owned()), (carol, "Carol".to_owned())]
        )
    );
}

/// `SRV-452`: each listed channel carries its members, as a push counts
/// them. A member still invited is no member yet.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_listed_channel_carries_its_member_count(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = named_user(&state, "alice@test.dev", "Alice").await;
    let bob = named_user(&state, "bob@test.dev", "Bob").await;
    let carol = named_user(&state, "carol@test.dev", "Carol").await;
    let space = space(&state, alice, &[(carol, Role::Editor)]).await;
    let public = public_channel(&state, alice, space).await;
    let accepted = direct_request(alice, &[carol, bob]);
    let direct = accepted.channel_id;
    open_accepted(&state, alice, accepted).await;
    let asked = direct_request(alice, &[bob]);
    let pending = asked.channel_id;
    open_direct(&state, alice, asked).await.expect("create");
    let counts = list_member_channels(State(state.clone()), session(alice))
        .await
        .expect("listed")
        .0
        .channels
        .into_iter()
        .map(|c| (c.channel_id, c.member_count.get()))
        .collect::<std::collections::HashMap<_, _>>();
    assert_eq!(counts[&public.id], 1, "the creator alone");
    assert_eq!(counts[&direct], 3);
    assert_eq!(counts[&pending], 1, "an invitation not yet answered");
    let pushed = crate::db::push_targets(&state.db, &direct, &alice)
        .await
        .expect("targets")
        .0;
    assert_eq!(pushed.get(), counts[&direct], "the count a push reads");
}

/// `SRV-223`: each listed channel carries the last number of its `meta`,
/// the higher of the ephemeral counter and the register's horizon. A
/// `meta` that holds nothing lists zero.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_listed_channel_carries_the_last_number_of_its_meta(pool: sqlx::PgPool) {
    use rustis::commands::StringCommands;
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[]).await;
    let public = public_channel(&state, alice, space).await;
    let private = private_channel(&state, alice, space).await;
    let req = direct_request(alice, &[bob]);
    let (direct, direct_meta) = (req.channel_id, req.meta_id.document_id());
    open_direct(&state, alice, req).await.expect("create");
    state
        .redis
        .set(format!("doc:{{{direct_meta}}}:seq"), 6)
        .await
        .expect("counter");
    sqlx::query(
        "INSERT INTO snapshots (document_id, author_pubkey, s3_key, covered_seq) \
         VALUES ($1, $2, 'k', 4)",
    )
    .bind(uuid_of_doc(public.meta.document_id()))
    .bind([1u8; 32].as_slice())
    .execute(&state.db)
    .await
    .expect("snapshot");

    let lasts: std::collections::HashMap<_, _> =
        list_member_channels(State(state.clone()), session(alice))
            .await
            .expect("listed")
            .0
            .channels
            .into_iter()
            .map(|c| (c.channel_id, c.meta_last))
            .collect();
    assert_eq!(
        lasts[&direct],
        ambre_core::Seq::<ambre_core::Relay>::new(6),
        "the live counter"
    );
    assert_eq!(
        lasts[&public.id],
        ambre_core::Seq::<ambre_core::Relay>::new(4),
        "the register"
    );
    assert_eq!(
        lasts[&private.id],
        ambre_core::Seq::<ambre_core::Relay>::new(0),
        "nothing held"
    );
}

/// `SRV-490`: the `meta` of a channel answers for each document of the
/// channel. Any other document answers for itself alone.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_meta_lists_the_standing_snapshots_of_each_document_of_its_channel(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let space = space(&state, alice, &[]).await;
    let channel = public_channel(&state, alice, space).await;
    let other = public_channel(&state, alice, space).await;
    let (meta, segment) = (channel.meta.document_id(), channel.segment.document_id());
    for document in [meta, segment, other.meta.document_id()] {
        sqlx::query(
            "INSERT INTO snapshots (document_id, author_pubkey, s3_key, covered_seq, status, \
             author_blob, author_signature) VALUES ($1, $2, 'k', 4, 'self', $3, $4)",
        )
        .bind(uuid_of_doc(document))
        .bind([1u8; 32].as_slice())
        .bind([2u8; 32].as_slice())
        .bind([3u8; 64].as_slice())
        .execute(&state.db)
        .await
        .expect("snapshot");
    }
    let listed = async |document: Id<Document>| {
        crate::db::standing_snapshots(
            &state.db,
            &document,
            &ambre_core::FixedBytes::from_array([1; 32]),
        )
        .await
        .expect("listed")
        .into_iter()
        .map(|l| l.document_id)
        .collect::<std::collections::HashSet<_>>()
    };
    assert_eq!(
        listed(meta).await,
        std::collections::HashSet::from([meta, segment])
    );
    assert_eq!(
        listed(segment).await,
        std::collections::HashSet::from([segment])
    );
}

/// `SRV-494` in a channel: the members of its `meta` decide for each of its
/// documents. A locked segment asks for no snapshot.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_locked_segment_asks_no_client_to_replace_its_snapshot(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let space = space(&state, alice, &[]).await;
    let segment = public_channel(&state, alice, space)
        .await
        .segment
        .document_id();
    let key: Vec<u8> = sqlx::query_scalar("SELECT signing_pubkey FROM users WHERE id = $1")
        .bind(uuid::Uuid::from_bytes(*alice.as_bytes()))
        .fetch_one(&state.db)
        .await
        .expect("a key");
    let asks = async || {
        let held = ambre_core::Seq::<ambre_core::Relay>::new(4);
        crate::db::outlives_its_member(&state.db, &segment, &alice, held)
            .await
            .expect("read")
    };
    for (author, expected) in [(key, false), (vec![1u8; 32], true)] {
        sqlx::query(
            "INSERT INTO snapshots (document_id, author_pubkey, s3_key, covered_seq, status) \
             VALUES ($1, $2, 'k', 4, 'self')",
        )
        .bind(uuid_of_doc(segment))
        .bind(author)
        .execute(&state.db)
        .await
        .expect("snapshot");
        assert_eq!(asks().await, expected);
    }
    sqlx::query("UPDATE channel_documents SET horizon = 4 WHERE document_id = $1")
        .bind(uuid_of_doc(segment))
        .execute(&state.db)
        .await
        .expect("locked");
    assert!(!asks().await);
}

/// The next message on `stream`, decoded, or `None` after `millis`.
async fn next_notice(
    stream: &mut rustis::client::PubSubStream,
    millis: u64,
) -> Option<ambre_protocol::ws::WsServerMsg> {
    use futures_util::StreamExt;
    let heard = tokio::time::timeout(std::time::Duration::from_millis(millis), stream.next())
        .await
        .ok()?
        .expect("a message")
        .expect("readable");
    Some(
        ambre_protocol::ws::decode_server_msg(&ambre_core::Payload::new(heard.payload().to_vec()))
            .expect("decodes"),
    )
}

/// `SRV-192`: a new direct message reaches the topic of each of its
/// members, its creator included, as the share of its `meta`. The same
/// request again finds the channel and says nothing. An invite into a
/// private channel reaches the invitee the same way.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_member_a_channel_adds_hears_the_share_of_its_meta(pool: sqlx::PgPool) {
    use ambre_protocol::ws::WsServerMsg;
    use rustis::commands::PubSubCommands;

    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    // Bob shares a space with Alice, so the direct message holds him at
    // once (`SRV-437`).
    space(&state, alice, &[(bob, Role::Editor)]).await;
    let mut topics = Vec::new();
    for member in [alice, bob, carol] {
        let listener = crate::test_helpers::connect_test_redis()
            .await
            .expect("redis");
        topics.push(
            listener
                .ssubscribe(format!("user:{{{member}}}"))
                .await
                .expect("subscribe"),
        );
    }
    let shared = |notice: Option<WsServerMsg>, meta: Id<Document>| {
        matches!(
            notice,
            Some(WsServerMsg::DocumentShared { document_id, doc_type })
                if document_id == meta && doc_type == ambre_core::DocType::Murmure
        )
    };

    let req = direct_request(alice, &[bob]);
    let meta = req.meta_id.document_id();
    open_direct(&state, alice, req).await.expect("create");
    for stream in &mut topics[..2] {
        assert!(shared(next_notice(stream, 5000).await, meta));
    }
    open_direct(&state, bob, direct_request(bob, &[alice]))
        .await
        .expect("open");
    for stream in &mut topics {
        assert!(next_notice(stream, 300).await.is_none(), "a reuse spoke");
    }

    let space = space(&state, alice, &[(carol, Role::Editor)]).await;
    let channel = private_channel(&state, alice, space).await;
    let meta = channel.meta.document_id();
    assert_eq!(
        invite(&state, alice, meta, "carol@test.dev", [6; 16]).await,
        StatusCode::OK
    );
    assert!(shared(next_notice(&mut topics[2], 5000).await, meta));
}

/// `SRV-176`: a request for a set of members that already has a direct
/// message answers it, from either side. It writes nothing: no channel,
/// no document, no member.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_same_members_reach_the_same_direct_message(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let first = direct_request(alice, &[bob]);
    let (channel_id, meta) = (first.channel_id, first.meta_id.document_id());
    open_direct(&state, alice, first).await.expect("create");

    let again = direct_request(bob, &[alice]);
    let (other_id, other_meta) = (again.channel_id, again.meta_id.document_id());
    let answer = open_direct(&state, bob, again).await.expect("open");
    assert_eq!(
        (answer.channel_id, answer.created),
        (channel_id, Creation::Existing)
    );
    assert!(
        db::get_channel(&state.db, &other_id)
            .await
            .expect("query")
            .is_none()
    );
    assert!(!exists(&state, other_meta).await);
    assert_eq!(member_ids(&state, meta).await.len(), 2);
    assert_eq!(
        db::membership_log(&state.db, &meta)
            .await
            .expect("log")
            .len(),
        4
    );
    assert_eq!(direct_messages(&state).await, 1);

    let wider = direct_request(alice, &[bob, user(&state, "carol@test.dev").await]);
    let answer = open_direct(&state, alice, wider).await.expect("create");
    assert_eq!(
        answer.created,
        Creation::Created,
        "one more member is another set"
    );
    assert_eq!(direct_messages(&state).await, 2);
}

/// `SRV-430`: Mallory creates a direct message with Alice and Bob, then
/// leaves it. A request for the direct message of Alice and Bob creates
/// one of its own, and never answers the channel Mallory chose.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_direct_message_answers_the_set_it_was_created_for(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let mallory = user(&state, "mallory@test.dev").await;
    let planted = direct_request(mallory, &[alice, bob]);
    let (planted_id, planted_meta) = (planted.channel_id, planted.meta_id.document_id());
    open_direct(&state, mallory, planted).await.expect("create");
    sqlx::query("DELETE FROM document_members WHERE document_id = $1 AND user_id = $2")
        .bind(uuid_of_doc(planted_meta))
        .bind(crate::db::id_to_uuid(mallory))
        .execute(&state.db)
        .await
        .expect("leave");
    assert_eq!(member_ids(&state, planted_meta).await.len(), 2);

    let asked = direct_request(alice, &[bob]);
    let answer = open_direct(&state, alice, asked).await.expect("create");
    assert_eq!(answer.created, Creation::Created);
    assert_ne!(answer.channel_id, planted_id);
}

/// `SRV-176`: two requests racing for one set of members create one
/// direct message, and both answer it.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn racing_requests_create_one_direct_message(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let (a, b) = tokio::join!(
        open_direct(&state, alice, direct_request(alice, &[bob])),
        open_direct(&state, bob, direct_request(bob, &[alice])),
    );
    let (a, b) = (a.expect("alice"), b.expect("bob"));
    assert_eq!(a.channel_id, b.channel_id);
    assert!(a.created != b.created, "exactly one created it");
    assert_eq!(direct_messages(&state).await, 1);
}

/// `SRV-240`: a direct message past its budget is refused before any
/// lookup. Its members are unknown users, so a lookup would answer
/// `NotFound`. One member fewer is the largest direct message, created.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_direct_message_past_its_budget_is_refused_before_any_lookup(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let max = ambre_protocol::membership::DIRECT_MESSAGE_MAX_MEMBERS;

    let strangers: Vec<Id<User>> = (0..max).map(|_| Id::<User>::mint()).collect();
    assert!(matches!(
        open_direct(&state, alice, direct_request(alice, &strangers)).await,
        Err(AppError::BadRequest(_))
    ));
    assert_eq!(direct_messages(&state).await, 0);

    let mut others = Vec::new();
    for i in 1..max {
        others.push(user(&state, &format!("member{i}@test.dev")).await);
    }
    let answer = open_direct(&state, alice, direct_request(alice, &others))
        .await
        .expect("the largest direct message");
    assert_eq!(answer.created, Creation::Created);
}

/// `SRV-175`: a log that leaves the creator an owner, or a request that
/// names the caller as a member, is refused, and nothing is written.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_direct_message_with_an_owner_is_refused(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;

    let mut owned = direct_request(alice, &[bob]);
    owned.entries.pop();
    assert!(matches!(
        open_direct(&state, alice, owned).await,
        Err(AppError::BadRequest(_))
    ));
    let mut swapped = direct_request(alice, &[bob]);
    let last = swapped.entries.len() - 1;
    swapped.entries[last] = authored_entry(
        swapped.meta_id.document_id(),
        u64::try_from(last).expect("position"),
        alice,
        MembershipAct::ChangeRole,
        Role::Owner,
        None,
        alice,
    );
    assert!(matches!(
        open_direct(&state, alice, swapped).await,
        Err(AppError::BadRequest(_))
    ));
    let with_self = direct_request(alice, &[alice]);
    assert!(matches!(
        open_direct(&state, alice, with_self).await,
        Err(AppError::BadRequest(_))
    ));
    assert_eq!(direct_messages(&state).await, 0);
}

// --- The consent of a member added to a direct message (audit `W641`) ---

/// The channels `user` lists, by identifier.
async fn listed_channels(state: &Arc<AppState>, user: Id<User>) -> Vec<Id<id::Channel>> {
    list_member_channels(State(state.clone()), session(user))
        .await
        .expect("listed")
        .0
        .channels
        .into_iter()
        .map(|c| c.channel_id)
        .collect()
}

/// The direct messages that wait for `user`, as their listing answers them.
async fn requests_of(state: &Arc<AppState>, user: Id<User>) -> Vec<DirectRequestJson> {
    list_direct_requests(State(state.clone()), session(user))
        .await
        .expect("listed")
        .0
        .requests
}

/// `who` accepts the direct message `channel`.
async fn accept(state: &Arc<AppState>, who: Id<User>, channel: Id<id::Channel>) -> StatusCode {
    status(
        accept_direct_request(
            State(state.clone()),
            session(who),
            OpaquePathId::new(channel),
        )
        .await,
    )
}

/// `who` declines the direct message `channel`, under the removal they
/// sign at the next place of its log (`SRV-439`).
async fn decline(state: &Arc<AppState>, who: Id<User>, channel: Id<id::Channel>) -> StatusCode {
    let entry = match db::pending_direct_meta(&state.db, &channel, &who)
        .await
        .expect("query")
    {
        Some(meta) => {
            let place = db::membership_log(&state.db, &meta)
                .await
                .expect("log")
                .len();
            let place = u64::try_from(place).expect("a place");
            Some(signed_entry(
                meta,
                place,
                who,
                MembershipAct::Revoke,
                Role::Editor,
            ))
        }
        None => None,
    };
    unsigned_decline(state, who, channel, entry).await
}

/// `who` declines `channel` with `entry`, or with none.
async fn unsigned_decline(
    state: &Arc<AppState>,
    who: Id<User>,
    channel: Id<id::Channel>,
    entry: Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
) -> StatusCode {
    status(
        decline_direct_request(
            State(state.clone()),
            session(who),
            OpaquePathId::new(channel),
            Json::new(crate::routes::share::RemovalRequest {
                entry,
                continued: Vec::new(),
                channels: Vec::new(),
            }),
        )
        .await,
    )
}

/// Gives `user` `count` channels of a space of their own, each with a row
/// of `consent`. The rows go straight to the store, as a long history
/// would leave them.
async fn fill_channels(state: &AppState, user: Id<User>, count: u32, consent: db::Consent) {
    let space = document(state, user).await;
    let uid = crate::db::id_to_uuid(user);
    let count = i32::try_from(count).expect("a count of rows");
    // A test fills one account twice, once per consent, so the salt names
    // both: each call mints identifiers of its own.
    let salt = match consent {
        db::Consent::Accepted => format!("{uid}a"),
        db::Consent::Pending => format!("{uid}p"),
    };
    for statement in [
        "INSERT INTO documents (id, owner_id, doc_type) \
         SELECT md5('d' || $2 || i)::uuid, $1, 'murmure' FROM generate_series(1, $3) i",
        "INSERT INTO channels (id, space_id, is_public) \
         SELECT md5('c' || $2 || i)::uuid, $4, false FROM generate_series(1, $3) i",
        "INSERT INTO channel_documents (document_id, channel_id, kind) \
         SELECT md5('d' || $2 || i)::uuid, md5('c' || $2 || i)::uuid, 'meta' \
         FROM generate_series(1, $3) i",
        "INSERT INTO document_members (document_id, user_id, role, doc_key_enc, pending) \
         SELECT md5('d' || $2 || i)::uuid, $1, 'editor', '\\x00'::bytea, $5 \
         FROM generate_series(1, $3) i",
    ] {
        sqlx::query(statement)
            .bind(uid)
            .bind(&salt)
            .bind(count)
            .bind(uuid_of_doc(space))
            .bind(consent == db::Consent::Pending)
            .execute(&state.db)
            .await
            .expect("fill");
    }
}

/// `SRV-435`: Bob shares no space with Alice, so her direct message asks
/// him. Until he answers, nothing of it reaches him: no listing entry, no
/// document entry, no row, no channel document and no call.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_pending_member_reads_nothing_of_a_direct_message(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let req = direct_request(alice, &[bob]);
    let (channel, meta) = (req.channel_id, req.meta_id.document_id());
    open_direct(&state, alice, req).await.expect("create");

    assert_eq!(listed_channels(&state, alice).await, [channel]);
    assert!(listed_channels(&state, bob).await.is_empty());
    let documents = db::list_documents_for_user(&state.db, &bob, db::Shelf::Live)
        .await
        .expect("query");
    assert!(documents.iter().all(|d| d.id != meta), "a document entry");
    assert!(
        db::get_document_member(&state.db, &meta, &bob)
            .await
            .expect("query")
            .is_none(),
        "the key wrapped for him"
    );
    assert_eq!(role_on(&state, meta, bob).await, None);
    assert_eq!(
        status(
            list_channel_documents(
                State(state.clone()),
                session(bob),
                OpaquePathId::new(channel)
            )
            .await
        ),
        StatusCode::FORBIDDEN
    );
    assert!(
        !db::is_channel_member(&state.db, &channel, &bob)
            .await
            .expect("query")
    );
    assert_eq!(
        member_ids(&state, meta).await.len(),
        2,
        "Alice reads his row"
    );
}

/// `SRV-436`: a direct message tells its creator of its `meta`, and says
/// nothing to the member it asked. An invite into it says nothing to a
/// stranger either. An accept then tells the member.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_pending_member_hears_no_share_of_the_direct_message(pool: sqlx::PgPool) {
    use ambre_protocol::ws::WsServerMsg;
    use rustis::commands::PubSubCommands;

    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let dave = user(&state, "dave@test.dev").await;
    let mut topics = Vec::new();
    for member in [alice, bob, dave] {
        let listener = crate::test_helpers::connect_test_redis()
            .await
            .expect("redis");
        topics.push(
            listener
                .ssubscribe(format!("user:{{{member}}}"))
                .await
                .expect("subscribe"),
        );
    }
    let shared = |notice: Option<WsServerMsg>, meta: Id<Document>| {
        matches!(
            notice,
            Some(WsServerMsg::DocumentShared { document_id, .. }) if document_id == meta
        )
    };

    let req = direct_request(alice, &[bob]);
    let (channel, meta) = (req.channel_id, req.meta_id.document_id());
    open_direct(&state, alice, req).await.expect("create");
    assert!(shared(next_notice(&mut topics[0], 5000).await, meta));
    assert!(
        next_notice(&mut topics[1], 300).await.is_none(),
        "Bob heard it"
    );

    assert_eq!(
        invite(&state, alice, meta, "dave@test.dev", [8; 16]).await,
        StatusCode::OK
    );
    assert!(
        next_notice(&mut topics[2], 300).await.is_none(),
        "Dave heard it"
    );

    assert_eq!(accept(&state, bob, channel).await, StatusCode::NO_CONTENT);
    assert!(shared(next_notice(&mut topics[1], 5000).await, meta));
}

/// `SRV-437`: a member who shares a space with whoever adds them joins the
/// direct message at once, and one who shares none is asked. An invite into
/// a direct message decides the same way.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_member_who_shares_a_space_joins_a_direct_message_at_once(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    let dave = user(&state, "dave@test.dev").await;
    let erin = user(&state, "erin@test.dev").await;
    space(&state, alice, &[(bob, Role::Editor), (erin, Role::Viewer)]).await;
    let req = direct_request(alice, &[bob, carol]);
    let (channel, meta) = (req.channel_id, req.meta_id.document_id());
    open_direct(&state, alice, req).await.expect("create");

    assert_eq!(role_on(&state, meta, bob).await, Some(Role::Editor));
    assert_eq!(listed_channels(&state, bob).await, [channel]);
    assert!(requests_of(&state, bob).await.is_empty());
    assert_eq!(role_on(&state, meta, carol).await, None);
    assert_eq!(requests_of(&state, carol).await.len(), 1);

    for (invitee, email) in [(dave, "dave@test.dev"), (erin, "erin@test.dev")] {
        assert_eq!(
            invite(&state, alice, meta, email, [8; 16]).await,
            StatusCode::OK,
            "{email}"
        );
        assert!(member_ids(&state, meta).await.contains(&invitee));
    }
    assert_eq!(
        role_on(&state, meta, dave).await,
        None,
        "a stranger is asked"
    );
    assert_eq!(requests_of(&state, dave).await.len(), 1);
    assert_eq!(role_on(&state, meta, erin).await, Some(Role::Editor));
    assert_eq!(
        invite(&state, bob, meta, "dave@test.dev", [8; 16]).await,
        StatusCode::CONFLICT,
        "the answer is Dave's"
    );
}

/// `SRV-438`: an accept makes the member asked a member: the channel is
/// listed with his own wrap, and his row grants him its documents. A second
/// accept, or one from a stranger, is refused.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_accept_makes_the_pending_member_a_member(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let eve = user(&state, "eve@test.dev").await;
    let req = direct_request(alice, &[bob]);
    let (channel, meta) = (req.channel_id, req.meta_id.document_id());
    open_direct(&state, alice, req).await.expect("create");

    assert_eq!(accept(&state, eve, channel).await, StatusCode::FORBIDDEN);
    assert_eq!(accept(&state, bob, channel).await, StatusCode::NO_CONTENT);
    assert_eq!(listed_channels(&state, bob).await, [channel]);
    let row = db::get_document_member(&state.db, &meta, &bob)
        .await
        .expect("query")
        .expect("a member");
    assert_eq!(row.role, Role::Editor);
    assert_eq!(row.doc_key_enc, ambre_core::Encoded::new([2; 48].to_vec()));
    assert!(requests_of(&state, bob).await.is_empty());
    assert_eq!(accept(&state, bob, channel).await, StatusCode::FORBIDDEN);
}

/// `SRV-439`: a decline appends the removal the member asked signs, and
/// deletes their row in the same transaction. One with no entry is refused.
/// The channel stays for the others, owing no rotation. A decline that
/// takes the last row deletes the channel. A member asked declines nothing
/// else.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_decline_removes_the_pending_member(pool: sqlx::PgPool) {
    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    let req = direct_request(alice, &[bob, carol]);
    let (channel, meta) = (req.channel_id, req.meta_id.document_id());
    open_direct(&state, alice, req).await.expect("create");
    assert_eq!(accept(&state, carol, channel).await, StatusCode::NO_CONTENT);

    assert_eq!(decline(&state, carol, channel).await, StatusCode::FORBIDDEN);
    // A row deleted with no entry would leave the log naming Bob: refused.
    assert_eq!(
        unsigned_decline(&state, bob, channel, None).await,
        StatusCode::BAD_REQUEST
    );
    let before = db::membership_log(&state.db, &meta)
        .await
        .expect("log")
        .len();
    assert_eq!(decline(&state, bob, channel).await, StatusCode::NO_CONTENT);
    assert_eq!(
        db::membership_log(&state.db, &meta)
            .await
            .expect("log")
            .len(),
        before + 1,
        "the log holds Bob's removal"
    );
    let mut stay = vec![alice, carol];
    stay.sort_by_key(|id| *id.as_bytes());
    assert_eq!(member_ids(&state, meta).await, stay);
    assert!(requests_of(&state, bob).await.is_empty());
    assert!(
        !db::rotation_owed(&state.db, &meta).await.expect("query"),
        "Bob read no key"
    );

    let lone = direct_request(alice, &[bob]);
    let (lone_channel, lone_meta) = (lone.channel_id, lone.meta_id.document_id());
    open_direct(&state, alice, lone).await.expect("create");
    sqlx::query("DELETE FROM document_members WHERE document_id = $1 AND user_id = $2")
        .bind(uuid_of_doc(lone_meta))
        .bind(crate::db::id_to_uuid(alice))
        .execute(&state.db)
        .await
        .expect("Alice leaves");
    assert_eq!(
        decline(&state, bob, lone_channel).await,
        StatusCode::NO_CONTENT
    );
    assert!(
        db::get_channel(&state.db, &lone_channel)
            .await
            .expect("query")
            .is_none()
    );
}

/// `SRV-440`: the listing of requests names each direct message that asks
/// the caller, who asked and the other members. An accepted one, and one
/// of a shared space, stay out.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_member_lists_the_direct_messages_that_ask_them(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = named_user(&state, "alice@test.dev", "Alice").await;
    let bob = named_user(&state, "bob@test.dev", "Bob").await;
    let carol = named_user(&state, "carol@test.dev", "Carol").await;
    let req = direct_request(alice, &[bob, carol]);
    let (channel, meta) = (req.channel_id, req.meta_id);
    open_direct(&state, alice, req).await.expect("create");
    open_accepted(&state, carol, direct_request(carol, &[bob])).await;

    let requests = requests_of(&state, bob).await;
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(
        (request.channel_id, request.meta_id, request.from),
        (channel, meta, alice)
    );
    assert_eq!(request.from_name.as_str(), "Alice");
    let peers: Vec<&str> = request.peers.iter().map(|p| p.as_str()).collect();
    assert_eq!(peers, ["Alice", "Carol"]);
    assert_eq!(requests_of(&state, carol).await.len(), 1, "Alice's");
}

/// `SRV-441`: an account creates at most its budget of direct messages in
/// a rolling day. One past it answers a 429 that names the wait until a
/// place frees, and writes nothing. A creation older than a day counts no
/// more, and a reuse counts none.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_direct_message_past_the_creations_of_a_day_is_refused(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    let budget = i32::try_from(db::DIRECT_MESSAGES_PER_DAY.get()).expect("budget");
    sqlx::query(
        "INSERT INTO direct_message_creations (user_id, created_at) \
         SELECT $1, now() - interval '2 days' FROM generate_series(1, 5) \
         UNION ALL SELECT $1, now() - interval '1 hour' FROM generate_series(1, $2 - 1)",
    )
    .bind(crate::db::id_to_uuid(alice))
    .bind(budget)
    .execute(&state.db)
    .await
    .expect("history");

    let last = open_direct(&state, alice, direct_request(alice, &[bob]))
        .await
        .expect("the last of the day");
    assert_eq!(last.created, Creation::Created);
    let reuse = open_direct(&state, alice, direct_request(alice, &[bob]))
        .await
        .expect("a reuse");
    assert_eq!(reuse.created, Creation::Existing);
    let past = direct_request(alice, &[carol]);
    let past_meta = past.meta_id.document_id();
    let Err(refusal) = open_direct(&state, alice, past).await else {
        panic!("a creation past the day's budget lands");
    };
    // The oldest creation of the day left an hour ago, so a place frees in
    // about 23 hours, which the 429 names.
    let AppError::TooManyRequests { retry_after, .. } = &refusal else {
        panic!("expected a 429, got {refusal:?}");
    };
    assert!(
        (82_000..=82_800).contains(&retry_after.get()),
        "{}",
        retry_after.get()
    );
    let response = axum::response::IntoResponse::into_response(refusal);
    assert_eq!(response.status(), axum::http::StatusCode::TOO_MANY_REQUESTS);
    assert!(response.headers().contains_key("retry-after"));
    assert!(!exists(&state, past_meta).await);
    assert_eq!(direct_messages(&state).await, 1);
}

/// `SRV-442`: an account holds a row in at most its budget of channels. A
/// direct message, a self-join and an invite that would add one more are
/// each refused, and add no row. One place short, the add lands.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_add_past_the_channels_of_an_account_is_refused(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    let budget = db::CHANNELS_PER_ACCOUNT.get();
    fill_channels(&state, bob, budget, db::Consent::Accepted).await;
    fill_channels(&state, carol, budget - 1, db::Consent::Accepted).await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let public = public_channel(&state, alice, space).await;
    let private = private_channel(&state, alice, space).await;

    let refused = direct_request(alice, &[bob]);
    let refused_meta = refused.meta_id.document_id();
    assert!(matches!(
        open_direct(&state, alice, refused).await,
        Err(AppError::Conflict { .. })
    ));
    assert!(!exists(&state, refused_meta).await);
    assert_eq!(join(&state, bob, public.id, 3).await, StatusCode::CONFLICT);
    assert_eq!(role_on(&state, public.meta.document_id(), bob).await, None);
    assert_eq!(
        invite(
            &state,
            alice,
            private.meta.document_id(),
            "bob@test.dev",
            [6; 16]
        )
        .await,
        StatusCode::CONFLICT
    );
    assert_eq!(role_on(&state, private.meta.document_id(), bob).await, None);

    let answer = open_direct(&state, alice, direct_request(alice, &[carol]))
        .await
        .expect("the last place");
    assert_eq!(answer.created, Creation::Created);
}

/// `SRV-443`: an account waits on at most its budget of requests. A direct
/// message that would ask it once more is refused and writes nothing. One
/// request short, the direct message lands.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_request_past_the_requests_of_an_account_is_refused(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    let budget = db::PENDING_REQUESTS_PER_ACCOUNT.get();
    fill_channels(&state, bob, budget, db::Consent::Pending).await;
    fill_channels(&state, carol, budget - 1, db::Consent::Pending).await;

    let refused = direct_request(alice, &[bob]);
    let refused_meta = refused.meta_id.document_id();
    assert!(matches!(
        open_direct(&state, alice, refused).await,
        Err(AppError::Conflict { .. })
    ));
    assert!(!exists(&state, refused_meta).await);
    let answer = open_direct(&state, alice, direct_request(alice, &[carol]))
        .await
        .expect("the last request");
    assert_eq!(answer.created, Creation::Created);
    assert_eq!(direct_messages(&state).await, 1);
}

/// `SRV-444`: a member asked who opens the direct message of the same set
/// reaches it, and joins it as an accept would.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_pending_member_who_opens_the_same_set_accepts_it(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let req = direct_request(alice, &[bob]);
    let (channel, meta) = (req.channel_id, req.meta_id.document_id());
    open_direct(&state, alice, req).await.expect("create");

    let answer = open_direct(&state, bob, direct_request(bob, &[alice]))
        .await
        .expect("open");
    assert_eq!(
        (answer.channel_id, answer.created),
        (channel, Creation::Existing)
    );
    assert_eq!(role_on(&state, meta, bob).await, Some(Role::Editor));
    assert_eq!(listed_channels(&state, bob).await, [channel]);
    assert!(requests_of(&state, bob).await.is_empty());
}

// --- The Murmure spaces spec: leaving and deleting a space ---

/// A relay state whose object store is a fake, for a delete to empty.
async fn with_store(pool: sqlx::PgPool) -> (Arc<AppState>, crate::test_helpers::S3Stub) {
    let stub = crate::test_helpers::S3Stub::spawn([]).await;
    let base = crate::test_helpers::test_app_state(pool).await;
    let state =
        crate::test_helpers::with_s3(&base, crate::test_helpers::offline_s3(Some(&stub.endpoint)));
    (state, stub)
}

/// `who` leaves `space`, posting no rotation.
async fn leave_space(state: &Arc<AppState>, who: Id<User>, space: Id<Space>) -> StatusCode {
    status(
        crate::routes::share::revoke_from_document(
            State(state.clone()),
            session(who),
            PathId::new((space.document_id(), who)),
            None,
        )
        .await,
    )
}

/// The documents of `channel`.
fn documents_of(channel: &Channel) -> [Id<Document>; 2] {
    [channel.meta.document_id(), channel.segment.document_id()]
}

/// Bob in a public channel, a private one Alice shares with him, and a
/// private one he alone holds, all in `space`.
async fn bobs_channels(
    state: &Arc<AppState>,
    alice: Id<User>,
    bob: Id<User>,
    space: Id<Space>,
) -> [Channel; 3] {
    let public = public_channel(state, alice, space).await;
    assert_eq!(join(state, bob, public.id, 3).await, StatusCode::NO_CONTENT);
    let shared = private_channel(state, alice, space).await;
    let invited = invite(
        state,
        alice,
        shared.meta.document_id(),
        "bob@test.dev",
        [5; 16],
    );
    assert!(invited.await.is_success());
    let own = private_channel(state, bob, space).await;
    [public, shared, own]
}

/// `SRV-136`: a member who leaves a space leaves every channel of it,
/// private ones included. Each private channel that stays owes a
/// rotation, and one they were the last member of goes. A join racing
/// the leave is refused under the lock on the space.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn leaving_a_space_leaves_every_channel_of_it(pool: sqlx::PgPool) {
    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let [public, shared, own] = bobs_channels(&state, alice, bob, space).await;

    assert_eq!(leave_space(&state, bob, space).await, StatusCode::OK);

    assert_eq!(member_ids(&state, public.meta.document_id()).await, [alice]);
    assert_eq!(member_ids(&state, shared.meta.document_id()).await, [alice]);
    assert!(owes(&state, &shared).await);
    assert!(!owes(&state, &public).await);
    let channel = db::get_channel(&state.db, &own.id).await.expect("query");
    assert!(channel.is_none());
    for document in documents_of(&own) {
        assert!(!exists(&state, document).await);
    }
    let space_owes = db::rotation_owed(&state.db, &space.document_id()).await;
    assert!(space_owes.expect("query"));
    let late = db::add_channel_member_if_absent(
        &state.db,
        &space,
        &public.meta,
        &bob,
        Role::Editor,
        &ambre_core::Encoded::new([1; 48].to_vec()),
        None,
    )
    .await;
    assert!(matches!(late, Err(AppError::Forbidden)));
    assert_eq!(member_ids(&state, public.meta.document_id()).await, [alice]);
}

/// `SRV-302`, audit `P38`: a member leaves a private channel. The debt
/// of `meta` is the debt of its segment, in the register and in the
/// store. So the relay refuses each frame of the segment under the key
/// the member keeps.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_leave_of_a_private_channel_owes_its_segment_a_rotation(pool: sqlx::PgPool) {
    use rustis::commands::GenericCommands;
    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let [_, shared, _] = bobs_channels(&state, alice, bob, space).await;
    let left = crate::routes::share::revoke_from_document(
        State(state.clone()),
        session(bob),
        PathId::new((shared.meta.document_id(), bob)),
        None,
    )
    .await;
    assert_eq!(status(left), StatusCode::OK);

    let segment = shared.segment.document_id();
    assert!(owes(&state, &shared).await);
    assert!(
        db::rotation_owed(&state.db, &segment).await.expect("query"),
        "the segment owes what its meta owes"
    );
    let mirrored: usize = state
        .redis
        .exists(crate::redis_keys::DocKey::<crate::redis_keys::RotationOwed>::of(&segment).as_str())
        .await
        .expect("exists");
    assert_eq!(mirrored, 1, "the store mirrors the debt of the segment");
    let refused = crate::redis_ops::verify_clock_and_assign_seq(
        &state.redis,
        &segment,
        &ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array([9; 32]),
        ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::new(1),
    )
    .await;
    assert!(
        matches!(refused, Err(AppError::RotationOwed)),
        "{refused:?}"
    );
    let keys = crate::redis_keys::DocumentStateKeys::of(&segment);
    let _: usize = state.redis.del(keys.texts()).await.expect("del");
}

/// `SRV-489`: a member leaves a private channel. A rotation posted on its
/// segment is refused and pays nothing. The same one on `meta` pays for both.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_rotation_of_a_channel_lands_on_its_meta_alone(pool: sqlx::PgPool) {
    use crate::routes::share::{RotateKeyEntry, RotateKeyRequest, rotate_document_key};
    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let [_, shared, _] = bobs_channels(&state, alice, bob, space).await;
    let left = crate::routes::share::revoke_from_document(
        State(state.clone()),
        session(bob),
        PathId::new((shared.meta.document_id(), bob)),
        None,
    )
    .await;
    assert_eq!(status(left), StatusCode::OK);
    let segment = shared.segment.document_id();
    let rotate = |document_id: Id<Document>| {
        let link = ambre_protocol::KeyLink {
            document_id,
            key: ambre_core::FixedBytes::<ambre_core::KeyId>::from_array([2; 16]),
            previous: ambre_core::FixedBytes::<ambre_core::KeyId>::from_array([1; 16]),
            head: ambre_protocol::LogHead::EMPTY,
            wraps: Vec::new(),
            sealed: ambre_core::Payload::new(vec![2; 200]),
        };
        rotate_document_key(
            State(state.clone()),
            session(alice),
            PathId::new(document_id),
            Json::new(RotateKeyRequest {
                keys: vec![RotateKeyEntry {
                    user_id: alice,
                    doc_key_enc: ambre_core::Encoded::new([4u8; 48].to_vec()),
                }],
                members: vec![alice],
                link: link.encode().expect("encode"),
            }),
        )
    };
    assert_eq!(status(rotate(segment).await), StatusCode::BAD_REQUEST);
    assert!(owes(&state, &shared).await, "the debt stands");
    assert_eq!(
        status(rotate(shared.meta.document_id()).await),
        StatusCode::OK
    );
    assert!(!owes(&state, &shared).await);
    assert!(!db::rotation_owed(&state.db, &segment).await.expect("query"));
}

/// `SRV-136`: the owner who removes a member from a space with its
/// rotation takes them out of every channel of it too.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_removal_from_a_space_leaves_every_channel_of_it(pool: sqlx::PgPool) {
    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let [public, shared, own] = bobs_channels(&state, alice, bob, space).await;
    let link = ambre_protocol::KeyLink {
        document_id: space.document_id(),
        key: ambre_core::FixedBytes::<ambre_core::KeyId>::from_array([2; 16]),
        previous: ambre_core::FixedBytes::<ambre_core::KeyId>::from_array([1; 16]),
        head: ambre_protocol::LogHead::EMPTY,
        wraps: Vec::new(),
        sealed: ambre_core::Payload::new(vec![2; 200]),
    };
    let revoked = crate::routes::share::revoke_and_rotate(
        State(state.clone()),
        session(alice),
        PathId::new(space.document_id()),
        Json::new(crate::routes::share::RevokeRequest {
            user_id: bob,
            keys: vec![crate::routes::share::RotateKeyEntry {
                user_id: alice,
                doc_key_enc: ambre_core::Encoded::new([4u8; 48].to_vec()),
            }],
            members: vec![alice],
            link: link.encode().expect("encode"),
            entry: None,
            continued: Vec::new(),
            channels: Vec::new(),
        }),
    )
    .await;

    assert_eq!(status(revoked), StatusCode::OK);
    assert_eq!(member_ids(&state, space.document_id()).await, [alice]);
    assert_eq!(member_ids(&state, public.meta.document_id()).await, [alice]);
    assert_eq!(member_ids(&state, shared.meta.document_id()).await, [alice]);
    assert!(owes(&state, &shared).await);
    let channel = db::get_channel(&state.db, &own.id).await.expect("query");
    assert!(channel.is_none());
}

/// The channels of [`bobs_channels`], each with a log, in a space that keeps
/// one too.
async fn logged_channels(
    state: &Arc<AppState>,
    alice: Id<User>,
    bob: Id<User>,
) -> (Id<Space>, [Channel; 3]) {
    let space = space(state, alice, &[(bob, Role::Editor)]).await;
    let channels = bobs_channels(state, alice, bob, space).await;
    open_log(state, space.document_id(), alice).await;
    for (channel, owner) in channels.iter().zip([alice, alice, bob]) {
        open_log(state, channel.meta.document_id(), owner).await;
    }
    (space, channels)
}

/// The revoke of `member` that `author` signs at the end of `document`'s log.
async fn revoke_at_end(
    state: &AppState,
    document: Id<Document>,
    member: Id<User>,
    author: Id<User>,
) -> ambre_core::Encoded<ambre_core::EncodedLogEntry> {
    let place = log_length(state, document).await;
    authored_entry(
        document,
        place,
        member,
        MembershipAct::Revoke,
        Role::Editor,
        None,
        author,
    )
}

/// The entries `author` signs to take `member` out of `channels`.
async fn channel_removals(
    state: &AppState,
    channels: &[&Channel],
    member: Id<User>,
    author: Id<User>,
) -> Vec<crate::routes::membership_entry::ChannelRemovalRequest> {
    let mut removals = Vec::new();
    for channel in channels {
        let meta = channel.meta.document_id();
        removals.push(crate::routes::membership_entry::ChannelRemovalRequest {
            meta_id: channel.meta,
            entry: revoke_at_end(state, meta, member, author).await,
            continued: Vec::new(),
        });
    }
    removals
}

/// `who` removes `member` from `space`, signing for it and for `channels`.
async fn remove_signed(
    state: &Arc<AppState>,
    who: Id<User>,
    member: Id<User>,
    space: Id<Space>,
    channels: Vec<crate::routes::membership_entry::ChannelRemovalRequest>,
) -> StatusCode {
    let entry = revoke_at_end(state, space.document_id(), member, who).await;
    status(
        crate::routes::share::revoke_from_document(
            State(state.clone()),
            session(who),
            PathId::new((space.document_id(), member)),
            Some(Json::new(crate::routes::share::RemovalRequest {
                entry: Some(entry),
                continued: Vec::new(),
                channels,
            })),
        )
        .await,
    )
}

/// The lengths of the logs of `space` and of `channels`.
async fn log_lengths(state: &AppState, space: Id<Space>, channels: &[Channel; 3]) -> [u64; 4] {
    let [public, shared, own] = channels;
    [
        log_length(state, space.document_id()).await,
        log_length(state, public.meta.document_id()).await,
        log_length(state, shared.meta.document_id()).await,
        log_length(state, own.meta.document_id()).await,
    ]
}

/// `SRV-491`: a member who leaves a space signs their departure of the space
/// and of each channel of it, and all of them land together. A channel left
/// out, one whose log moved, or a channel of another space refuses the whole
/// request, and no log and no row changes.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_departure_of_a_space_signs_each_channel_or_lands_nothing(pool: sqlx::PgPool) {
    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let (space, channels) = logged_channels(&state, alice, bob).await;
    let [public, shared, own] = &channels;
    let (_, elsewhere) = logged_channels(&state, alice, bob).await;
    let before = log_lengths(&state, space, &channels).await;

    let short = channel_removals(&state, &[public, own], bob, bob).await;
    let foreign = channel_removals(&state, &[public, shared, own, &elsewhere[0]], bob, bob).await;
    let mut moved = channel_removals(&state, &[public, shared, own], bob, bob).await;
    moved[1].entry = authored_entry(
        shared.meta.document_id(),
        before[2] + 1,
        bob,
        MembershipAct::Revoke,
        Role::Editor,
        None,
        bob,
    );
    for (case, removals) in [
        ("none signed", Vec::new()),
        ("one left out", short),
        ("a channel of another space", foreign),
        ("a log that moved", moved),
    ] {
        assert_eq!(
            remove_signed(&state, bob, bob, space, removals).await,
            StatusCode::CONFLICT,
            "{case}"
        );
        assert_eq!(
            log_lengths(&state, space, &channels).await,
            before,
            "{case}"
        );
        for document in [
            space.document_id(),
            public.meta.document_id(),
            shared.meta.document_id(),
        ] {
            assert_eq!(member_ids(&state, document).await.len(), 2, "{case}");
        }
    }

    let all = channel_removals(&state, &[public, shared, own], bob, bob).await;
    assert_eq!(
        remove_signed(&state, bob, bob, space, all).await,
        StatusCode::OK
    );
    let after = log_lengths(&state, space, &channels).await;
    assert_eq!(after[..3], [before[0] + 1, before[1] + 1, before[2] + 1]);
    assert_eq!(member_ids(&state, public.meta.document_id()).await, [alice]);
    assert_eq!(member_ids(&state, shared.meta.document_id()).await, [alice]);
    assert!(owes(&state, shared).await);
}

/// `SRV-491`: an owner who removes a member from a space signs for the
/// channels they own. An entry for a channel they do not own is refused, and
/// one channel left out delays nothing.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_removal_from_a_space_signs_for_the_channels_its_owner_owns(pool: sqlx::PgPool) {
    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let (space, channels) = logged_channels(&state, alice, bob).await;
    let [public, shared, own] = &channels;
    let before = log_lengths(&state, space, &channels).await;

    let foreign = channel_removals(&state, &[own], bob, alice).await;
    assert_eq!(
        remove_signed(&state, alice, bob, space, foreign).await,
        StatusCode::FORBIDDEN
    );
    let one = channel_removals(&state, &[public], bob, alice).await;
    assert_eq!(
        remove_signed(&state, alice, bob, space, one).await,
        StatusCode::OK
    );

    let after = log_lengths(&state, space, &channels).await;
    assert_eq!(after[..3], [before[0] + 1, before[1] + 1, before[2]]);
    assert_eq!(member_ids(&state, shared.meta.document_id()).await, [alice]);
}

/// `SRV-491`: a departure signs for 256 channels at once, and one more
/// refuses it before anything lands.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_departure_of_a_space_lands_at_its_bound(pool: sqlx::PgPool) {
    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    open_log(&state, space.document_id(), alice).await;
    let mut channels = Vec::new();
    for _ in 0..ambre_protocol::SPACE_REMOVALS_MAX.get() {
        let channel = private_channel(&state, alice, space).await;
        let meta = channel.meta.document_id();
        grant(&state, meta, bob, Role::Editor).await;
        open_log(&state, meta, alice).await;
        channels.push(channel);
    }
    let all: Vec<&Channel> = channels.iter().collect();
    let removals = channel_removals(&state, &all, bob, bob).await;
    let mut over = channel_removals(&state, &all, bob, bob).await;
    over.extend(channel_removals(&state, &all[..1], bob, bob).await);

    assert_eq!(
        remove_signed(&state, bob, bob, space, over).await,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(departures(&state, bob, bob, space).await.len(), all.len());
    assert_eq!(
        remove_signed(&state, bob, bob, space, removals).await,
        StatusCode::OK
    );
    for channel in &channels {
        let meta = channel.meta.document_id();
        assert_eq!(member_ids(&state, meta).await, [alice]);
        assert_eq!(log_length(&state, meta).await, 2);
    }
}

/// The channels `who` reads for the removal of `member` from `space`, by
/// their `meta`, in order.
async fn departures(
    state: &Arc<AppState>,
    who: Id<User>,
    member: Id<User>,
    space: Id<Space>,
) -> Vec<Id<Meta>> {
    let answer = crate::routes::document_members::list_document_members(
        State(state.clone()),
        session(who),
        PathId::new(space.document_id()),
        axum::extract::Query(crate::routes::document_members::MembersQuery {
            standing: Some(member),
        }),
    )
    .await
    .expect("members");
    let body = axum::body::to_bytes(answer.into_response().into_body(), usize::MAX)
        .await
        .expect("body");
    let value: serde_json::Value = serde_json::from_slice(&body).expect("json");
    let Some(channels) = value.get("channels") else {
        return Vec::new();
    };
    let listed = channels["listed"].as_array().expect("channels").iter();
    let metas: Vec<Id<Meta>> = listed
        .map(|c| ambre_core::serde_id::text::deserialize(&c["head"]["meta_id"]).expect("an id"))
        .collect();
    assert_eq!(channels["total"], metas.len());
    metas
}

/// `SRV-492`: a member reads the end of every channel of the space they are
/// in, for themself. For another member they read the channels they own, and
/// learn of no other one.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_channels_of_a_removal_name_no_channel_its_signer_does_not_own(pool: sqlx::PgPool) {
    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let (space, [public, shared, own]) = logged_channels(&state, alice, bob).await;
    let sorted = |mut metas: Vec<Id<Meta>>| {
        metas.sort_by_key(|meta| *meta.as_bytes());
        metas
    };

    assert_eq!(
        departures(&state, bob, bob, space).await,
        sorted(vec![public.meta, shared.meta, own.meta])
    );
    assert_eq!(
        departures(&state, alice, bob, space).await,
        sorted(vec![public.meta, shared.meta])
    );
    assert_eq!(departures(&state, bob, alice, space).await, []);
}

/// `SRV-283`, audit `P32`: the creator of a public channel leaves it as
/// its last member, and an owner removes her from the space. Her retry
/// of the creation of the `meta` is refused, and grants her no row.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_creator_never_reclaims_the_meta_of_a_channel(pool: sqlx::PgPool) {
    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let mallory = user(&state, "mallory@test.dev").await;
    let space = space(&state, alice, &[(mallory, Role::Editor)]).await;
    let channel = public_channel(&state, mallory, space).await;
    let meta = channel.meta.document_id();
    assert_eq!(
        leave(&state, mallory, &channel).await.expect("leave"),
        db::Removed::Kept
    );
    let link = ambre_protocol::KeyLink {
        document_id: space.document_id(),
        key: ambre_core::FixedBytes::<ambre_core::KeyId>::from_array([2; 16]),
        previous: ambre_core::FixedBytes::<ambre_core::KeyId>::from_array([1; 16]),
        head: ambre_protocol::LogHead::EMPTY,
        wraps: Vec::new(),
        sealed: ambre_core::Payload::new(vec![2; 200]),
    };
    let removed = crate::routes::share::revoke_and_rotate(
        State(state.clone()),
        session(alice),
        PathId::new(space.document_id()),
        Json::new(crate::routes::share::RevokeRequest {
            user_id: mallory,
            keys: vec![crate::routes::share::RotateKeyEntry {
                user_id: alice,
                doc_key_enc: ambre_core::Encoded::new([4u8; 48].to_vec()),
            }],
            members: vec![alice],
            link: link.encode().expect("encode"),
            entry: None,
            continued: Vec::new(),
            channels: Vec::new(),
        }),
    )
    .await;
    assert_eq!(status(removed), StatusCode::OK);
    assert!(member_ids(&state, meta).await.is_empty());

    let retry = crate::routes::create_document(
        State(state.clone()),
        session(mallory),
        Json::new(crate::routes::CreateDocumentRequest {
            doc_type: ambre_core::DocType::Murmure,
            name_enc: None,
            doc_key_enc: ambre_core::Encoded::new([9u8; 48].to_vec()),
            document_id: Some(meta),
            entry: None,
            seal: None,
            space: ambre_core::DocumentScope::default(),
            draft: ambre_core::Draft::Whole,
        }),
    )
    .await;

    assert_eq!(status(retry), StatusCode::NOT_FOUND);
    assert_eq!(role_on(&state, meta, mallory).await, None);
}

/// Leaving a space touches neither a direct message nor a channel of
/// another space (the Murmure spaces spec).
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn leaving_a_space_keeps_direct_messages_and_other_spaces(pool: sqlx::PgPool) {
    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let left = space(&state, alice, &[(bob, Role::Editor)]).await;
    let other = space(&state, alice, &[(bob, Role::Editor)]).await;
    let elsewhere = public_channel(&state, alice, other).await;
    assert_eq!(
        join(&state, bob, elsewhere.id, 3).await,
        StatusCode::NO_CONTENT
    );
    let direct = direct_request(alice, &[bob]);
    let direct_meta = direct.meta_id.document_id();
    open_direct(&state, alice, direct).await.expect("create");

    assert_eq!(leave_space(&state, bob, left).await, StatusCode::OK);

    let mut both = [alice, bob];
    both.sort_by_key(|id| *id.as_bytes());
    assert_eq!(member_ids(&state, elsewhere.meta.document_id()).await, both);
    assert_eq!(member_ids(&state, direct_meta).await, both);
    assert!(!owes(&state, &elsewhere).await);
}

async fn delete_space(state: &Arc<AppState>, who: Id<User>, space: Id<Space>) -> StatusCode {
    status(
        crate::routes::delete_document(
            State(state.clone()),
            session(who),
            PathId::new(space.document_id()),
        )
        .await,
    )
}

/// `SRV-143`: erasing a deleted space deletes every channel of it with each of
/// their documents, then the space. A direct message of its members
/// stays, and so does a channel of another space.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn deleting_a_space_deletes_every_channel_then_the_space(pool: sqlx::PgPool) {
    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let gone = space(&state, alice, &[(bob, Role::Editor)]).await;
    let other = space(&state, alice, &[]).await;
    let channels = bobs_channels(&state, alice, bob, gone).await;
    let kept = public_channel(&state, alice, other).await;
    let direct = direct_request(alice, &[bob]);
    let direct_meta = direct.meta_id.document_id();
    open_direct(&state, alice, direct).await.expect("create");

    assert_eq!(delete_space(&state, alice, gone).await, StatusCode::OK);
    assert!(exists(&state, gone.document_id()).await);
    let erased = erase_trashed(&state, alice, gone.document_id()).await;
    assert_eq!(erased, StatusCode::OK);

    assert!(!exists(&state, gone.document_id()).await);
    for channel in &channels {
        let row = db::get_channel(&state.db, &channel.id)
            .await
            .expect("query");
        assert!(row.is_none());
        for document in documents_of(channel) {
            assert!(!exists(&state, document).await);
            assert!(crate::test_helpers::deletion_marked(&state.db, document).await);
        }
    }
    for document in documents_of(&kept).into_iter().chain([direct_meta]) {
        assert!(exists(&state, document).await);
    }
}

/// `SRV-487`: the notice of a delete leaves before the rows of the space go.
/// A client that lists its spaces on that notice reads the space no more.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_space_whose_delete_began_is_listed_no_more(pool: sqlx::PgPool) {
    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let mut spaces = Vec::new();
    for _ in 0..2 {
        let held = space(&state, alice, &[]).await;
        db::register_space(&state.db, &held)
            .await
            .expect("register");
        spaces.push(held);
    }
    let kept = spaces.pop().expect("two spaces");
    let gone = spaces.pop().expect("two spaces");
    db::begin_deletion(&state.db, &gone.document_id(), ambre_core::Instant::new(0))
        .await
        .expect("mark");
    let listed = db::list_member_spaces(&state.db, &alice)
        .await
        .expect("list");
    assert_eq!(listed, vec![kept]);
}

/// `SRV-218`: a space delete reaches the topic of each member of the
/// space, one in no channel of it included. The delete of a document
/// that is no space tells its members nothing.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_space_delete_reaches_every_member_of_the_space(pool: sqlx::PgPool) {
    use ambre_protocol::ws::{WsServerMsg, decode_server_msg};
    use futures_util::StreamExt;
    use rustis::commands::PubSubCommands;

    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    let gone = space(&state, alice, &[(bob, Role::Viewer)]).await;
    db::register_space(&state.db, &gone)
        .await
        .expect("register");
    let plain = document(&state, alice).await;
    grant(&state, plain, carol, Role::Viewer).await;
    let mut topics = Vec::new();
    for member in [bob, carol] {
        let listener = crate::test_helpers::connect_test_redis()
            .await
            .expect("redis");
        topics.push(
            listener
                .ssubscribe(format!("user:{{{member}}}"))
                .await
                .expect("subscribe"),
        );
    }
    let mut outside = topics.pop().expect("carol's topic");
    let mut inside = topics.pop().expect("bob's topic");

    assert_eq!(delete_space(&state, alice, gone).await, StatusCode::OK);
    let heard = tokio::time::timeout(std::time::Duration::from_secs(5), inside.next())
        .await
        .expect("the notice arrives")
        .expect("a message")
        .expect("readable");
    let notice =
        decode_server_msg(&ambre_core::Payload::new(heard.payload().to_vec())).expect("decodes");
    assert!(
        matches!(notice, WsServerMsg::Error { document_id: Some(document_id), code }
            if document_id == gone.document_id() && code == ambre_core::RefusalCode::InTrash),
        "heard {notice:?}"
    );

    assert_eq!(
        delete_space(&state, alice, Id::<Space>::from_document(plain)).await,
        StatusCode::OK
    );
    let silent = tokio::time::timeout(std::time::Duration::from_millis(300), outside.next()).await;
    assert!(
        silent.is_err(),
        "a member of a document that is no space heard it"
    );
}

/// A space delete from an editor or a stranger is refused, and every
/// channel of the space stays (the Murmure spaces spec).
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_space_delete_from_anyone_but_its_owner_is_refused(pool: sqlx::PgPool) {
    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let mallory = user(&state, "mallory@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let channel = public_channel(&state, alice, space).await;

    for who in [bob, mallory] {
        assert_eq!(
            delete_space(&state, who, space).await,
            StatusCode::FORBIDDEN
        );
    }
    assert!(exists(&state, space.document_id()).await);
    for document in documents_of(&channel) {
        assert!(exists(&state, document).await);
    }
}

/// `who` re-keys `meta` from key 1 to key 2, wrapping for `members`.
async fn rekey(
    state: &Arc<AppState>,
    who: Id<User>,
    meta: Id<Document>,
    members: Vec<Id<User>>,
) -> StatusCode {
    let link = ambre_protocol::KeyLink {
        document_id: meta,
        key: ambre_core::FixedBytes::<ambre_core::KeyId>::from_array([2; 16]),
        previous: ambre_core::FixedBytes::<ambre_core::KeyId>::from_array([1; 16]),
        head: ambre_protocol::LogHead::EMPTY,
        wraps: Vec::new(),
        sealed: ambre_core::Payload::new(vec![2; 200]),
    };
    let keys = members
        .iter()
        .map(|&user_id| crate::routes::share::RotateKeyEntry {
            user_id,
            doc_key_enc: ambre_core::Encoded::new([4u8; 48].to_vec()),
        })
        .collect();
    status(
        crate::routes::share::rotate_document_key(
            State(state.clone()),
            session(who),
            PathId::new(meta),
            Json::new(crate::routes::share::RotateKeyRequest {
                keys,
                members,
                link: link.encode().expect("encode"),
            }),
        )
        .await,
    )
}

/// What `who` reads of `meta`: its member list, then its key links.
async fn read_access(
    state: &Arc<AppState>,
    who: Id<User>,
    meta: Id<Document>,
) -> (StatusCode, StatusCode) {
    let members = crate::routes::list_document_members(
        State(state.clone()),
        session(who),
        PathId::new(meta),
        axum::extract::Query(crate::routes::document_members::MembersQuery { standing: None }),
    )
    .await;
    let links =
        crate::routes::share::list_key_links(State(state.clone()), session(who), PathId::new(meta))
            .await;
    (status(members), status(links))
}

/// `SRV-146`: an admin of a space re-keys a public channel of it, though
/// no member of the channel. It reads the members and the links first. A
/// viewer of the space is refused, and so is a private channel.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_admin_of_the_space_rekeys_a_public_channel_of_it(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let vera = user(&state, "vera@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor), (vera, Role::Viewer)]).await;
    let public = public_channel(&state, alice, space).await;
    let private = private_channel(&state, alice, space).await;
    let meta = public.meta.document_id();

    assert_eq!(
        read_access(&state, bob, meta).await,
        (StatusCode::OK, StatusCode::OK)
    );
    assert_eq!(
        read_access(&state, vera, meta).await,
        (StatusCode::NOT_FOUND, StatusCode::FORBIDDEN)
    );
    assert_eq!(
        rekey(&state, vera, meta, vec![alice]).await,
        StatusCode::FORBIDDEN
    );
    let private_meta = private.meta.document_id();
    assert_eq!(
        rekey(&state, bob, private_meta, vec![alice]).await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(rekey(&state, bob, meta, vec![alice]).await, StatusCode::OK);
    assert_eq!(
        db::document_key_links(&state.db, &meta)
            .await
            .expect("links")
            .len(),
        1
    );
}

// --- Closing a segment into its successor ---

async fn close(
    state: &Arc<AppState>,
    who: Id<User>,
    channel: &Channel,
    successor: Id<Document>,
) -> Result<ClosedSegmentJson, StatusCode> {
    close_segment(
        State(state.clone()),
        session(who),
        OpaquePathId::new(channel.id),
        Json::new(CloseSegmentRequest {
            closing: channel.segment,
            successor: Id::<Segment>::from_document(successor),
        }),
    )
    .await
    .map(|axum::Json(answer)| answer)
    .map_err(|e| e.into_response().status())
}

/// `SRV-194`, `SRV-195`: a writer closes the active segment into its own
/// successor, and a second writer racing it is answered that successor.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_writer_closes_a_segment_and_a_late_close_learns_the_winner(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let channel = public_channel(&state, alice, space).await;
    grant(&state, channel.meta.document_id(), bob, Role::Editor).await;

    let mine = document(&state, alice).await;
    let first = close(&state, alice, &channel, mine).await.expect("close");
    assert_eq!(first.active, Id::<Segment>::from_document(mine));
    assert_eq!(first.created, Creation::Created);

    let theirs = document(&state, bob).await;
    let late = close(&state, bob, &channel, theirs).await.expect("close");
    assert_eq!(late.active, Id::<Segment>::from_document(mine));
    assert_eq!(
        late.created,
        Creation::Existing,
        "the late close registered nothing"
    );
    assert_eq!(
        db::channel_document_kind(&state.db, &theirs)
            .await
            .expect("query"),
        None
    );
}

/// A viewer fills no segment, so closes none, and a successor the caller
/// does not own is refused.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_close_needs_a_writer_and_its_own_successor(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let vera = user(&state, "vera@test.dev").await;
    let space = space(&state, alice, &[(vera, Role::Viewer)]).await;
    let channel = public_channel(&state, alice, space).await;
    grant(&state, channel.meta.document_id(), vera, Role::Viewer).await;

    let veras = document(&state, vera).await;
    assert_eq!(
        close(&state, vera, &channel, veras).await.err(),
        Some(StatusCode::FORBIDDEN)
    );
    assert_eq!(
        close(&state, alice, &channel, veras).await.err(),
        Some(StatusCode::FORBIDDEN),
        "the successor belongs to another member"
    );
    assert_eq!(
        close(&state, alice, &channel, channel.segment.document_id())
            .await
            .err(),
        Some(StatusCode::FORBIDDEN),
        "a segment is not its own successor"
    );
}

// --- The amendments of a locked segment ---

async fn amend(
    state: &Arc<AppState>,
    who: Id<User>,
    channel: &Channel,
    amendments: Id<Document>,
) -> Result<AmendmentsJson, StatusCode> {
    register_amendments(
        State(state.clone()),
        session(who),
        OpaquePathId::new((channel.id, channel.segment)),
        Json::new(RegisterAmendmentsRequest { amendments }),
    )
    .await
    .map(|axum::Json(answer)| answer)
    .map_err(|e| e.into_response().status())
}

/// `SRV-201`, `SRV-202`: a writer registers its own document as the
/// amendments of a locked segment, and a late writer learns the winner.
/// A viewer amends nothing, nor does a document of another member.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_writer_registers_the_amendments_and_a_late_one_learns_them(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let (alice, bob, channel) = closed_channel(&state, 2).await;
    let vera = user(&state, "vera@test.dev").await;
    grant(&state, channel.meta.document_id(), vera, Role::Viewer).await;
    let mine = document(&state, alice).await;
    assert_eq!(
        amend(&state, alice, &channel, mine).await.err(),
        Some(StatusCode::CONFLICT),
        "the segment is not locked yet"
    );
    on_segment(
        &state,
        &channel,
        "UPDATE channel_documents SET horizon = 2 WHERE document_id = $1",
    )
    .await;
    let veras = document(&state, vera).await;
    assert_eq!(
        amend(&state, vera, &channel, veras).await.err(),
        Some(StatusCode::FORBIDDEN)
    );
    assert_eq!(
        amend(&state, bob, &channel, mine).await.err(),
        Some(StatusCode::FORBIDDEN),
        "the document belongs to another member"
    );

    let first = amend(&state, alice, &channel, mine).await.expect("amend");
    assert_eq!((first.amendments, first.created), (mine, Creation::Created));
    let theirs = document(&state, bob).await;
    let late = amend(&state, bob, &channel, theirs).await.expect("amend");
    assert_eq!((late.amendments, late.created), (mine, Creation::Existing));
    assert_eq!(
        db::channel_document_kind(&state.db, &mine)
            .await
            .expect("query"),
        Some(ambre_core::ChannelDocumentKind::Amendments)
    );
    assert_eq!(
        db::channel_document_kind(&state.db, &theirs)
            .await
            .expect("query"),
        None
    );
}

// --- The thread of a root message ---

async fn thread(
    state: &Arc<AppState>,
    who: Id<User>,
    channel: &Channel,
    root: Id<Message>,
    thread: Id<Document>,
) -> Result<ThreadJson, StatusCode> {
    register_thread(
        State(state.clone()),
        session(who),
        OpaquePathId::new(channel.id),
        Json::new(RegisterThreadRequest { root, thread }),
    )
    .await
    .map(|axum::Json(answer)| answer)
    .map_err(|e| e.into_response().status())
}

/// `SRV-213`, `SRV-214`: a writer registers its own document as the
/// thread of a root, and a late writer learns the winner. A viewer opens
/// no thread, nor does a document of another member.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_writer_registers_a_thread_and_a_late_one_learns_it(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let vera = user(&state, "vera@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor), (vera, Role::Viewer)]).await;
    let channel = public_channel(&state, alice, space).await;
    grant(&state, channel.meta.document_id(), bob, Role::Editor).await;
    grant(&state, channel.meta.document_id(), vera, Role::Viewer).await;
    let root = Id::<Message>::mint();

    let veras = document(&state, vera).await;
    assert_eq!(
        thread(&state, vera, &channel, root, veras).await.err(),
        Some(StatusCode::FORBIDDEN)
    );
    let mine = document(&state, alice).await;
    assert_eq!(
        thread(&state, bob, &channel, root, mine).await.err(),
        Some(StatusCode::FORBIDDEN),
        "the document belongs to another member"
    );

    let first = thread(&state, alice, &channel, root, mine)
        .await
        .expect("thread");
    assert_eq!((first.thread, first.created), (mine, Creation::Created));
    let theirs = document(&state, bob).await;
    let late = thread(&state, bob, &channel, root, theirs)
        .await
        .expect("thread");
    assert_eq!((late.thread, late.created), (mine, Creation::Existing));
    assert_eq!(
        db::channel_document_kind(&state.db, &mine)
            .await
            .expect("query"),
        Some(ambre_core::ChannelDocumentKind::Thread)
    );
    assert_eq!(
        db::channel_document_kind(&state.db, &theirs)
            .await
            .expect("query"),
        None
    );
    let row = db::get_document_member(&state.db, &mine, &bob)
        .await
        .expect("query")
        .expect("a member of the channel reaches its thread");
    assert_eq!(row.role, Role::Editor);
}

/// `SRV-363`: a registration answers the relay's receipt of the link it
/// holds, under the link key alone. The winner and the late writer get a
/// receipt of the same thread. It verifies over no other thread and no
/// other channel. It verifies neither as an erasure nor under the
/// access-token key.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_registration_answers_a_receipt_of_the_link_it_holds(pool: sqlx::PgPool) {
    use ambre_protocol::thread_erasure::{DEV_LINK_KEY, erasure_transcript, link_transcript};
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let channel = public_channel(&state, alice, space).await;
    grant(&state, channel.meta.document_id(), bob, Role::Editor).await;
    let root = Id::<Message>::mint();
    let mine = document(&state, alice).await;
    let theirs = document(&state, bob).await;
    let first = thread(&state, alice, &channel, root, mine)
        .await
        .expect("thread");
    let late = thread(&state, bob, &channel, root, theirs)
        .await
        .expect("thread");

    let verifies =
        |key: [u8; 32], transcript: ambre_protocol::SignedTranscript, answer: &ThreadJson| {
            let receipt = answer.receipt.expect("a receipt");
            ed25519_dalek::VerifyingKey::from_bytes(&key)
                .and_then(|key| {
                    key.verify_strict(
                        transcript.as_bytes(),
                        &ed25519_dalek::Signature::from_bytes(receipt.as_array()),
                    )
                })
                .is_ok()
        };
    let link_key = *DEV_LINK_KEY.as_array();
    for answer in [&first, &late] {
        assert!(verifies(
            link_key,
            link_transcript(channel.id, mine),
            answer
        ));
        assert!(!verifies(
            link_key,
            link_transcript(channel.id, theirs),
            answer
        ));
        assert!(!verifies(
            link_key,
            link_transcript(Id::<id::Channel>::mint(), mine),
            answer
        ));
        assert!(!verifies(
            link_key,
            erasure_transcript(channel.id, mine),
            answer
        ));
        assert!(!verifies(
            crate::jwt::JwtSeed::from_array(crate::test_helpers::TEST_JWT_SEED)
                .verifying_key_bytes(),
            link_transcript(channel.id, mine),
            answer
        ));
    }
    assert_eq!(
        crate::jwt::JwtSeed::dev_link().verifying_key_bytes(),
        link_key,
        "the dev seed signs under the key a dev client pins"
    );
}

/// `SRV-370`: the relay stores no receipt. After a rotation of its link
/// seed, the registration of a root it linked before answers a receipt
/// under the new key alone. The retired key, which a leak may hold,
/// signs none of it.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_registration_after_a_rotation_answers_under_the_new_link_key(pool: sqlx::PgPool) {
    use ambre_protocol::thread_erasure::{DEV_LINK_KEY, link_transcript};
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let space = space(&state, alice, &[]).await;
    let channel = public_channel(&state, alice, space).await;
    let root = Id::<Message>::mint();
    let mine = document(&state, alice).await;
    let before = thread(&state, alice, &channel, root, mine)
        .await
        .expect("thread");

    let new_seed = crate::jwt::JwtSeed::from_array([0x5a; 32]);
    let new_key = new_seed.verifying_key_bytes();
    let rotated = Arc::new(AppState {
        jwt: Arc::new(
            crate::jwt::JwtKeys::from_seed(&crate::jwt::JwtSeed::from_array(
                crate::test_helpers::TEST_JWT_SEED,
            ))
            .with_link(&new_seed),
        ),
        ..(*state).clone()
    });
    let after = thread(&rotated, alice, &channel, root, mine)
        .await
        .expect("thread");

    let under = |key: [u8; 32], answer: &ThreadJson| {
        let receipt = answer.receipt.expect("a receipt");
        ed25519_dalek::VerifyingKey::from_bytes(&key)
            .and_then(|key| {
                key.verify_strict(
                    link_transcript(channel.id, mine).as_bytes(),
                    &ed25519_dalek::Signature::from_bytes(receipt.as_array()),
                )
            })
            .is_ok()
    };
    assert_eq!(after.thread, mine, "the link it holds");
    assert!(under(*DEV_LINK_KEY.as_array(), &before));
    assert!(under(new_key, &after), "the link it holds, signed again");
    assert!(
        !under(*DEV_LINK_KEY.as_array(), &after),
        "no receipt under the retired key"
    );
}

/// `who` asks the receipt of the link the relay holds for `root` in
/// `channel`.
async fn receipt_of(
    state: &Arc<AppState>,
    who: Id<User>,
    channel: &Channel,
    root: Id<Message>,
) -> Result<ThreadJson, StatusCode> {
    thread_receipt(
        State(state.clone()),
        session(who),
        OpaquePathId::new(channel.id),
        Json::new(RegisterThreadRequest {
            root,
            thread: Id::<Document>::mint(),
        }),
    )
    .await
    .map(|axum::Json(answer)| answer)
    .map_err(|e| e.into_response().status())
}

/// `SRV-374`, `SRV-375`: any member of the channel, a viewer too, gets
/// the receipt of the link a root holds. The relay signs it under its
/// current link key. A stranger gets none, and so do a root not linked yet and a
/// root of another channel. The ask links nothing: a later registration
/// still creates.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_member_gets_the_receipt_of_a_held_link_and_the_ask_writes_nothing(pool: sqlx::PgPool) {
    use ambre_protocol::thread_erasure::link_transcript;
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let vera = user(&state, "vera@test.dev").await;
    let eve = user(&state, "eve@test.dev").await;
    let space = space(&state, alice, &[(vera, Role::Viewer)]).await;
    let channel = public_channel(&state, alice, space).await;
    let other = public_channel(&state, alice, space).await;
    grant(&state, channel.meta.document_id(), vera, Role::Viewer).await;
    let root = Id::<Message>::mint();
    let mine = document(&state, alice).await;

    assert_eq!(
        receipt_of(&state, vera, &channel, root).await.err(),
        Some(StatusCode::NOT_FOUND),
        "no link held yet"
    );
    let linked = thread(&state, alice, &channel, root, mine)
        .await
        .expect("thread");
    assert_eq!(linked.created, Creation::Created, "the ask linked nothing");

    let new_seed = crate::jwt::JwtSeed::from_array([0x6b; 32]);
    let new_key = new_seed.verifying_key_bytes();
    let rotated = Arc::new(AppState {
        jwt: Arc::new(
            crate::jwt::JwtKeys::from_seed(&crate::jwt::JwtSeed::from_array(
                crate::test_helpers::TEST_JWT_SEED,
            ))
            .with_link(&new_seed),
        ),
        ..(*state).clone()
    });
    let answer = receipt_of(&rotated, vera, &channel, root)
        .await
        .expect("a member gets the receipt");
    assert_eq!(
        (answer.thread, answer.created),
        (mine, Creation::Existing),
        "the link it holds"
    );
    let receipt = answer.receipt.expect("a receipt");
    let verifies = |channel_id, thread| {
        ed25519_dalek::VerifyingKey::from_bytes(&new_key)
            .and_then(|key| {
                key.verify_strict(
                    link_transcript(channel_id, thread).as_bytes(),
                    &ed25519_dalek::Signature::from_bytes(receipt.as_array()),
                )
            })
            .is_ok()
    };
    assert!(verifies(channel.id, mine), "under the current link key");
    assert!(!verifies(other.id, mine), "over that channel alone");

    assert_eq!(
        receipt_of(&rotated, eve, &channel, root).await.err(),
        Some(StatusCode::FORBIDDEN),
        "a stranger"
    );
    assert_eq!(
        receipt_of(&rotated, alice, &other, root).await.err(),
        Some(StatusCode::NOT_FOUND),
        "a root of another channel"
    );
    assert_eq!(
        db::held_thread(&state.db, &channel.id, root)
            .await
            .expect("query"),
        Some(mine),
        "the asks moved no link"
    );
}

/// `who` posts the erasure of `thread` in `channel`, signed by `signer`
/// over the erasure of `signed` in `channel`.
async fn erase(
    state: &Arc<AppState>,
    who: Id<User>,
    channel: &Channel,
    thread: Id<Document>,
    (signer, signed): (Id<User>, Id<id::Channel>),
) -> StatusCode {
    let transcript = ambre_protocol::thread_erasure::erasure_transcript(signed, thread);
    let signature = ed25519_dalek::Signer::sign(&signing_key_of(signer), transcript.as_bytes());
    status(
        erase_thread(
            State(state.clone()),
            session(who),
            OpaquePathId::new(channel.id),
            Json::new(EraseThreadsRequest {
                erasures: vec![EraseThreadRequest {
                    thread,
                    signature: ambre_core::FixedBytes::from_array(signature.to_bytes()),
                }],
            }),
        )
        .await,
    )
}

/// `SRV-347`: the relay records an erasure from an owner of the `meta`
/// alone, under that owner's signature over this channel and this
/// thread. It refuses an erasure of a document the channel groups, keeps
/// one row per thread, and lists each one to a member.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_owner_alone_erases_a_thread_the_channel_does_not_group(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let eve = user(&state, "eve@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let channel = public_channel(&state, alice, space).await;
    grant(&state, channel.meta.document_id(), bob, Role::Editor).await;
    let phantom = Id::<Document>::mint();
    let here = (alice, channel.id);

    assert_eq!(
        erase(&state, bob, &channel, phantom, (bob, channel.id)).await,
        StatusCode::FORBIDDEN,
        "an editor erases nothing"
    );
    assert_eq!(
        erase(&state, eve, &channel, phantom, (eve, channel.id)).await,
        StatusCode::FORBIDDEN
    );
    for forged in [(bob, channel.id), (alice, Id::<id::Channel>::mint())] {
        assert_eq!(
            erase(&state, alice, &channel, phantom, forged).await,
            AppError::InvalidSignature.into_response().status()
        );
    }
    let thread_doc = document(&state, alice).await;
    thread(&state, alice, &channel, Id::<Message>::mint(), thread_doc)
        .await
        .expect("thread");
    for grouped in [thread_doc, channel.segment.document_id()] {
        assert_eq!(
            erase(&state, alice, &channel, grouped, here).await,
            StatusCode::CONFLICT,
            "the channel groups it"
        );
    }
    assert!(
        db::list_thread_erasures(&state.db, &channel.id)
            .await
            .expect("query")
            .is_empty()
    );

    for _ in 0..2 {
        assert_eq!(
            erase(&state, alice, &channel, phantom, here).await,
            StatusCode::OK
        );
    }
    let axum::Json(listed) = list_thread_erasures(
        State(state.clone()),
        session(bob),
        OpaquePathId::new(channel.id),
    )
    .await
    .expect("a member lists them");
    assert_eq!(listed.erasures.len(), 1, "one row per thread");
    let erasure = listed.erasures.first().expect("one");
    assert_eq!(erasure.thread, phantom);
    assert_eq!(erasure.signer, session(alice).signing_pubkey);
    assert!(
        list_thread_erasures(
            State(state.clone()),
            session(eve),
            OpaquePathId::new(channel.id)
        )
        .await
        .is_err(),
        "a stranger lists nothing"
    );
}

/// `SRV-424`: one request carries every erasure of a removal. The relay
/// records each of them, and refuses an empty request or one past the
/// bound before it reads the channel.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn one_request_erases_every_thread_it_names_up_to_the_bound(pool: sqlx::PgPool) {
    use ambre_protocol::thread_erasure::{ERASURES_MAX_PER_REQUEST, erasure_transcript};
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let space = space(&state, alice, &[]).await;
    let channel = public_channel(&state, alice, space).await;
    let key = signing_key_of(alice);
    let signed = |thread: Id<Document>| EraseThreadRequest {
        thread,
        signature: ambre_core::FixedBytes::from_array(
            ed25519_dalek::Signer::sign(&key, erasure_transcript(channel.id, thread).as_bytes())
                .to_bytes(),
        ),
    };
    let post = |threads: Vec<Id<Document>>| {
        erase_thread(
            State(state.clone()),
            session(alice),
            OpaquePathId::new(channel.id),
            Json::new(EraseThreadsRequest {
                erasures: threads.into_iter().map(signed).collect(),
            }),
        )
    };

    for count in [0, ERASURES_MAX_PER_REQUEST + 1] {
        let threads = (0..count).map(|_| Id::<Document>::mint()).collect();
        assert_eq!(
            status(post(threads).await),
            StatusCode::BAD_REQUEST,
            "{count}"
        );
    }
    let threads: Vec<_> = (0..3).map(|_| Id::<Document>::mint()).collect();
    let axum::Json(erased) = post(threads.clone()).await.expect("erased");
    assert_eq!(erased.threads, threads, "the answer names each thread");
    let listed: std::collections::HashSet<_> = db::list_thread_erasures(&state.db, &channel.id)
        .await
        .expect("query")
        .into_iter()
        .map(|row| row.thread)
        .collect();
    assert_eq!(listed, threads.into_iter().collect());
}

/// `SRV-359`: the relay gives the erasure to each writer exactly when the
/// `meta` holds no owner, as the census reads an ownerless log. An editor of a public channel erases nothing while its
/// owner stays, and erases once the last owner left. A direct message
/// holds no owner from its creation.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_writer_erases_exactly_when_the_meta_holds_no_owner(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor), (carol, Role::Editor)]).await;
    let channel = public_channel(&state, bob, space).await;
    let meta = channel.meta.document_id();
    assert_eq!(
        join(&state, carol, channel.id, 9).await,
        StatusCode::NO_CONTENT
    );
    let phantom = Id::<Document>::mint();
    let by_carol = (carol, channel.id);

    assert!(db::holds_owner(&state.db, &meta).await.expect("query"));
    assert_eq!(
        erase(&state, carol, &channel, phantom, by_carol).await,
        StatusCode::FORBIDDEN,
        "an owner stays"
    );
    assert_eq!(
        leave(&state, bob, &channel).await.expect("leave"),
        db::Removed::Kept
    );
    assert!(!db::holds_owner(&state.db, &meta).await.expect("query"));
    assert_eq!(
        erase(&state, carol, &channel, phantom, by_carol).await,
        StatusCode::OK,
        "no owner is left"
    );
}

/// `SRV-358`: a departure from a channel caps the leaver in documents
/// of that channel alone. A cap of a document the channel does not
/// group refuses the departure and adds nothing to the log. Caps of the
/// segment and of a linked thread pass.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_removal_caps_only_documents_of_its_channel(pool: sqlx::PgPool) {
    use ed25519_dalek::Signer;
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let space = space(&state, alice, &[(bob, Role::Editor)]).await;
    let channel = public_channel(&state, alice, space).await;
    let meta = channel.meta.document_id();
    open_log(&state, meta, alice).await;
    grant(&state, meta, bob, Role::Editor).await;
    let thread_doc = document(&state, alice).await;
    thread(&state, alice, &channel, Id::<Message>::mint(), thread_doc)
        .await
        .expect("thread");
    let position = log_length(&state, meta).await;
    let departure = |capped: &[Id<Document>], named: &[Id<Document>]| {
        let text = signed_entry(meta, position, bob, MembershipAct::Revoke, Role::Editor);
        let mut entry = ambre_protocol::MembershipEntry::decode(&text).expect("decode");
        entry.document_caps = capped
            .iter()
            .map(|document| ambre_protocol::DocumentCap {
                document: *document,
                cap: ambre_core::Seq::<ambre_protocol::messages::DeltaAuthor>::new(0),
            })
            .collect();
        entry.document_caps.sort_by_key(|c| *c.document.as_bytes());
        entry.standing = named
            .iter()
            .map(|document| ambre_protocol::StandingSnapshot {
                document: *document,
                blob: ambre_core::FixedBytes::from_array([7; 32]),
            })
            .collect();
        entry
            .standing
            .sort_by(ambre_protocol::StandingSnapshot::order);
        let signed = entry.signed_bytes().expect("signed bytes");
        entry.signature = ambre_core::FixedBytes::<ambre_protocol::Signature>::from_array(
            signing_key_of(bob).sign(signed.as_bytes()).to_bytes(),
        );
        crate::routes::share::RemovalRequest {
            entry: Some(entry.encode().expect("encode")),
            continued: Vec::new(),
            channels: Vec::new(),
        }
    };
    let leave = |body| {
        crate::routes::share::revoke_from_document(
            State(state.clone()),
            session(bob),
            PathId::new((meta, bob)),
            Some(Json::new(body)),
        )
    };

    let stray = Id::<Document>::mint();
    for (capped, named) in [
        (&[thread_doc, stray][..], &[][..]),
        (&[thread_doc][..], &[meta, stray][..]),
    ] {
        assert_eq!(
            status(leave(departure(capped, named)).await),
            StatusCode::BAD_REQUEST,
            "a cap or a snapshot outside the channel"
        );
    }
    assert_eq!(
        log_length(&state, meta).await,
        position,
        "nothing is logged"
    );
    assert_eq!(role_on(&state, meta, bob).await, Some(Role::Editor));

    let grouped = [thread_doc, channel.segment.document_id()];
    assert_eq!(
        status(leave(departure(&grouped, &[meta, thread_doc])).await),
        StatusCode::OK
    );
    assert_eq!(log_length(&state, meta).await, position + 1);
}

/// `SRV-349`: a direct message has no owner, so each of its writers
/// erases a thread name, under their own signature over this channel. A
/// stranger still erases nothing, and the channel still refuses an
/// erasure of a document it groups.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_writer_of_a_direct_message_erases_a_thread_name(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let eve = user(&state, "eve@test.dev").await;
    let req = direct_request(alice, &[bob]);
    let channel = Channel {
        id: req.channel_id,
        meta: req.meta_id,
        segment: req.segment_id,
    };
    open_accepted(&state, alice, req).await;
    let phantom = Id::<Document>::mint();

    assert_eq!(
        erase(&state, eve, &channel, phantom, (eve, channel.id)).await,
        StatusCode::FORBIDDEN,
        "a stranger erases nothing"
    );
    assert_eq!(
        erase(&state, bob, &channel, phantom, (alice, channel.id)).await,
        AppError::InvalidSignature.into_response().status(),
        "a writer signs under their own key"
    );
    assert_eq!(
        erase(
            &state,
            bob,
            &channel,
            channel.segment.document_id(),
            (bob, channel.id)
        )
        .await,
        StatusCode::CONFLICT,
        "the channel groups it"
    );
    assert_eq!(
        erase(&state, bob, &channel, phantom, (bob, channel.id)).await,
        StatusCode::OK
    );
    let axum::Json(listed) = list_thread_erasures(
        State(state.clone()),
        session(alice),
        OpaquePathId::new(channel.id),
    )
    .await
    .expect("a member lists them");
    let erasure = listed.erasures.first().expect("one");
    assert_eq!(
        (erasure.thread, erasure.signer),
        (phantom, session(bob).signing_pubkey)
    );
}

// --- Finalizing a closed segment ---

async fn lease(
    state: &Arc<AppState>,
    who: Id<User>,
    channel: &Channel,
) -> Result<FinalizeLeaseJson, StatusCode> {
    take_finalize_lease(
        State(state.clone()),
        session(who),
        OpaquePathId::new((channel.id, channel.segment)),
    )
    .await
    .map(|axum::Json(answer)| answer)
    .map_err(|e| e.into_response().status())
}

async fn finalize(
    state: &Arc<AppState>,
    who: Id<User>,
    channel: &Channel,
    lease_id: Id<Lease>,
    snapshot_id: Id<Snapshot>,
) -> StatusCode {
    status(
        finalize_segment(
            State(state.clone()),
            session(who),
            OpaquePathId::new((channel.id, channel.segment)),
            Json::new(FinalizeSegmentRequest {
                lease_id,
                snapshot_id,
            }),
        )
        .await,
    )
}

/// Run `sql` against the row of the channel's first segment.
async fn on_segment(state: &AppState, channel: &Channel, sql: &str) {
    sqlx::query(sql)
        .bind(uuid_of_doc(channel.segment.document_id()))
        .execute(&state.db)
        .await
        .expect("update");
}

/// A delta of `document` at `seq`, stored `age` ago.
async fn delta(state: &AppState, document: Id<Document>, seq: i64, age: &str) {
    let snapshot = Id::<Snapshot>::mint();
    db::insert_update(
        &state.db,
        &db::NewUpdate {
            document_id: &document,
            author_pubkey: &ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array([1; 32]),
            snapshot_id: &snapshot,
            clock: ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::new(
                seq.unsigned_abs(),
            ),
            seq: ambre_core::Seq::<ambre_core::Relay>::new(seq.unsigned_abs()),
        },
        &ambre_core::ObjectKey::from("k"),
        ambre_core::Count::<ambre_core::Octets>::new(0),
    )
    .await
    .expect("insert");
    sqlx::query(
        "UPDATE updates SET created_at = now() - $2::interval \
         WHERE document_id = $1 AND seq = $3",
    )
    .bind(uuid_of_doc(document))
    .bind(age)
    .bind(seq)
    .execute(&state.db)
    .await
    .expect("age");
}

/// A snapshot of `document` covering every delta up to `covered`.
async fn snapshot(state: &AppState, document: Id<Document>, covered: i64) -> Id<Snapshot> {
    db::create_snapshot(
        &state.db,
        &document,
        ambre_core::id::Id::<ambre_core::id::Snapshot>::mint(),
        &ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array([1; 32]),
        &ambre_core::ObjectKey::from("s"),
        ambre_core::Seq::<ambre_core::Relay>::try_from(covered).expect("a relay number"),
        None,
    )
    .await
    .expect("snapshot")
}

/// A public channel of `alice` and `bob`, its first segment closed, and the
/// relay holding `seq` deltas for it.
async fn closed_channel(state: &Arc<AppState>, seq: u64) -> (Id<User>, Id<User>, Channel) {
    use rustis::commands::StringCommands;
    let alice = user(state, "alice@test.dev").await;
    let bob = user(state, "bob@test.dev").await;
    let space = space(state, alice, &[(bob, Role::Editor)]).await;
    let channel = public_channel(state, alice, space).await;
    grant(state, channel.meta.document_id(), bob, Role::Editor).await;
    let successor = document(state, alice).await;
    close(state, alice, &channel, successor)
        .await
        .expect("close");
    let key = format!("doc:{{{}}}:seq", channel.segment.document_id());
    state.redis.set(key, seq).await.expect("seq");
    (alice, bob, channel)
}

async fn forget_store(state: &AppState, channel: &Channel) {
    use rustis::commands::GenericCommands;
    let keys = crate::redis_keys::DocumentStateKeys::of(&channel.segment.document_id());
    let _: usize = state.redis.del(keys.texts()).await.expect("del");
}

/// `SRV-412`, audit `W642`: a segment closed longer ago than the ceiling of
/// the grace goes to a lease. A delta of an hour ago holds it no longer.
#[sqlx::test]
#[cfg_attr(
    not(feature = "db"),
    ignore = "needs postgres+redis; run with --features db"
)]
async fn a_late_delta_holds_no_segment_open_past_the_ceiling(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let (alice, _bob, channel) = closed_channel(&state, 4).await;
    let segment = channel.segment.document_id();
    on_segment(
        &state,
        &channel,
        "UPDATE channel_documents SET closed_at = now() - interval '8 days' \
         WHERE document_id = $1",
    )
    .await;
    delta(&state, segment, 4, "1 hour").await;
    let granted = lease(&state, alice, &channel).await.expect("lease");
    assert!(
        granted.lease.is_some(),
        "a delta held the segment open past the ceiling"
    );
}

/// `SRV-199`, `SRV-113`, `SRV-114`: no lease before the grace period has
/// passed since the close and since the latest delta. The first lease
/// locks the segment at its last delta number, and a second writer waits
/// out the live lease.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_lease_waits_out_the_grace_then_goes_to_one_writer_at_a_time(pool: sqlx::PgPool) {
    use rustis::commands::GenericCommands;
    let state = crate::test_helpers::test_app_state(pool).await;
    let (alice, bob, channel) = closed_channel(&state, 4).await;
    let segment = channel.segment.document_id();

    let early = lease(&state, alice, &channel).await.expect("lease");
    assert!(early.lease.is_none(), "the segment just closed");
    assert!(
        early.retry_in
            > TimeSpan::<Ms>::from_duration(FINALIZE_GRACE - std::time::Duration::from_secs(60))
    );

    on_segment(
        &state,
        &channel,
        "UPDATE channel_documents SET closed_at = now() - interval '2 days' \
         WHERE document_id = $1",
    )
    .await;
    delta(&state, segment, 4, "1 hour").await;
    let quiet = lease(&state, alice, &channel).await.expect("lease");
    assert!(
        quiet.lease.is_none(),
        "a delta came within the grace period"
    );
    assert!(
        !db::segment_locked(&state.db, &segment)
            .await
            .expect("query")
    );

    sqlx::query("UPDATE updates SET created_at = now() - interval '2 days'")
        .execute(&state.db)
        .await
        .expect("age");
    let granted = lease(&state, alice, &channel).await.expect("lease");
    let held = granted.lease.expect("the grace period has passed");
    assert_eq!(held.horizon, ambre_core::Seq::<ambre_core::Relay>::new(4));
    assert_eq!(
        held.expires_in,
        TimeSpan::<Ms>::from_duration(FINALIZE_LEASE)
    );
    assert!(
        db::segment_locked(&state.db, &segment)
            .await
            .expect("query")
    );
    let mirrored: usize = state
        .redis
        .exists(crate::redis_keys::DocKey::<crate::redis_keys::Locked>::of(&segment).as_str())
        .await
        .expect("exists");
    assert_eq!(mirrored, 1, "the store refuses every later delta");

    let second = lease(&state, bob, &channel).await.expect("lease");
    assert!(second.lease.is_none(), "one lease at a time");
    assert!(
        second.retry_in > TimeSpan::<Ms>::new(0)
            && second.retry_in <= TimeSpan::<Ms>::from_duration(FINALIZE_LEASE)
    );
    forget_store(&state, &channel).await;
}

/// `SRV-290`: a reset of the ephemeral store loses the counter. The
/// finalize lease then takes its horizon from the delta rows the register
/// holds.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_lease_after_a_store_reset_takes_its_horizon_from_the_register(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let (alice, _, channel) = closed_channel(&state, 5).await;
    let segment = channel.segment.document_id();
    for seq in 1..=5 {
        delta(&state, segment, seq, "2 days").await;
    }
    on_segment(
        &state,
        &channel,
        "UPDATE channel_documents SET closed_at = now() - interval '2 days' \
         WHERE document_id = $1",
    )
    .await;
    forget_store(&state, &channel).await;

    let granted = lease(&state, alice, &channel).await.expect("lease");
    let held = granted.lease.expect("the grace period has passed");
    assert_eq!(held.horizon, ambre_core::Seq::<ambre_core::Relay>::new(5));
    let recorded: Option<i64> =
        sqlx::query_scalar("SELECT horizon FROM channel_documents WHERE document_id = $1")
            .bind(uuid_of_doc(segment))
            .fetch_one(&state.db)
            .await
            .expect("query");
    assert_eq!(recorded, Some(5), "the register keeps the durable horizon");
    forget_store(&state, &channel).await;
}

/// Whether the store mirrors the lock of `segment`.
async fn lock_mirrored(state: &AppState, segment: Id<Document>) -> bool {
    use rustis::commands::GenericCommands;
    let mirrored: usize = state
        .redis
        .exists(crate::redis_keys::DocKey::<crate::redis_keys::Locked>::of(&segment).as_str())
        .await
        .expect("exists");
    mirrored == 1
}

/// `SRV-147`: a rotation of `meta` locks the closing segment at once, at
/// its last delta number. Its lease then waits out no grace period.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_rotation_locks_the_closing_segment_at_once(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let (alice, bob, channel) = closed_channel(&state, 3).await;
    let segment = channel.segment.document_id();
    let meta = channel.meta.document_id();
    assert_eq!(
        rekey(&state, alice, meta, vec![alice, bob]).await,
        StatusCode::OK
    );
    assert!(
        db::segment_locked(&state.db, &segment)
            .await
            .expect("query")
    );
    assert!(lock_mirrored(&state, segment).await);

    let granted = lease(&state, bob, &channel).await.expect("lease");
    let held = granted.lease.expect("a rotation lock waits out no grace");
    assert_eq!(held.horizon, ambre_core::Seq::<ambre_core::Relay>::new(3));
    forget_store(&state, &channel).await;
}

/// `SRV-147`: a rotation of `meta` leaves the active segment open, and the
/// close of that segment locks it.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_rotation_locks_the_active_segment_at_its_close(pool: sqlx::PgPool) {
    use rustis::commands::StringCommands;
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let space = space(&state, alice, &[]).await;
    let channel = public_channel(&state, alice, space).await;
    let segment = channel.segment.document_id();
    let key = format!("doc:{{{segment}}}:seq");
    state.redis.set(key, 2).await.expect("seq");

    let meta = channel.meta.document_id();
    assert_eq!(
        rekey(&state, alice, meta, vec![alice]).await,
        StatusCode::OK
    );
    assert!(
        !db::segment_locked(&state.db, &segment)
            .await
            .expect("query"),
        "the active segment stays open"
    );
    assert!(!lock_mirrored(&state, segment).await);

    let successor = document(&state, alice).await;
    close(&state, alice, &channel, successor)
        .await
        .expect("close");
    assert!(
        db::segment_locked(&state.db, &segment)
            .await
            .expect("query")
    );
    assert!(lock_mirrored(&state, segment).await);
    forget_store(&state, &channel).await;
}

/// `SRV-119`: an expired lease lets another writer take the lease, at the
/// horizon the lock fixed.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_expired_lease_goes_to_another_writer(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let (alice, bob, channel) = closed_channel(&state, 3).await;
    on_segment(
        &state,
        &channel,
        "UPDATE channel_documents SET closed_at = now() - interval '2 days' \
         WHERE document_id = $1",
    )
    .await;
    let first = lease(&state, alice, &channel).await.expect("lease");
    let first = first.lease.expect("granted");

    on_segment(
        &state,
        &channel,
        "UPDATE channel_documents SET lease_until = now() - interval '1 second' \
         WHERE document_id = $1",
    )
    .await;
    let second = lease(&state, bob, &channel).await.expect("lease");
    let second = second.lease.expect("the first lease expired");
    assert_ne!(second.lease_id, first.lease_id);
    assert_eq!(second.horizon, first.horizon);
    assert_eq!(
        finalize(
            &state,
            alice,
            &channel,
            first.lease_id,
            snapshot(&state, channel.segment.document_id(), 3).await,
        )
        .await,
        StatusCode::CONFLICT,
        "the expired lease commits nothing"
    );
    forget_store(&state, &channel).await;
}

/// `SRV-116`, `SRV-117`, `SRV-120`: a commit needs the live lease and a
/// snapshot of the segment at its horizon. An accepted one records the
/// time, and touches no delta of the segment or of any other document.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_commit_needs_the_live_lease_and_a_snapshot_of_the_horizon(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let (alice, bob, channel) = closed_channel(&state, 2).await;
    let segment = channel.segment.document_id();
    let meta = channel.meta.document_id();
    delta(&state, segment, 2, "2 days").await;
    delta(&state, meta, 1, "2 days").await;
    on_segment(
        &state,
        &channel,
        "UPDATE channel_documents SET closed_at = now() - interval '2 days' \
         WHERE document_id = $1",
    )
    .await;
    let held = lease(&state, alice, &channel).await.expect("lease");
    let held = held.lease.expect("granted");
    let short = snapshot(&state, segment, 1).await;
    let elsewhere = snapshot(&state, meta, 2).await;
    let exact = snapshot(&state, segment, 2).await;

    for (who, lease_id, snapshot_id) in [
        (bob, Id::<Lease>::mint(), exact),
        (alice, held.lease_id, short),
        (alice, held.lease_id, elsewhere),
    ] {
        assert_eq!(
            finalize(&state, who, &channel, lease_id, snapshot_id).await,
            StatusCode::CONFLICT
        );
    }
    assert_eq!(
        finalize(&state, alice, &channel, held.lease_id, exact).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        finalize(&state, alice, &channel, held.lease_id, exact).await,
        StatusCode::NO_CONTENT,
        "a retry of the accepted commit"
    );
    let (state_word, finalized): (String, bool) = sqlx::query_as(
        "SELECT state, finalized_at IS NOT NULL FROM channel_documents WHERE document_id = $1",
    )
    .bind(uuid_of_doc(segment))
    .fetch_one(&state.db)
    .await
    .expect("row");
    assert_eq!((state_word.as_str(), finalized), ("final", true));
    let deltas: i64 = sqlx::query_scalar("SELECT count(*) FROM updates")
        .fetch_one(&state.db)
        .await
        .expect("count");
    assert_eq!(deltas, 2, "the commit purges no delta");
    let meta_final: Option<bool> = sqlx::query_scalar(
        "SELECT finalized_at IS NOT NULL FROM channel_documents WHERE document_id = $1",
    )
    .bind(uuid_of_doc(meta))
    .fetch_one(&state.db)
    .await
    .expect("row");
    assert_eq!(meta_final, Some(false));
    // `SRV-499`: a member whose `meta` still says closing learns the end.
    let done = lease(&state, bob, &channel).await.expect("answered");
    assert_eq!(done.finality, ambre_core::Finality::Final);
    assert!(done.lease.is_none(), "a final segment takes no lease");
    forget_store(&state, &channel).await;
}

/// A report dropped the final snapshot of a segment: its finalization
/// goes with it. Another writer takes the lease at the same horizon at
/// once, and commits a new snapshot (the Murmure segments spec).
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_dropped_final_snapshot_is_finalized_again(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let (alice, bob, channel) = closed_channel(&state, 2).await;
    let segment = channel.segment.document_id();
    on_segment(
        &state,
        &channel,
        "UPDATE channel_documents SET closed_at = now() - interval '2 days' \
         WHERE document_id = $1",
    )
    .await;
    let held = lease(&state, alice, &channel).await.expect("lease");
    let held = held.lease.expect("granted");
    let sealed = snapshot(&state, segment, 2).await;
    assert_eq!(
        finalize(&state, alice, &channel, held.lease_id, sealed).await,
        StatusCode::NO_CONTENT
    );

    let other = snapshot(&state, segment, 2).await;
    let ignored = db::drop_pending_snapshot(&state.db, &segment, &other)
        .await
        .expect("drop")
        .expect("pending");
    assert_eq!(
        ignored.after,
        ambre_core::AfterDrop::Keep,
        "another snapshot leaves the segment final"
    );
    let done = lease(&state, bob, &channel).await.expect("answered");
    assert_eq!(done.finality, ambre_core::Finality::Final);

    let dropped = db::drop_pending_snapshot(&state.db, &segment, &sealed)
        .await
        .expect("drop")
        .expect("pending");
    assert_eq!(dropped.after, ambre_core::AfterDrop::Refinalize);
    let (word, finalized): (String, bool) = sqlx::query_as(
        "SELECT state, finalized_at IS NOT NULL FROM channel_documents WHERE document_id = $1",
    )
    .bind(uuid_of_doc(segment))
    .fetch_one(&state.db)
    .await
    .expect("row");
    assert_eq!((word.as_str(), finalized), ("final", false), "still locked");

    let again = lease(&state, bob, &channel).await.expect("lease");
    let again = again.lease.expect("no grace period this time");
    assert_eq!(again.horizon, ambre_core::Seq::<ambre_core::Relay>::new(2));
    let resealed = snapshot(&state, segment, 2).await;
    assert_eq!(
        finalize(&state, bob, &channel, again.lease_id, resealed).await,
        StatusCode::NO_CONTENT
    );
    let done = lease(&state, alice, &channel).await.expect("answered");
    assert_eq!(done.finality, ambre_core::Finality::Final);
    assert!(done.lease.is_none(), "finalized again, it takes no lease");
    forget_store(&state, &channel).await;
}

/// `SRV-118`: the deltas of a final segment stay while only its author
/// vouched for the final snapshot. Another member's confirmation purges
/// them all.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_final_segment_keeps_its_deltas_until_another_member_confirms(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let (alice, _bob, channel) = closed_channel(&state, 2).await;
    let segment = channel.segment.document_id();
    delta(&state, segment, 1, "2 days").await;
    delta(&state, segment, 2, "2 days").await;
    on_segment(
        &state,
        &channel,
        "UPDATE channel_documents SET closed_at = now() - interval '2 days' \
         WHERE document_id = $1",
    )
    .await;
    let held = lease(&state, alice, &channel).await.expect("lease");
    let held = held.lease.expect("granted");
    let exact = snapshot(&state, segment, 2).await;
    let author = ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array([1; 32]);
    assert_eq!(
        db::confirm_snapshot(&state.db, &segment, &exact, &crate::db::vouched_by(&author))
            .await
            .expect("confirm"),
        Some(db::SnapshotStatus::Pending),
        "the author vouches for no final snapshot"
    );
    assert_eq!(
        finalize(&state, alice, &channel, held.lease_id, exact).await,
        StatusCode::NO_CONTENT
    );
    let count = async || -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM updates WHERE document_id = $1")
            .bind(uuid_of_doc(segment))
            .fetch_one(&state.db)
            .await
            .expect("count")
    };
    db::purge_superseded_updates(&state.db)
        .await
        .expect("purge");
    assert_eq!(
        count().await,
        2,
        "an unconfirmed final snapshot purges nothing"
    );
    assert_eq!(
        db::confirm_snapshot(
            &state.db,
            &segment,
            &exact,
            &crate::db::vouched_by(
                &ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array([2; 32])
            )
        )
        .await
        .expect("confirm"),
        Some(db::SnapshotStatus::Confirmed)
    );
    db::purge_superseded_updates(&state.db)
        .await
        .expect("purge");
    assert_eq!(
        count().await,
        0,
        "a confirmed final snapshot purges every delta"
    );
    forget_store(&state, &channel).await;
}

// --- Folding the amendments of a final segment ---

async fn fold_lease(
    state: &Arc<AppState>,
    who: Id<User>,
    channel: &Channel,
) -> Result<FoldLeaseJson, StatusCode> {
    take_fold_lease(
        State(state.clone()),
        session(who),
        OpaquePathId::new((channel.id, channel.segment)),
    )
    .await
    .map(|axum::Json(answer)| answer)
    .map_err(|e| e.into_response().status())
}

async fn fold(
    state: &Arc<AppState>,
    who: Id<User>,
    channel: &Channel,
    lease_id: Id<Lease>,
    snapshot_id: Id<Snapshot>,
    amendments_seq: u64,
) -> StatusCode {
    status(
        fold_segment(
            State(state.clone()),
            session(who),
            OpaquePathId::new((channel.id, channel.segment)),
            Json::new(FoldSegmentRequest {
                lease_id,
                snapshot_id,
                amendments_seq: ambre_core::Seq::<ambre_core::Relay>::new(amendments_seq),
            }),
        )
        .await,
    )
}

/// The confirmation of `snapshot_id` of the segment by `who`, a member
/// other than its author.
async fn confirm(
    state: &Arc<AppState>,
    who: Id<User>,
    channel: &Channel,
    snapshot_id: Id<Snapshot>,
) -> Option<Id<Document>> {
    let document = channel.segment.document_id();
    let snapshot = db::get_snapshot(&state.db, &document, &snapshot_id)
        .await
        .expect("read")
        .expect("the snapshot");
    let blob = ambre_core::FixedBytes::from_array([6; 32]);
    let transcript = ambre_protocol::snapshot_confirm::confirm_transcript(
        ambre_protocol::snapshot_confirm::Confirmed {
            document_id: document,
            snapshot_id,
            covered_seq: snapshot.covered_seq,
            author: &snapshot.author_pubkey,
            blob: &blob,
            head: None,
        },
    );
    let signature = ed25519_dalek::Signer::sign(&signing_key_of(who), transcript.as_bytes());
    let axum::Json(answer) = crate::routes::confirm_snapshot(
        State(state.clone()),
        session(who),
        PathId::new((document, snapshot_id)),
        Json::new(crate::routes::ConfirmSnapshotRequest {
            signature: ambre_core::FixedBytes::from_array(signature.to_bytes()),
            blob,
            head: None,
        }),
    )
    .await
    .expect("confirm");
    answer.folded
}

async fn set_seq(state: &AppState, document: Id<Document>, seq: u64) {
    use rustis::commands::StringCommands;
    let key = format!("doc:{{{document}}}:seq");
    state.redis.set(key, seq).await.expect("seq");
}

/// A final segment of `alice` and `bob` at the horizon 2, and the
/// amendments document `alice` registered for it, created 8 days ago.
async fn amended_channel(state: &Arc<AppState>) -> (Id<User>, Id<User>, Channel, Id<Document>) {
    let (alice, bob, channel) = closed_channel(state, 2).await;
    on_segment(
        state,
        &channel,
        "UPDATE channel_documents SET closed_at = now() - interval '2 days' \
         WHERE document_id = $1",
    )
    .await;
    let held = lease(state, alice, &channel).await.expect("lease");
    let held = held.lease.expect("granted");
    let sealed = snapshot(state, channel.segment.document_id(), 2).await;
    assert_eq!(
        finalize(state, alice, &channel, held.lease_id, sealed).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        fold_lease(state, alice, &channel).await.err(),
        Some(StatusCode::CONFLICT),
        "no amendments to fold"
    );
    let amendments = document(state, alice).await;
    amend(state, alice, &channel, amendments)
        .await
        .expect("amend");
    sqlx::query("UPDATE documents SET created_at = now() - interval '8 days' WHERE id = $1")
        .bind(uuid_of_doc(amendments))
        .execute(&state.db)
        .await
        .expect("age");
    (alice, bob, channel, amendments)
}

/// The fold of the amendments, as the register holds it.
async fn folded(state: &AppState, amendments: Id<Document>) -> (Option<uuid::Uuid>, Option<i64>) {
    sqlx::query_as("SELECT folded_by, folded_seq FROM channel_documents WHERE document_id = $1")
        .bind(uuid_of_doc(amendments))
        .fetch_one(&state.db)
        .await
        .expect("row")
}

async fn final_snapshot(state: &AppState, channel: &Channel) -> Option<uuid::Uuid> {
    sqlx::query_scalar("SELECT final_snapshot FROM channel_documents WHERE document_id = $1")
        .bind(uuid_of_doc(channel.segment.document_id()))
        .fetch_one(&state.db)
        .await
        .expect("row")
}

/// `SRV-204`, `SRV-205`, `SRV-206`: no fold lease while the amendments
/// hold nothing, nor before the delay since their creation. Then one
/// writer at a time holds it, and a viewer never does.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_fold_lease_waits_for_a_fold_owed_and_its_delay(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let (alice, bob, channel, amendments) = amended_channel(&state).await;
    let vera = user(&state, "vera@test.dev").await;
    grant(&state, channel.meta.document_id(), vera, Role::Viewer).await;
    assert_eq!(
        fold_lease(&state, alice, &channel).await.err(),
        Some(StatusCode::CONFLICT),
        "nothing to fold"
    );
    set_seq(&state, amendments, 3).await;
    sqlx::query("UPDATE documents SET created_at = now() WHERE id = $1")
        .bind(uuid_of_doc(amendments))
        .execute(&state.db)
        .await
        .expect("age");
    let early = fold_lease(&state, alice, &channel).await.expect("lease");
    assert!(early.lease.is_none());
    assert!(
        early.retry_in > TimeSpan::<Ms>::new(6 * 24 * 3600 * 1000),
        "{:?}",
        early.retry_in
    );
    sqlx::query("UPDATE documents SET created_at = now() - interval '8 days' WHERE id = $1")
        .bind(uuid_of_doc(amendments))
        .execute(&state.db)
        .await
        .expect("age");

    assert_eq!(
        fold_lease(&state, vera, &channel).await.err(),
        Some(StatusCode::FORBIDDEN)
    );
    let held = fold_lease(&state, alice, &channel).await.expect("lease");
    let held = held.lease.expect("granted");
    assert_eq!(
        (held.horizon, held.amendments, held.amendments_seq),
        (
            ambre_core::Seq::<ambre_core::Relay>::new(2),
            amendments,
            ambre_core::Seq::<ambre_core::Relay>::new(3)
        )
    );
    let second = fold_lease(&state, bob, &channel).await.expect("lease");
    assert!(second.lease.is_none(), "one writer at a time");
    assert!(second.retry_in > TimeSpan::<Ms>::new(0));
    forget_store(&state, &channel).await;
    set_seq(&state, amendments, 0).await;
}

/// `SRV-207`, `SRV-210`, `SRV-212`, `SRV-425`: a fold commit needs the live
/// lease and a snapshot of the segment at its horizon. Its reach passes the
/// last fold, and the amendments hold it.
/// The final snapshot stays. A dropped fold snapshot owes the fold again
/// at once.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_fold_commit_needs_the_lease_and_a_snapshot_of_the_horizon(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let (alice, bob, channel, amendments) = amended_channel(&state).await;
    let segment = channel.segment.document_id();
    let before = final_snapshot(&state, &channel).await;
    set_seq(&state, amendments, 3).await;
    let held = fold_lease(&state, alice, &channel).await.expect("lease");
    let held = held.lease.expect("granted");
    let short = snapshot(&state, segment, 1).await;
    let exact = snapshot(&state, segment, 2).await;
    for (who, lease_id, snapshot_id) in [
        (bob, Id::<Lease>::mint(), exact),
        (alice, held.lease_id, short),
    ] {
        assert_eq!(
            fold(&state, who, &channel, lease_id, snapshot_id, 3).await,
            StatusCode::CONFLICT
        );
    }
    assert_eq!(
        fold(&state, alice, &channel, held.lease_id, exact, 4).await,
        StatusCode::CONFLICT,
        "a reach past the deltas the amendments hold"
    );
    assert_eq!(
        fold(&state, alice, &channel, held.lease_id, exact, 3).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        fold(&state, alice, &channel, held.lease_id, exact, 3).await,
        StatusCode::NO_CONTENT,
        "a retry of the accepted commit"
    );
    assert_eq!(
        folded(&state, amendments).await,
        (Some(uuid_of_snap(exact)), Some(3))
    );
    assert_eq!(final_snapshot(&state, &channel).await, before);
    assert_eq!(
        fold_lease(&state, bob, &channel).await.err(),
        Some(StatusCode::CONFLICT),
        "the fold holds every delta"
    );
    set_seq(&state, amendments, 4).await;
    let waits = fold_lease(&state, bob, &channel).await.expect("lease");
    assert!(
        waits.retry_in > TimeSpan::<Ms>::new(6 * 24 * 3600 * 1000),
        "the delay restarts"
    );

    db::drop_pending_snapshot(&state.db, &segment, &exact)
        .await
        .expect("drop")
        .expect("pending");
    assert_eq!(folded(&state, amendments).await.0, None);
    let again = fold_lease(&state, bob, &channel).await.expect("lease");
    let again = again.lease.expect("owed at once");
    assert_eq!(
        again.amendments_seq,
        ambre_core::Seq::<ambre_core::Relay>::new(4)
    );
    forget_store(&state, &channel).await;
    set_seq(&state, amendments, 0).await;
}

/// `SRV-208`, `SRV-209`, `SRV-211`: a fold confirmed by a member other
/// than its author becomes the final snapshot, and the older snapshots
/// go. A delta past the fold keeps the amendments. A fold that holds them
/// all erases them.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_confirmed_fold_becomes_final_and_erases_the_amendments(pool: sqlx::PgPool) {
    let (state, _stub) = with_store(pool).await;
    let (alice, bob, channel, amendments) = amended_channel(&state).await;
    let segment = channel.segment.document_id();
    set_seq(&state, amendments, 3).await;
    let held = fold_lease(&state, alice, &channel).await.expect("lease");
    let held = held.lease.expect("granted");
    let first = snapshot(&state, segment, 2).await;
    assert_eq!(
        fold(&state, alice, &channel, held.lease_id, first, 3).await,
        StatusCode::NO_CONTENT
    );
    set_seq(&state, amendments, 4).await;
    assert_eq!(confirm(&state, bob, &channel, first).await, None);
    assert_eq!(
        final_snapshot(&state, &channel).await,
        Some(uuid_of_snap(first))
    );
    let kept: Vec<uuid::Uuid> =
        sqlx::query_scalar("SELECT id FROM snapshots WHERE document_id = $1")
            .bind(uuid_of_doc(segment))
            .fetch_all(&state.db)
            .await
            .expect("snapshots");
    assert_eq!(
        kept,
        [uuid_of_snap(first)],
        "the replaced final snapshot goes"
    );
    assert_eq!(
        db::channel_document_kind(&state.db, &amendments)
            .await
            .expect("query"),
        Some(ambre_core::ChannelDocumentKind::Amendments),
        "a delta past the fold keeps the amendments"
    );

    sqlx::query(
        "UPDATE channel_documents SET folded_at = now() - interval '8 days' \
         WHERE document_id = $1",
    )
    .bind(uuid_of_doc(amendments))
    .execute(&state.db)
    .await
    .expect("age");
    let held = fold_lease(&state, bob, &channel).await.expect("lease");
    let held = held.lease.expect("granted");
    assert_eq!(
        held.amendments_seq,
        ambre_core::Seq::<ambre_core::Relay>::new(4)
    );
    let second = snapshot(&state, segment, 2).await;
    assert_eq!(
        fold(&state, bob, &channel, held.lease_id, second, 4).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        confirm(&state, alice, &channel, second).await,
        Some(amendments)
    );
    assert_eq!(
        final_snapshot(&state, &channel).await,
        Some(uuid_of_snap(second))
    );
    assert_eq!(
        db::channel_document_kind(&state.db, &amendments)
            .await
            .expect("query"),
        None,
        "the amendments are erased"
    );
    forget_store(&state, &channel).await;
}

/// A viewer finalizes nothing, and the active segment takes no lease.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_lease_needs_a_writer_and_a_closing_segment(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let vera = user(&state, "vera@test.dev").await;
    let space = space(&state, alice, &[(vera, Role::Viewer)]).await;
    let channel = public_channel(&state, alice, space).await;
    grant(&state, channel.meta.document_id(), vera, Role::Viewer).await;
    assert_eq!(
        lease(&state, vera, &channel).await.err(),
        Some(StatusCode::FORBIDDEN)
    );
    assert_eq!(
        lease(&state, alice, &channel).await.err(),
        Some(StatusCode::CONFLICT),
        "the active segment is not closing"
    );
}

/// `SRV-417`: a removal and a role change on a segment of a channel are
/// refused, with no owed rotation left behind. The rows of `meta` decide
/// access to the segment, so the routes write on `meta` alone (audit
/// `W637`).
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_member_route_on_a_channel_document_other_than_meta_is_refused(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    let space = space(&state, alice, &[(carol, Role::Editor)]).await;
    let channel = private_channel(&state, alice, space).await;
    let meta = channel.meta.document_id();
    let segment = channel.segment.document_id();
    assert_eq!(
        invite(&state, alice, meta, "carol@test.dev", [2; 16]).await,
        StatusCode::OK
    );
    assert_eq!(
        status(
            crate::routes::share::revoke_from_document(
                State(state.clone()),
                session(carol),
                PathId::new((segment, carol)),
                None,
            )
            .await
        ),
        StatusCode::CONFLICT
    );
    assert_eq!(
        status(
            crate::routes::document_members::update_document_member_role(
                State(state.clone()),
                session(alice),
                PathId::new((segment, carol)),
                Json::new(crate::routes::document_members::UpdateMemberRoleRequest {
                    role: Role::Viewer,
                    entry: None,
                }),
            )
            .await
        ),
        StatusCode::CONFLICT
    );
    let owed: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM documents WHERE id = $1 AND rotation_owed)",
    )
    .bind(uuid_of_doc(segment))
    .fetch_one(&state.db)
    .await
    .unwrap_or(false);
    assert!(!owed, "the refused removal marked the segment owing");
    assert!(
        db::get_document_member(&state.db, &segment, &carol)
            .await
            .expect("query")
            .is_some(),
        "carol still reaches the segment through meta"
    );
}

/// `SRV-418`: no document of a channel is deleted alone, `meta` included.
/// The channel is deleted whole, through its own route (audit `W603`).
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_document_of_a_channel_is_not_deleted_alone(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let space = space(&state, alice, &[]).await;
    let channel = private_channel(&state, alice, space).await;
    for document in [channel.segment.document_id(), channel.meta.document_id()] {
        assert_eq!(
            status(
                crate::routes::documents::delete_document(
                    State(state.clone()),
                    session(alice),
                    PathId::new(document),
                )
                .await
            ),
            StatusCode::CONFLICT
        );
        assert!(
            db::get_document(&state.db, &document)
                .await
                .expect("query")
                .is_some(),
            "a refused delete removed the document"
        );
    }
}

/// `SRV-445`: Bob shares no space with Alice. The member list of her direct
/// message names him pending beside her, then accepted once he accepts.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_member_list_names_whom_a_direct_message_waits_for(pool: sqlx::PgPool) {
    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let req = direct_request(alice, &[bob]);
    let (channel, meta) = (req.channel_id, req.meta_id.document_id());
    open_direct(&state, alice, req).await.expect("create");
    let consent_of = async |who: Id<User>| {
        db::list_document_members(&state.db, &meta)
            .await
            .expect("rows")
            .into_iter()
            .find(|row| row.user_id == who)
            .map(|row| row.consent)
    };
    assert_eq!(consent_of(alice).await, Some(db::Consent::Accepted));
    assert_eq!(consent_of(bob).await, Some(db::Consent::Pending));
    assert_eq!(accept(&state, bob, channel).await, StatusCode::NO_CONTENT);
    assert_eq!(consent_of(bob).await, Some(db::Consent::Accepted));
}

/// `SRV-446`: requests Bob never asked for fill none of his
/// channels. With one channel left and fifty requests waiting, a stranger's
/// direct message still asks him, and his own next channel still lands.
/// Once his channels are full, an accept is refused and he stays asked.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn requests_fill_none_of_the_channels_of_an_account(pool: sqlx::PgPool) {
    let state = crate::test_helpers::test_app_state(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let carol = user(&state, "carol@test.dev").await;
    fill_channels(
        &state,
        bob,
        db::CHANNELS_PER_ACCOUNT.get() - 1,
        db::Consent::Accepted,
    )
    .await;
    fill_channels(&state, bob, 50, db::Consent::Pending).await;

    let asked = direct_request(alice, &[bob]);
    let asked_channel = asked.channel_id;
    let answer = open_direct(&state, alice, asked).await.expect("a request");
    assert_eq!(answer.created, Creation::Created);
    let own = open_direct(&state, bob, direct_request(bob, &[carol]))
        .await
        .expect("his own last channel");
    assert_eq!(own.created, Creation::Created);
    assert_eq!(
        accept(&state, bob, asked_channel).await,
        StatusCode::CONFLICT
    );
    assert!(
        requests_of(&state, bob)
            .await
            .iter()
            .any(|request| request.channel_id == asked_channel),
        "the request still waits"
    );
}

/// `SRV-447`: Bob, asked by Alice, reads the end of the log of the direct
/// message, which his removal extends, with the role of his row. Alice,
/// who holds no pending row there, is refused.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_member_asked_reads_the_head_a_decline_extends(pool: sqlx::PgPool) {
    let (state, _stub) = with_store(pool).await;
    let alice = user(&state, "alice@test.dev").await;
    let bob = user(&state, "bob@test.dev").await;
    let req = direct_request(alice, &[bob]);
    let (channel, meta) = (req.channel_id, req.meta_id.document_id());
    open_direct(&state, alice, req).await.expect("create");
    let head = |who| {
        crate::routes::channels::decline_direct_head(
            State(state.clone()),
            session(who),
            OpaquePathId::new(channel),
        )
    };
    let axum::Json(read) = head(bob).await.expect("the head");
    let log = db::membership_log(&state.db, &meta).await.expect("log");
    assert_eq!(read.meta_id.document_id(), meta);
    assert_eq!(read.length, ambre_protocol::place_after(log.len()));
    assert_eq!(read.last, log.last().cloned());
    assert_eq!(status(head(alice).await), StatusCode::FORBIDDEN);
}

/// The trash of the channels and of the spaces.
#[path = "trash_tests.rs"]
mod trash;
