use super::*;

fn stop(twentieths: i64, alignment: TabAlignment) -> TabStop {
    #[expect(clippy::cast_precision_loss, reason = "a small test position")]
    let position = PrintLength::new(twentieths as f32 / 20.0);
    TabStop {
        position,
        alignment,
        leader: TabLeader::None,
    }
}

/// A paragraph keeps the stops of its style chain, the
/// root first. Its own entries set a stop over one at the same position,
/// and clear a stop a style set.
#[test]
fn a_paragraph_merges_its_style_stops_and_clears_one() {
    let root = [TabEntry::Set(stop(708, TabAlignment::Left))];
    let style = [TabEntry::Set(stop(1416, TabAlignment::Left))];
    let own = [
        TabEntry::Clear(stop(708, TabAlignment::Left).position),
        TabEntry::Set(stop(1416, TabAlignment::Right)),
        TabEntry::Set(stop(100, TabAlignment::Decimal)),
    ];
    let merged = merged([&root[..], &style[..], &own[..]].into_iter());
    assert_eq!(
        merged,
        vec![
            stop(100, TabAlignment::Decimal),
            stop(1416, TabAlignment::Right)
        ]
    );
}

/// A paragraph holds at most the stops Word allows, the
/// first by position.
#[test]
fn a_paragraph_holds_at_most_sixty_four_stops() {
    let many: Vec<TabEntry> = (0..100)
        .rev()
        .map(|n| TabEntry::Set(stop(n * 20, TabAlignment::Left)))
        .collect();
    let merged = merged(std::iter::once(many.as_slice()));
    assert_eq!(merged.len(), MAX_TAB_STOPS);
    assert_eq!(merged.first().map(TabStop::key), Some(0));
}
