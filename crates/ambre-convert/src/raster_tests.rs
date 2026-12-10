use super::*;

fn bytes(file: &[u8]) -> Payload<FileBytes> {
    Payload::new(file.to_vec())
}

/// A PNG header of `width` by `height`: the signature and the `IHDR`.
fn png_header(width: u32, height: u32) -> Vec<u8> {
    let mut out = PNG_SIGNATURE.to_vec();
    out.extend_from_slice(&13u32.to_be_bytes());
    out.extend_from_slice(b"IHDR");
    out.extend_from_slice(&width.to_be_bytes());
    out.extend_from_slice(&height.to_be_bytes());
    out.extend_from_slice(&[8, 6, 0, 0, 0]);
    out
}

#[test]
fn a_png_header_gives_its_size_and_a_broken_one_none() {
    assert_eq!(
        png_size(&bytes(&png_header(4032, 3024))),
        Some(Size::new(Px::new(4032), Px::new(3024)))
    );
    assert_eq!(png_size(&bytes(&png_header(0, 3))), None);
    assert_eq!(png_size(&bytes(&PNG_SIGNATURE)), None);
    let mut other = png_header(3, 3);
    other[12..16].copy_from_slice(b"tEXt");
    assert_eq!(png_size(&bytes(&other)), None);
    assert_eq!(png_size(&bytes(b"GIF89a\x03\x00\x03\x00")), None);
}

#[test]
fn a_gif_header_gives_its_logical_screen_and_a_broken_one_none() {
    for signature in GIF_SIGNATURES {
        let mut file = signature.to_vec();
        file.extend_from_slice(&[0x40, 0x01, 0xF0, 0x00]);
        assert!(is_gif(&bytes(&file)));
        assert_eq!(
            gif_size(&bytes(&file)),
            Some(Size::new(Px::new(320), Px::new(240)))
        );
    }
    assert_eq!(gif_size(&bytes(b"GIF89a\x00\x00\x01\x00")), None);
    assert_eq!(gif_size(&bytes(b"GIF89a\x01")), None);
    assert_eq!(gif_size(&bytes(&png_header(3, 3))), None);
}
