use super::*;

/// `CHROME-183`: no rule of the shell stylesheet reveals a control by
/// hover alone. Each one the scan finds shows under the keyboard focus
/// and on a touch screen too.
#[test]
fn no_rule_of_the_shell_reveals_a_control_by_hover_alone() {
    assert_eq!(hover_only(STYLES), Vec::<String>::new());
    // The add control of a Murmure section is a hover reveal the scan
    // reads.
    let css = uncommented(STYLES);
    assert!(rules(&css).iter().any(|r| {
        r.selectors
            .iter()
            .any(|s| s == ".murmure-section-head:hover .murmure-section-add")
    }));
}

/// The scan goes red on each missing twin, and passes a tooltip.
#[test]
fn the_scan_names_a_reveal_that_lacks_a_twin() {
    let base = ".row .act { opacity: 0; }\n.row:hover .act { opacity: 1; }\n";
    assert_eq!(hover_only(base), [".row:hover .act"]);
    let keyboard = format!("{base}.row:focus-within .act {{ opacity: 1; }}\n");
    assert_eq!(hover_only(&keyboard), [".row:hover .act"]);
    let both = format!("{keyboard}@media (hover: none) {{\n  .row .act {{ opacity: 1; }}\n}}\n");
    assert_eq!(hover_only(&both), Vec::<String>::new());
    let touch_alone = format!("{base}@media (hover: none) {{ .row .act {{ opacity: 1; }} }}\n");
    assert_eq!(hover_only(&touch_alone), [".row:hover .act"]);
    let tooltip = ".tip::after { opacity: 0; }\n.tip:hover::after { opacity: 1; }\n";
    assert_eq!(hover_only(tooltip), Vec::<String>::new());
    let colour = ".edge { display: none; }\n.edge:hover { background: red; }\n";
    assert_eq!(
        hover_only(colour),
        Vec::<String>::new(),
        "a colour reveals nothing"
    );
}
