use super::*;
use loro::{ExportMode, LoroDoc};

/// A board document with the marks configured, as peer `peer`, whose text
/// `t` holds what `from` holds.
fn peer(peer: u64, from: Option<&LoroDoc>) -> (LoroDoc, LoroText) {
    let doc = LoroDoc::new();
    doc.set_peer_id(peer).expect("a fresh document");
    configure(&doc);
    if let Some(from) = from {
        sync(from, &doc);
    }
    let text = doc.get_text("t");
    (doc, text)
}

fn sync(from: &LoroDoc, to: &LoroDoc) {
    let bytes = from
        .export(ExportMode::all_updates())
        .expect("the updates export");
    to.import(&bytes).expect("the updates import");
}

fn span(start: u32, end: u32) -> Span<Char> {
    Span::<Char>::new(Pos::new(start), Pos::new(end))
}

/// Set `change` on the letters of `text` over `span`.
fn restyle(text: &LoroText, span: Span<Char>, change: impl Fn(&mut RunLook)) {
    let mut body = read(text);
    body.restyle(span, change);
    write(text, &body).expect("the marks are written");
}

/// [`restyle`], for the paragraphs `span` touches.
fn realign(text: &LoroText, span: Span<Char>, change: impl Fn(&mut ParagraphLook)) {
    let mut body = read(text);
    body.realign(span, change);
    write(text, &body).expect("the marks are written");
}

fn item(level: u8) -> Option<ListItem> {
    Some(ListItem {
        kind: ListKind::Ordered(OrderedStyle::LowerRoman),
        level: Bounded::<ListLevel>::new(level).expect("a level of a list"),
    })
}

#[test]
fn a_body_reads_back_with_every_look_it_was_written_with() {
    let (_, text) = peer(1, None);
    text.insert(0, "one\ntwo\nthree").expect("the letters");
    let mut body = read(&text);
    body.restyle(span(1, 6), |look| {
        *look = RunLook {
            weight: Some(Weight::Bold),
            slant: Some(Slant::Italic),
            underline: Some(Underline::Underlined),
            strike: Some(Strikethrough::Struck),
            ink: Some(Rgba::from_bits(0xC0FF_EEFF)),
            size: FontSize::try_from(18.5).ok(),
            family: Some(FontFamily::Mono),
        };
    });
    body.realign(span(4, 5), |look| {
        *look = ParagraphLook {
            align: Some(TextAlign::Justify),
            list: item(8),
        };
    });
    write(&text, &body).expect("the marks are written");
    assert_eq!(read(&text), body);

    // A cleared field leaves no mark behind.
    let plain = Body::from("one\ntwo\nthree");
    write(&text, &plain).expect("the marks are cleared");
    assert_eq!(read(&text), plain);
}

#[test]
fn two_peers_who_format_and_type_at_once_read_one_body() {
    let (a, ta) = peer(1, None);
    ta.insert(0, "one two").expect("the letters");
    a.commit();
    let (b, tb) = peer(2, Some(&a));

    restyle(&ta, span(0, 3), |look| look.weight = Some(Weight::Bold));
    restyle(&tb, span(0, 7), |look| look.slant = Some(Slant::Italic));
    tb.insert(3, "!").expect("a letter");
    a.commit();
    b.commit();
    sync(&a, &b);
    sync(&b, &a);

    let body = read(&ta);
    assert_eq!(body, read(&tb));
    assert_eq!(body.text(), "one! two");
    let look = body.run_at(Pos::ZERO).0;
    assert_eq!(
        (look.weight, look.slant),
        (Some(Weight::Bold), Some(Slant::Italic))
    );
    let last = body.run_at(Pos::new(7)).0;
    assert_eq!((last.weight, last.slant), (None, Some(Slant::Italic)));
}

#[test]
fn two_peers_who_align_one_paragraph_and_list_it_keep_both() {
    let (a, ta) = peer(1, None);
    ta.insert(0, "one\ntwo").expect("the letters");
    a.commit();
    let (b, tb) = peer(2, Some(&a));

    realign(&ta, span(4, 4), |look| look.align = Some(TextAlign::Right));
    realign(&tb, span(4, 4), |look| look.list = item(2));
    // A letter typed before the first one of the paragraph belongs to it.
    tb.insert(4, ">").expect("a letter");
    a.commit();
    b.commit();
    sync(&a, &b);
    sync(&b, &a);

    let body = read(&ta);
    assert_eq!(body, read(&tb));
    let look = body.paragraphs().nth(1).expect("the second paragraph");
    assert_eq!(look.1, ">two");
    assert_eq!(
        (look.2.align, look.2.list),
        (Some(TextAlign::Right), item(2))
    );
}

#[test]
fn a_mark_no_build_writes_sets_nothing_and_a_huge_size_reads_as_the_cap() {
    let (_, text) = peer(1, None);
    text.insert(0, "word").expect("the letters");
    for (key, value) in [
        (MarkKey::Align, LoroValue::I64(77)),
        (MarkKey::List, LoroValue::I64(-1)),
        (MarkKey::Ink, LoroValue::I64(-1)),
        (MarkKey::Bold, LoroValue::I64(1)),
        (MarkKey::Size, LoroValue::Double(f64::NAN)),
    ] {
        text.mark(0..4, key.as_str(), value).expect("a mark");
    }
    assert!(read(&text).is_plain());
    text.mark(0..4, MarkKey::Size.as_str(), 1.0e9)
        .expect("a mark");
    let size = read(&text).run_at(Pos::ZERO).0.size;
    assert_eq!(size, Some(TEXT_FONT_SIZE_MAX));
}
