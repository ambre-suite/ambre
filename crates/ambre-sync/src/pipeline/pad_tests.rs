use super::*;

/// `ZK-067`: a body takes the smallest bucket that holds it, a power of two
/// from 256 bytes, and a multiple of 1 MiB past it.
#[test]
fn a_body_takes_the_smallest_bucket_that_holds_it() {
    let cases = [
        (1, 256),
        (256, 256),
        (257, 512),
        (1000, 1024),
        (1 << 20, 1 << 20),
        ((1 << 20) + 1, 2 << 20),
        ((3 << 20) - 1, 3 << 20),
    ];
    for (len, size) in cases {
        assert_eq!(
            bucket(Count::<Octets>::new(len)),
            Count::<Octets>::new(size),
            "{len}"
        );
    }
}

/// `ZK-067`: two bodies of one bucket seal to one plaintext size, and each
/// opens back to its own bytes. A bucket costs at most twice the body, plus
/// its five bytes of header.
#[test]
fn two_bodies_of_one_bucket_seal_to_one_size_and_open_back() {
    let short = b"ok".to_vec();
    let long = vec![7_u8; 200];
    let sealed: Vec<Vec<u8>> = [&short, &long]
        .iter()
        .map(|body| plaintext(CompressionVersion::Raw, body, Padding::Buckets).expect("a pad"))
        .collect();
    assert_eq!(sealed[0].len(), sealed[1].len());
    for (plain, body) in sealed.iter().zip([&short, &long]) {
        let (version, opened) = body_of(plain).expect("an open");
        assert_eq!(version, CompressionVersion::Raw);
        assert_eq!(opened, body.as_slice());
    }
    for len in [1_usize, 300, 5000, 70_000] {
        let body = vec![1_u8; len];
        let padded = plaintext(CompressionVersion::Zstd, &body, Padding::Buckets).expect("a pad");
        assert!(
            padded.len() <= 2 * (len + 5) || padded.len() == 256,
            "{len}"
        );
    }
}

/// An exact plaintext keeps its size, and a padded one whose length runs
/// past its end opens to nothing.
#[test]
fn an_exact_body_keeps_its_size_and_a_lying_length_is_refused() {
    let exact = plaintext(CompressionVersion::Raw, b"ok", Padding::Exact).expect("a seal");
    assert_eq!(exact, vec![0x00, b'o', b'k']);
    let mut lying = plaintext(CompressionVersion::Raw, b"ok", Padding::Buckets).expect("a pad");
    lying[1..5].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(matches!(body_of(&lying), Err(PipelineError::Decompress)));
}

/// `ZK-067`: a body whose header fills the bucket to its last byte opens back
/// whole, and one byte more takes the next bucket.
#[test]
fn a_body_at_the_edge_of_its_bucket_opens_back_whole() {
    for (len, size) in [(250_usize, 256_usize), (251, 256), (252, 512), (1019, 1024)] {
        let body = vec![1_u8; len];
        let padded = plaintext(CompressionVersion::Raw, &body, Padding::Buckets).expect("a pad");
        assert_eq!(padded.len(), size, "{len}");
        let (_, opened) = body_of(&padded).expect("an open");
        assert_eq!(opened, body.as_slice(), "{len}");
    }
}
