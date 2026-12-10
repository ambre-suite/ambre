use super::*;

/// A request refused for a key setup still owed reaches Logic as a setup
/// to complete, whichever error variant its handler raised it under
/// (`SYNC-134`). The refusal is read from its value: a text that ends
/// with the code, or a bare 403, passes through unchanged.
#[test]
fn a_request_refused_for_a_setup_owed_reaches_logic_as_a_setup() {
    let (sink, rx) = LogicSink::channel();
    let url = "https://relay.example/api/documents";
    let refused = http::HttpError::refused(
        http::Method::Get,
        &crate::http::Target::relay(url),
        ambre_core::HttpStatus::new(403),
        Some(ambre_core::RefusalCode::SetupRequired),
    );
    let _ = sink.send(LogicEvent::ApiError {
        id: None,
        request: ApiRequest::ListDocuments,
        failure: refused.failure(),
    });
    let _ = sink.send(auth_failed(refused.clone()));
    let _ = sink.send(LogicEvent::ApiError {
        id: None,
        request: ApiRequest::ListDocuments,
        failure: ApiFailure::NoAnswer,
    });
    let bare = http::HttpError::refused(
        http::Method::Get,
        &crate::http::Target::relay(url),
        ambre_core::HttpStatus::new(403),
        None,
    );
    let _ = sink.send(LogicEvent::ApiError {
        id: None,
        request: ApiRequest::ListDocuments,
        failure: bare.failure(),
    });
    let told: Vec<LogicEvent> = rx.try_iter().collect();
    assert!(matches!(told[0], LogicEvent::SetupRequired));
    assert!(matches!(told[1], LogicEvent::SetupRequired));
    assert!(matches!(
        told[2],
        LogicEvent::ApiError {
            failure: ApiFailure::NoAnswer,
            ..
        }
    ));
    assert!(matches!(
        told[3],
        LogicEvent::ApiError {
            failure: ApiFailure::Relay {
                status,
                code: None
            },
            ..
        } if status.get() == 403
    ));
}

/// Holds `SYNC-152`: an answer naming a word this build does not know
/// reaches Logic as an update to install, under either error variant.
/// Any other parse error passes through unchanged.
#[test]
fn an_answer_with_an_unknown_word_reaches_logic_as_an_update() {
    let (sink, rx) = LogicSink::channel();
    use ambre_core::UnreadableCause;
    let unreadable = |cause| http::HttpError::Unreadable {
        method: http::Method::Get,
        url: crate::http::Target::relay("https://relay.example/api/documents/d/members").shown(),
        reason: "unknown variant `auditor`".into(),
        cause,
    };
    let unknown = unreadable(UnreadableCause::UnknownWord);
    let _ = sink.send(LogicEvent::ApiError {
        id: None,
        request: ApiRequest::ListDocumentMembers,
        failure: unknown.failure(),
    });
    let _ = sink.send(auth_failed(unknown));
    let other = unreadable(UnreadableCause::Malformed);
    let _ = sink.send(LogicEvent::ApiError {
        id: None,
        request: ApiRequest::ListDocumentMembers,
        failure: other.failure(),
    });
    let told: Vec<LogicEvent> = rx.try_iter().collect();
    assert!(matches!(told[0], LogicEvent::UpdateRequired));
    assert!(matches!(told[1], LogicEvent::UpdateRequired));
    assert!(matches!(
        told[2],
        LogicEvent::ApiError {
            failure: ApiFailure::Unreadable {
                cause: UnreadableCause::Malformed
            },
            ..
        }
    ));
}
