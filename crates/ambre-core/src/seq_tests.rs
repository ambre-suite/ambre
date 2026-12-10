use super::{Deltas, Issuer, Relay, Seq, SeqKind, SharedIssuer, Wire};
use crate::count::Count;
use crate::span::StoredAsI64;

/// An open test family.
enum Tick {}
impl SeqKind for Tick {
    type IssueRight = ();
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Tick");
}
impl Wire for Tick {}

/// A sealed test family: only this module builds its right.
enum Ticket {}
#[derive(Clone, Copy)]
struct TicketRight(());
impl SeqKind for Ticket {
    type IssueRight = TicketRight;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Ticket");
}

fn seq(n: u64) -> Seq<Relay> {
    Seq::<Relay>::new(n)
}

fn deltas(n: u64) -> Count<Deltas> {
    Count::<Deltas>::new(n)
}

#[test]
fn a_counter_only_grows_and_saturates() {
    let first = Seq::<Tick>::ZERO.next();
    assert!(first > Seq::ZERO);
    assert!(first.next() > first);
    assert_eq!(Seq::<Tick>::default(), Seq::ZERO);
    assert_eq!(Seq::<Tick>::nth(2), first.next());
    let last = Seq::<Tick>::nth(u64::MAX);
    assert_eq!(last.next(), last);
}

#[test]
fn an_issuer_hands_out_each_number_once_and_never_zero() {
    let mut issuer = Issuer::<Ticket>::new(TicketRight(()));
    assert_eq!(issuer.latest(), Seq::ZERO);
    let (one, two) = (issuer.issue(), issuer.issue());
    assert!(Seq::ZERO < one && one < two);
    assert_eq!(issuer.latest(), two);
    assert_eq!(issuer.issue(), Seq::nth(3));
}

#[test]
fn a_shared_issuer_counts_like_an_issuer() {
    static SHARED: SharedIssuer<Tick> = SharedIssuer::new(());
    let one = SHARED.issue();
    assert_eq!(one, Seq::nth(1));
    assert_eq!(SHARED.issue(), one.next());
}

#[test]
fn debug_prints_the_family_name() {
    assert_eq!(format!("{:?}", Seq::<Ticket>::nth(3)), "Ticket(3)");
    assert_eq!(format!("{:?}", seq(3)), "Seq(3)");
    assert_eq!(seq(3).to_string(), "3");
}

#[test]
fn a_wire_family_round_trips_as_its_bare_number() {
    let tick = Seq::<Tick>::nth(300);
    let json = serde_json::to_string(&tick).expect("serialize");
    assert_eq!(json, "300");
    assert_eq!(serde_json::from_str::<Seq<Tick>>(&json).ok(), Some(tick));
    let bytes = postcard::to_allocvec(&tick).expect("serialize");
    assert_eq!(bytes, postcard::to_allocvec(&300_u64).expect("serialize"));
    assert_eq!(postcard::from_bytes::<Seq<Tick>>(&bytes).ok(), Some(tick));
    assert_eq!(Seq::<Tick>::new(tick.get()), tick);
}

/// The history past a horizon counts the deltas after it, and a horizon
/// ahead of the number reads as no history rather than wrapping.
#[test]
fn the_deltas_since_a_number_saturate_at_zero() {
    assert_eq!(seq(532).since(seq(32)), deltas(500));
    assert_eq!(seq(7).since(seq(7)), deltas(0));
    assert_eq!(seq(3).since(seq(9)), deltas(0));
}

#[test]
fn the_number_before_the_start_is_the_start() {
    assert_eq!(seq(5).before(), seq(4));
    assert_eq!(Seq::<Relay>::ZERO.before(), Seq::<Relay>::ZERO);
    assert_eq!(seq(5).next(), seq(6));
}

#[test]
fn a_signed_column_round_trips_and_refuses_a_negative() {
    assert_eq!(Seq::<Relay>::try_from(9_i64), Ok(seq(9)));
    assert!(Seq::<Relay>::try_from(-1_i64).is_err());
    assert_eq!(seq(9).to_i64_saturating(), 9);
    assert_eq!(seq(u64::MAX).to_i64_saturating(), i64::MAX);
}

/// A delta count reads a `COUNT` back: a negative one, which no `COUNT`
/// returns, reads as zero, and a count past `i64::MAX` saturates.
#[test]
fn a_delta_count_round_trips_through_a_signed_column() {
    assert_eq!(Count::<Deltas>::from_i64(12), deltas(12));
    assert_eq!(Count::<Deltas>::from_i64(-3), deltas(0));
    assert_eq!(deltas(u64::MAX).to_i64_saturating(), i64::MAX);
    assert_eq!(format!("{:?}", deltas(2)), "DeltaCount(2)");
}

/// The hand-written `Seq` the generic replaced, as it derived its serde.
#[derive(serde::Serialize)]
#[serde(transparent)]
struct OldSeq(u64);

/// The hand-written `Clock` and `Counter` derived their serde without
/// `transparent`: serde wrote them as a newtype struct.
#[derive(serde::Serialize, serde::Deserialize)]
struct OldClock(u64);

/// Postcard and JSON write a newtype struct as its inside. So the bare
/// number the generic writes is the bytes each hand-written type wrote,
/// and each reads the other's bytes back.
#[test]
fn a_number_writes_the_bytes_of_the_type_it_replaced() {
    for n in [0, 1, 300, u64::MAX] {
        let new = Seq::<Tick>::new(n);
        let bytes = postcard::to_allocvec(&new).expect("a number encodes");
        assert_eq!(bytes, postcard::to_allocvec(&OldClock(n)).expect("encodes"));
        assert_eq!(bytes, postcard::to_allocvec(&OldSeq(n)).expect("encodes"));
        let back: Seq<Tick> = postcard::from_bytes(&bytes).expect("decodes");
        assert_eq!(back, new);
        let old: OldClock = postcard::from_bytes(&bytes).expect("decodes");
        assert_eq!(old.0, n);
        let json = serde_json::to_string(&new).expect("a number encodes");
        assert_eq!(json, serde_json::to_string(&OldClock(n)).expect("encodes"));
        assert_eq!(json, serde_json::to_string(&OldSeq(n)).expect("encodes"));
        let back: Seq<Tick> = serde_json::from_str(&json).expect("decodes");
        assert_eq!(back, new);
        let old: OldClock = serde_json::from_str(&json).expect("decodes");
        assert_eq!(old.0, n);
    }
}
