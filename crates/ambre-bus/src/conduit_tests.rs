use super::*;
use std::sync::mpsc;
use std::time::Duration;

/// Long enough for a parked thread to have parked, short enough that a
/// lost wake fails the test instead of hanging it.
const PATIENCE: Duration = Duration::from_secs(5);

#[test]
fn messages_arrive_in_order() {
    let (tx, rx) = local(Bounded::<ChannelSlots>::of::<4>());
    for n in 0..4 {
        tx.try_send(n).expect("room");
    }
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), vec![0, 1, 2, 3]);
    assert_eq!(rx.try_recv(), Err(TryRecvError::Empty));
}

#[test]
fn a_full_channel_hands_the_value_back() {
    let (tx, rx) = local(Bounded::<ChannelSlots>::of::<1>());
    tx.try_send(1).expect("room");
    assert_eq!(tx.try_send(2), Err(TrySendError::Full(2)));
    assert_eq!(rx.try_recv(), Ok(1));
}

/// The lowest capacity holds one value, and no capacity holds none: a
/// run-time zero is refused, as the `const` door refuses it at compile
/// time.
#[test]
fn the_lowest_capacity_holds_one_and_zero_is_refused() {
    let (tx, _rx) = local(Bounded::<ChannelSlots>::MIN);
    assert_eq!(tx.try_send(1), Ok(()));
    assert_eq!(tx.try_send(2), Err(TrySendError::Full(2)));
    assert_eq!(Bounded::<ChannelSlots>::of::<1>(), Bounded::MIN);
    assert_eq!(Bounded::<ChannelSlots>::new(0), None);
    assert_eq!(Bounded::<ChannelSlots>::new(1 << 16), Some(Bounded::MAX));
    assert_eq!(Bounded::<ChannelSlots>::new((1 << 16) + 1), None);
    assert_eq!(
        format!("{:?}", Bounded::<ChannelSlots>::of::<8>()),
        "ChannelCapacity(8)"
    );
}

#[test]
fn a_backlog_counts_full_channels_and_holds_at_the_top() {
    let capacity = Bounded::<ChannelSlots>::of::<1024>();
    assert_eq!(backlog(capacity, 4), Count::<Backlogged>::new(4096));
    assert_eq!(backlog(capacity, 1), Count::<Backlogged>::new(1024));
    assert_eq!(
        backlog(Bounded::<ChannelSlots>::MAX, u32::MAX),
        Count::<Backlogged>::new(u32::MAX)
    );
    assert_eq!(
        format!("{:?}", Count::<Backlogged>::new(3)),
        "BacklogLength(3)"
    );
}

/// A pair of marks whose low one does not sit below the high one would
/// hold its source for good, and is refused.
#[test]
fn a_low_mark_must_sit_below_the_high_one() {
    assert_eq!(
        Marks::new(Count::<Backlogged>::new(3), Count::<Backlogged>::new(3)),
        None
    );
    assert_eq!(
        Marks::new(Count::<Backlogged>::new(1), Count::<Backlogged>::new(3)),
        None
    );
    let marks = Marks::new(Count::<Backlogged>::new(3), Count::<Backlogged>::new(1))
        .expect("1 sits below 3");
    assert_eq!(
        (marks.high(), marks.low()),
        (Count::<Backlogged>::new(3), Count::<Backlogged>::new(1))
    );
}

/// `ARCH-024`: the last sender gone reads as a disconnection, once the
/// messages it queued are taken.
#[test]
fn the_last_sender_dropped_disconnects_after_its_messages() {
    let (tx, rx) = local(Bounded::<ChannelSlots>::of::<4>());
    let second = tx.clone();
    tx.try_send(1).expect("room");
    drop(tx);
    assert!(!rx.is_disconnected(), "a clone still holds the channel");
    drop(second);
    assert_eq!(rx.try_recv(), Ok(1));
    assert_eq!(rx.try_recv(), Err(TryRecvError::Disconnected));
}

#[test]
fn a_dropped_receiver_refuses_the_send() {
    let (tx, rx) = local(Bounded::<ChannelSlots>::of::<4>());
    drop(rx);
    assert!(tx.is_disconnected());
    assert_eq!(tx.try_send(1), Err(TrySendError::Disconnected(1)));
}

#[test]
fn a_second_thread_cannot_bind_a_bound_bell() {
    let bell = Doorbell::new();
    let _waiter = bell.bind().expect("first bind");
    let other = bell.clone();
    let bound = thread::spawn(move || other.bind().is_some())
        .join()
        .expect("joined");
    assert!(!bound);
}

/// A waiter that watches a deadline wakes for it when no channel rings.
#[test]
fn a_bounded_wait_returns_with_nothing_rung() {
    let bell = Doorbell::new();
    let waiter = bell.bind().expect("the test thread binds the bell");
    let started = std::time::Instant::now();
    waiter.wait_at_most(Duration::from_millis(20));
    assert!(started.elapsed() < PATIENCE, "the wait ends at its bound");
}

/// `BUS-025`: what a full channel refuses is held, then delivered in
/// arrival order once the receiver takes room. Nothing is dropped.
#[test]
fn a_backlog_holds_past_a_full_channel_and_keeps_the_order() {
    let (tx, rx) = local(Bounded::<ChannelSlots>::of::<2>());
    let mut backlog = Backlog::new(tx);
    for n in 0..5 {
        backlog.push(n);
    }
    assert_eq!(backlog.len().get(), 3, "two in the channel, three held");
    let mut read: Vec<_> = rx.try_iter().collect();
    backlog.flush();
    read.extend(rx.try_iter());
    backlog.flush();
    read.extend(rx.try_iter());
    assert_eq!(read, vec![0, 1, 2, 3, 4]);
    assert!(backlog.is_empty());
}

/// A value pushed while others are held waits behind them, even when the
/// channel has room by then.
#[test]
fn a_backlog_never_lets_a_new_value_overtake_a_held_one() {
    let (tx, rx) = local(Bounded::<ChannelSlots>::of::<1>());
    let mut backlog = Backlog::new(tx);
    backlog.push(1);
    backlog.push(2);
    assert_eq!(rx.try_recv(), Ok(1));
    backlog.push(3);
    assert_eq!(rx.try_recv(), Ok(2));
    backlog.flush();
    assert_eq!(rx.try_recv(), Ok(3));
}

/// A backlog asks its source to stop once at the high mark, and to start
/// again once at the low mark, never in between (`SYNC-059`).
#[test]
fn a_backlog_holds_its_source_at_the_high_mark_and_releases_it_at_the_low() {
    let (tx, rx) = local(Bounded::<ChannelSlots>::of::<1>());
    let mut backlog = Backlog::with_marks(
        tx,
        Marks::new(Count::<Backlogged>::new(3), Count::<Backlogged>::new(1))
            .expect("1 sits below 3"),
    );
    let mut asked = Vec::new();
    for n in 0..5 {
        backlog.push(n);
        asked.extend(backlog.pressure());
    }
    assert_eq!(backlog.len().get(), 4, "one in the channel, four held");
    assert_eq!(asked, vec![Pressure::Hold]);
    for _ in 0..3 {
        let _ = rx.try_recv();
        backlog.flush();
        asked.extend(backlog.pressure());
    }
    assert_eq!(backlog.len().get(), 1);
    assert_eq!(asked, vec![Pressure::Hold, Pressure::Release]);
    assert_eq!(backlog.pressure(), None, "one request per crossing");
}

#[test]
fn a_backlog_drops_what_a_gone_receiver_will_never_take() {
    let (tx, rx) = local(Bounded::<ChannelSlots>::of::<1>());
    let mut backlog = Backlog::new(tx);
    backlog.push(1);
    backlog.push(2);
    drop(rx);
    backlog.flush();
    assert!(backlog.is_empty());
}

/// Spawn a worker that binds `bell`, reports it is bound, then waits
/// until `rx` yields a message or disconnects, and hands back what it
/// read.
fn parked_reader(
    bell: Doorbell,
    rx: Receiver<u32>,
) -> (
    mpsc::Receiver<()>,
    mpsc::Receiver<Result<u32, TryRecvError>>,
) {
    let (bound_tx, bound_rx) = mpsc::channel();
    let (read_tx, read_rx) = mpsc::channel();
    thread::spawn(move || {
        let waiter = bell.bind().expect("bind");
        bound_tx.send(()).expect("report bound");
        let read = loop {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => waiter.wait(),
                other => break other,
            }
        };
        read_tx.send(read).expect("report read");
    });
    (bound_rx, read_rx)
}

/// `ARCH-022`: a push from another thread wakes the worker parked on
/// the channel's bell.
#[test]
fn a_send_wakes_the_parked_worker() {
    let bell = Doorbell::new();
    let (tx, rx) = to_worker(Bounded::<ChannelSlots>::of::<4>(), &bell);
    let (bound, read) = parked_reader(bell, rx);
    bound.recv_timeout(PATIENCE).expect("bound");
    thread::sleep(Duration::from_millis(20));
    tx.try_send(7).expect("room");
    assert_eq!(read.recv_timeout(PATIENCE), Ok(Ok(7)));
}

/// `ARCH-024`: the last sender dropped wakes the parked worker, which
/// reads the disconnection.
#[test]
fn the_last_sender_dropped_wakes_the_parked_worker() {
    let bell = Doorbell::new();
    let (tx, rx) = to_worker::<u32>(Bounded::<ChannelSlots>::of::<4>(), &bell);
    let (bound, read) = parked_reader(bell, rx);
    bound.recv_timeout(PATIENCE).expect("bound");
    thread::sleep(Duration::from_millis(20));
    drop(tx);
    assert_eq!(
        read.recv_timeout(PATIENCE),
        Ok(Err(TryRecvError::Disconnected))
    );
}

/// `ARCH-023`: a worker send on a full channel parks, and completes once
/// the main side takes a message. Nothing is dropped, and the order holds.
#[test]
fn a_full_send_resumes_when_the_receiver_takes_one() {
    let bell = Doorbell::new();
    let (tx, rx) = to_main(Bounded::<ChannelSlots>::of::<2>(), &bell);
    let (done_tx, done_rx) = mpsc::channel();
    thread::spawn(move || {
        let _waiter = bell.bind().expect("bind");
        let sent: Vec<_> = (0..5).map(|n| tx.send(n)).collect();
        done_tx.send(sent).expect("report");
    });
    let mut read = Vec::new();
    while read.len() < 5 {
        match rx.try_recv() {
            Ok(n) => read.push(n),
            Err(TryRecvError::Empty) => thread::sleep(Duration::from_millis(5)),
            Err(TryRecvError::Disconnected) => break,
        }
    }
    assert_eq!(read, vec![0, 1, 2, 3, 4]);
    let sent = done_rx.recv_timeout(PATIENCE).expect("the sender finished");
    assert!(sent.iter().all(Result::is_ok));
}

/// A receiver dropped while the worker is parked on a full channel wakes
/// it with the value it could not deliver.
#[test]
fn a_dropped_receiver_wakes_a_parked_sender() {
    let bell = Doorbell::new();
    let (tx, rx) = to_main(Bounded::<ChannelSlots>::of::<1>(), &bell);
    let (parked_tx, parked_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    thread::spawn(move || {
        let _waiter = bell.bind().expect("bind");
        tx.send(1).expect("room");
        parked_tx.send(()).expect("report");
        done_tx.send(tx.send(2)).expect("report");
    });
    parked_rx.recv_timeout(PATIENCE).expect("first send");
    thread::sleep(Duration::from_millis(20));
    drop(rx);
    assert_eq!(
        done_rx.recv_timeout(PATIENCE),
        Ok(Err(SendError::Disconnected(2)))
    );
}

/// A full send from a thread the bell does not know returns instead of
/// parking forever.
#[test]
fn a_full_send_off_the_bound_thread_hands_the_value_back() {
    let bell = Doorbell::new();
    let (tx, _rx) = to_main(Bounded::<ChannelSlots>::of::<1>(), &bell);
    tx.send(1).expect("room");
    assert_eq!(tx.send(2), Err(SendError::Unbound(2)));
}

/// Counts its wakes, so a test polls a future by hand, with no executor.
struct CountingWaker(std::sync::atomic::AtomicUsize);

impl std::task::Wake for CountingWaker {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn poll_once<F: std::future::Future>(
    future: std::pin::Pin<&mut F>,
    wakes: &Arc<CountingWaker>,
) -> Poll<F::Output> {
    let waker = std::task::Waker::from(Arc::clone(wakes));
    future.poll(&mut std::task::Context::from_waker(&waker))
}

#[test]
fn a_push_wakes_the_awaiting_task() {
    let (tx, rx) = unbounded();
    let wakes = Arc::new(CountingWaker(AtomicUsize::new(0)));
    let mut recv = std::pin::pin!(rx.recv());
    assert!(poll_once(recv.as_mut(), &wakes).is_pending());

    tx.send(7).expect("receiver alive");

    assert_eq!(wakes.0.load(Ordering::SeqCst), 1);
    assert_eq!(poll_once(recv.as_mut(), &wakes), Poll::Ready(Ok(7)));
}

#[test]
fn the_last_sender_dropped_ends_the_awaiting_task() {
    let (tx, rx) = unbounded::<u8>();
    let wakes = Arc::new(CountingWaker(AtomicUsize::new(0)));
    let mut recv = std::pin::pin!(rx.recv());
    assert!(poll_once(recv.as_mut(), &wakes).is_pending());

    drop(tx);

    assert_eq!(wakes.0.load(Ordering::SeqCst), 1);
    assert_eq!(
        poll_once(recv.as_mut(), &wakes),
        Poll::Ready(Err(RecvError))
    );
}

#[test]
fn an_unbounded_channel_never_fills() {
    let (tx, rx) = unbounded();
    for n in 0..10_000 {
        tx.send(n).expect("receiver alive");
    }
    assert!(rx.try_iter().eq(0..10_000));
    drop(rx);
    assert_eq!(tx.send(1), Err(Disconnected(1)));
}

/// A message with no `Debug`: a derived form on an error would not compile here.
struct Silent;

#[test]
fn a_refused_send_names_its_reason_and_never_its_message() {
    assert_eq!(format!("{:?}", TrySendError::Full(Silent)), "Full");
    assert_eq!(
        format!("{:?}", TrySendError::Disconnected(Silent)),
        "Disconnected"
    );
    assert_eq!(
        format!("{:?}", SendError::Disconnected(Silent)),
        "Disconnected"
    );
    assert_eq!(format!("{:?}", SendError::Unbound(Silent)), "Unbound");
    assert_eq!(format!("{:?}", Disconnected::new(Silent)), "Disconnected");
}
