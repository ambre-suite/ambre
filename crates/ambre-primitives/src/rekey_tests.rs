use std::collections::BTreeSet;

use super::{Shape, past_modules, rekeyed};

const OLD: &str = "ambre-demo | src/logic/mod.rs | crate::logic | State.count | field | u32";
const NEW: &str =
    "ambre-demo | src/logic/state.rs | crate::logic::state | State.count | field | u32";

fn found(keys: &[&str]) -> BTreeSet<String> {
    keys.iter().map(|k| (*k).to_owned()).collect()
}

// A line whose item moved takes the new key, and keeps its category and note.
#[test]
fn a_moved_site_takes_its_new_key() {
    let text = format!("key\tcategory\tnote\n{OLD}\tlocal\ta counter\n");
    let out = rekeyed(&text, &found(&[NEW]), Shape::Site);
    assert_eq!(out.moved.to_string(), "1");
    assert_eq!(
        out.text,
        format!("key\tcategory\tnote\n{NEW}\tlocal\ta counter\n")
    );
}

// Two unlisted sites for one stale line are left to a hand edit.
#[test]
fn an_ambiguous_pair_is_reported_and_left() {
    let other = "ambre-demo | src/logic/other.rs | crate::logic::other | State.count | field | u32";
    let text = format!("{OLD}\tlocal\ta counter\n");
    let out = rekeyed(&text, &found(&[NEW, other]), Shape::Site);
    assert_eq!(out.moved.to_string(), "0");
    assert_eq!(out.ambiguous.len(), 1);
    assert_eq!(out.text, text);
}

// A site of another item is never paired, whatever its file.
#[test]
fn another_item_is_not_paired() {
    let other = "ambre-demo | src/logic/state.rs | crate::logic::state | State.total | field | u32";
    let text = format!("{OLD}\tlocal\ta counter\n");
    assert_eq!(
        rekeyed(&text, &found(&[other]), Shape::Site)
            .moved
            .to_string(),
        "0"
    );
}

// The modules of a function path drop, a type and a free function stay.
#[test]
fn the_modules_of_a_path_drop() {
    assert_eq!(
        past_modules("crate::unit::Px<Doc>::zoomed"),
        "Px<Doc>::zoomed"
    );
    assert_eq!(past_modules("crate::aead::open"), "open");
    assert_eq!(
        past_modules("crate::a::B<crate::c::D>::f"),
        "B<crate::c::D>::f"
    );
}
