//! The looks of the style list (`features/ambre-spec-prose-style-management.md
//! section 4`).

use super::style_looks;
use crate::logic::document;
use crate::logic::document::sheet::read_sheet;
use crate::logic::styles::tests::{fresh, made_style};
use crate::message::StyleId;
use ambre_core::{Slant, Weight};

/// `PROSE-STYLE-012`: the list reads a look for every built-in and every
/// style of the document. A heading reads bold and larger than the body, a
/// quote italic, and a style made of a plain paragraph reads as the body.
#[test]
fn each_row_reads_the_look_of_its_style() {
    let (mut state, _, _, anchor, focus) = fresh();
    let lead = made_style(&mut state, anchor, focus, "Lead");
    let sheet = read_sheet(&state.doc, &state.roots);
    let defaults = document::read_defaults(&state.doc, &state.roots);
    let looks = style_looks(&sheet, &defaults);
    let look = |id: &str| {
        looks
            .iter()
            .find(|l| l.style == StyleId::new(id.to_owned()))
            .cloned()
            .expect("the list reads a look for each style")
    };
    let body = look("body");
    let h1 = look("heading-1");
    assert_eq!(body.weight, Weight::Regular);
    assert_eq!(h1.weight, Weight::Bold);
    assert!(
        h1.size.points() > body.size.points(),
        "a heading reads larger"
    );
    assert_eq!(look("quote").slant, Slant::Italic);
    let own = look(lead.as_str());
    assert_eq!((own.weight, own.size), (body.weight, body.size));
}
