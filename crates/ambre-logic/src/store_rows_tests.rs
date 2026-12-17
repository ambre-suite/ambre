use ambre_core::id::User;

use super::*;
use crate::store_ledger::StoreLedger;

fn tag(byte: u8) -> FixedBytes<RowTag> {
    FixedBytes::from_array([byte; 16])
}

/// `RESID-036`: a record carries its identifier in its plaintext, so a boot
/// reads each document back from a row whose key names none. A plaintext of
/// another shape names nothing.
#[test]
fn a_record_names_its_document_in_its_plaintext() {
    let doc = Id::<Document>::from_bytes([0x11; 16]);
    let mut ledger = StoreLedger::default();
    ledger.observe(doc, &crate::SealedWrite::Shown);
    let meta = ledger.meta(doc).expect("held");
    assert_eq!(read_ledger_row(&ledger_row(doc, &meta)), Some((doc, meta)));

    let pin = FixedBytes::<InviterPin>::from_array([0xA1; 32]);
    assert_eq!(read_inviter_row(&inviter_row(doc, &pin)), Some((doc, pin)));

    let kept = ambre_bus::KeptLog {
        anchor: FixedBytes::from_array([0xA1; 32]),
        head: ambre_bus::LogHead {
            position: ambre_core::Seq::new(5),
            previous: None,
        },
        key: FixedBytes::from_array([0xA3; 16]),
        links: Vec::new(),
        writers: Vec::new(),
    };
    let row = kept_log_row(doc, &kept).expect("a log encodes");
    assert_eq!(read_kept_log_row(&row), Some((doc, kept)));

    assert_eq!(read_settings_row(&settings_row(doc)), Some(doc));

    let short = Confidential::<Plaintext>::new(vec![0x11; 15]);
    assert_eq!(read_ledger_row(&short), None);
    assert_eq!(read_inviter_row(&short), None);
    assert_eq!(read_settings_row(&short), None);
}

/// `CHROME-141`: a pin reads back only as the two keys, the
/// exchange key first. The exchange key alone and a longer row are no pin.
#[test]
fn a_pin_reads_back_only_as_both_keys() {
    let keys = RecipientKeys {
        exchange: FixedBytes::from_array([0x5A; 32]),
        signing: FixedBytes::from_array([0xDA; 32]),
    };
    assert_eq!(read_pin_row(&pin_row(&keys)), Some(keys));
    let alone = Confidential::<Plaintext>::new(keys.exchange.as_slice().to_vec());
    assert_eq!(read_pin_row(&alone), None, "the exchange key alone");
    let longer = pin_row(&keys).with_plaintext(|row| [row, &[0]].concat());
    assert_eq!(
        read_pin_row(&Confidential::<Plaintext>::new(longer)),
        None,
        "a longer row"
    );
}

/// A draft row keeps the shelf's key and the draft whole, so a boot reads
/// the key back from a row keyed by its tag.
#[test]
fn a_draft_row_keeps_its_key_and_its_draft() {
    let key = DraftKey::new(format!("{}/{}", Id::<User>::mint(), Id::<User>::mint()));
    let draft = Confidential::<Plaintext>::new(b"{\"text\":\"hi\"}".to_vec());
    let (back, text) = read_draft_row(&draft_row(&key, &draft)).expect("a draft row");
    assert_eq!(back, key);
    assert_eq!(text.into_plaintext(), b"{\"text\":\"hi\"}");
    let cut = Confidential::<Plaintext>::new(vec![200, 0, 0, 0, b'k']);
    assert_eq!(read_draft_row(&cut).map(|(key, _)| key), None);
}

/// `RESID-036`: the store takes each write in the order Logic made it. A
/// write whose tag is known waits behind one whose tag is on its way, and
/// each label is asked once.
#[test]
fn a_write_waits_behind_one_whose_tag_is_on_its_way() {
    let (first, second) = (
        Id::<Document>::from_bytes([1; 16]),
        Id::<Document>::from_bytes([2; 16]),
    );
    let mut book = TagBook::default();
    book.learn(RowLabel::Document(second), tag(2));
    let mut queue = TagQueue::default();
    queue.push(RowLabel::Document(first), "first");
    queue.push(RowLabel::Document(second), "second");
    queue.push(RowLabel::Document(first), "third");
    assert!(queue.ready(&book).is_empty(), "the second passed the first");
    let asked = queue.to_ask(&book);
    assert_eq!(asked, vec![RowLabel::Document(first)]);
    assert!(queue.to_ask(&book).is_empty(), "a label asked twice");
    queue.answered(asked, Some(vec![tag(1)]), &mut book);
    assert_eq!(
        queue.ready(&book),
        vec![(tag(1), "first"), (tag(2), "second"), (tag(1), "third")]
    );
    assert!(queue.ready(&book).is_empty(), "a write left twice");
}

/// A locked answer keeps the writes waiting, and the next turn asks again.
#[test]
fn a_locked_answer_asks_again_on_the_next_turn() {
    let doc = Id::<Document>::from_bytes([1; 16]);
    let mut book = TagBook::default();
    let mut queue = TagQueue::default();
    queue.push(RowLabel::Document(doc), ());
    let asked = queue.to_ask(&book);
    queue.answered(asked, None, &mut book);
    assert!(queue.ready(&book).is_empty());
    assert_eq!(queue.to_ask(&book), vec![RowLabel::Document(doc)]);
}

/// `RESID-044`: a session row reads back as its PeerID and its nonce, and
/// a row of any other length reads as none.
#[test]
fn a_session_row_reads_back_as_its_peer_and_its_nonce() {
    let peer = ambre_core::PeerId::new(0x0123_4567_89ab_cdef);
    let nonce = FixedBytes::<ambre_core::SessionNonce>::from_array([7; 16]);
    let row = session_row(peer, &nonce);
    assert_eq!(read_session_row(&row), Some((peer, nonce)));
    let short = Confidential::<Plaintext>::new(vec![1; 23]);
    assert_eq!(read_session_row(&short), None);
}
