//! The layout rule of a frame, one key per field (`TOILE-FEAT-009`).
//!
//! The keys lie in the map of the frame itself. The direction carries the
//! rule: with no direction the frame has none, whatever the other keys hold.
//! So a clear removes that key alone. A peer that changes the gap meanwhile
//! brings no rule back (`TOILE-FEAT-128`), and one that changes the direction
//! meanwhile finds its other fields (`TOILE-FEAT-129`).

use ambre_core::crdt::CrdtName as _;
use ambre_core::{Board, Px};
use ambre_crdt::Fields;
use loro::LoroValue;

use crate::logic::interop::Limits;
use crate::message::{Align, AutoLayout, CrossAlign, Direction, ElementKey, Padding, Sizing};

ambre_core::crdt_names! {
    /// The keys of a layout rule, in the map of a frame.
    pub(crate) enum LayoutKey: FieldKey {
        /// The code of the direction. No key means no rule.
        Direction = "layout_direction",
        /// The space between two members.
        Gap = "layout_gap",
        /// The four sides of the padding, whole.
        Padding = "layout_padding",
        /// The code of the alignment along the direction.
        Align = "layout_align",
        /// The code of the alignment across it.
        Cross = "layout_cross",
        /// The code of the sizing.
        Sizing = "layout_sizing",
    }
}

/// What a rule reads as where a field holds no key. Its values are part of
/// the format: a change here changes each stored board (`TOILE-372`).
const fn plain(direction: Direction) -> AutoLayout {
    AutoLayout {
        direction,
        gap: Px::<Board>::ZERO,
        padding: Padding::ZERO,
        align: Align::Start,
        cross: CrossAlign::Start,
        sizing: Sizing::Fixed,
    }
}

/// The rule the map of a frame holds. A field whose stored value this build
/// does not read has its default, and a direction it does not read is no rule.
pub(crate) fn read(map: &Fields<ElementKey>) -> Option<AutoLayout> {
    let LoroValue::I64(code) = stored(map, LayoutKey::Direction)? else {
        return None;
    };
    let mut rule = plain(match code {
        0 => Direction::Horizontal,
        1 => Direction::Vertical,
        2 => Direction::Wrap,
        _ => return None,
    });
    for &key in LayoutKey::ALL {
        if let Some(value) = stored(map, key) {
            let _ = take(&mut rule, key, &value);
        }
    }
    Some(rule)
}

/// Write the fields of `new` that differ from what the map reads as, and no
/// other. A frame with no rule takes each field of `new`, so a key left from
/// an earlier rule never comes back (`TOILE-FEAT-130`).
pub(crate) fn write(map: &Fields<ElementKey>, new: Option<&AutoLayout>) -> loro::LoroResult<()> {
    let Some(new) = new else {
        if stored(map, LayoutKey::Direction).is_some() {
            map.map().delete(LayoutKey::Direction.as_str())?;
        }
        return Ok(());
    };
    let held = read(map);
    let plain = plain(new.direction);
    for &key in LayoutKey::ALL {
        let wanted = value_of(new, key);
        if held.is_some_and(|held| value_of(&held, key) == wanted) {
            continue;
        }
        let old = stored(map, key);
        if key != LayoutKey::Direction && wanted == value_of(&plain, key) {
            if old.is_some() {
                map.map().delete(key.as_str())?;
            }
        } else if old.as_ref() != Some(&wanted) {
            map.map().insert(key.as_str(), wanted)?;
        }
    }
    Ok(())
}

/// The value the document holds for `key`, if any.
fn stored(map: &Fields<ElementKey>, key: LayoutKey) -> Option<LoroValue> {
    map.map().get(key.as_str())?.into_value().ok()
}

/// The value the document holds for field `key` of `rule`.
fn value_of(rule: &AutoLayout, key: LayoutKey) -> LoroValue {
    let code = |code: i64| code.into();
    match key {
        LayoutKey::Direction => code(match rule.direction {
            Direction::Horizontal => 0,
            Direction::Vertical => 1,
            Direction::Wrap => 2,
        }),
        LayoutKey::Gap => rule.gap.get().into(),
        LayoutKey::Padding => LoroValue::Binary(
            postcard::to_allocvec(&rule.padding)
                .unwrap_or_default()
                .into(),
        ),
        LayoutKey::Align => code(match rule.align {
            Align::Start => 0,
            Align::Center => 1,
            Align::End => 2,
            Align::SpaceBetween => 3,
        }),
        LayoutKey::Cross => code(match rule.cross {
            CrossAlign::Start => 0,
            CrossAlign::Center => 1,
            CrossAlign::End => 2,
        }),
        LayoutKey::Sizing => code(match rule.sizing {
            Sizing::Fixed => 0,
            Sizing::Hug => 1,
            Sizing::Fill => 2,
        }),
    }
}

/// Lay one stored value over `rule`, or answer `None` for a value this build
/// does not read, which changes nothing. A peer writes the value.
fn take(rule: &mut AutoLayout, key: LayoutKey, value: &LoroValue) -> Option<()> {
    match (key, value) {
        (LayoutKey::Direction, _) => {}
        (LayoutKey::Gap, LoroValue::Double(gap)) => rule.gap = length(Px::new(*gap))?,
        (LayoutKey::Padding, LoroValue::Binary(bytes)) => {
            let read: Padding = postcard::from_bytes(bytes).ok()?;
            rule.padding = Padding {
                top: length(read.top)?,
                right: length(read.right)?,
                bottom: length(read.bottom)?,
                left: length(read.left)?,
            };
        }
        (LayoutKey::Align, LoroValue::I64(code)) => {
            rule.align = match code {
                0 => Align::Start,
                1 => Align::Center,
                2 => Align::End,
                3 => Align::SpaceBetween,
                _ => return None,
            };
        }
        (LayoutKey::Cross, LoroValue::I64(code)) => {
            rule.cross = match code {
                0 => CrossAlign::Start,
                1 => CrossAlign::Center,
                2 => CrossAlign::End,
                _ => return None,
            };
        }
        (LayoutKey::Sizing, LoroValue::I64(code)) => {
            rule.sizing = match code {
                0 => Sizing::Fixed,
                1 => Sizing::Hug,
                2 => Sizing::Fill,
                _ => return None,
            };
        }
        _ => return None,
    }
    Some(())
}

/// A stored length, unless it is negative or no number. One wider than the
/// board reads as wide as the board, so no solved box leaves it
/// (`TOILE-384`).
fn length(px: Px<Board>) -> Option<Px<Board>> {
    (px.get().is_finite() && px.get() >= 0.0).then(|| Limits::default().clamp_coord(px))
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "layout_keys_tests.rs"]
mod tests;
