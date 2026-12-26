//! What the board shows after each key that acts on a selection, over a real
//! Logic state.

use super::*;
use crate::message::LockState;
use ambre_commands::{KeyState, ModifierFold as _};

/// One key, with the accelerator, with `Shift`, or alone.
fn stroke(name: &str) -> (Key, Flags<ModifierKeys>) {
    let (rest, primary) = match name.strip_prefix("Ctrl+") {
        Some(rest) => (rest, KeyState::Held),
        None => (name, KeyState::Released),
    };
    let (rest, shift) = match rest.strip_prefix("Shift+") {
        Some(rest) => (rest, KeyState::Held),
        None => (rest, KeyState::Released),
    };
    let mods = ModifierKeys::NONE.ctrl_if(primary).shift_if(shift);
    (Key::from_dom(rest).expect("a key of the browser"), mods)
}

/// The board of [`Wired::selecting`] at 100 %, which shows its three
/// rectangles.
fn board(selected: usize) -> Wired {
    let mut wired = Wired::selecting(selected);
    wired
        .rig
        .view
        .apply_menu_command(crate::ui::menu_bar::ZOOM_RESET);
    wired.settle();
    wired
}

/// The rectangles of [`Wired::selecting`] from the back to the front, one
/// letter each, `a` on the left. A copy is a capital, `*` marks a locked one
/// and `+` a member of a group.
fn shown(wired: &Wired) -> String {
    let mut out = String::new();
    for element in wired.elements() {
        if element.kind == ElementKind::Group {
            continue;
        }
        let letter = match element.bounds.x0 {
            x if x < 0.5 => 'a',
            x if x < 199.5 => 'A',
            x if x < 200.5 => 'b',
            x if x < 449.5 => 'B',
            x if x < 450.5 => 'c',
            _ => 'C',
        };
        out.push(letter);
        if element.locked == LockState::Locked {
            out.push('*');
        }
        if element.group.is_some() {
            out.push('+');
        }
    }
    out
}

/// `TOILE-UI-545`: each key acts on the board it is pressed over. The first
/// column is the number of selected rectangles, then the keys, then the board
/// after them.
#[test]
fn each_key_of_the_board_changes_what_it_shows() {
    let cases: [(usize, &[&str], &str); 17] = [
        (2, &[], "abc"),
        (2, &["Ctrl+d"], "abcAB"),
        (2, &["Ctrl+d", "Ctrl+z"], "abc"),
        (2, &["Ctrl+d", "Ctrl+z", "Ctrl+Shift+Z"], "abcAB"),
        (2, &["Ctrl+d", "Ctrl+z", "Ctrl+y"], "abcAB"),
        (2, &["Ctrl+g"], "a+b+c"),
        (2, &["Ctrl+g", "Ctrl+Shift+G"], "abc"),
        (2, &["Delete"], "c"),
        (2, &["Backspace"], "c"),
        (2, &["Delete", "Ctrl+z"], "abc"),
        (0, &["Ctrl+a", "Delete"], ""),
        (1, &["Ctrl+]"], "bac"),
        (1, &["Ctrl+Shift+]"], "bca"),
        (1, &["Ctrl+Shift+]", "Ctrl+["], "bac"),
        (1, &["Ctrl+Shift+]", "Ctrl+Shift+["], "abc"),
        (2, &["Ctrl+Shift+L"], "a*b*c"),
        (0, &["Ctrl+d", "Ctrl+g", "Delete", "Ctrl+]"], "abc"),
    ];
    for (selected, keys, after) in cases {
        let mut wired = board(selected);
        for name in keys {
            let (key, mods) = stroke(name);
            wired.rig.input(InputEvent::Key { key, mods });
            wired.settle();
        }
        assert_eq!(shown(&wired), after, "{keys:?} over {selected} selected");
    }
}

/// `TOILE-UI-545`: the same keys sent in one frame, before the Logic thread
/// answers any of them, leave the same board.
#[test]
fn keys_typed_faster_than_the_board_answers_all_act() {
    let cases: [(usize, &[&str], &str); 5] = [
        (2, &["Ctrl+d", "Ctrl+z"], "abc"),
        (2, &["Ctrl+d", "Ctrl+z", "Ctrl+y"], "abcAB"),
        (1, &["Ctrl+]", "Ctrl+]"], "bca"),
        (1, &["Ctrl+Shift+]", "Delete"], "bc"),
        (2, &["Ctrl+g", "Delete"], "c"),
    ];
    for (selected, keys, after) in cases {
        let mut wired = board(selected);
        for name in keys {
            let (key, mods) = stroke(name);
            wired.rig.input(InputEvent::Key { key, mods });
        }
        wired.settle();
        assert_eq!(shown(&wired), after, "{keys:?} over {selected} selected");
    }
}

/// `TOILE-UI-546`: a group takes the place of its members in the selection,
/// and the members take it back once ungrouped. The menu then offers the act
/// that comes next. A selection made before the answer stands.
#[test]
fn a_group_and_an_ungroup_select_what_they_leave() {
    let mut wired = board(2);
    let members = wired.rig.view.selection.clone();
    let press = |wired: &mut Wired, name| {
        let (key, mods) = stroke(name);
        wired.rig.input(InputEvent::Key { key, mods });
        wired.settle();
    };
    press(&mut wired, "Ctrl+g");
    let [group] = wired.rig.view.selection.as_slice() else {
        panic!("not one group: {:?}", wired.rig.view.selection);
    };
    let group = group.clone();
    assert!(!members.contains(&group));
    press(&mut wired, "Ctrl+Shift+G");
    assert_eq!(wired.rig.view.selection, members);

    // Another element selected before the answer comes.
    let other = wired
        .elements()
        .into_iter()
        .map(|element| element.id)
        .find(|id| !members.contains(id))
        .expect("the third rectangle");
    let (key, mods) = stroke("Ctrl+g");
    wired.rig.input(InputEvent::Key { key, mods });
    wired.rig.view.selection = vec![other.clone()];
    wired.settle();
    assert_eq!(shown(&wired), "a+b+c");
    assert_eq!(wired.rig.view.selection, [other]);
}

/// One way to copy the selection of a board.
type Copying<'a> = &'a dyn Fn(&mut Wired);

/// `TOILE-UI-548`: each way to copy elements selects the copies, so a second
/// copy starts from the first, and one undo takes one copy back.
#[test]
fn each_way_to_copy_selects_the_copies() {
    let key = |wired: &mut Wired, name: &str| {
        let (key, mods) = stroke(name);
        wired.rig.input(InputEvent::Key { key, mods });
    };
    let ways: [(&str, Copying<'_>); 3] = [
        ("the chord", &|wired| key(wired, "Ctrl+d")),
        ("the entry", &|wired| {
            wired
                .rig
                .view
                .apply_menu_command(crate::ui::menu::DUPLICATE);
        }),
        ("the paste", &|wired| {
            let copied = wired.rig.view.poll_clipboard().or_else(|| {
                wired.rig.view.apply_menu_command(crate::ui::menu::COPY);
                wired.settle();
                wired.rig.view.poll_clipboard()
            });
            let copied = copied.expect("the copy");
            wired.rig.view.paste_clipboard(copied, PasteSource::Own);
        }),
    ];
    for (way, copy) in ways {
        let mut wired = board(2);
        let originals = wired.rig.view.selection.clone();
        copy(&mut wired);
        wired.settle();
        let first = wired.rig.view.selection.clone();
        assert_eq!(first.len(), 2, "{way} selects {first:?}");
        assert!(first.iter().all(|id| !originals.contains(id)), "{way}");
        copy(&mut wired);
        wired.settle();
        let second = wired.rig.view.selection.clone();
        assert_eq!(second.len(), 2, "{way} selects {second:?}");
        assert!(second.iter().all(|id| !first.contains(id)), "{way}");
        assert_eq!(wired.elements().len(), 7, "{way} copied the copies");
        key(&mut wired, "Ctrl+z");
        wired.settle();
        assert_eq!(wired.elements().len(), 5, "one undo of {way}");
    }
}

/// `TOILE-UI-548`: the copy of a group is one selected group, and a selection
/// made before the answer stands.
#[test]
fn a_copied_group_is_selected_as_one_and_a_later_selection_stands() {
    let mut wired = board(2);
    for name in ["Ctrl+g", "Ctrl+d"] {
        let (key, mods) = stroke(name);
        wired.rig.input(InputEvent::Key { key, mods });
        wired.settle();
    }
    assert_eq!(shown(&wired), "a+b+cA+B+");
    let [_] = wired.rig.view.selection.as_slice() else {
        panic!("not one group: {:?}", wired.rig.view.selection);
    };
    let (key, mods) = stroke("Ctrl+d");
    wired.rig.input(InputEvent::Key { key, mods });
    wired.rig.view.selection = Vec::new();
    wired.settle();
    assert!(wired.rig.view.selection.is_empty());
}
