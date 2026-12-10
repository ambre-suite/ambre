use super::*;

fn run(unit: &str, count: usize) -> String {
    unit.repeat(count)
}

/// `P52`: a misnested formatting element closes alone, so a run of
/// `<b><div></b>` deepens the count as it deepens the tree.
#[test]
fn a_misnested_formatting_run_is_too_deep() {
    assert!(too_deep(&run("<b><div></b>", 50_000)));
    assert!(!too_deep(&run("<b><i>x</i></b>", 50_000)));
}

/// `P52`: ruby elements outside a `ruby` nest and count; inside one each
/// closes the one before.
#[test]
fn a_run_of_ruby_elements_counts_outside_a_ruby_alone() {
    assert!(too_deep(&run("<rt>", 50_000)));
    let ruby = format!("<ruby>{}</ruby>", run("a<rt>b<rp>c", 50_000));
    assert!(!too_deep(&ruby));
}

/// A nesting under the cap reads whole, and one past it is refused.
#[test]
fn the_cap_holds_on_plain_nesting() {
    let shallow = format!("{}x{}", run("<div>", DEPTH_MAX), run("</div>", DEPTH_MAX));
    assert!(!too_deep(&shallow));
    let deep = format!(
        "{}x{}",
        run("<div>", DEPTH_MAX + 1),
        run("</div>", DEPTH_MAX + 1)
    );
    assert!(too_deep(&deep));
}
