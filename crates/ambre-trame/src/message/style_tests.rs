use super::{CELL_FONT_SIZE_MAX, CellStyle, FontSize};

/// A cell size a peer stored past the cap reads as the cap, and a size
/// in range keeps its bytes (`CANVAS-088`).
#[test]
fn a_cell_size_past_the_cap_reads_as_the_cap() {
    let sized = |points| CellStyle {
        size: Some(FontSize::from_whole_points(points)),
        ..CellStyle::default()
    };
    let huge = postcard::to_allocvec(&sized(4000)).expect("encodes");
    let read = postcard::from_bytes::<CellStyle>(&huge).expect("decodes");
    assert_eq!(read.size, Some(CELL_FONT_SIZE_MAX));
    assert_eq!(CELL_FONT_SIZE_MAX.points(), 409.0);
    let twelve = postcard::to_allocvec(&sized(12)).expect("encodes");
    let read = postcard::from_bytes::<CellStyle>(&twelve).expect("decodes");
    assert_eq!(postcard::to_allocvec(&read).expect("encodes"), twelve);
}

/// A cell with no stored alignment sits at the bottom. A stored `Middle`
/// keeps its byte, so an existing document reads as it was written
/// (`TRAME-326`).
#[test]
fn a_cell_with_no_stored_alignment_sits_at_the_bottom() {
    use super::CellVAlign;
    assert_eq!(CellStyle::default().v_align, CellVAlign::Bottom);
    let bytes = |v: CellVAlign| postcard::to_allocvec(&v).expect("encodes");
    assert_eq!(bytes(CellVAlign::Top), [0]);
    assert_eq!(bytes(CellVAlign::Middle), [1]);
    assert_eq!(bytes(CellVAlign::Bottom), [2]);
    let read = postcard::from_bytes::<CellVAlign>(&[1]).expect("decodes");
    assert_eq!(read, CellVAlign::Middle);
}

/// The bytes a style record stores with every alignment, every line and a
/// coloured pen on each edge. The move of the cell values to the shared
/// toolkit keeps each byte (`CHROME-638`).
#[test]
fn the_shared_cell_values_keep_the_stored_bytes_of_a_style() {
    use super::{BorderLine, BorderPen, Borders, CellHAlign, CellVAlign};
    let pen = |line, colour| {
        Some(BorderPen {
            line,
            colour: Some(ambre_core::Rgb::from_bits(colour)),
        })
    };
    let lines = [
        BorderLine::Solid,
        BorderLine::Dashed,
        BorderLine::Dotted,
        BorderLine::Medium,
        BorderLine::Thick,
        BorderLine::Double,
    ];
    let mut stored = Vec::new();
    for (at, h_align) in [
        CellHAlign::Auto,
        CellHAlign::Left,
        CellHAlign::Centre,
        CellHAlign::Right,
    ]
    .into_iter()
    .enumerate()
    {
        let style = CellStyle {
            h_align,
            v_align: [CellVAlign::Top, CellVAlign::Middle, CellVAlign::Bottom][at % 3],
            borders: Borders {
                top: pen(lines[at], 0x11_22_33),
                right: pen(lines[at + 1], 0x44_55_66),
                bottom: pen(lines[at + 2], 0x77_88_99),
                left: (at > 0).then_some(BorderPen::default()),
            },
            ..CellStyle::default()
        };
        stored.extend(postcard::to_allocvec(&style).expect("encodes"));
    }
    assert_eq!(stored, GOLDEN);
}

/// Recorded before the move, from the types Trame then declared.
const GOLDEN: &[u8] = &[
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 179, 196, 68, 1, 1, 1, 230, 170, 145, 2, 1, 2, 1,
    153, 145, 222, 3, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 179, 196, 68, 1, 2, 1,
    230, 170, 145, 2, 1, 3, 1, 153, 145, 222, 3, 1, 0, 0, 0, 0, 0, 0, 2, 2, 0, 0, 0, 0, 0, 0, 0, 1,
    2, 1, 179, 196, 68, 1, 3, 1, 230, 170, 145, 2, 1, 4, 1, 153, 145, 222, 3, 1, 0, 0, 0, 0, 0, 0,
    3, 0, 0, 0, 0, 0, 0, 0, 0, 1, 3, 1, 179, 196, 68, 1, 4, 1, 230, 170, 145, 2, 1, 5, 1, 153, 145,
    222, 3, 1, 0, 0, 0, 0,
];
