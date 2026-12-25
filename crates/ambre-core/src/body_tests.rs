use super::*;
use proptest::prelude::*;

fn span(start: u32, end: u32) -> Span<Char> {
    Span::<Char>::new(Pos::new(start), Pos::new(end))
}

fn bold() -> RunLook {
    RunLook {
        weight: Some(Weight::Bold),
        ..RunLook::default()
    }
}

/// The look of each letter, and the look of each paragraph: the slow form
/// the edits are checked against.
fn spelled(body: &Body) -> (Vec<(char, RunLook)>, Vec<ParagraphLook>) {
    let letters = body
        .text()
        .chars()
        .enumerate()
        .map(|(i, c)| (c, body.run_at(Pos::from_usize(i)).0.clone()))
        .collect();
    (
        letters,
        body.paragraphs().map(|(_, _, look)| look).collect(),
    )
}

fn centred() -> ParagraphLook {
    ParagraphLook {
        align: Some(TextAlign::Center),
        list: None,
    }
}

#[test]
fn a_plain_body_lists_no_look_and_a_look_taken_back_leaves_none() {
    let mut body = Body::from("one two");
    assert!(body.is_plain());
    body.restyle(span(0, 3), |look| *look = bold());
    assert_eq!(body.runs().collect::<Vec<_>>(), [(span(0, 3), &bold())]);
    body.restyle(span(0, 3), |look| look.weight = None);
    assert_eq!(body, Body::from("one two"));
}

#[test]
fn a_run_past_the_text_is_cut_to_it() {
    let run = Run {
        len: Len::new(90),
        look: bold(),
    };
    let body = Body::from_parts("ab".into(), vec![run], vec![centred(); 7]);
    assert_eq!(body.runs().collect::<Vec<_>>(), [(span(0, 2), &bold())]);
    assert_eq!(body.paragraphs().count(), 1);
}

#[test]
fn a_new_paragraph_takes_the_look_of_the_one_it_splits() {
    let mut body = Body::from("ab\ncd");
    body.realign(span(0, 0), |look| *look = centred());
    body.splice(span(1, 1), "\n", RunLook::default());
    let looks: Vec<_> = body.paragraphs().map(|(_, _, look)| look).collect();
    assert_eq!(looks, [centred(), centred(), ParagraphLook::default()]);
}

#[test]
fn two_joined_paragraphs_keep_the_look_of_the_first() {
    let mut body = Body::from("ab\ncd\nef");
    body.realign(span(3, 4), |look| *look = centred());
    body.splice(span(2, 3), "", RunLook::default());
    assert_eq!(body.text(), "abcd\nef");
    assert_eq!(spelled(&body).1, [ParagraphLook::default(); 2]);
}

#[test]
fn a_body_prints_its_length_and_none_of_its_letters() {
    let shown = format!("{:?}", Body::from("secret"));
    assert!(!shown.contains("secret"), "{shown}");
    assert!(shown.contains("6 chars"), "{shown}");
}

proptest! {
    /// The runs and the paragraphs follow each edit as a list of one look per
    /// letter does.
    #[test]
    fn an_edit_moves_the_looks_as_it_moves_the_letters(
        text in "[ab\n]{0,12}",
        steps in proptest::collection::vec((0u32..14, 0u32..14, "[xy\n]{0,3}", 0u8..3), 0..12),
    ) {
        let mut body = Body::from(text.as_str());
        for (a, b, insert, kind) in steps {
            let len = u32::try_from(body.text().chars().count()).unwrap();
            let at = span(a.min(b).min(len), a.max(b).min(len));
            let (mut letters, mut looks) = spelled(&body);
            let first = body.paragraph_at(at.start).to_usize();
            match kind {
                0 => {
                    body.restyle(at, |look| *look = bold());
                    for (_, look) in &mut letters[at.to_usize_range()] {
                        *look = bold();
                    }
                }
                1 => {
                    body.realign(at, |look| *look = centred());
                    let last = at.last().map_or(first, |l| body.paragraph_at(l).to_usize());
                    for look in &mut looks[first..=last.max(first)] {
                        *look = centred();
                    }
                }
                _ => {
                    let last = body.paragraph_at(at.end).to_usize();
                    body.splice(at, &insert, bold());
                    letters.splice(at.to_usize_range(), insert.chars().map(|c| (c, bold())));
                    let held = looks[first];
                    looks.splice(
                        first + 1..last + 1,
                        std::iter::repeat_n(held, insert.matches('\n').count()),
                    );
                }
            }
            prop_assert_eq!(spelled(&body), (letters, looks));
            let (letters, looks) = spelled(&body);
            let lines = body.lines();
            prop_assert_eq!(lines.iter().map(|l| l.look).collect::<Vec<_>>(), looks);
            let cut: Vec<Vec<(char, RunLook)>> = lines
                .iter()
                .map(|l| l.pieces.iter().flat_map(|(t, k)| t.chars().map(|c| (c, (*k).clone()))).collect())
                .collect();
            let whole: Vec<Vec<(char, RunLook)>> =
                letters.split(|(c, _)| *c == '\n').map(<[_]>::to_vec).collect();
            prop_assert_eq!(cut, whole);
            let part = spelled(&body.slice(at));
            prop_assert_eq!(&part.0[..], &spelled(&body).0[at.start.to_usize()..][..part.0.len()]);
            prop_assert_eq!(part.0.len(), char_len(&body.text).as_end().min(at.end).len_from(at.start.min(char_len(&body.text).as_end())).to_usize());
            let from = body.paragraph_at(at.start).to_usize();
            prop_assert_eq!(&part.1[..], &spelled(&body).1[from..][..part.1.len()]);
            let again = Body::from_parts(body.text.clone(), body.runs.clone(), body.paragraphs.clone());
            prop_assert_eq!(&again, &body);
        }
    }
}
