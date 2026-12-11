use super::*;

fn cluster(start: u32, end: u32, draws: Draws) -> Shaped {
    Shaped {
        bytes: Span::new(Pos::new(start), Pos::new(end)),
        draws,
    }
}

fn span(start: u32, end: u32) -> Span<Byte> {
    Span::new(Pos::new(start), Pos::new(end))
}

#[test]
fn a_ligature_component_joins_the_glyph_before_it() {
    // "f", "i" ligated: the first cluster draws one glyph, the second none.
    let owned = own_glyphless_clusters(&[
        cluster(0, 1, Draws::Glyphs),
        cluster(1, 2, Draws::Nothing),
        cluster(2, 3, Draws::Glyphs),
    ]);
    assert_eq!(owned[0], span(0, 2));
    assert_eq!(owned[2], span(2, 3));
}

#[test]
fn a_glyphless_head_joins_the_glyph_after_it() {
    let owned =
        own_glyphless_clusters(&[cluster(0, 2, Draws::Nothing), cluster(2, 3, Draws::Glyphs)]);
    assert_eq!(owned[1], span(0, 3));
}

#[test]
fn a_cluster_spans_its_bytes() {
    let cluster = GlyphCluster {
        start: Pos::from_usize(2),
        len: Len::of(3),
    };
    assert_eq!(cluster.span(), span(2, 5));
}

#[test]
fn a_tail_reads_only_the_bytes_it_holds() {
    let tail = LayoutText::from_byte("world", Pos::new(6));
    assert_eq!(tail.get(span(6, 11)), Some("world"));
    assert_eq!(tail.get(span(0, 5)), None);
    assert_eq!(LayoutText::whole("\u{e9}").get(span(0, 1)), None);
}
