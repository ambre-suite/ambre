use super::{Canvases, CommandNames, Commands, StaticKey};

#[test]
fn a_command_name_prints_its_bare_words_and_its_old_debug_form() {
    let name = StaticKey::<CommandNames>::new("typing");
    assert_eq!(name.to_string(), "typing");
    assert_eq!(format!("{name:?}"), "CommandName(\"typing\")");
}

#[test]
fn a_key_prints_its_kind_and_a_canvas_id_its_bare_text() {
    assert_eq!(StaticKey::<Canvases>::CONTENT.to_string(), "ambre-canvas");
    assert_eq!(
        format!("{:?}", StaticKey::<Canvases>::new("x")),
        "CanvasId(\"x\")"
    );
    assert_eq!(
        format!("{:?}", StaticKey::<Commands>::new("a.b")),
        "CommandId(\"a.b\")"
    );
}

#[test]
fn each_new_kind_prints_its_own_name() {
    use super::{AssetPaths, Attributes, CssClasses, StorageKeys};
    let asset = StaticKey::<AssetPaths>::new("/fonts/a.ttf");
    assert_eq!(format!("{asset:?}"), "AssetPath(\"/fonts/a.ttf\")");
    assert_eq!(asset.to_string(), "/fonts/a.ttf");
    assert_eq!(
        format!("{:?}", StaticKey::<StorageKeys>::new("a.b")),
        "StorageKey(\"a.b\")"
    );
    assert_eq!(
        format!("{:?}", StaticKey::<CssClasses>::new("c")),
        "CssClass(\"c\")"
    );
    assert_eq!(
        format!("{:?}", StaticKey::<Attributes>::new("data-x")),
        "AttributeName(\"data-x\")"
    );
}

#[test]
fn a_constant_key_stands_in_a_pattern() {
    const BOLD: StaticKey<Commands> = StaticKey::<Commands>::new("bold");
    assert!(matches!(StaticKey::<Commands>::new("bold"), BOLD));
}
