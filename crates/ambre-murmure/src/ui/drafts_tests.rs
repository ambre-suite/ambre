use super::*;

/// A shelf whose writes a test reads back.
fn recorded() -> (DraftShelf, Rc<RefCell<Vec<DraftWrite>>>) {
    let shelf = DraftShelf::default();
    let log = Rc::new(RefCell::new(Vec::new()));
    let writes = Rc::clone(&log);
    shelf.set_sink(Rc::new(move |write| writes.borrow_mut().push(write)));
    (shelf, log)
}

fn draft(text: &str) -> MessageDraft {
    MessageDraft {
        text: text.to_owned(),
        mentions: Vec::new(),
        styles: Vec::new(),
    }
}

/// The row of a draft of `text` and no file.
fn row(text: &str) -> Opaque<DraftRows> {
    encode(&Kept {
        draft: Some(draft(text)),
        files: Vec::new(),
    })
}

/// A draft goes through its row whole: its text, a member's mention and
/// the channel's, and every style. A row that does not parse is no
/// draft (`MURMURE-210`).
#[test]
fn a_row_keeps_the_draft_whole() {
    let ada = Id::<User>::mint();
    let full = MessageDraft {
        text: "hi @Ada @channel see".to_owned(),
        mentions: vec![
            Mention {
                target: MentionTarget::User(ada),
                range: Span::<Char>::from_usize_range(3..7),
            },
            Mention {
                target: MentionTarget::Channel,
                range: Span::<Char>::from_usize_range(8..16),
            },
        ],
        styles: [
            TextStyle::Bold,
            TextStyle::Italic,
            TextStyle::Code,
            TextStyle::Link("https://a.example".into()),
            TextStyle::CodeBlock,
            TextStyle::Quote,
            TextStyle::List,
        ]
        .into_iter()
        .map(|style| StyleMark {
            style,
            range: Span::<Char>::from_usize_range(0..2),
        })
        .collect(),
    };
    let file = Attachment {
        media_ref: ambre_core::Validated::<ambre_bus::ContentHash>::parse("ab".repeat(32))
            .expect("an address"),
        name: "a plan\nof two lines.png".to_owned(),
        media_type: ambre_bus::MediaType::new("image/png".to_owned()),
        size: Count::<ambre_bus::Octets>::new(7),
    };
    let stored = encode(&Kept {
        draft: Some(full.clone()),
        files: vec![file.clone()],
    });
    let kept = decode(&stored).expect("a row");
    assert_eq!((kept.draft, kept.files), (Some(full), vec![file.clone()]));
    let alone = encode(&Kept {
        draft: None,
        files: vec![file.clone()],
    });
    let kept = decode(&alone).expect("a row of files alone");
    assert_eq!((kept.draft, kept.files), (None, vec![file]));
    let older = Opaque::<DraftRows>::new(r#"{"text":"hi","mentions":[],"styles":[]}"#);
    let kept = decode(&older).expect("a row of an older build");
    assert_eq!((kept.draft, kept.files), (Some(draft("hi")), Vec::new()));
    assert!(decode(&Opaque::<DraftRows>::new("not a row")).is_none());
}

/// The bytes of an opened row are its text, and bytes that are no text
/// are no row.
#[test]
fn an_opened_row_is_its_text_and_other_bytes_are_none() {
    let row = row("hi");
    assert_eq!(
        Opaque::<DraftRows>::from_bytes(row.as_str().as_bytes().to_vec()),
        Some(row)
    );
    assert_eq!(Opaque::<DraftRows>::from_bytes(vec![0xff, 0xfe]), None);
}

/// A row's `Debug` form holds no byte of what the user typed, so a log
/// carries none of it.
#[test]
fn a_row_prints_its_length_and_none_of_its_text() {
    let row = row("a secret plan");
    let len = row.as_str().len();
    let printed = format!("{row:?}");
    assert_eq!(printed, format!("DraftRow({len} bytes)"));
    assert!(!printed.contains("secret"));
    let key = DraftKey::new("k".into());
    let put = format!("{:?}", DraftWrite::Put { key, row });
    assert!(!put.contains("secret"));
}

/// A row read back from a reload is the draft of its channel or thread,
/// for its user alone. A draft typed before the rows landed wins, and
/// is saved once the user is known (`MURMURE-210`).
#[test]
fn a_reload_reads_back_the_users_rows() {
    let (me, other) = (Id::<User>::mint(), Id::<User>::mint());
    let (channel, root) = (Id::<Channel>::mint(), Id::<Message>::mint());
    let (typed, thread) = (
        DraftOf::Channel(Id::<Channel>::mint()),
        DraftOf::Thread(channel, root),
    );
    let (shelf, log) = recorded();
    shelf.put(typed, Some(draft("typed")));
    assert!(log.borrow().is_empty(), "no user, no row");
    let rows = vec![
        (row_key(me, DraftOf::Channel(channel)), row("one")),
        (row_key(me, thread), row("two")),
        (row_key(other, DraftOf::Channel(channel)), row("theirs")),
        (row_key(me, typed), row("older")),
        (DraftKey::new("junk".to_owned()), row("junk")),
    ];
    shelf.load(me, rows);
    assert_eq!(shelf.get(DraftOf::Channel(channel)), Some(draft("one")));
    assert_eq!(shelf.get(thread), Some(draft("two")));
    assert_eq!(
        shelf.get(typed),
        Some(draft("typed")),
        "the typed draft won"
    );
    let saved = DraftWrite::Put {
        key: row_key(me, typed),
        row: row("typed"),
    };
    assert_eq!(*log.borrow(), [saved]);
}

/// A change writes its row, an unchanged draft writes nothing, and a
/// draft taken out deletes its row: a sent message's is gone
/// (`MURMURE-212`).
#[test]
fn a_change_writes_its_row_and_a_send_deletes_it() {
    let me = Id::<User>::mint();
    let of = DraftOf::Channel(Id::<Channel>::mint());
    let (shelf, log) = recorded();
    shelf.load(me, Vec::new());
    shelf.put(of, Some(draft("hi")));
    shelf.put(of, Some(draft("hi")));
    shelf.put(of, None);
    shelf.put(of, None);
    let key = row_key(me, of);
    let expected = [
        DraftWrite::Put {
            key: key.clone(),
            row: row("hi"),
        },
        DraftWrite::Delete { key },
    ];
    assert_eq!(*log.borrow(), expected);
    assert_eq!(shelf.get(of), None);
}

/// A lost channel takes its draft and its threads' with it, and its
/// range covers no other channel's row (`MURMURE-217`).
#[test]
fn a_lost_channel_takes_its_drafts_and_no_other() {
    let me = Id::<User>::mint();
    let (lost, kept) = (Id::<Channel>::mint(), Id::<Channel>::mint());
    let (shelf, log) = recorded();
    shelf.load(me, Vec::new());
    for of in [
        DraftOf::Channel(lost),
        DraftOf::Thread(lost, Id::<Message>::mint()),
        DraftOf::Channel(kept),
        DraftOf::Thread(kept, Id::<Message>::mint()),
    ] {
        shelf.put(of, Some(draft("x")));
    }
    log.borrow_mut().clear();
    shelf.forget_channel(lost);
    let Some(DraftWrite::DeleteRange { lower, upper }) = log.borrow().first().cloned() else {
        panic!("no range deleted");
    };
    let covered = |key: &DraftKey| (&lower..=&upper).contains(&key);
    assert!(covered(&row_key(me, DraftOf::Channel(lost))));
    assert!(covered(&row_key(
        me,
        DraftOf::Thread(lost, Id::<Message>::mint())
    )));
    assert!(!covered(&row_key(me, DraftOf::Channel(kept))));
    assert!(!covered(&row_key(
        me,
        DraftOf::Thread(kept, Id::<Message>::mint())
    )));
    assert_eq!(shelf.get(DraftOf::Channel(lost)), None);
    assert_eq!(shelf.get(DraftOf::Channel(kept)), Some(draft("x")));
}

/// A sign-out sends the store no write. Every draft stays for the next
/// sign-in of the user, and the shelf shows none (`MURMURE-216`,
/// `CHROME-108`).
#[test]
fn a_sign_out_keeps_every_draft_in_the_store() {
    let of = DraftOf::Channel(Id::<Channel>::mint());
    let (shelf, log) = recorded();
    shelf.load(Id::<User>::mint(), Vec::new());
    shelf.put(of, Some(draft("x")));
    let written = log.borrow().len();
    shelf.sign_out();
    assert_eq!(log.borrow().len(), written, "the store deletes nothing");
    assert_eq!(shelf.get(of), None, "the page shows no draft");
}

/// Every key of a user falls in that user's range, and no other user's
/// does.
#[test]
fn a_users_range_holds_their_keys_alone() {
    let (me, other) = (Id::<User>::mint(), Id::<User>::mint());
    let (lower, upper) = user_range(me);
    let covered = |key: &DraftKey| (&lower..=&upper).contains(&key);
    let of = DraftOf::Thread(Id::<Channel>::mint(), Id::<Message>::mint());
    assert!(covered(&row_key(me, of)));
    assert!(!covered(&row_key(other, of)));
}
