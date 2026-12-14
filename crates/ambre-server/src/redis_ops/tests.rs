use super::*;

/// `SRV-255`: the sweep reads each primary that serves a slot, at the
/// address before the cluster bus port. A replica, a failed primary and a
/// primary with no slot hold nothing a sweep owes a read.
#[test]
fn the_primaries_are_the_masters_that_serve_a_slot() {
    let nodes = "\
a1 127.0.0.1:7001@17001 myself,master - 0 0 1 connected 0-5460
a2 127.0.0.1:7002@17002,node-2 master - 0 0 2 connected 5461-10922
a3 ::1:7003@17003 master - 0 0 3 connected 10923-16383
r1 127.0.0.1:7004@17004 slave a1 0 0 1 connected
f1 127.0.0.1:7005@17005 master,fail - 0 0 4 disconnected 100
e1 127.0.0.1:7006@17006 master - 0 0 5 connected
";
    let servers: Vec<String> = primary_servers(nodes)
        .iter()
        .map(|server| match server {
            rustis::client::ServerConfig::Standalone { host, port } => format!("{host} {port}"),
            _ => "other".to_owned(),
        })
        .collect();
    assert_eq!(servers, ["127.0.0.1 7001", "127.0.0.1 7002", "::1 7003"]);
    assert!(primary_servers("").is_empty());
}

#[test]
fn a_store_older_than_the_minimum_is_refused() {
    let info = |v: &str| format!("# Server\r\nredis_version:{v}\r\nredis_mode:standalone\r\n");
    assert_eq!(
        check_store_version(&info("7.4.0")).ok(),
        Some(StoreVersion { major: 7, minor: 4 })
    );
    assert_eq!(
        check_store_version(&info("8.2.1")).ok(),
        Some(StoreVersion { major: 8, minor: 2 })
    );
    assert!(matches!(
        check_store_version(&info("7.2.5")),
        Err(AppError::Redis(_))
    ));
    assert!(matches!(
        check_store_version(&info("6.10.0")),
        Err(AppError::Redis(_))
    ));
    assert!(matches!(
        check_store_version("# Server\r\nredis_mode:standalone\r\n"),
        Err(AppError::Redis(_))
    ));
    assert!(matches!(
        check_store_version(&info("unstable")),
        Err(AppError::Redis(_))
    ));
}

/// A presence sample: its bytes stand for an encrypted cursor.
pub(super) fn sample() -> ambre_core::Payload<ambre_protocol::messages::Ciphertext> {
    ambre_core::Payload::<ambre_protocol::messages::Ciphertext>::new(b"blob".to_vec())
}

#[test]
fn the_script_refusal_becomes_the_typed_conflict() {
    let err = clock_refusal(
        "ERR Error running script: CLOCK_MISMATCH:4",
        Seq::<DeltaAuthor>::new(7),
    );
    assert!(
        matches!(
            err,
            AppError::ClockMismatch {
                expected,
                got
            } if expected.get() == 5 && got.get() == 7
        ),
        "{err:?}"
    );
    let err = clock_refusal("connection reset by peer", Seq::<DeltaAuthor>::new(7));
    assert!(matches!(err, AppError::Redis(_)), "{err:?}");
}
