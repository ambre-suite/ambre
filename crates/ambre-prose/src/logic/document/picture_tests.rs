use super::*;
use crate::message::{Orientation, PictureShown};
use ambre_core::{Count, Octets};
use std::io::Cursor;
use std::sync::Arc;

fn address(digit: char) -> Validated<ContentHash> {
    Validated::<ContentHash>::parse(digit.to_string().repeat(64)).expect("a hex digit")
}

/// The JPEG marker that opens the scan.
const SOS: u8 = 0xDA;

/// A decoded picture of `octets` bytes.
fn picture(octets: usize) -> Arc<DecodedPicture> {
    Arc::new(DecodedPicture {
        pixels: Payload::new(vec![0; octets]),
        size: Size::new(Px::new(1), Px::new(1)),
    })
}

fn cap() -> usize {
    usize::try_from(CACHE_CAP.get()).expect("the cap fits a usize")
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::RgbaImage::new(width, height)
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .expect("a PNG encodes");
    bytes
}

/// `PROSE-FEAT-054`: the cap counts decoded bytes, not entries. Two
/// pictures that fit stay; a third that tips the total over evicts.
#[test]
fn the_cap_counts_decoded_bytes_not_entries() {
    let mut cache = PictureCache::default();
    let third = cap() / 3;
    for digit in ['a', 'b'] {
        cache.want(&address(digit));
        assert!(cache.insert(&address(digit), picture(third)).is_empty());
    }
    cache.want(&address('c'));
    assert!(cache.insert(&address('c'), picture(third)).is_empty());
    cache.want(&address('d'));
    let evicted = cache.insert(&address('d'), picture(third));
    assert_eq!(evicted, [address('a')], "one entry leaves, by bytes");
    assert!(cache.held() <= CACHE_CAP);
}

/// `PROSE-FEAT-223`, `PROSE-FEAT-286`: the least recently painted goes
/// first, and eviction stops once the total fits.
#[test]
fn eviction_takes_the_least_recently_painted_and_stops_when_it_fits() {
    let mut cache = PictureCache::default();
    let half = cap() / 2;
    cache.want(&address('a'));
    cache.insert(&address('a'), picture(half - 1));
    cache.want(&address('b'));
    cache.insert(&address('b'), picture(half - 1));
    // `a` is painted again, so `b` is now the older.
    cache.want(&address('a'));
    cache.want(&address('c'));
    let evicted = cache.insert(&address('c'), picture(3));
    assert_eq!(evicted, [address('b')]);
    assert!(matches!(cache.shown(&address('a')), PictureShown::Ready(_)));
}

/// `PROSE-FEAT-224`: one entry larger than the whole cap is kept.
#[test]
fn one_entry_stands_even_over_the_cap() {
    let mut cache = PictureCache::default();
    cache.want(&address('a'));
    assert!(cache.insert(&address('a'), picture(cap() + 1)).is_empty());
    assert!(matches!(cache.shown(&address('a')), PictureShown::Ready(_)));
}

/// `PROSE-FEAT-055`: a transfer in flight is never evicted, however old.
#[test]
fn a_transfer_in_flight_is_never_evicted() {
    let mut cache = PictureCache::default();
    cache.want(&address('a'));
    cache.want(&address('b'));
    cache.insert(&address('b'), picture(cap() / 2 + 1));
    cache.want(&address('c'));
    let evicted = cache.insert(&address('c'), picture(cap() / 2 + 1));
    assert_eq!(evicted, [address('b')]);
    assert!(cache.is_loading(&address('a')));
}

/// `PROSE-FEAT-057`: a failed address is not asked again by a paint.
#[test]
fn a_failed_picture_is_not_asked_again_by_a_paint() {
    let mut cache = PictureCache::default();
    assert_eq!(cache.want(&address('a')), Want::Fetch);
    cache.fail(&address('a'), MediaFailure::Unavailable);
    assert_eq!(cache.want(&address('a')), Want::Held);
    assert_eq!(
        cache.shown(&address('a')),
        PictureShown::Failed(MediaFailure::Unavailable)
    );
    cache.forget(&address('a'));
    assert_eq!(cache.want(&address('a')), Want::Fetch);
}

/// `PROSE-FEAT-058`, `PROSE-FEAT-059`: zero is refused, a huge size is
/// clamped, and a fraction is rounded.
#[test]
fn a_zero_side_is_refused_and_a_huge_one_clamped() {
    let size = |w: f32, h: f32| Size::new(Px::<Doc>::new(w), Px::<Doc>::new(h));
    assert_eq!(clamp_display(size(0.0, 10.0)), Err(ResizeRefusal::NoArea));
    assert_eq!(clamp_display(size(10.0, 0.2)), Err(ResizeRefusal::NoArea));
    assert_eq!(
        clamp_display(size(f32::NAN, 10.0)),
        Err(ResizeRefusal::NoArea)
    );
    assert_eq!(clamp_display(size(9_000.0, 10.4)), Ok(size(4096.0, 10.0)));
}

/// `PROSE-FEAT-214`, `PROSE-FEAT-215`: the dimension that moved most
/// drives, the other follows the decoded ratio, else the stored one.
#[test]
fn a_locked_resize_follows_the_side_that_moved_most() {
    let size = |w: f32, h: f32| Size::new(Px::<Doc>::new(w), Px::<Doc>::new(h));
    let stored = size(200.0, 100.0);
    let decoded = Some(Size::new(Px::<Image>::new(400), Px::<Image>::new(100)));
    // The width moved by 100, the height by 10: the width drives.
    assert_eq!(
        locked_size(size(300.0, 110.0), stored, AspectLock::Locked, decoded),
        size(300.0, 75.0)
    );
    // The height moved most, the stored ratio follows with no decode.
    assert_eq!(
        locked_size(size(210.0, 200.0), stored, AspectLock::Locked, None),
        size(400.0, 200.0)
    );
    assert_eq!(
        locked_size(size(210.0, 200.0), stored, AspectLock::Free, None),
        size(210.0, 200.0)
    );
}

/// `PROSE-FEAT-314`, `PROSE-FEAT-315`: a header past the source bound is
/// refused before any decode. A picture past the cache edge is held at
/// it, its ratio kept.
#[test]
fn a_source_past_the_bound_is_refused_and_a_large_one_scaled_down() {
    assert_eq!(
        decode_here(&media(&png(8193, 1))).map(|p| p.size),
        Err(MediaFailure::Undecodable)
    );
    let decoded = decode_here(&media(&png(4096, 1024))).expect("a PNG decodes");
    assert_eq!(decoded.size, Size::new(Px::new(2048), Px::new(512)));
    assert_eq!(decoded.held(), Count::<Octets>::new(2048 * 512 * 4));
    let small = decode_here(&media(&png(3, 2))).expect("a PNG decodes");
    assert_eq!(small.size, Size::new(Px::new(3), Px::new(2)));
    assert_eq!(
        decode_here(&media(b"not a picture")),
        Err(MediaFailure::Undecodable).map(|p: DecodedPicture| p)
    );
}

/// `PROSE-FEAT-317`: a picture wider than the column is drawn at the
/// column's width, its ratio kept.
#[test]
fn a_picture_wider_than_the_column_is_scaled_to_it() {
    let size = |w: f32, h: f32| Size::new(Px::<Doc>::new(w), Px::<Doc>::new(h));
    assert_eq!(
        laid_size(size(1248.0, 400.0), Px::new(624.0)),
        size(624.0, 200.0)
    );
    assert_eq!(
        laid_size(size(300.0, 400.0), Px::new(624.0)),
        size(300.0, 400.0)
    );
}

/// A JPEG of `width` by `height` pixels, written by the encoder.
pub(crate) fn jpeg(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    let picture = image::RgbImage::from_fn(width, height, |x, y| {
        image::Rgb([(x * 40) as u8, (y * 40) as u8, 128])
    });
    image::codecs::jpeg::JpegEncoder::new_with_quality(Cursor::new(&mut bytes), 90)
        .encode_image(&picture)
        .expect("a JPEG encodes");
    bytes
}

/// One JPEG segment of `marker` holding `payload`.
fn segment(marker: u8, payload: &[u8]) -> Vec<u8> {
    let len = u16::try_from(payload.len() + 2).expect("a short segment");
    let mut out = vec![0xFF, marker];
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(payload);
    out
}

/// An EXIF block, big-endian: IFD0 holds the orientation, the camera's
/// make and a pointer to a GPS IFD, which holds a latitude reference.
fn exif_with_gps(orientation: u16) -> Vec<u8> {
    let mut tiff = b"MM\x00\x2a\x00\x00\x00\x08".to_vec();
    // IFD0 at 8: three entries.
    tiff.extend_from_slice(&3u16.to_be_bytes());
    let entry = |tag: u16, kind: u16, count: u32, value: [u8; 4]| {
        let mut e = tag.to_be_bytes().to_vec();
        e.extend_from_slice(&kind.to_be_bytes());
        e.extend_from_slice(&count.to_be_bytes());
        e.extend_from_slice(&value);
        e
    };
    let [o0, o1] = orientation.to_be_bytes();
    tiff.extend(entry(0x0112, 3, 1, [o0, o1, 0, 0]));
    tiff.extend(entry(0x010F, 2, 4, *b"ACME"));
    // The GPS IFD sits after IFD0: 8 + 2 + 3 * 12 + 4 = 50.
    tiff.extend(entry(0x8825, 4, 1, 50u32.to_be_bytes()));
    tiff.extend_from_slice(&0u32.to_be_bytes());
    tiff.extend_from_slice(&1u16.to_be_bytes());
    tiff.extend(entry(0x0001, 2, 2, *b"N\x00\x00\x00"));
    tiff.extend_from_slice(&0u32.to_be_bytes());
    let mut payload = b"Exif\x00\x00".to_vec();
    payload.extend(tiff);
    payload
}

/// A JPEG that carries a location, a camera, an XMP packet and a
/// comment beside its pixels, turned a quarter clockwise.
pub(crate) fn jpeg_with_metadata() -> Vec<u8> {
    let plain = jpeg(8, 4);
    let mut out = plain[..2].to_vec();
    out.extend(segment(0xE1, &exif_with_gps(6)));
    out.extend(segment(
        0xE1,
        b"http://ns.adobe.com/xap/1.0/\x00<x:xmpmeta>secret place</x:xmpmeta>",
    ));
    out.extend(segment(0xED, b"Photoshop 3.0\x00IPTC city"));
    out.extend(segment(0xFE, b"a secret comment"));
    out.extend_from_slice(&plain[2..]);
    out
}

/// `bytes` as the media flow stores them.
pub(crate) fn media(bytes: &[u8]) -> Payload<MediaBytes> {
    Payload::new(bytes.to_vec())
}

pub(crate) fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

/// `PROSE-FEAT-326`: a stored JPEG carries none of the metadata its file
/// held: no location, no camera, no XMP, no IPTC and no comment.
#[test]
fn a_stored_picture_carries_no_exif_location() {
    let source = jpeg_with_metadata();
    assert!(contains(&source, b"ACME") && contains(&source, &0x8825u16.to_be_bytes()));
    let stored = stripped(&media(&source)).expect("a JPEG strips");
    for left_out in [
        b"ACME".as_slice(),
        b"secret place",
        b"IPTC city",
        b"a secret comment",
        b"N\x00\x00\x00",
    ] {
        assert!(!contains(stored.as_bytes(), left_out), "{left_out:?} left");
    }
    assert!(
        !contains(stored.as_bytes(), &[0x88, 0x25]),
        "no GPS pointer"
    );
}

/// `PROSE-FEAT-327`: stripping leaves the scan, the pixels, byte for
/// byte.
#[test]
fn stripping_leaves_the_pixels_byte_for_byte() {
    let source = jpeg_with_metadata();
    let stored = stripped(&media(&source)).expect("a JPEG strips");
    let scan = |bytes: &[u8]| {
        let at = bytes
            .windows(2)
            .position(|w| w == [0xFF, SOS])
            .expect("a scan");
        bytes[at..].to_vec()
    };
    assert_eq!(scan(stored.as_bytes()), scan(&source));
    let png_source = {
        let mut plain = Vec::new();
        image::RgbaImage::from_pixel(2, 2, image::Rgba([7; 4]))
            .write_to(&mut Cursor::new(&mut plain), image::ImageFormat::Png)
            .expect("a PNG encodes");
        // A text chunk after the 33 bytes of signature and header.
        let body = b"tEXtAuthor\x00a secret name";
        let crc = body.iter().fold(0xFFFF_FFFFu32, |mut crc, byte| {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
            crc
        }) ^ 0xFFFF_FFFF;
        let mut bytes = plain[..33].to_vec();
        bytes.extend_from_slice(&u32::try_from(body.len() - 4).expect("short").to_be_bytes());
        bytes.extend_from_slice(body);
        bytes.extend_from_slice(&crc.to_be_bytes());
        bytes.extend_from_slice(&plain[33..]);
        bytes
    };
    assert!(
        decode_here(&media(&png_source)).is_ok(),
        "the chunk is well formed"
    );
    assert!(contains(&png_source, b"a secret name"));
    let png_stored = stripped(&media(&png_source)).expect("a PNG strips");
    assert!(!contains(png_stored.as_bytes(), b"a secret name"));
    let decoded = decode_here(&png_stored).expect("the stripped PNG decodes");
    assert_eq!(decoded.pixels.as_bytes(), &[7; 16]);
}

/// `PROSE-FEAT-328`: the stored picture keeps its orientation alone, so
/// it shows as it was taken: on its side, as the file asked.
#[test]
fn a_stored_picture_keeps_its_orientation() {
    let stored = stripped(&media(&jpeg_with_metadata())).expect("a JPEG strips");
    assert_eq!(orientation_of(&stored), Orientation::Rotate90);
    assert_eq!(native_size(&stored), Ok(Size::new(Px::new(4), Px::new(8))));
    let decoded = decode_here(&stored).expect("the stored JPEG decodes");
    assert_eq!(decoded.size, Size::new(Px::new(4), Px::new(8)));
    let upright = stripped(&media(&jpeg(8, 4))).expect("a JPEG strips");
    assert_eq!(orientation_of(&upright), Orientation::Upright);
    assert!(
        !contains(upright.as_bytes(), b"Exif"),
        "an upright picture keeps no EXIF"
    );
}

/// `PROSE-155`, audit `W457`: a stored side a peer wrote past the display
/// bound reads at the bound, a huge one included. One below zero reads as
/// zero. No side reads as an infinity.
#[test]
fn a_stored_picture_side_reads_inside_the_display_bound() {
    let doc = loro::LoroDoc::new();
    let block = crate::logic::document::create_block(&doc, None, crate::message::BlockType::Image)
        .expect("an image block");
    let tree = crate::logic::document::blocks(&doc);
    let node = crate::logic::document::node_of(&tree, &block).expect("the node");
    let attrs = crate::logic::document::attrs_at(&node).expect("its attributes");
    attrs
        .insert(crate::logic::document::AttrKey::ImageWidth, 1e300_f64)
        .expect("a width");
    attrs
        .insert(crate::logic::document::AttrKey::ImageHeight, -5_i64)
        .expect("a height");
    doc.commit();
    let record = read_image(&tree, &block).expect("an image");
    assert_eq!(record.size.width, MAX_DISPLAY_EDGE);
    assert_eq!(record.size.height, Px::ZERO);
}

/// `PROSE-UI-492`: a box stands at the left edge of its column, in the middle
/// or at the right edge. A box as wide as the column, or scaled down to it,
/// fills it under every alignment.
#[test]
fn a_box_stands_where_its_alignment_puts_it_in_its_column() {
    use crate::message::ImageAlign;
    let column = Px::<Doc>::new(600.0);
    for (align, share) in [
        (ImageAlign::Block, 0.0),
        (ImageAlign::Left, 0.0),
        (ImageAlign::Center, 0.5),
        (ImageAlign::Right, 1.0),
    ] {
        for width in [200.0, 600.0, 900.0] {
            let laid = laid_size(Size::new(Px::new(width), Px::new(100.0)), column);
            assert_eq!(
                laid_left(align, laid.width, column),
                (column - laid.width) * share,
                "{align:?} at {width}"
            );
        }
    }
}
