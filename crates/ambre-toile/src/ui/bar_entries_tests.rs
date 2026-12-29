use super::super::menu::{self, GroupHeld, LockMix};
use super::super::style::{Mix, StyleModel, Styled};
use super::*;
use crate::message::ElementKind;
use ambre_core::Count;

/// The model of the elements `kinds`, whose locks are `locks`.
fn over(kinds: &[ElementKind], locks: LockMix) -> StyleModel {
    let lone = match kinds {
        &[kind] => Some(panel::Lone {
            kind,
            text: String::new(),
        }),
        _ => None,
    };
    StyleModel {
        chart: None,
        wire: None,
        base: Default::default(),
        mixed: Default::default(),
        on: Styled::Elements(Vec::new()),
        placement: None,
        lone,
        kinds: kinds.to_vec(),
        drawn_size: None,
        text: None,
        marks: Default::default(),
        layout: None,
        combines: Default::default(),
        locks,
    }
}

fn bar(locks: LockMix) -> FloatBar {
    FloatBar {
        at: Default::default(),
        count: Count::new(1),
        groups: GroupHeld::NoGroup,
        locks,
        fill: None,
        mixed: Default::default(),
        lead: None,
    }
}

/// `TOILE-UI-606`: no entry stands twice, since its value is its key. A line
/// stands between two parts alone.
#[test]
fn an_entry_stands_once_and_a_line_between_two_parts() {
    let note = ElementKind::Sticky;
    for kinds in [&[note][..], &[note, note]] {
        for locks in [LockMix::Unlocked, LockMix::Locked, LockMix::Both] {
            let bar = FloatBar {
                lead: Some(menu::DUPLICATE),
                ..bar(locks)
            };
            let entries = bar_entries(Some(&over(kinds, locks)), &bar);
            let once: ambre_core::hash::HashSet<_> = entries.iter().collect();
            assert_eq!(once.len(), entries.len(), "{entries:?}");
            let line = |e: &BarEntry| matches!(e, BarEntry::Rule(_));
            assert!(!entries.first().is_some_and(line) && !entries.last().is_some_and(line));
            assert!(!entries.windows(2).any(|two| two.iter().all(line)));
        }
    }
}

/// `TOILE-UI-606`: the word stands right after the colour that differs, and
/// adds nothing else to the bar.
#[test]
fn a_mixed_colour_adds_its_word_alone() {
    let note = ElementKind::Sticky;
    let model = over(&[note, note], LockMix::Unlocked);
    let plain = bar_entries(Some(&model), &bar(LockMix::Unlocked));
    let mut mixed = bar(LockMix::Unlocked);
    mixed.mixed.fill = Mix::Mixed;
    let mut shown = bar_entries(Some(&model), &mixed);
    assert_eq!(shown.remove(1), BarEntry::Mixed(panel::FILL));
    assert_eq!(shown, plain);
}
