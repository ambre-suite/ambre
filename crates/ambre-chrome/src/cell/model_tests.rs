use ambre_core::{BorderPreset, CellHAlign};

use super::{BORDER_GRID, BORDER_LINES, h_align_face, preset_words};

/// The grid of borders holds ten presets: those of the whole range,
/// then those of one side and the clear (`CHROME-416`).
#[test]
fn the_grid_of_borders_holds_ten_presets_in_order() {
    use BorderPreset as B;
    assert_eq!(
        BORDER_GRID,
        [
            B::All,
            B::Inner,
            B::InnerHorizontal,
            B::InnerVertical,
            B::Outline,
            B::Top,
            B::Bottom,
            B::Left,
            B::Right,
            B::None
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

/// The sources of the shared cell component, each with its name.
const SOURCES: [(&str, &str); 5] = [
    ("mod.rs", include_str!("mod.rs")),
    ("actions.rs", include_str!("actions.rs")),
    ("controls.rs", include_str!("controls.rs")),
    ("glyphs.rs", include_str!("glyphs.rs")),
    ("model.rs", include_str!("model.rs")),
];

/// The shared cell component names neither application, nor a container or
/// a message of either (`CHROME-635`). Each word is matched in any case.
#[test]
fn the_shared_cell_component_names_no_application() {
    const NAMES: [&str; 8] = [
        "prose",
        "trame",
        "tableedit",
        "stylepatch",
        "borderedit",
        "loro",
        "tree",
        "register",
    ];
    for (file, source) in SOURCES {
        let lower = source.to_lowercase();
        for name in NAMES {
            assert!(!lower.contains(name), "{file} names {name}");
        }
    }
}

/// The neutral cell look never reaches a document (`CHROME-636`): the
/// toolkit links no CRDT and no encoder, and the cell component derives no
/// stored form.
#[test]
fn the_neutral_cell_look_has_no_stored_form() {
    let manifest = include_str!("../../Cargo.toml");
    for dependency in ["ambre-crdt", "loro", "serde", "postcard", "bincode"] {
        assert!(
            !manifest.contains(dependency),
            "the toolkit depends on {dependency}"
        );
    }
    for (file, source) in SOURCES {
        for word in ["Serialize", "Deserialize", "Encode", "Decode"] {
            assert!(!source.contains(word), "{file} derives {word}");
        }
    }
}
