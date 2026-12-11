use super::{Axis, Circular, Delta, IdxVec, Len, MapsTo, MeasuresAs, Pos, Span};

/// A test line.
#[derive(PartialEq, Eq)]
enum Line {}

impl Axis for Line {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Line");
}

/// A second test axis, one for one with [`Line`].
#[derive(PartialEq, Eq)]
enum Mirror {}

impl Axis for Mirror {
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("Mirror");
}

impl MeasuresAs<Mirror> for Line {}

impl MapsTo<Mirror> for Line {}

impl Circular for Line {}

fn line(raw: u32) -> Pos<Line> {
    Pos::new(raw)
}

fn len(raw: u32) -> Len<Line> {
    Len::new(raw)
}

fn delta(raw: i64) -> Delta<Line> {
    Delta::new(raw)
}

#[test]
fn a_position_plus_a_len_is_a_position() {
    assert_eq!(line(2) + len(3), line(5));
    assert_eq!(Pos::<Line>::MAX + Len::ONE, Pos::<Line>::MAX);
}

#[test]
fn two_positions_differ_by_a_signed_delta() {
    assert_eq!(line(2) - line(5), delta(-3));
    assert_eq!(
        Pos::<Line>::MAX - Pos::<Line>::ZERO,
        delta(i64::from(u32::MAX))
    );
}

#[test]
fn an_offset_off_the_axis_is_checked_or_clamped() {
    let at = line(1);
    assert_eq!(at.checked_offset(delta(-1)), Some(Pos::<Line>::ZERO));
    assert_eq!(at.checked_offset(delta(-2)), None);
    assert_eq!(at.saturating_offset(delta(-2)), Pos::<Line>::ZERO);
    assert_eq!(at.saturating_offset(delta(i64::MAX)), Pos::<Line>::MAX);
}

#[test]
fn a_len_moves_a_position_back_and_a_delta_moves_it_either_way() {
    assert_eq!(line(5) - len(3), line(2));
    assert_eq!(line(1) - len(3), Pos::<Line>::ZERO);
    assert_eq!(line(1).checked_sub(len(3)), None);
    let back = Delta::from_len(len(2)).reversed();
    assert_eq!(line(5) + back, line(3));
    assert_eq!(line(1) + back, Pos::<Line>::ZERO);
}

#[test]
fn a_span_iterates_its_positions_and_stops_before_its_end() {
    let span = line(1).through(line(3));
    let lines: Vec<Pos<Line>> = span.into_iter().collect();
    assert_eq!(lines, vec![line(1), line(2), line(3)]);
    assert_eq!(span.len(), len(3));
    assert!(span.contains(line(3)) && !span.contains(line(4)));
    assert!(Span::new(line(4), line(2)).is_empty());
}

#[test]
fn a_span_finds_the_first_position_a_monotone_test_holds_at() {
    let span = Span::new(line(2), line(9));
    assert_eq!(span.first_where(|at| at >= line(5)), line(5));
    assert_eq!(span.first_where(|_| true), line(2));
    assert_eq!(span.first_where(|_| false), line(9));
    let empty = Span::new(line(4), line(2));
    assert_eq!(empty.first_where(|_| true), line(4));
}

#[test]
fn the_collection_refuses_a_position_past_its_end() {
    let mut items: IdxVec<Line, char> = IdxVec::new();
    assert_eq!(items.push('a'), Pos::<Line>::ZERO);
    assert_eq!(items.insert(line(5), 'z'), Err('z'));
    assert_eq!(items.insert(line(1), 'b'), Ok(()));
    assert_eq!(items.get(line(1)), Some(&'b'));
    assert_eq!(items.remove(line(9)), None);
    assert_eq!(items.len(), len(2));
}

#[test]
fn the_collection_takes_its_position_in_brackets() {
    let mut items: IdxVec<Line, char> = vec!['a', 'b'].into();
    items[line(1)] = 'c';
    assert_eq!(items[Pos::<Line>::ZERO], 'a');
    assert_eq!(items[line(1)], 'c');
}

#[test]
#[should_panic(expected = "index out of bounds")]
fn the_bracket_panics_past_the_end() {
    let items: IdxVec<Line, char> = vec!['a'].into();
    let _ = items[line(1)];
}

#[test]
fn a_delta_covers_its_magnitude_either_way() {
    assert_eq!(delta(-3).magnitude(), len(3));
    assert_eq!(delta(i64::MIN).magnitude(), len(u32::MAX));
    assert!(delta(-1).is_negative() && !Delta::<Line>::ZERO.is_negative());
    let sum: Delta<Line> = [delta(4), delta(-6)].into_iter().sum();
    assert_eq!(sum, delta(-2));
}

#[test]
fn a_span_through_the_last_position_leaves_it_out() {
    let span = line(u32::MAX - 1).through(Pos::<Line>::MAX);
    assert_eq!(
        span.into_iter().collect::<Vec<_>>(),
        vec![line(u32::MAX - 1)]
    );
    assert!(!span.contains(Pos::<Line>::MAX));
    assert_eq!(span.len(), Len::ONE);
    assert_eq!(Pos::<Line>::MAX.through(Pos::<Line>::MAX).len(), Len::ZERO);
}

#[test]
fn a_len_names_its_last_position_and_its_span() {
    assert_eq!(len(3).last(), Some(line(2)));
    assert_eq!(Len::<Line>::ZERO.last(), None);
    assert_eq!(len(3).span(), Span::new(Pos::<Line>::ZERO, line(3)));
    assert_eq!(Len::through(line(4)), len(5));
}

#[test]
fn a_wrapped_position_comes_round_at_either_end() {
    let len = len(3);
    assert_eq!(line(2).wrapped(delta(1), len), Some(Pos::<Line>::ZERO));
    assert_eq!(Pos::<Line>::ZERO.wrapped(delta(-1), len), Some(line(2)));
    assert_eq!(line(1).wrapped(delta(8), len), Some(Pos::<Line>::ZERO));
    assert_eq!(line(9).wrapped(delta(1), len), Some(Pos::<Line>::ZERO));
    assert_eq!(Pos::<Line>::ZERO.wrapped(delta(1), Len::ZERO), None);
}

#[test]
fn a_position_within_a_length_stops_at_its_last() {
    assert_eq!(line(7).within(len(3)), line(2));
    assert_eq!(line(1).within(len(3)), line(1));
    assert_eq!(line(1).within(Len::ZERO), Pos::<Line>::ZERO);
    assert_eq!(line(2).midpoint(line(7)), line(4));
    assert_eq!(line(7).midpoint(line(2)), line(7));
}

#[test]
fn a_mapped_axis_keeps_the_position() {
    let mirrored: Pos<Mirror> = line(4).as_axis();
    assert_eq!(mirrored, Pos::new(4));
    assert_eq!(len(2).as_axis::<Mirror>(), Len::new(2));
}

#[test]
fn debug_prints_the_axis_name_and_the_kind() {
    assert_eq!(format!("{:?}", len(12)), "LineCount(12)");
    assert_eq!(format!("{:?}", line(3)), "LinePos(3)");
    assert_eq!(
        format!("{:?}", Span::new(line(1), line(2))),
        "LineSpan { start: LinePos(1), end: LinePos(2) }"
    );
}

#[test]
fn each_type_serialises_as_its_bare_integer() {
    let at = postcard::to_allocvec(&line(300)).unwrap();
    assert_eq!(at, postcard::to_allocvec(&300u32).unwrap());
    assert_eq!(at, postcard::to_allocvec(&300usize).unwrap());
    let back: Delta<Line> = postcard::from_bytes(&postcard::to_allocvec(&-7i64).unwrap()).unwrap();
    assert_eq!(back, delta(-7));
    let wide: Pos<Line> = postcard::from_bytes(&postcard::to_allocvec(&300usize).unwrap()).unwrap();
    assert_eq!(wide, line(300));
}
