use super::*;
use crate::http::scripted::{Scripted, session};

/// The root the calls under test reach.
fn root() -> http::Url<http::ApiRoot> {
    http::Url::<http::ApiRoot>::of(
        http::UrlScheme::Https,
        &http::Url::<http::RelayHost>::new("relay.test".to_owned()),
    )
}

const LINK: &str = "https://store.test/avatars/u/a?sig=x";

/// `PROFILE-012`: a picture asks a link for its own size. It goes through the
/// link as it is, and the confirmation names the id the link named. Nothing
/// seals it, and no digest rides with it.
#[tokio::test]
async fn setting_a_picture_asks_a_link_puts_the_bytes_and_confirms_its_id() {
    let minted = Id::<Avatar>::mint();
    let transport = Scripted::new([
        Ok((
            200,
            serde_json::json!({ "upload_url": LINK, "avatar": minted.to_string() }),
        )),
        Ok((200, serde_json::Value::Null)),
        Ok((200, serde_json::json!({ "avatar": minted.to_string() }))),
    ]);
    let picture = ambre_core::Payload::<ambre_core::AvatarJpeg>::new(vec![0xff, 0xd8, 7, 7]);
    let set = set_avatar_via(&transport, &root(), &session("a", "r"), picture.clone()).await;
    assert_eq!(set, Ok(minted));
    assert_eq!(
        transport.calls(),
        vec![
            (
                http::Method::Post,
                "https://relay.test/api/profile/avatar/upload-url".to_owned()
            ),
            (http::Method::Put, LINK.to_owned()),
            (
                http::Method::Post,
                "https://relay.test/api/profile/avatar".to_owned()
            ),
        ]
    );
    let sent = transport.sent.borrow();
    let body = |i: usize| sent[i].body.as_ref().map(|(_, b)| b.as_bytes().to_vec());
    assert_eq!(body(0), Some(br#"{"size_bytes":4}"#.to_vec()));
    assert_eq!(body(1), Some(picture.as_bytes().to_vec()));
    assert!(sent[1].bearer.is_none(), "a link carries no token");
    assert!(sent[1].checksum.is_none());
    let confirm = format!(r#"{{"avatar":"{minted}"}}"#);
    assert_eq!(body(2), Some(confirm.into_bytes()));
}

/// A size the relay refuses draws no put and no confirmation.
#[tokio::test]
async fn a_refused_picture_puts_nothing_and_confirms_nothing() {
    let transport = Scripted::new([Ok((
        413,
        serde_json::json!({ "error": "PAYLOAD_TOO_LARGE" }),
    ))]);
    let picture = ambre_core::Payload::<ambre_core::AvatarJpeg>::new(vec![1; 9]);
    let set = set_avatar_via(&transport, &root(), &session("a", "r"), picture).await;
    assert!(set.is_err());
    assert_eq!(transport.calls().len(), 1);
}

/// `PROFILE-006`: a removal is one `DELETE` of the picture of the caller.
#[tokio::test]
async fn a_removal_deletes_the_picture_of_the_caller() {
    let transport = Scripted::new([Ok((200, serde_json::json!({})))]);
    assert_eq!(
        remove_avatar_via(&transport, &root(), &session("a", "r")).await,
        Ok(())
    );
    assert_eq!(
        transport.calls(),
        vec![(
            http::Method::Delete,
            "https://relay.test/api/profile/avatar".to_owned()
        )]
    );
}

/// A user the relay serves no picture of reads as `None`, and
/// no download leaves. A served one carries its id and the bytes of its link.
#[tokio::test]
async fn a_fetch_reads_the_served_picture_or_none() {
    let (user, avatar) = (Id::<User>::mint(), Id::<Avatar>::mint());
    let transport = Scripted::new([
        Ok((404, serde_json::json!({ "error": "NOT_FOUND" }))),
        Ok((
            200,
            serde_json::json!({ "avatar": avatar.to_string(), "download_url": LINK }),
        )),
        Ok((200, serde_json::json!("jpeg"))),
    ]);
    let auth = session("a", "r");
    let hidden = fetch_avatar_via(&transport, &root(), &auth, user).await;
    assert!(matches!(hidden, Ok(None)));
    let served = fetch_avatar_via(&transport, &root(), &auth, user)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(served.avatar, avatar);
    assert_eq!(served.bytes.as_bytes(), br#""jpeg""#);
    let read = format!("https://relay.test/api/users/{user}/avatar");
    assert_eq!(
        transport.calls(),
        vec![
            (http::Method::Get, read.clone()),
            (http::Method::Get, read),
            (http::Method::Get, LINK.to_owned()),
        ]
    );
    assert_eq!(
        transport.sent.borrow()[2].ceiling,
        ambre_protocol::AVATAR_CAP
    );
}

/// Each avatar request answers its caller under its own id. One that held
/// answers its event, and one that did not answers its failure.
#[test]
fn an_avatar_request_answers_its_caller_either_way() {
    let (sink, rx) = LogicSink::channel();
    let (held, failed) = (Seq::nth(1), Seq::nth(2));
    let set = Ok(RestEvent::AvatarSet { avatar: None });
    answer_avatar(&sink, held, ApiRequest::SetAvatar, set);
    let refused = Err(HttpError::Local(
        ambre_core::LocalFailure::PictureUnreadable,
    ));
    answer_avatar(&sink, failed, ApiRequest::SetAvatar, refused);
    let heard: Vec<_> = rx.try_iter().collect();
    assert!(
        matches!(
            heard.as_slice(),
            [
                LogicEvent::Rest { id: Some(first), evt: RestEvent::AvatarSet { avatar: None } },
                LogicEvent::ApiError { id: Some(second), request: ApiRequest::SetAvatar, .. },
            ] if *first == held && *second == failed
        ),
        "{heard:?}"
    );
}
