use super::*;

/// What the `image` crate reads in `tiff`, as an EXIF value.
fn by_image(tiff: &[u8]) -> u16 {
    image::metadata::Orientation::from_exif_chunk(tiff).map_or(1, |turn| turn.to_exif().into())
}

/// An EXIF block of two entries, the orientation the second, in the byte
/// order `big` names.
fn block(big: bool, value: u16) -> Vec<u8> {
    let short = |n: u16| {
        if big {
            n.to_be_bytes()
        } else {
            n.to_le_bytes()
        }
    };
    let long = |n: u32| {
        if big {
            n.to_be_bytes()
        } else {
            n.to_le_bytes()
        }
    };
    let mut out = if big { b"MM".to_vec() } else { b"II".to_vec() };
    out.extend(short(42));
    out.extend(long(8));
    out.extend(short(2));
    for (tag, held) in [(0x010F, 7), (0x0112, value)] {
        out.extend(short(tag));
        out.extend(short(3));
        out.extend(long(1));
        out.extend(short(held));
        out.extend(short(0));
    }
    out
}

/// The reader answers what the `image` crate answers, on each value of the
/// tag. So it does on a block cut at any byte, or with any byte changed.
#[test]
fn the_orientation_reads_as_the_image_crate_reads_it() {
    for big in [true, false] {
        for value in 0..=10 {
            let whole = block(big, value);
            assert_eq!(exif_orientation(&whole).exif(), by_image(&whole));
            for cut in 0..whole.len() {
                let part: Vec<u8> = whole.iter().copied().take(cut).collect();
                assert_eq!(exif_orientation(&part).exif(), by_image(&part), "cut {cut}");
            }
            for at in 0..whole.len() {
                for byte in 0..=u8::MAX {
                    let mut other = whole.clone();
                    if let Some(held) = other.get_mut(at) {
                        *held = byte;
                    }
                    assert_eq!(
                        exif_orientation(&other).exif(),
                        by_image(&other),
                        "byte {at} set to {byte}"
                    );
                }
            }
        }
    }
}
