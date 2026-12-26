use super::*;

/// `CANVAS-114`: a picture across an edge of the clip is drawn inside it
/// alone, and samples the matching part of its texture. One past the clip
/// draws nothing, and a turned one stays whole.
#[test]
fn a_picture_is_trimmed_to_the_clip() {
    let corners = |[tl, tr, br, bl]: [(f32, f32); 4]| {
        [tl, tr, br, bl].map(|(x, y)| Point::new(Px::<View>::new(x), Px::<View>::new(y)))
    };
    let upright = corners([(10.0, 0.0), (50.0, 0.0), (50.0, 80.0), (10.0, 80.0)]);
    let clip = Some(Rect::new(20.0, 0.0, 100.0, 60.0));
    let (at, uv) = trimmed_picture(upright, clip).expect("a part shows");
    assert_eq!(
        at,
        corners([(20.0, 0.0), (50.0, 0.0), (50.0, 60.0), (20.0, 60.0)])
    );
    let read = |p: Point<Px<Uv>>| (p.x.get(), p.y.get());
    assert_eq!((read(uv.min), read(uv.max)), ((0.25, 0.0), (1.0, 0.75)));

    let whole = Some((upright, UvBox::WHOLE));
    assert_eq!(trimmed_picture(upright, None), whole);
    let past = Some(Rect::new(0.0, 80.0, 100.0, 90.0));
    assert_eq!(trimmed_picture(upright, past), None);
    let turned = corners([(30.0, 0.0), (60.0, 30.0), (30.0, 60.0), (0.0, 30.0)]);
    assert_eq!(trimmed_picture(turned, clip), Some((turned, UvBox::WHOLE)));
}

fn mesh(corners: &[(f32, f32)], indices: &[u32]) -> Mesh {
    let at = |&(x, y): &(f32, f32)| Point::new(Px::<View>::new(x), Px::<View>::new(y));
    let mut mesh = Mesh::new();
    mesh.vertices.extend(corners.iter().map(at));
    mesh.indices.extend(indices);
    mesh
}

/// The area the triangles of `mesh` cover, none over another.
fn area(mesh: &Mesh) -> f32 {
    let at = |index: u32| {
        let at = mesh.vertices[index as usize];
        (at.x.get(), at.y.get())
    };
    let area = |t: &[u32]| {
        let (a, b, c) = (at(t[0]), at(t[1]), at(t[2]));
        ((b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1)).abs() / 2.0
    };
    mesh.indices.chunks(3).map(area).sum()
}

/// `CANVAS-091`: a path across an edge of the clip keeps the part inside. A
/// path inside is untouched and a path past the clip draws nothing.
#[test]
fn a_path_is_trimmed_to_the_clip() {
    let square = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
    let square = || mesh(&square, &[0, 1, 2, 0, 2, 3]);
    let trimmed = |clip| trimmed_mesh(square(), clip);

    for whole in [None, Some(Rect::new(0.0, 0.0, 10.0, 10.0))] {
        let kept = trimmed(whole);
        assert_eq!(kept.vertices, square().vertices);
        assert_eq!(kept.indices, square().indices);
    }
    // Across each edge, across a corner, and around the clip.
    for (clip, covered) in [
        (Rect::new(4.0, -5.0, 20.0, 20.0), 60.0),
        (Rect::new(-5.0, -5.0, 4.0, 20.0), 40.0),
        (Rect::new(-5.0, 7.0, 20.0, 20.0), 30.0),
        (Rect::new(-5.0, -5.0, 20.0, 7.0), 70.0),
        (Rect::new(8.0, 8.0, 20.0, 20.0), 4.0),
        (Rect::new(2.0, 3.0, 7.0, 9.0), 30.0),
    ] {
        let kept = trimmed(Some(clip));
        assert!((area(&kept) - covered).abs() < 1e-3, "{clip:?}");
        for at in &kept.vertices {
            let at = kurbo::Point::new(f64::from(at.x.get()), f64::from(at.y.get()));
            assert!(clip.inflate(1e-3, 1e-3).contains(at), "{clip:?} {at:?}");
        }
    }
    let past = trimmed(Some(Rect::new(20.0, 20.0, 30.0, 30.0)));
    assert!(past.indices.is_empty() && past.vertices.is_empty());
}
