use super::{BorderLine, BorderPen, CellEdges, CellHAlign, CellVAlign};

/// The variant order of each stored value is its byte (`CHROME-638`).
#[test]
fn each_stored_cell_value_keeps_its_byte() {
    let byte = |v: &dyn erased::Encode| v.bytes();
    assert_eq!(byte(&CellHAlign::Auto), [0]);
    assert_eq!(byte(&CellHAlign::Right), [3]);
    assert_eq!(byte(&CellHAlign::Justify), [4]);
    assert_eq!(byte(&CellVAlign::Bottom), [2]);
    assert_eq!(byte(&BorderLine::Double), [5]);
    assert_eq!(
        byte(&BorderPen {
            line: BorderLine::Thick,
            colour: None,
        }),
        [4, 0]
    );
}

/// The four edges make the whole set, and no edge is another.
#[test]
fn the_four_edges_make_the_whole_set() {
    let four = [
        CellEdges::TOP,
        CellEdges::RIGHT,
        CellEdges::BOTTOM,
        CellEdges::LEFT,
    ];
    let all = four
        .iter()
        .fold(CellEdges::NONE, |set, edge| set.with(*edge));
    assert_eq!(all, CellEdges::ALL);
    for (at, edge) in four.iter().enumerate() {
        for other in &four[at + 1..] {
            assert!(!edge.contains(*other));
        }
    }
}

mod erased {
    /// A value encoded the way Trame stores it.
    pub trait Encode {
        fn bytes(&self) -> Vec<u8>;
    }
    impl<T: serde::Serialize> Encode for T {
        fn bytes(&self) -> Vec<u8> {
            postcard::to_allocvec(self).expect("encodes")
        }
    }
}
