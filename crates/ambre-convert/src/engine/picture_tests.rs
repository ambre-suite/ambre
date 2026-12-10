use super::*;

#[test]
fn each_output_position_weighs_one_in_all() {
    for (src, dst) in [(7, 3), (8192, 256), (300, 299), (5, 5)] {
        let (firsts, flat) = weights(src, dst);
        assert_eq!(firsts.len(), dst);
        let taps = flat.len() / dst;
        for (i, row) in flat.chunks_exact(taps).enumerate() {
            let sum: f32 = row.iter().sum();
            assert!((sum - 1.0).abs() < 1e-4, "{src}->{dst} at {i}: {sum}");
            assert!(firsts[i] < src);
        }
    }
}

#[test]
fn the_triangle_scale_keeps_a_flat_colour_flat() {
    let from = Size::new(Px::new(7), Px::new(5));
    let flat = vec![123u8; 7 * 5 * 3];
    let out = scale::<3>(&flat, from, Size::new(Px::new(3), Px::new(2)));
    assert_eq!(out.len(), 3 * 2 * 3);
    assert!(out.iter().all(|&b| b == 123));
}
