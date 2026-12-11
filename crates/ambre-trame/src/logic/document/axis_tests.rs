use super::*;
use crate::logic::default_sheet;

fn uid(peer: u64, counter: u32) -> Uid {
    Uid {
        peer: ambre_core::PeerId::new(peer),
        counter: ambre_core::IdCounter::new(counter),
    }
}

/// A document whose row list holds `values`, raw.
fn rows_of(values: &[String]) -> (LoroDoc, SheetIndex) {
    let doc = LoroDoc::new();
    let sheet = default_sheet();
    let list = Axes::of(&doc, &sheet).list::<Row>();
    for value in values {
        list.push(value.as_str()).unwrap();
    }
    doc.commit();
    let index = Axes::of(&doc, &sheet).index();
    (doc, index)
}

/// A uid the list holds twice reads as one line, at the slot of its
/// element with the smallest element id.
#[test]
fn a_repeated_uid_reads_as_one_line_at_its_smallest_element() {
    let line = uid(7, 1);
    let late = Element::derived(line, ElementId::minted(uid(9, 4)));
    let early = Element::derived(line, ElementId::minted(uid(3, 8)));
    let other = Element::minted(uid(1, 0));
    let (_doc, index) = rows_of(&[late.spell(), other.spell(), early.spell()]);
    let view = index.rows();
    assert_eq!(view.len(), Len::<Row>::new(2));
    assert_eq!(view.lines().as_slice(), &[uid(1, 0), line]);
    assert_eq!(view.element(Pos::<Row>::new(1)), Some(early));
    assert_eq!(view.hidden(), Len::<Slot>::new(1));
    assert!(early.id < late.id);
    // Both elements are live, so a reference bound to either reads the line.
    assert_eq!(view.pos_of_element(&late), Some(Pos::<Row>::new(1)));
    assert_eq!(view.pos_of_element(&early), Some(Pos::<Row>::new(1)));
    // An element the list never held reads no line, whatever uid it names.
    let gone = Element::derived(line, ElementId::minted(uid(5, 5)));
    assert_eq!(view.pos_of_element(&gone), None);
}

/// A delete removes every element of the uid, and a move moves the
/// visible one alone.
#[test]
fn a_delete_drops_every_element_and_a_move_moves_the_visible_one() {
    let line = uid(7, 1);
    let late = Element::derived(line, ElementId::minted(uid(9, 4)));
    let early = Element::derived(line, ElementId::minted(uid(3, 8)));
    let a = Element::minted(uid(1, 0));
    let b = Element::minted(uid(1, 1));
    let (doc, _) = rows_of(&[a.spell(), late.spell(), b.spell(), early.spell()]);
    let sheet = default_sheet();
    let axes = Axes::of(&doc, &sheet);
    // Shown: a, b, line. Move the line to the top.
    axes.move_line::<Row>(Pos::new(2), Pos::new(0)).unwrap();
    let index = axes.index();
    assert_eq!(index.row_ids().as_slice(), &[line, uid(1, 0), uid(1, 1)]);
    assert_eq!(index.rows().hidden(), Len::<Slot>::new(1));
    axes.delete::<Row>(&mut None, Pos::new(0)).unwrap();
    let index = axes.index();
    assert_eq!(index.row_ids().as_slice(), &[uid(1, 0), uid(1, 1)]);
    assert_eq!(index.rows().hidden(), Len::<Slot>::ZERO);
}

/// A derived element reads back from its canonical spelling alone.
#[test]
fn a_derived_element_reads_back_from_its_canonical_spelling_alone() {
    let element = Element::derived(uid(0xab, 2), ElementId::minted(uid(1, 3)));
    assert_eq!(Element::parse(&element.spell()), Some(element));
    assert_eq!(element.spell().len(), 51);
    for form in [
        "00000000000000ab_00000002#1_3",
        "00000000000000ab_00000002#",
        "00000000000000ab_00000002#00000000000000ab_00000002",
    ] {
        assert_eq!(Element::parse(form), None, "{form}");
    }
}
