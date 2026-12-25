use super::*;

/// A WebP file of `chunks`, each padded to an even length.
fn file(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let mut body = b"WEBP".to_vec();
    for (kind, data) in chunks {
        body.extend_from_slice(*kind);
        body.extend_from_slice(&(data.len() as u32).to_le_bytes());
        body.extend_from_slice(data);
        body.resize(body.len().next_multiple_of(2), 0);
    }
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

/// A `VP8X` chunk that announces `flags`, over a canvas of one pixel.
fn canvas(flags: u8) -> [u8; 10] {
    [flags, 0, 0, 0, 0, 0, 0, 0, 0, 0]
}

/// A WebP file loses its EXIF and its XMP, and no longer
/// announces them. Its pixels, its alpha and its colour profile stay.
#[test]
fn a_webp_leaves_without_its_place() {
    let source = file(&[
        (b"VP8X", &canvas(0x3C)),
        (b"ICCP", b"icc"),
        (b"VP8 ", b"pixels"),
        (b"EXIF", b"Paris"),
        (b"XMP ", b"<x>Paris</x>"),
    ]);
    let bare = file(&[
        (b"VP8X", &canvas(0x30)),
        (b"ICCP", b"icc"),
        (b"VP8 ", b"pixels"),
    ]);
    assert_eq!(stripped_in(&source), Some(bare.clone()));
    assert_eq!(stripped_in(&bare), Some(bare));
}

/// A WebP file its EXIF turns keeps the turn alone, so it shows as it was
/// taken.
#[test]
fn a_turned_webp_keeps_its_turn_alone() {
    let turn = orientation_segment(Orientation::Rotate90);
    let mut exif = turn[10..].to_vec();
    exif.extend_from_slice(b"Paris");
    for exif in [exif.clone(), [EXIF_ID.as_slice(), &exif].concat()] {
        let source = file(&[
            (b"VP8X", &canvas(0x08)),
            (b"VP8 ", b"pixels"),
            (b"EXIF", &exif),
        ]);
        let kept = file(&[
            (b"VP8X", &canvas(0x08)),
            (b"VP8 ", b"pixels"),
            (b"EXIF", &turn[10..]),
        ]);
        assert_eq!(stripped_in(&source), Some(kept));
    }
}

/// A file cut in a chunk, a chunk that names a length past the file, and a
/// file of another kind give no WebP back.
#[test]
fn a_file_that_is_no_whole_webp_is_refused() {
    let whole = file(&[(b"VP8 ", b"pixels")]);
    assert_eq!(stripped_in(&whole[..whole.len() - 3]), None);
    let mut long = whole.clone();
    long[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(stripped_in(&long), None);
    for other in [&b"notes"[..], b"", b"RIFF\0\0\0\0WAVEfmt "] {
        assert_eq!(stripped_in(other), None);
    }
}
