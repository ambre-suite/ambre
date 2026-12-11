use super::*;

#[test]
fn first_message_wins_and_latches() {
    assert_eq!(fatal_message(), None);
    signal_fatal("root cause");
    signal_fatal("later noise");
    assert_eq!(fatal_message().as_deref(), Some("root cause"));
}
