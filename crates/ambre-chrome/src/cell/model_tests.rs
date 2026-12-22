use ambre_core::{BorderPreset, CellHAlign};

use super::{BORDER_GRID, BORDER_LINES, h_align_face, preset_words};

/// The grid of borders holds eight presets, in the order of the mockup:
/// all, inner, outer, clear, then top, bottom, left and right (`CHROME-416`).
#[test]
fn the_grid_of_borders_holds_eight_presets_in_order() {
    use BorderPreset as B;
    assert_eq!(
        BORDER_GRID,
        [
            B::All,
            B::Inner,
            B::Outline,
            B::None,
            B::Top,
            B::Bottom,
            B::Left,
            B::Right
        ]
    );
}

/// Each preset of the grid names itself in its own tooltip.
#[test]
fn each_preset_of_the_grid_has_its_own_name() {
    for (at, preset) in BORDER_GRID.iter().enumerate() {
        for other in &BORDER_GRID[at + 1..] {
            assert_ne!(preset_words(*preset).en, preset_words(*other).en);
        }
    }
}

/// The line list offers each line once.
#[test]
fn the_line_list_offers_each_line_once() {
    for (at, (line, _)) in BORDER_LINES.iter().enumerate() {
        assert!(
            BORDER_LINES[at + 1..]
                .iter()
                .all(|(other, _)| other != line)
        );
    }
}

/// Auto shows the face of Left, the side a text draws on.
#[test]
fn auto_shows_the_face_of_left() {
    assert_eq!(
        h_align_face(CellHAlign::Auto).1.en,
        h_align_face(CellHAlign::Left).1.en
    );
}
