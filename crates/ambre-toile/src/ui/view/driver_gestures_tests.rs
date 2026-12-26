//! What a drag, a wheel and a key do to the board, driven through the view.

use super::*;
use crate::message::DrawnShape;
use crate::ui::grid::SnapToGrid;

/// The commands that write to the board.
fn writes(rig: &mut Rig) -> Vec<ToileCommand> {
    let mut sent = rig.sent();
    sent.retain(ToileCommand::is_mutating);
    sent
}

/// `TOILE-UI-008`: a drag that draws, moves or resizes sends nothing on its
/// way, and one command on its release.
#[test]
fn a_gesture_sends_its_one_command_on_release() {
    type Is = fn(&ToileCommand) -> bool;
    let gestures: [(Tool, (f64, f64), Is); 3] = [
        (Tool::Shape(DrawnShape::Rectangle), (400.0, 300.0), |c| {
            matches!(c, ToileCommand::DrawShape { .. })
        }),
        (Tool::Select, (50.0, 50.0), |c| {
            matches!(c, ToileCommand::MoveElements { .. })
        }),
        (Tool::Select, (A.x1, A.y1), |c| {
            matches!(c, ToileCommand::ResizeElement { .. })
        }),
    ];
    for (tool, from, is) in gestures {
        let mut rig = Rig::with_stickies(&[("a", A)]);
        rig.click(50.0, 50.0);
        rig.frame();
        rig.sent();
        rig.view.set_tool(tool);
        let at = rig.screen(from.0, from.1);
        rig.press(at);
        for by in [10.0, 40.0] {
            rig.input(InputEvent::PointerMove {
                at: pointer(at.0 + by, at.1 + by),
            });
        }
        assert!(writes(&mut rig).is_empty(), "{tool:?} at {from:?} wrote");
        rig.release((at.0 + 40.0, at.1 + 40.0));
        let sent = writes(&mut rig);
        assert!(matches!(&sent[..], [one] if is(one)), "{from:?}: {sent:?}");
    }
}

/// `TOILE-UI-008`: a drag of the rotate handle of a group sends nothing on its
/// way, and one rotation of the group on its release.
#[test]
fn a_drag_of_the_handle_of_a_group_sends_one_rotation() {
    let mut group = sticky("g", A);
    group.kind = ElementKind::Group;
    group.geom = crate::message::DisplayGeom::Group;
    let mut rig = Rig::new();
    rig.show(vec![DisplayNode::Element(group)]);
    rig.view.selection = vec![eid("g")];
    rig.frame();
    rig.sent();
    let knob = crate::ui::tool::rotate_handle_point(crate::ui::tool::world_rect_to_screen(
        A,
        &rig.view.cam,
    ));
    rig.press((knob.x, knob.y));
    rig.input(InputEvent::PointerMove {
        at: pointer(knob.x + 60.0, knob.y + 20.0),
    });
    assert!(writes(&mut rig).is_empty(), "the drag wrote");
    rig.release((knob.x + 60.0, knob.y + 20.0));
    let sent = writes(&mut rig);
    assert!(
        matches!(&sent[..], [ToileCommand::RotateElement { id, radians }]
            if *id == eid("g") && radians.get() > 0.0),
        "{sent:?}"
    );
}

/// `TOILE-UI-026`: the Hand, `Space` and the middle button each move the board
/// by the drag, here at twice the size.
#[test]
fn each_way_to_pan_moves_the_board_by_the_drag() {
    for way in ["hand", "space", "middle"] {
        let mut rig = Rig::with_stickies(&[("a", A)]);
        rig.view.cam.zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(2.0);
        let before = rig.screen(0.0, 0.0);
        let mut button = PointerButton::Primary;
        match way {
            "hand" => rig.view.set_tool(Tool::Hand),
            "space" => {
                rig.key(Key::Space, ModifierKeys::NONE);
            }
            _ => button = PointerButton::Auxiliary,
        }
        let mods = ModifierKeys::NONE;
        rig.input(InputEvent::PointerDown {
            at: pointer(300.0, 200.0),
            button,
            mods,
        });
        rig.input(InputEvent::PointerMove {
            at: pointer(370.0, 160.0),
        });
        rig.input(InputEvent::PointerUp {
            at: pointer(370.0, 160.0),
            button,
            mods,
        });
        let after = rig.screen(0.0, 0.0);
        let moved = (after.0 - before.0, after.1 - before.1);
        assert!(
            (moved.0 - 70.0).abs() < 1e-6 && (moved.1 + 40.0).abs() < 1e-6,
            "{way}: {moved:?}"
        );
        assert!(rig.view.selection.is_empty(), "{way} selects nothing");
    }
}

/// `TOILE-UI-027`: in the automatic mode, a notch of a mouse zooms and a glide
/// of a trackpad pans, each read from its own event.
#[test]
fn the_automatic_mode_reads_each_wheel() {
    let mut rig = Rig::new();
    for (delta, mode, zooms) in [
        ((0.0, 120.0), 0, true),
        ((3.0, 2.0), 0, false),
        ((0.0, 3.0), 1, true),
        ((-5.0, 4.0), 0, false),
    ] {
        let (zoom, at) = (rig.view.cam.zoom, rig.screen(40.0, 40.0));
        wheel(&mut rig, delta, mode, ModifierKeys::NONE);
        assert_eq!(rig.view.cam.zoom != zoom, zooms, "{delta:?}");
        assert_ne!(rig.screen(40.0, 40.0), at, "{delta:?} moved nothing");
    }
}

/// `ZOOM-003`: in the mouse mode the wheel zooms about the pointer.
#[test]
fn the_mouse_wheel_zooms_about_the_pointer() {
    let mut rig = Rig::new();
    rig.view.pointer_mode = PointerMode::Mouse;
    rig.input(InputEvent::PointerMove {
        at: pointer(300.0, 220.0),
    });
    let under = rig.view.cam.screen_to_world() * kurbo::Point::new(300.0, 220.0);
    let zoom = rig.view.cam.zoom;
    wheel(&mut rig, (0.0, -120.0), 0, ModifierKeys::NONE);
    assert!(rig.view.cam.zoom > zoom);
    let (x, y) = rig.screen(under.x, under.y);
    assert!((x - 300.0).abs() < 1e-3 && (y - 220.0).abs() < 1e-3);
}

/// `TOILE-UI-466`: with the snap on, a drawn shape, a note and a text land on
/// the grid the board shows. With it off, each lands where the pointer goes.
#[test]
fn what_a_tool_places_lands_on_the_grid() {
    let note = Tool::Sticky(Rgba::from_bits(0xFEF0_8AFF));
    for tool in [Tool::Shape(DrawnShape::Rectangle), note, Tool::Text] {
        for snap in [SnapToGrid::On, SnapToGrid::Off] {
            let mut rig = Rig::new();
            rig.view.set_snap(snap);
            rig.view.set_tool(tool);
            match tool {
                Tool::Shape(_) => drag(&mut rig, (13.0, 27.0), (151.0, 94.0)),
                _ => rig.click(13.0, 27.0),
            }
            let step = rig.view.snap_step().map(|step| step.get());
            assert_eq!(step.is_some(), snap == SnapToGrid::On);
            let sent = writes(&mut rig);
            let at = match &sent[..] {
                [ToileCommand::CreateElement { at, .. }] => *at,
                [ToileCommand::DrawShape { area, .. }] => area.rect.origin(),
                _ => panic!("{tool:?}: {sent:?}"),
            };
            let corner = (at.x, at.y);
            match step {
                Some(step) => assert_eq!((at.x % step, at.y % step), (0.0, 0.0), "{tool:?}"),
                None => assert_eq!(corner, (13.0, 27.0), "{tool:?}"),
            }
        }
    }
}

/// `TOILE-UI-009`, `TOILE-UI-257`: `Escape` during a placement drops it and
/// gives the board back to Select, so the release and the next click place
/// nothing.
#[test]
fn escape_drops_a_placement_and_gives_select_back() {
    let mut rig = Rig::new();
    rig.view.set_tool(Tool::Shape(DrawnShape::Rectangle));
    let at = rig.screen(0.0, 0.0);
    rig.press(at);
    rig.input(InputEvent::PointerMove {
        at: pointer(at.0 + 60.0, at.1 + 60.0),
    });
    rig.key(Key::Escape, ModifierKeys::NONE);
    rig.release((at.0 + 60.0, at.1 + 60.0));
    rig.click(200.0, 200.0);
    assert!(writes(&mut rig).is_empty());
    assert_eq!(rig.view.machine.tool(), Tool::Select);
}

/// `TOILE-UI-062`: a click beside a text under edit writes it once and closes
/// its editor.
#[test]
fn a_click_beside_the_editor_writes_and_closes() {
    let mut rig = Rig::with_stickies(&[("a", A)]);
    rig.click(50.0, 50.0);
    rig.double_click(50.0, 50.0);
    rig.type_text("!");
    assert!(rig.view.editor.is_some());
    rig.click(500.0, 300.0);
    rig.paint();
    assert!(rig.view.editor.is_none());
    let sent = writes(&mut rig);
    assert!(
        matches!(&sent[..], [ToileCommand::SetText { id, text, .. }]
            if id == &eid("a") && text.text() == "hi!"),
        "{sent:?}"
    );
}

/// `TOILE-351`, `TOILE-043`: over a selected arrow, `Delete` and the keys of
/// the paint order send the arrow.
#[test]
fn the_keys_act_on_a_selected_arrow() {
    let bracket = |name| Key::from_dom(name).expect("a key of the browser");
    let (one, end) = (ModifierKeys::PRIMARY, ModifierKeys::PRIMARY_SHIFT);
    for (key, mods) in [
        (Key::Delete, ModifierKeys::NONE),
        (bracket("["), one),
        (bracket("]"), one),
        (bracket("["), end),
        (bracket("]"), end),
    ] {
        let mut rig = with_arrow(&[("a", A)]);
        rig.click(200.0, 300.0);
        rig.sent();
        let took = rig.key(key, mods);
        assert!(took, "{key:?} over {:?}", rig.view.arrows);
        let sent = writes(&mut rig);
        let [one] = &sent[..] else {
            panic!("{key:?}: {sent:?}");
        };
        let said = format!("{one:?}");
        assert!(said.contains("\"c\"") && !said.contains("\"a\""), "{said}");
    }
}
