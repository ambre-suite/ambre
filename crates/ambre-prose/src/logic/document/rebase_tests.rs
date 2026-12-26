use super::*;

const A: BlockId = BlockId::new(ambre_core::PeerId::new(1), ambre_core::OpCounter::new(0));
const B: BlockId = BlockId::new(ambre_core::PeerId::new(1), ambre_core::OpCounter::new(1));

fn ins(at: u32, n: u32) -> TextEdit {
    insertion(A, Pos::<DocChar>::new(at), Len::<DocChar>::new(n))
}

fn del(at: u32, n: u32) -> TextEdit {
    TextEdit {
        block_id: A,
        at: Pos::<DocChar>::new(at),
        delta: Delta::<DocChar>::new(-i64::from(n)),
    }
}

/// Apply a run of edits to a text, marking what each inserts with `tag`.
fn apply(text: &str, edits: &[TextEdit], tag: char) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    for edit in edits {
        let at = edit.at.to_usize();
        let n = edit.delta.magnitude().to_usize();
        if edit.delta.is_negative() {
            chars.drain(at..at + n);
        } else {
            for _ in 0..n {
                chars.insert(at, tag);
            }
        }
    }
    chars.into_iter().collect()
}

/// The edits of a list that moves nothing.
fn edits(steps: &[TextStep]) -> Vec<TextEdit> {
    let edit = |step: &TextStep| match step {
        TextStep::Edit(edit) => *edit,
        TextStep::Move(moved) => panic!("{moved:?}"),
    };
    steps.iter().map(edit).collect()
}

/// Apply steps to the texts of the two blocks.
fn walk(mut texts: [String; 2], steps: &[TextStep], tag: char) -> [String; 2] {
    let place = |block: BlockId| usize::from(block == B);
    for step in steps {
        match step {
            TextStep::Edit(edit) => {
                let text = &mut texts[place(edit.block_id)];
                *text = apply(text, &[*edit], tag);
            }
            TextStep::Move(moved) => {
                let from = &mut texts[place(moved.from)];
                let gone = from.split_off(moved.at.to_usize());
                assert_eq!(gone.len(), moved.len.to_usize(), "it runs to the end");
                texts[place(moved.to)].insert_str(moved.to_at.to_usize(), &gone);
            }
        }
    }
    texts
}

/// `PROSE-UI-584`: every edit converges with a part and with a join, at every
/// place of the two blocks. What it put or took never crosses to other text.
#[test]
fn an_edit_and_a_moved_text_land_on_one_document() {
    let moved = |from, at: u32, len: u32, to, to_at: u32| TextMove {
        from,
        at: Pos::new(at),
        len: Len::new(len),
        to,
        to_at: Pos::new(to_at),
    };
    let cases = [
        // Parts of a paragraph, its start and its end among them.
        (["abcdef", ""], moved(A, 0, 6, B, 0)),
        (["abcdef", ""], moved(A, 2, 4, B, 0)),
        (["abcdef", ""], moved(A, 5, 1, B, 0)),
        // A join, an empty one, and text that lands inside another.
        (["abcdef", "xyz"], moved(B, 0, 3, A, 6)),
        (["abcdef", ""], moved(B, 0, 0, A, 6)),
        (["abcdef", "xyz"], moved(B, 1, 2, A, 3)),
    ];
    for (texts, moved) in cases {
        let texts = texts.map(str::to_owned);
        let step = TextStep::Move(moved);
        for (block, text) in [(A, &texts[0]), (B, &texts[1])] {
            let len = u32::try_from(text.len()).unwrap();
            for at in 0..=len {
                let puts = std::iter::once(ins(at, 2));
                for c in puts.chain((1..=len - at).map(|n| del(at, n))) {
                    let c = TextEdit {
                        block_id: block,
                        ..c
                    };
                    let (c_after, o_after) = transform_step(&c, &step);
                    let c_after: Vec<TextStep> = c_after.map(Into::into).into_iter().collect();
                    let c_first = walk(walk(texts.clone(), &[c.into()], 'C'), &o_after, 'O');
                    let o_first = walk(walk(texts.clone(), &[step], 'O'), &c_after, 'C');
                    // What comes back on the view reads as text put there.
                    let sizes = |t: &[String; 2]| t.clone().map(|t| t.len());
                    assert_eq!(sizes(&c_first), sizes(&o_first), "{c:?}, {moved:?}");
                    if !c_first.concat().contains('O') {
                        assert_eq!(c_first, o_first, "{c:?}, {moved:?}");
                    }
                }
            }
        }
    }
}

/// `PROSE-UI-584`: a caret goes with the text after it, and the end of a range
/// with the text before it. A parted range keeps its first piece.
#[test]
fn a_caret_and_the_end_of_a_range_part_at_the_cut() {
    let cut = [TextStep::Move(TextMove {
        from: A,
        at: Pos::new(3),
        len: Len::new(3),
        to: B,
        to_at: Pos::ZERO,
    })];
    let at = Pos::<DocChar>::new;
    assert_eq!(through_all((A, at(2)), &cut), (A, at(2)));
    assert_eq!(through_all((A, at(3)), &cut), (B, at(0)));
    assert_eq!(through_all((A, at(6)), &cut), (B, at(3)));
    assert_eq!(end_through_all((A, at(3)), &cut), (A, at(3)));
    assert_eq!(end_through_all((A, at(4)), &cut), (B, at(1)));
    let range = |start, end| Span::<DocChar>::new(at(start), at(end));
    let through = |start, end| range_through_all(A, range(start, end), &cut);
    assert_eq!(through(1, 3), (A, range(1, 3)));
    assert_eq!(through(1, 5), (A, range(1, 3)));
    assert_eq!(through(3, 5), (B, range(0, 2)));
    assert_eq!(through(3, 3), (B, range(0, 0)));
    // The ends of a selection with no text between them stay one place.
    let ends = |start, end| ends_through_all((A, at(start)), (A, at(end)), &cut);
    assert_eq!(ends(1, 3), ((A, at(1)), (A, at(3))));
    assert_eq!(ends(3, 3), ((B, at(0)), (B, at(0))));
}

/// Every pair converges: `c` then `o'` reads the same as `o` then `c'`.
#[test]
fn both_orders_land_on_one_text() {
    let text = "abcdefghij";
    let mut edits = Vec::new();
    for at in 0..=10 {
        edits.push(ins(at, 2));
        for n in 1..=(10 - at).min(4) {
            edits.push(del(at, n));
        }
    }
    for c in &edits {
        for o in &edits {
            let (c_after, o_after) = transform(c, o);
            let c_first = apply(&apply(text, &[*c], 'C'), &o_after, 'O');
            let c_after: Vec<TextEdit> = c_after.into_iter().collect();
            let o_first = apply(&apply(text, &[*o], 'O'), &c_after, 'C');
            assert_eq!(c_first, o_first, "c {c:?}, o {o:?}");
        }
    }
}

#[test]
fn two_lists_land_on_one_text() {
    let text = "abcdefghij";
    let cs = [ins(3, 2), del(1, 3), ins(6, 1)];
    let os = [del(2, 4), ins(0, 3), del(5, 2)];
    let (c_after, o_after) = transform_all(&cs, &os.map(TextStep::Edit));
    let c_first = apply(&apply(text, &cs, 'C'), &edits(&o_after), 'O');
    let o_first = apply(&apply(text, &os, 'O'), &c_after, 'C');
    assert_eq!(c_first, o_first);
}

#[test]
fn the_logic_threads_insertion_goes_first_at_one_position() {
    let (c_after, o_after) = transform(&ins(4, 2), &ins(4, 3));
    assert_eq!(c_after, Some(ins(7, 2)));
    assert_eq!(o_after, vec![ins(4, 3)]);
    assert_eq!(
        through(Pos::<DocChar>::new(4), A, &ins(4, 3)),
        Pos::<DocChar>::new(7)
    );
}

#[test]
fn another_block_is_left_alone() {
    let other = insertion(B, Pos::<DocChar>::ZERO, Len::<DocChar>::new(5));
    assert_eq!(
        transform(&ins(2, 1), &other),
        (Some(ins(2, 1)), vec![other])
    );
    assert_eq!(
        through(Pos::<DocChar>::new(2), A, &other),
        Pos::<DocChar>::new(2)
    );
}

#[test]
fn the_inverse_takes_the_edits_back_last_first() {
    let edits = [ins(1, 2), del(0, 1)];
    assert_eq!(inverse(&edits), vec![ins(0, 1), del(1, 2)]);
    let back = apply(&apply("abcdef", &edits, 'X'), &inverse(&edits), 'Y');
    assert_eq!(back.len(), 6);
}

/// The acknowledgements count the commands, so one a concurrent deletion
/// emptied keeps its place.
#[test]
fn an_edit_with_nothing_left_keeps_its_place_in_the_list() {
    let (c_after, o_after) = transform_all(&[del(0, 3), ins(0, 1)], &[del(0, 5).into()]);
    assert_eq!(c_after, vec![ins(0, 0), ins(0, 1)]);
    assert_eq!(o_after, vec![del(1, 2).into()]);
    // It moves nothing the next time either.
    let (c_after, o_after) = transform_all(&c_after, &[ins(0, 2).into()]);
    assert_eq!(c_after, vec![ins(0, 0), ins(2, 1)]);
    assert_eq!(o_after, vec![ins(0, 2).into()]);
}

#[test]
fn the_runs_of_one_deletion_or_one_insertion_are_joined() {
    assert_eq!(joined(vec![del(2, 1), del(2, 3)]), vec![del(2, 4)]);
    assert_eq!(joined(vec![ins(2, 1), ins(3, 3)]), vec![ins(2, 4)]);
    let apart = vec![del(2, 1), del(5, 1), ins(5, 1), del(5, 1)];
    assert_eq!(joined(apart.clone()), apart);
}
