use super::*;

fn at(ms: f64) -> Option<Instant<PageLoad>> {
    Some(Instant::<PageLoad>::new(ms))
}

fn delta(byte: u8) -> Payload<DeltaBytes> {
    Payload::<DeltaBytes>::new(vec![byte])
}

/// One key typed at each instant of `keys`, in milliseconds, with the
/// thread waking at each due instant as the run loop does. Returns each
/// send: its instant, and the instants of the keys it carries.
fn typed(keys: &[f64]) -> Vec<(f64, Vec<f64>)> {
    let mut window = SendWindow::default();
    let mut sends = Vec::new();
    let mut waiting: Vec<f64> = Vec::new();
    let mut keys = keys.iter().copied().peekable();
    loop {
        let due = window.due().map(Instant::get);
        let next_key = keys.peek().copied();
        let (now, sent) = match (next_key, due) {
            (Some(key), Some(due)) if due <= key => (due, window.release(at(due))),
            (Some(key), _) => {
                keys.next();
                waiting.push(key);
                (key, window.offer(at(key), vec![delta(0)]))
            }
            (None, Some(due)) => (due, window.release(at(due))),
            (None, None) => return sends,
        };
        if !sent.is_empty() {
            sends.push((now, std::mem::take(&mut waiting)));
        }
    }
}

/// The longest wait of any key between its pass and its send.
fn longest_wait(sends: &[(f64, Vec<f64>)]) -> f64 {
    sends
        .iter()
        .flat_map(|(sent, keys)| keys.iter().map(move |key| sent - key))
        .fold(0.0, f64::max)
}

/// `SYNC-193`: a key typed with no window open leaves in its own pass.
#[test]
fn a_lone_key_leaves_at_once() {
    let sends = typed(&[0.0]);
    assert_eq!(sends, vec![(0.0, vec![0.0])]);
    let sends = typed(&[0.0, 500.0]);
    assert_eq!(sends, vec![(0.0, vec![0.0]), (500.0, vec![500.0])]);
}

/// `SYNC-192`: a burst of keys faster than the window leaves as one delta
/// per window, and the first key of the burst leaves at once. Forty keys at
/// one per 5 ms, key repeat or a fast typist, cost nine deltas, not forty.
#[test]
fn a_burst_leaves_once_per_window() {
    let keys: Vec<f64> = (0..40).map(|i| f64::from(i) * 5.0).collect();
    let sends = typed(&keys);
    assert_eq!(sends.len(), 9, "{sends:?}");
    assert_eq!(sends[0], (0.0, vec![0.0]), "the first key left alone");
    assert_eq!(
        sends.iter().map(|(_, keys)| keys.len()).sum::<usize>(),
        40,
        "every key left"
    );
    for pair in sends.windows(2) {
        assert!(
            pair[1].0 - pair[0].0 >= 25.0,
            "two sends inside one window: {pair:?}"
        );
    }
}

/// `SYNC-192`: at five keys a second the keys are farther apart than the
/// window, so each leaves alone and none waits. The window caps a rate, and
/// a slow typist never meets the cap.
#[test]
fn keys_farther_apart_than_the_window_leave_one_by_one() {
    let keys: Vec<f64> = (0..10).map(|i| f64::from(i) * 200.0).collect();
    let sends = typed(&keys);
    assert_eq!(sends.len(), 10);
    assert!(longest_wait(&sends) == 0.0, "{sends:?}");
}

/// `SYNC-193`: no key waits past the window, whatever the rhythm. Every
/// spacing from 1 ms to 60 ms, with jitter, keeps the longest wait at or
/// under 25 ms.
#[test]
fn no_key_waits_past_the_window() {
    for spacing in 1..=60_u32 {
        let mut keys: Vec<f64> = (0..50_u32)
            .map(|i| f64::from(i * spacing) + f64::from((i * 7) % 3))
            .collect();
        keys.sort_by(f64::total_cmp);
        let sends = typed(&keys);
        let wait = longest_wait(&sends);
        assert!(wait <= 25.0, "spacing {spacing} ms waits {wait} ms");
        assert_eq!(sends.iter().map(|(_, keys)| keys.len()).sum::<usize>(), 50);
    }
}

/// `SYNC-195`: a flush hands back every delta held, inside the window too.
#[test]
fn a_flush_takes_every_held_delta() {
    let mut window = SendWindow::default();
    assert_eq!(window.offer(at(0.0), vec![delta(1)]).len(), 1);
    assert!(window.offer(at(3.0), vec![delta(2), delta(3)]).is_empty());
    assert_eq!(window.due(), at(25.0));
    let flushed = window.flush();
    assert_eq!(flushed, vec![delta(2), delta(3)]);
    assert_eq!(window.due(), None, "nothing waits after a flush");
}

/// With no clock, nothing would end a window, so no delta waits.
#[test]
fn with_no_clock_no_delta_waits() {
    let mut window = SendWindow::default();
    assert_eq!(window.offer(None, vec![delta(1)]).len(), 1);
    assert_eq!(window.offer(None, vec![delta(2)]).len(), 1);
    assert_eq!(window.due(), None);
}

/// The deltas a Loro document of one peer writes, one per insert, each
/// exported past the one before it as an engine does.
fn typed_doc(peer: u64, keys: usize) -> (loro::LoroDoc, Vec<Payload<DeltaBytes>>) {
    let doc = loro::LoroDoc::new();
    doc.set_peer_id(peer).expect("a peer id");
    let text = doc.get_text("body");
    let mut deltas = Vec::new();
    for i in 0..keys {
        let before = doc.oplog_vv();
        text.insert(i, "a").expect("an insert");
        doc.commit();
        let bytes = doc
            .export(loro::ExportMode::updates(&before))
            .expect("an export");
        deltas.push(Payload::<DeltaBytes>::new(bytes));
    }
    (doc, deltas)
}

/// `SYNC-194`: the deltas of one window leave as one delta, and a peer
/// that imports it holds every key.
#[test]
fn the_deltas_of_a_window_merge_into_one() {
    let (doc, deltas) = typed_doc(7, 5);
    let merged = merge(&doc, deltas);
    assert_eq!(merged.len(), 1, "one delta leaves");
    let reader = loro::LoroDoc::new();
    reader
        .import(merged[0].as_bytes())
        .expect("the merged delta imports");
    assert_eq!(reader.get_text("body").to_string(), "aaaaa");
}

/// `SYNC-194`: a run with a gap leaves apart and in order.
#[test]
fn deltas_that_are_no_single_run_leave_apart() {
    let (doc, mut deltas) = typed_doc(7, 3);
    deltas.remove(1);
    assert_eq!(merge(&doc, deltas.clone()), deltas, "a gap merges nothing");
}

/// `AUTHOR-057`: a delta that holds an operation of another session leaves
/// with the operations of this one alone, and one that holds nothing else
/// stays.
#[test]
fn no_operation_of_another_session_leaves() {
    let (theirs, their_deltas) = typed_doc(8, 2);
    let (doc, _) = typed_doc(7, 3);
    doc.import(their_deltas[0].as_bytes()).expect("theirs");
    doc.import(their_deltas[1].as_bytes()).expect("theirs");
    let whole = doc.export(loro::ExportMode::all_updates()).expect("all");
    let sent = merge(&doc, vec![Payload::new(whole)]);
    assert_eq!(sent.len(), 1);
    assert!(crate::authored_by(&sent[0], ambre_core::PeerId::new(7)));
    theirs
        .import(sent[0].as_bytes())
        .expect("a member takes it");
    assert_eq!(theirs.get_text("body").to_string().len(), 5);
    assert!(merge(&doc, their_deltas).is_empty(), "theirs alone");
}

/// `SYNC-425`: a paste or an import past the largest delta of the relay leaves
/// in several. A reader that takes them holds the whole of it.
#[test]
fn a_delta_past_the_goal_leaves_in_several() {
    let doc = loro::LoroDoc::new();
    doc.set_peer_id(7).expect("a peer");
    let mut noise: u64 = 1;
    let mut text = String::new();
    while text.len() < 5 * 1024 * 1024 {
        // Text no compression shrinks under the goal.
        noise = noise
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        text.push_str(&format!("{noise:x}"));
    }
    doc.get_text("body").insert(0, &text).expect("one paste");
    doc.commit();
    let whole = doc.export(loro::ExportMode::all_updates()).expect("all");
    let whole = Payload::<DeltaBytes>::new(whole);
    assert!(whole.len() > DELTA_GOAL);

    let sent = merge(&doc, vec![whole]);
    assert!(sent.len() > 1);
    let reader = loro::LoroDoc::new();
    for delta in &sent {
        assert!(delta.len() <= DELTA_GOAL, "{:?}", delta.len());
        reader.import(delta.as_bytes()).expect("it imports");
    }
    assert_eq!(reader.get_text("body").to_string(), text);
}
