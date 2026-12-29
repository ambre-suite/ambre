use super::*;

// The chord types are the tests' business now: the module itself reads
// every binding from the registry.
use ambre_commands::{Key, KeyBinding, KeyChar, ModifierKeys};

#[test]
fn tool_for_command_maps_every_tool_id() {
    assert_eq!(tool_for_command(TOOL_SELECT), Some(Tool::Select));
    assert_eq!(tool_for_command(TOOL_PEN), Some(Tool::Pen));
    assert_eq!(
        tool_for_command(TOOL_SHAPE),
        Some(Tool::Shape(DrawnShape::Rectangle))
    );
    assert_eq!(
        tool_for_command(TOOL_ELLIPSE),
        Some(Tool::Shape(DrawnShape::Ellipse))
    );
    assert_eq!(
        tool_for_command(TOOL_CONNECTOR),
        Some(Tool::Connector(ArrowPick::LastUsed))
    );
    assert_eq!(tool_for_command(TOOL_DRAW), Some(Tool::Draw));
    assert_eq!(
        tool_for_command(TOOL_STICKY),
        Some(Tool::Sticky(STICKY_DEFAULT_FILL))
    );
    assert_eq!(tool_for_command(TOOL_TEXT), Some(Tool::Text));
    assert_eq!(tool_for_command(TOOL_HAND), Some(Tool::Hand));
}

/// `TOILE-UI-409`: an id that names no tool arms no tool.
#[test]
fn tool_for_command_rejects_non_tool_ids() {
    // A non-tool Toile command (the Find panel opener) and an unknown id both
    // resolve to `None`, so the launcher never switches tools for them.
    assert_eq!(
        tool_for_command(StaticKey::<Commands>::new("toile.find.open")),
        None
    );
    assert_eq!(
        tool_for_command(StaticKey::<Commands>::new("nonsense")),
        None
    );
}

/// The creation bar presses the one tool the board holds, whatever its
/// sub-option.
#[test]
fn each_tool_names_the_command_that_arms_it() {
    for &id in TOOL_COMMANDS {
        let tool = tool_for_command(id).expect("a tool command arms a tool");
        assert_eq!(command_for_tool(tool), Some(id), "{id:?}");
    }
}

/// `CHROME-389`, `CHROME-390`: Insert folds the slide, the picture and the two
/// embeds, and Draw folds the pen and the highlighter. No other command
/// of the bar sits in a menu. Draw reads pressed while one of its tools
/// is armed; Insert never does.
#[test]
fn the_bar_folds_the_pen_and_the_highlighter_under_draw_and_the_embeds_under_insert() {
    use crate::ui::menu_bar::{EMBED_DOC, EMBED_WEB, INSERT_CHART, INSERT_PICTURE, NEW_SLIDE};
    assert_eq!(
        CreationMenu::ALL,
        [
            CreationMenu::Shapes,
            CreationMenu::Arrows,
            CreationMenu::Insert,
            CreationMenu::Draw
        ]
    );
    assert_eq!(CreationMenu::of(TOOL_PEN), Some(CreationMenu::Draw));
    assert_eq!(CreationMenu::of(TOOL_LASER), Some(CreationMenu::Draw));
    assert_eq!(
        CreationMenu::Insert.members(),
        [
            NEW_SLIDE,
            INSERT_CHART,
            INSERT_PICTURE,
            EMBED_WEB,
            EMBED_DOC
        ]
    );
    for id in [TOOL_SELECT, TOOL_DRAW, TOOL_STICKY, TOOL_COMMENT] {
        assert_eq!(CreationMenu::of(id), None, "{id:?} keeps its own button");
    }
    assert!(CreationMenu::Draw.holds(Tool::Pen));
    assert!(CreationMenu::Draw.holds(Tool::Laser));
    assert!(!CreationMenu::Draw.holds(Tool::Draw));
    assert!(!CreationMenu::Draw.holds(Tool::Comment));
    assert!(!CreationMenu::Insert.holds(Tool::Pen));
    assert_eq!(CreationMenu::Draw.words().en, "Draw");
    assert_eq!(CreationMenu::Insert.words().en, "Insert");
}

/// `CHROME-291`: Shapes folds the nine shapes in the order of the mockup, each
/// under its own command. Its button arms the last shape used, and reads
/// pressed under any shape.
#[test]
fn the_shapes_button_folds_the_nine_shapes_and_arms_the_last_one() {
    let mut shapes = Vec::new();
    for &id in CreationMenu::Shapes.members() {
        let tool = tool_for_command(id).expect("a shape arms a tool");
        assert!(CreationMenu::Shapes.holds(tool), "{id:?}");
        assert_eq!(command_for_tool(tool), Some(id));
        let Tool::Shape(shape) = tool else {
            panic!("{id:?} arms no shape");
        };
        assert_eq!(shape_offered(tool, DrawnShape::Rectangle), shape);
        assert_eq!(shape_offered(Tool::Select, shape), shape);
        shapes.push(shape);
    }
    assert_eq!(
        shapes,
        [
            DrawnShape::Rectangle,
            DrawnShape::Rounded,
            DrawnShape::Ellipse,
            DrawnShape::Triangle,
            DrawnShape::Flow(FlowShape::Diamond),
            DrawnShape::Flow(FlowShape::Parallelogram),
            DrawnShape::Flow(FlowShape::Cylinder),
            DrawnShape::Flow(FlowShape::Hexagon),
            DrawnShape::Line,
        ]
    );
    assert!(!CreationMenu::Shapes.holds(Tool::Frame));
    assert_eq!(CreationMenu::Shapes.words().en, "Shapes");
}

#[test]
fn tool_keys_round_trip_key_to_command_to_tool() {
    let mut keymap = Keymap::new();
    bind_tool_keys(&mut keymap);
    // Each chord resolves to its command, and the command maps back to the
    // expected tool. That is the full key -> command -> tool wiring, no
    // DOM.
    let cases = [
        ('v', TOOL_SELECT, Tool::Select),
        ('h', TOOL_HAND, Tool::Hand),
        ('r', TOOL_SHAPE, Tool::Shape(DrawnShape::Rectangle)),
        ('o', TOOL_ELLIPSE, Tool::Shape(DrawnShape::Ellipse)),
        ('f', TOOL_FRAME, Tool::Frame),
        ('a', TOOL_CONNECTOR, Tool::Connector(ArrowPick::LastUsed)),
        ('p', TOOL_DRAW, Tool::Draw),
        ('t', TOOL_TEXT, Tool::Text),
        ('n', TOOL_STICKY, Tool::Sticky(STICKY_DEFAULT_FILL)),
        ('b', TOOL_PEN, Tool::Pen),
        ('m', TOOL_COMMENT, Tool::Comment),
        ('l', TOOL_LASER, Tool::Laser),
    ];
    for (c, id, tool) in cases {
        let chord = KeyBinding::new(ModifierKeys::NONE, Key::Char(KeyChar::new(c)));
        assert_eq!(keymap.resolve(chord), Some(id), "chord {c} -> command");
        assert_eq!(tool_for_command(id), Some(tool), "command {c} -> tool");
    }
}

#[test]
fn tool_chords_are_distinct() {
    // No two tools share a chord (a collision would silently drop a tool from
    // the keyboard).
    let mut keymap = Keymap::new();
    bind_tool_keys(&mut keymap);
    let mut ids: Vec<StaticKey<Commands>> =
        ['v', 'h', 'r', 'o', 'f', 'a', 'p', 't', 'n', 'b', 'm', 'l']
            .into_iter()
            .filter_map(|c| {
                keymap.resolve(KeyBinding::new(
                    ModifierKeys::NONE,
                    Key::Char(KeyChar::new(c)),
                ))
            })
            .collect();
    // The seven shapes with no letter are picked from the menu.
    let keyless = [
        TOOL_ROUNDED,
        TOOL_TRIANGLE,
        TOOL_DIAMOND,
        TOOL_PARALLELOGRAM,
        TOOL_CYLINDER,
        TOOL_HEXAGON,
        TOOL_LINE,
        TOOL_ARROW_STRAIGHT,
        TOOL_ARROW_ELBOW,
        TOOL_ARROW_CURVED,
    ];
    assert!(!ids.iter().any(|id| keyless.contains(id)));
    assert_eq!(ids.len() + keyless.len(), TOOL_COMMANDS.len());
    ids.sort_by_key(|id| id.as_str());
    let bound = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), bound, "tool chords collide");
}

#[test]
fn cursor_reflects_the_active_tool() {
    assert_eq!(cursor_css(Tool::Select).0, "default");
    assert_eq!(cursor_css(Tool::Hand).0, "grab");
    assert_eq!(
        cursor_css(Tool::Sticky(STICKY_DEFAULT_FILL)).0,
        STICKY_CURSOR
    );
    assert!(STICKY_CURSOR.starts_with("url("));
    assert_eq!(cursor_css(Tool::Text).0, "crosshair");
    assert_eq!(
        cursor_css(Tool::Shape(DrawnShape::Rectangle)).0,
        "crosshair"
    );
    assert_eq!(cursor_css(Tool::Pen).0, "crosshair");
    assert_eq!(
        cursor_css(Tool::Connector(ArrowPick::LastUsed)).0,
        "crosshair"
    );
    assert_eq!(cursor_css(Tool::Draw).0, "crosshair");
}

#[test]
fn resize_cursor_uses_native_keywords_when_axis_aligned() {
    // Axis-aligned element (theta = 0): each handle keeps its native keyword.
    assert_eq!(
        resize_cursor(Handle::Nw, ambre_core::Radians::ZERO).as_ref(),
        "nwse-resize"
    );
    assert_eq!(
        resize_cursor(Handle::Se, ambre_core::Radians::ZERO).as_ref(),
        "nwse-resize"
    );
    assert_eq!(
        resize_cursor(Handle::Ne, ambre_core::Radians::ZERO).as_ref(),
        "nesw-resize"
    );
    assert_eq!(
        resize_cursor(Handle::Sw, ambre_core::Radians::ZERO).as_ref(),
        "nesw-resize"
    );
    assert_eq!(
        resize_cursor(Handle::N, ambre_core::Radians::ZERO).as_ref(),
        "ns-resize"
    );
    assert_eq!(
        resize_cursor(Handle::S, ambre_core::Radians::ZERO).as_ref(),
        "ns-resize"
    );
    assert_eq!(
        resize_cursor(Handle::E, ambre_core::Radians::ZERO).as_ref(),
        "ew-resize"
    );
    assert_eq!(
        resize_cursor(Handle::W, ambre_core::Radians::ZERO).as_ref(),
        "ew-resize"
    );
    assert_eq!(
        resize_cursor(Handle::Rotate, ambre_core::Radians::ZERO).as_ref(),
        ROTATE_CURSOR.as_str()
    );
    assert!(ROTATE_CURSOR.starts_with("url(\""));
    assert!(ROTATE_CURSOR.ends_with("grab"));
    // The Lucide glyph made it in, and its `"` were swapped for `'`. The only
    // double quotes left are the two wrapping the `url(...)` value.
    assert!(ROTATE_CURSOR.contains("<path"));
    assert_eq!(ROTATE_CURSOR.matches('"').count(), 2);
}

#[test]
fn resize_cursor_rotates_continuously_when_the_element_is_rotated() {
    use std::f64::consts::{FRAC_PI_2, FRAC_PI_6};
    // A rotated element yields a custom SVG cursor tilted to the exact angle,
    // not a native keyword. The E handle at a quarter turn points along 90 deg.
    let c = resize_cursor(Handle::E, ambre_core::Radians::new(FRAC_PI_2));
    assert!(
        c.starts_with("url(\""),
        "rotated resize cursor is a data URI"
    );
    assert!(
        c.contains("rotate(90 12 12)"),
        "tilted to the exact angle: {c}"
    );
    // It carries the move-arrow glyph and falls back to the nearest keyword.
    assert!(c.contains("<path"));
    assert!(c.ends_with("ns-resize"), "graceful native fallback: {c}");
    // Only the two `url("...")` quotes survive (paths were re-quoted to `'`).
    assert_eq!(c.matches('"').count(), 2);
    // An arbitrary (non-45) angle is honoured exactly: 30 deg for the E axis.
    let c = resize_cursor(Handle::E, ambre_core::Radians::new(FRAC_PI_6));
    assert!(c.contains("rotate(30 12 12)"), "{c}");
    // The rotate handle stays the rotation cursor regardless of angle.
    assert_eq!(
        resize_cursor(Handle::Rotate, ambre_core::Radians::new(FRAC_PI_6)).as_ref(),
        ROTATE_CURSOR.as_str()
    );
}

/// `TOILE-UI-410`: the note swatches are distinct opaque colours, the
/// default colour first.
#[test]
fn sticky_swatches_lead_with_the_default_and_are_distinct() {
    assert_eq!(STICKY_SWATCHES.first(), Some(&STICKY_DEFAULT_FILL));
    let mut seen = STICKY_SWATCHES.to_vec();
    seen.sort_unstable_by_key(|c| c.bits());
    seen.dedup();
    assert_eq!(seen.len(), STICKY_SWATCHES.len(), "swatch colours collide");
    // Every swatch is fully opaque (alpha = 0xFF), so a note is never
    // accidentally transparent.
    assert!(STICKY_SWATCHES.iter().all(|c| c.channels()[3] == 0xFF));
}

#[test]
fn editable_tag_guards_text_entry() {
    assert!(is_editable_tag("INPUT", Host::Plain));
    assert!(is_editable_tag("textarea", Host::Plain)); // case-insensitive
    assert!(is_editable_tag("DIV", Host::ContentEditable)); // contenteditable host
    assert!(!is_editable_tag("DIV", Host::Plain));
    assert!(!is_editable_tag("CANVAS", Host::Plain));
}
