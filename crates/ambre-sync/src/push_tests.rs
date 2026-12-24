use super::*;

use crate::http::scripted::{Scripted, session};
use crate::sink::LogicSink;
use ambre_bus::LogicEvent;
use ambre_protocol::ws::decode_client_msg;

fn state_with_socket() -> (
    SyncState,
    ambre_bus::conduit::Receiver<ambre_core::Payload<ambre_protocol::WireFrame>>,
    ambre_bus::conduit::Receiver<LogicEvent>,
) {
    let (sink, logic) = LogicSink::channel();
    let mut state = SyncState::new(
        sink,
        crate::http::Url::<crate::RelayHost>::new(String::new()),
    );
    let (tx, wire) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(tx);
    (state, wire, logic)
}

fn frames(
    wire: &ambre_bus::conduit::Receiver<ambre_core::Payload<ambre_protocol::WireFrame>>,
) -> Vec<WsClientMsg> {
    wire.try_iter()
        .map(|bytes| decode_client_msg(&bytes).expect("decode"))
        .collect()
}

/// `PUSH-022`: a device the relay stored is named on the open socket at
/// once, and again on each socket after its token. A refused device is
/// named on none.
#[test]
fn a_stored_device_is_named_on_the_socket_and_a_refused_one_is_not() {
    let (mut state, wire, logic) = state_with_socket();
    let request = Seq::<Request>::new(1);
    state.push_answered(request, PushAnswer::Subscribed(None));
    assert!(frames(&wire).is_empty());
    assert!(state.push_device.is_none());

    let device = Id::<PushSubscription>::from_bytes([9; 16]);
    state.push_answered(request, PushAnswer::Subscribed(Some(device)));
    let sent = frames(&wire);
    assert!(
        matches!(sent.as_slice(), [WsClientMsg::PushDevice { subscription }] if *subscription == device),
        "{sent:?}"
    );
    state.name_push_device();
    assert_eq!(frames(&wire).len(), 1, "a reopened socket names it again");

    let answers: Vec<_> = logic.try_iter().collect();
    let outcomes: Vec<_> = answers
        .iter()
        .filter_map(|event| match event {
            LogicEvent::Rest {
                evt: RestEvent::PushSubscribed { outcome },
                ..
            } => Some(*outcome),
            _ => None,
        })
        .collect();
    assert_eq!(outcomes, [PushOutcome::Refused, PushOutcome::Stored]);
}

/// `PUSH-023`, `PUSH-024`: the removal at a sign-out deletes the
/// subscription of this device and no other.
#[tokio::test]
async fn a_sign_out_removes_this_device_alone() {
    let transport = Scripted::new([Ok((204, serde_json::Value::Null))]);
    let auth = session("access", "refresh");
    let base = http::Url::<http::ApiRoot>::of(auth.url_scheme, &auth.api_base);
    let device = Id::<PushSubscription>::from_bytes([9; 16]);
    unsubscribe_device(&transport, &base, device, &auth).await;
    assert_eq!(
        transport.calls(),
        [(
            http::Method::Delete,
            format!("https://relay.test/api/push/subscriptions/{device}")
        )]
    );
}

/// With no relay each push request of the page is answered at once: no key,
/// no device and no level. The page waits on none of them.
#[test]
fn with_no_relay_each_push_request_is_answered_as_refused() {
    let (state, _wire, logic) = state_with_socket();
    let channel = Id::<Channel>::mint();
    state.handle_push_key(Seq::<Request>::new(1));
    state.handle_subscribe_push(Seq::<Request>::new(2), Opaque::new(String::new()));
    state.handle_set_push_level(Seq::<Request>::new(3), channel, NotifyLevel::All);
    let told: Vec<LogicEvent> = logic.try_iter().collect();
    assert!(
        matches!(
            told.as_slice(),
            [
                LogicEvent::Rest { id: Some(key), evt: RestEvent::PushKey { key: None } },
                LogicEvent::Rest {
                    id: Some(device),
                    evt: RestEvent::PushSubscribed { outcome: PushOutcome::Refused },
                },
                LogicEvent::Rest {
                    id: Some(level),
                    evt: RestEvent::PushLevelSet { channel_id, outcome: PushOutcome::Refused },
                },
            ] if [key.get(), device.get(), level.get()] == [1, 2, 3] && *channel_id == channel
        ),
        "{told:?}"
    );
}
