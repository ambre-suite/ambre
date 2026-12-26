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
    let (c_after, o_after) = transform_all(&cs, &os);
    let c_first = apply(&apply(text, &cs, 'C'), &o_after, 'O');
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
    let (c_after, o_after) = transform_all(&[del(0, 3), ins(0, 1)], &[del(0, 5)]);
    assert_eq!(c_after, vec![ins(0, 0), ins(0, 1)]);
    assert_eq!(o_after, vec![del(1, 2)]);
    // It moves nothing the next time either.
    let (c_after, o_after) = transform_all(&c_after, &[ins(0, 2)]);
    assert_eq!(c_after, vec![ins(0, 0), ins(2, 1)]);
    assert_eq!(o_after, vec![ins(0, 2)]);
}

#[test]
fn the_runs_of_one_deletion_or_one_insertion_are_joined() {
    assert_eq!(joined(vec![del(2, 1), del(2, 3)]), vec![del(2, 4)]);
    assert_eq!(joined(vec![ins(2, 1), ins(3, 3)]), vec![ins(2, 4)]);
    let apart = vec![del(2, 1), del(5, 1), ins(5, 1), del(5, 1)];
    assert_eq!(joined(apart.clone()), apart);
}
