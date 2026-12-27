// ambre-trame/src/logic/cond_spread.rs
//
// The conditional formats that read their whole range: the scales, the bar and
// the rankings (`trame-cell-styles`, section 3). Each draws a cell by the
// place of its number among the numbers of the range.
//
// Such a rule needs one pass over its whole range. The state keeps what the
// pass found until a value or a line of the workbook moves, so a scroll reads
// no cell twice (`TRAME-431`).

use super::hash::HashMap;
use super::*;
use crate::logic::formula::engine::EngineRevision;
use crate::message::{CellBar, CondFormatKind, CondStyle, Percent, Ranks, Weight};
use ambre_core::id::CondFormat;
use ambre_core::{Bounded, Count, Rgb, Seq, UnitFraction};

/// What a rule draws over a cell: a style, and the bar of a bar rule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Painted {
    pub(super) style: CondStyle,
    pub(super) bar: Option<CellBar>,
    /// The colour of a text that names none, over the fill of a scale. Nobody
    /// picked that fill for the text, and a theme may draw the text light
    /// (`TRAME-UI-335`).
    pub(super) ink: Option<Rgb>,
}

impl Painted {
    /// A style alone.
    pub(super) const fn plain(style: CondStyle) -> Self {
        Self {
            style,
            bar: None,
            ink: None,
        }
    }

    /// A fill alone.
    fn fill(bg: Rgb) -> Self {
        Self {
            style: CondStyle {
                fg: None,
                bg: Some(bg),
                bold: Weight::Regular,
            },
            bar: None,
            ink: Some(bg.initials_ink()),
        }
    }
}

/// What the pass over the range of a rule leaves to place one number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Spread {
    /// Two colours, on the lowest and the highest number.
    Scale2 { low: Stop, high: Stop },
    /// Three colours, the second on the median.
    Scale3 { low: Stop, middle: Stop, high: Stop },
    /// The two ends the bars are drawn between, zero among them.
    Bar { low: f64, high: f64, color: Rgb },
    /// The numbers no lower than this one.
    AtLeast(f64),
    /// The numbers no higher than this one.
    AtMost(f64),
}

/// A colour of a scale, on the number it stands on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Stop {
    at: f64,
    color: Rgb,
}

impl Spread {
    /// What `rule` finds in `numbers`, the finite numbers of its range in any
    /// order. `None` for a rule of another kind, and for one that marks none.
    fn of(rule: &CondFormatKind, mut numbers: Vec<f64>) -> Option<Self> {
        let (low, high) = numbers.iter().fold((f64::MAX, f64::MIN), |(low, high), n| {
            (low.min(*n), high.max(*n))
        });
        let stop = |at, color: &Rgb| Stop { at, color: *color };
        if numbers.is_empty() {
            return None;
        }
        match rule {
            CondFormatKind::ColorScale2 {
                min_color,
                max_color,
            } => Some(Self::Scale2 {
                low: stop(low, min_color),
                high: stop(high, max_color),
            }),
            CondFormatKind::ColorScale3 {
                min_color,
                mid_color,
                max_color,
            } => Some(Self::Scale3 {
                low: stop(low, min_color),
                middle: stop(median(&mut numbers)?, mid_color),
                high: stop(high, max_color),
            }),
            CondFormatKind::DataBar { color } => Some(Self::Bar {
                low: low.min(0.0),
                high: high.max(0.0),
                color: *color,
            }),
            CondFormatKind::TopN(count) => highest(&mut numbers, marked(*count)).map(Self::AtLeast),
            CondFormatKind::BottomN(count) => {
                lowest(&mut numbers, marked(*count)).map(Self::AtMost)
            }
            CondFormatKind::TopNPercent(share) => {
                let count = share_of(numbers.len(), *share);
                highest(&mut numbers, count).map(Self::AtLeast)
            }
            CondFormatKind::BottomNPercent(share) => {
                let count = share_of(numbers.len(), *share);
                lowest(&mut numbers, count).map(Self::AtMost)
            }
            _ => None,
        }
    }

    /// What the rule draws over a cell that holds `number`, `style` being the
    /// one a ranking gives. `None` for a number a ranking does not mark.
    pub(super) fn paint(&self, number: f64, style: CondStyle) -> Option<Painted> {
        match self {
            Self::Scale2 { low, high } => Some(Painted::fill(blended(*low, *high, number))),
            Self::Scale3 { low, middle, high } => {
                let (from, to) = if number < middle.at {
                    (*low, *middle)
                } else {
                    (*middle, *high)
                };
                Some(Painted::fill(blended(from, to, number)))
            }
            Self::Bar { low, high, color } => {
                let (zero, end) = (share(*low, *high, 0.0), share(*low, *high, number));
                let (from, to) = if number < 0.0 {
                    (end, zero)
                } else {
                    (zero, end)
                };
                Some(Painted {
                    style: CondStyle {
                        fg: None,
                        bg: None,
                        bold: Weight::Regular,
                    },
                    bar: Some(CellBar {
                        from,
                        to,
                        color: *color,
                    }),
                    ink: None,
                })
            }
            Self::AtLeast(least) => (number >= *least).then_some(Painted::plain(style)),
            Self::AtMost(most) => (number <= *most).then_some(Painted::plain(style)),
        }
    }
}

/// How far `number` lies from `low` to `high`, zero when the two are one. The
/// halves keep the distance finite whatever the two ends.
fn share(low: f64, high: f64, number: f64) -> Bounded<UnitFraction> {
    let width = high / 2.0 - low / 2.0;
    let share = ((number / 2.0 - low / 2.0) / width) as f32;
    // Zero over zero is no number, and reads as zero.
    Bounded::<UnitFraction>::new(share.clamp(0.0, 1.0)).unwrap_or(Bounded::<UnitFraction>::MIN)
}

/// The colour of `number` between two stops, channel by channel.
fn blended(from: Stop, to: Stop, number: f64) -> Rgb {
    let t = share(from.at, to.at, number).get();
    let [r, g, b] = from.color.channels();
    let [to_r, to_g, to_b] = to.color.channels();
    let mixed = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
    Rgb::from_channels(mixed(r, to_r), mixed(g, to_g), mixed(b, to_b))
}

/// The middle number, or halfway between the two middle ones.
fn median(numbers: &mut [f64]) -> Option<f64> {
    let half = numbers.len() / 2;
    let even = numbers.len().is_multiple_of(2);
    if half >= numbers.len() {
        return None;
    }
    let (below, upper, _) = numbers.select_nth_unstable_by(half, f64::total_cmp);
    let upper = *upper;
    if !even {
        return Some(upper);
    }
    let lower = below.iter().copied().max_by(f64::total_cmp)?;
    Some(lower.midpoint(upper))
}

/// The `count`-th highest number, or the lowest one when there are fewer.
fn highest(numbers: &mut [f64], count: usize) -> Option<f64> {
    let nth = count.min(numbers.len()).checked_sub(1)?;
    let (_, found, _) = numbers.select_nth_unstable_by(nth, |a, b| b.total_cmp(a));
    Some(*found)
}

/// The `count`-th lowest number, or the highest one when there are fewer.
fn lowest(numbers: &mut [f64], count: usize) -> Option<f64> {
    let nth = count.min(numbers.len()).checked_sub(1)?;
    let (_, found, _) = numbers.select_nth_unstable_by(nth, f64::total_cmp);
    Some(*found)
}

/// The numbers a ranking of `count` cells marks.
fn marked(count: Count<Ranks>) -> usize {
    usize::try_from(count.get()).unwrap_or(usize::MAX)
}

/// The numbers a ranking of `share` percent marks among `len`, rounded down
/// as Excel does. A share above zero marks one at least.
fn share_of(len: usize, share: Bounded<Percent>) -> usize {
    let share = f64::from(share.get());
    if share > 0.0 {
        ((len as f64 * share / 100.0) as usize).max(1)
    } else {
        0
    }
}

/// What the passes of the sheet on screen found, for one revision of its
/// values and its lines.
#[derive(Debug, Default)]
pub(super) struct Spreads {
    revision: Seq<EngineRevision>,
    held: HashMap<Id<CondFormat>, Held>,
}

/// What one pass found, and what it was asked.
#[derive(Debug)]
struct Held {
    rect: CellRect,
    rule: CondFormatKind,
    spread: Option<Spread>,
}

impl TrameState {
    /// What the pass over the range of `rule` finds. A second call reads no
    /// cell while no value and no line moved (`TRAME-431`).
    pub(super) fn spread_of(&self, rule: &super::cond_formats::Conditional) -> Option<Spread> {
        let revision = self.engine.revision();
        let mut spreads = self.spreads.borrow_mut();
        if spreads.revision != revision {
            spreads.revision = revision;
            spreads.held.clear();
        }
        if let Some(held) = spreads.held.get(&rule.id)
            && held.rect == rule.rect
            && held.rule == rule.rule
        {
            // Each test checks the kept result against a new pass.
            #[cfg(test)]
            assert_eq!(held.spread, self.pass_over(rule), "the pass kept is stale");
            return held.spread;
        }
        let spread = self.pass_over(rule);
        spreads.held.insert(
            rule.id.clone(),
            Held {
                rect: rule.rect,
                rule: rule.rule.clone(),
                spread,
            },
        );
        spread
    }

    /// Read every number of the range of `rule`, up to the last line of the
    /// sheet. Never inlined: the budget of the pass counts in it by name.
    #[inline(never)]
    fn pass_over(&self, rule: &super::cond_formats::Conditional) -> Option<Spread> {
        let used = self.index.used_range()?;
        if !rule.rect.overlaps(used) {
            return None;
        }
        let last = CellPos::new(
            rule.rect.bottom_right.row.min(used.bottom_right.row),
            rule.rect.bottom_right.col.min(used.bottom_right.col),
        );
        let read = CellRect::spanning(rule.rect.top_left, last);
        let numbers = self
            .engine
            .numbers(read.cells().map(|at| self.active_cell_id(at)));
        Spread::of(&rule.rule, numbers)
    }
}

#[cfg(test)]
#[path = "cond_spread_tests.rs"]
mod tests;
