use super::*;
use crate::logic::test_support::rect;
use ambre_core::PeerId;
#[cfg(not(target_arch = "wasm32"))]
use proptest::prelude::*;

/// Ask for one format more over A1, greater than `value`.
fn add(state: &mut TrameState, value: &str) {
    state.handle_command(TrameCommand::AddCondFormat {
        sheet_id: state.active_sheet.clone(),
        range: rect(0, 0, 0, 0),
        rule: CondFormatKind::GreaterThan(value.to_owned()),
        style: CondStyle {
            fg: None,
            bg: None,
            bold: crate::message::Weight::Bold,
        },
    });
}

/// The values of the formats of the sheet, in the order they draw in.
fn order(state: &TrameState) -> String {
    let value = |rule: Conditional| match rule.rule {
        CondFormatKind::GreaterThan(value) => value,
        other => panic!("another rule: {other:?}"),
    };
    state.cond_formats().into_iter().map(value).collect()
}

/// The id of the format greater than `value`.
fn id(state: &TrameState, value: &str) -> Id<CondFormat> {
    let holds =
        |rule: &Conditional| matches!(&rule.rule, CondFormatKind::GreaterThan(v) if v == value);
    let mut rules = state.cond_formats().into_iter();
    rules.find(holds).expect("the format").id
}

fn shift(state: &mut TrameState, value: &str, side: RuleSide, other: &str) -> TrameOutcome {
    state.handle_command(TrameCommand::MoveCondFormat {
        sheet_id: state.active_sheet.clone(),
        id: id(state, value),
        side,
        other: id(state, other),
    })
}

fn remove(state: &mut TrameState, value: &str) {
    state.handle_command(TrameCommand::RemoveCondFormat {
        sheet_id: state.active_sheet.clone(),
        id: id(state, value),
    });
}

/// `TRAME-421`: a new format draws after every other one, older ones gone
/// or not.
#[test]
fn a_new_format_draws_last() {
    let mut state = TrameState::new();
    for value in ["1", "2", "3"] {
        add(&mut state, value);
    }
    remove(&mut state, "1");
    remove(&mut state, "2");
    add(&mut state, "4");
    assert_eq!(order(&state), "34");
}

/// `TRAME-423`: a move puts a format beside another one in one undo item, and
/// one that changes nothing writes nothing.
#[test]
fn a_format_moves_beside_another_one() {
    let mut state = TrameState::new();
    for value in ["1", "2", "3"] {
        add(&mut state, value);
    }
    for (value, side, other, after) in [
        ("3", RuleSide::Before, "2", "132"),
        ("1", RuleSide::After, "2", "321"),
        ("1", RuleSide::Before, "3", "132"),
    ] {
        shift(&mut state, value, side, other);
        assert_eq!(order(&state), after);
    }
    assert!(
        shift(&mut state, "1", RuleSide::Before, "3")
            .update
            .is_none()
    );
    assert!(
        shift(&mut state, "1", RuleSide::Before, "1")
            .update
            .is_none()
    );
    state.handle_command(TrameCommand::Undo);
    assert_eq!(order(&state), "321");
}

/// `TRAME-422`: a save brings back a format a peer removed meanwhile, and
/// keeps the place of one that is still there.
#[test]
fn a_save_brings_back_a_format_a_peer_removed() {
    let mut ana = TrameState::new();
    for value in ["1", "2"] {
        add(&mut ana, value);
    }
    let mut bob = TrameState::with_peer(PeerId::new(9));
    bob.apply_remote_snapshot(&ana.export_snapshot());
    let opened = id(&ana, "1");
    let save = |state: &mut TrameState, value: &str| {
        state.handle_command(TrameCommand::UpdateCondFormat {
            sheet_id: state.active_sheet.clone(),
            id: opened.clone(),
            range: rect(0, 0, 0, 0),
            rule: CondFormatKind::GreaterThan(value.to_owned()),
            style: CondStyle {
                fg: None,
                bg: None,
                bold: crate::message::Weight::Bold,
            },
        });
    };
    save(&mut ana, "7");
    assert_eq!(order(&ana), "72");
    bob.apply_remote_snapshot(&ana.export_snapshot());
    remove(&mut bob, "7");
    ana.apply_remote_snapshot(&bob.export_snapshot());
    assert_eq!(order(&ana), "2");
    save(&mut ana, "8");
    assert_eq!(order(&ana), "28");
}

#[cfg(not(target_arch = "wasm32"))]
proptest! {
    /// `TRAME-423`: whatever the ranks, the ones a move settles on keep the
    /// new order.
    #[test]
    fn a_move_settles_on_ranks_that_keep_the_order(
        mut held in proptest::collection::vec(
            prop_oneof![-3_i64..3, Just(i64::MIN), Just(i64::MAX), any::<i64>()],
            1..8,
        ),
        from in 0_usize..8,
        to in 0_usize..8,
    ) {
        held.sort_unstable();
        // Each rule is its place among the ids: a tie draws in that order.
        let mut rules: Vec<(usize, i64)> = held.into_iter().enumerate().collect();
        let (from, to) = (from % rules.len(), to % rules.len());
        let moved = rules.remove(from);
        rules.insert(to, moved);
        let held: Vec<i64> = rules.iter().map(|(_, rank)| *rank).collect();
        let ranks = settled(&held, to);
        let mut drawn: Vec<(i64, usize)> =
            ranks.iter().zip(&rules).map(|(rank, (id, _))| (*rank, *id)).collect();
        drawn.sort_unstable();
        prop_assert_eq!(
            drawn.iter().map(|(_, id)| *id).collect::<Vec<_>>(),
            rules.iter().map(|(id, _)| *id).collect::<Vec<_>>()
        );
    }
}
