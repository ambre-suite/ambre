//! The window of rows the view lays out, counted from the bottom of the list.

use super::ListRow;
use ambre_core::Flag as _;
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Px, View};
use std::collections::{HashMap, VecDeque};

/// The rows a viewport `height` tall shows when the list rests on its
/// latest message, each with the top of it, from the latest up.
///
/// Walked from the bottom, and `measure` is asked only for a row the walk
/// reaches: a row above the viewport is never laid out (`MURMURE-187`).
pub fn from_bottom(
    count: Len<ListRow>,
    height: Px<View>,
    mut measure: impl FnMut(Pos<ListRow>) -> Px<View>,
) -> Vec<(Pos<ListRow>, Px<View>)> {
    let mut shown = Vec::new();
    let mut bottom = height;
    for i in Span::<ListRow>::from_len(Pos::<ListRow>::ZERO, count)
        .into_iter()
        .rev()
    {
        if bottom <= Px::<View>::ZERO {
            break;
        }
        let top = bottom - measure(i);
        shown.push((i, top));
        bottom = top;
    }
    shown
}

/// How close to the bottom of the viewport the last row may end and still
/// rest the list on its latest message.
const FLUSH: Px<View> = Px::<View>::new(0.5);

ambre_core::define_flag! {
    /// Whether a row of the list is on screen.
    pub enum OnScreen {
        /// The viewport does not reach it.
        Hidden,
        /// The viewport shows it.
        Shown,
    }
}

/// The rows a viewport shows, top first, and where the list rests.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    /// Each row shown, top first: its index, its top and its height.
    pub rows: Vec<(Pos<ListRow>, Px<View>, Px<View>)>,
    /// Whether the oldest row is on screen.
    pub oldest: OnScreen,
    /// Whether the latest row is on screen.
    pub latest: OnScreen,
    /// The row the list rests on, and its top: the first row on screen.
    /// `None` when the list rests on its latest message.
    pub anchor: Option<(Pos<ListRow>, Px<View>)>,
}

/// The rows a viewport `height` tall shows with the row `anchor` names at
/// its top, or resting on the latest row with no anchor.
///
/// The list keeps a row in place, never a pixel offset, so rows loaded
/// above leave the screen still (`MURMURE-192`). A last row that ends
/// inside the viewport rests the list on its latest row. Each row is
/// measured once, and only the rows the walk reaches (`MURMURE-187`).
pub fn window(
    count: Len<ListRow>,
    height: Px<View>,
    anchor: Option<(Pos<ListRow>, Px<View>)>,
    mut measure: impl FnMut(Pos<ListRow>) -> Px<View>,
) -> Window {
    let mut known: HashMap<Pos<ListRow>, Px<View>> = HashMap::new();
    let mut tall = |i: Pos<ListRow>| *known.entry(i).or_insert_with(|| measure(i));
    let Some((at, top)) = anchor.filter(|&(at, _)| at < count.as_end()) else {
        return at_bottom(count, height, &mut tall);
    };
    let mut rows = VecDeque::new();
    let (mut next, mut y) = (at, top);
    if fill_down(&mut rows, (&mut next, &mut y), (count, height), &mut tall) {
        return at_bottom(count, height, &mut tall);
    }
    let (mut first, mut above) = (at, top);
    while above > Px::<View>::ZERO
        && let Some(previous) = first.prev()
    {
        first = previous;
        let h = tall(first);
        above -= h;
        rows.push_front((first, above, h));
    }
    if above > Px::<View>::ZERO {
        // The oldest row came down past the top: it rests there instead.
        for row in &mut rows {
            row.1 -= above;
        }
        y -= above;
        if fill_down(&mut rows, (&mut next, &mut y), (count, height), &mut tall) {
            return at_bottom(count, height, &mut tall);
        }
    }
    rows.retain(|&(_, top, h)| top + h > Px::<View>::ZERO && top < height);
    Window {
        oldest: OnScreen::from_bool(rows.front().is_some_and(|r| r.0 == Pos::<ListRow>::ZERO)),
        latest: OnScreen::from_bool(rows.back().is_some_and(|r| r.0.next() == count.as_end())),
        anchor: rows.front().map(|&(i, top, _)| (i, top)),
        rows: rows.into(),
    }
}

/// Lay rows out from row `next`, whose top is `y`, down to the bottom of the
/// viewport. Answers whether the last row ends inside it, which rests the
/// list on its latest row.
fn fill_down(
    rows: &mut VecDeque<(Pos<ListRow>, Px<View>, Px<View>)>,
    (next, y): (&mut Pos<ListRow>, &mut Px<View>),
    (count, height): (Len<ListRow>, Px<View>),
    tall: &mut impl FnMut(Pos<ListRow>) -> Px<View>,
) -> bool {
    while *next < count.as_end() && *y < height {
        let h = tall(*next);
        rows.push_back((*next, *y, h));
        *y += h;
        *next = next.next();
    }
    *next == count.as_end() && *y < height + FLUSH
}

/// The window of a list resting on its latest row.
fn at_bottom(
    count: Len<ListRow>,
    height: Px<View>,
    tall: &mut impl FnMut(Pos<ListRow>) -> Px<View>,
) -> Window {
    let mut shown = from_bottom(count, height, &mut *tall);
    shown.reverse();
    // Rows that fill less than the viewport start at its top (`MURMURE-747`).
    let lift = match shown.first() {
        Some(&(first, top)) if first == Pos::<ListRow>::ZERO && top > Px::<View>::ZERO => top,
        _ => Px::<View>::ZERO,
    };
    let rows: Vec<(Pos<ListRow>, Px<View>, Px<View>)> = shown
        .iter()
        .map(|&(i, top)| (i, top - lift, tall(i)))
        .collect();
    Window {
        oldest: OnScreen::from_bool(rows.first().is_some_and(|r| r.0 == Pos::<ListRow>::ZERO)),
        latest: OnScreen::from_bool(!rows.is_empty()),
        anchor: None,
        rows,
    }
}
