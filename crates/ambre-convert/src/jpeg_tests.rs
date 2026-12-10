use super::*;

/// The segments of a JPEG up to its frame: a JFIF header, then a frame
/// of `width` by `height`.
fn header(marker: u8, width: u16, height: u16) -> Vec<u8> {
    let mut bytes = SOI.to_vec();
    bytes.extend_from_slice(&[0xFF, 0xE0, 0x00, 0x05, b'J', b'F', b'I']);
    bytes.extend_from_slice(&[0xFF, 0xC4, 0x00, 0x03, 0x00]);
    bytes.extend_from_slice(&[0xFF, marker, 0x00, 0x0B, 0x08]);
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&[0x01, 0x01, 0x11, 0x00]);
    bytes
}

fn bytes(file: Vec<u8>) -> Payload<FileBytes> {
    Payload::new(file)
}

#[test]
fn an_orientation_reads_back_from_its_exif_value() {
    for value in 1..=8 {
        assert_eq!(Orientation::of_exif(value).exif(), value);
    }
    assert_eq!(Orientation::of_exif(0), Orientation::Upright);
    assert_eq!(Orientation::of_exif(9), Orientation::Upright);
}

#[test]
fn the_frame_header_gives_the_stored_size() {
    for marker in [0xC0, 0xC1, 0xC2, 0xCF] {
        assert_eq!(
            stored_size(&bytes(header(marker, 4032, 3024))),
            Some(Size::new(Px::new(4032), Px::new(3024)))
        );
    }
}

#[test]
fn a_file_with_no_frame_or_of_no_area_has_no_size() {
    assert_eq!(stored_size(&bytes(header(0xC0, 0, 10))), None);
    assert_eq!(stored_size(&bytes(b"\x89PNG\r\n\x1a\n".to_vec())), None);
    assert_eq!(stored_size(&bytes(SOI.to_vec())), None);
    let mut cut = header(0xC0, 10, 10);
    cut.truncate(cut.len() - 8);
    assert_eq!(stored_size(&bytes(cut)), None);
    let mut scan_first = SOI.to_vec();
    scan_first.extend_from_slice(&[0xFF, SOS, 0x00, 0x02]);
    assert_eq!(stored_size(&bytes(scan_first)), None);
}
