use super::*;

#[test]
fn a_stored_mark_value_prints_its_length_alone() {
    let value = Opaque::<StoredMarkValues>::new("https://private.example/page");
    assert!(crate::logic::redact::tests::hides(
        &value,
        "https://private.example/page"
    ));
    assert_eq!(format!("{value:?}"), "StoredMarkValue(28 chars)");
}

fn marks(pairs: &[(&str, &str)]) -> BTreeMap<MarkKey, Opaque<StoredMarkValues>> {
    pairs
        .iter()
        .map(|(key, value)| (MarkKey::from(*key), Opaque::<StoredMarkValues>::new(*value)))
        .collect()
}

fn body() -> BlockContext {
    BlockContext {
        block_type: BlockType::Paragraph,
        heading_level: None,
    }
}

fn heading(level: u8) -> BlockContext {
    BlockContext {
        block_type: BlockType::Heading,
        heading_level: HeadingLevel::new(level),
    }
}

/// Each level keeps the scale the level-indexed table gave it, shallowest
/// first, so no arm of the match swaps two levels.
#[test]
fn each_heading_level_is_drawn_at_its_own_scale() {
    let table: [f32; 6] = [2.0, 1.5, 1.25, 1.1, 1.0, 0.9];
    assert_eq!(table.len(), HeadingLevel::ALL.len());
    for (level, scale) in HeadingLevel::ALL.into_iter().zip(table) {
        assert_eq!(heading_scale(level).to_bits(), scale.to_bits(), "{level}");
    }
}

/// A property is taken from the first level that carries it
/// (`PROSE-FEAT-311`).
#[test]
fn a_mark_wins_over_the_block_which_wins_over_the_defaults() {
    let defaults = DocDefaults::default();
    // The defaults alone.
    let plain = resolve(&BTreeMap::new(), body(), &defaults);
    assert_eq!(plain.font_size, defaults.font_size);
    assert_eq!(plain.bold, Weight::Regular);

    // The block type, above the defaults.
    let titled = resolve(&BTreeMap::new(), heading(1), &defaults);
    assert_eq!(
        titled.bold,
        Weight::Bold,
        "a heading is drawn bold by its type"
    );
    assert!(titled.font_size > defaults.font_size);

    // The mark, above both.
    let marked = resolve(&marks(&[("fs", "30")]), heading(1), &defaults);
    assert_eq!(marked.font_size, FontSize::from_whole_points(30));
}

/// A stored size past the Prose cap reads as the cap, and a heading over
/// a default at the cap stays at it (`CANVAS-088`).
#[test]
fn a_stored_size_past_the_prose_cap_reads_as_the_cap() {
    let defaults = DocDefaults::default();
    let huge = resolve(&marks(&[("fs", "1000000")]), body(), &defaults);
    assert_eq!(huge.font_size, mark::FONT_SIZE_MAX);
    assert_eq!(mark::FONT_SIZE_MAX.points(), 1638.0);
    assert!(
        mark::parse_font_size("1639").is_err(),
        "a command is refused"
    );
    let capped = DocDefaults {
        font_size: mark::FONT_SIZE_MAX,
        ..DocDefaults::default()
    };
    let titled = resolve(&BTreeMap::new(), heading(1), &capped);
    assert_eq!(titled.font_size, mark::FONT_SIZE_MAX);
}

/// A property no level carries resolves to a decided absence, and the
/// reader stops there (`PROSE-FEAT-177`).
#[test]
fn a_property_no_level_carries_resolves_to_a_decided_absence() {
    let resolved = resolve(&BTreeMap::new(), body(), &DocDefaults::default());
    assert_eq!(resolved.color, None);
    assert_eq!(resolved.background, None);
    assert_eq!(resolved.link, None);
    // The size and the family are always decided: the defaults carry both.
    assert!(resolved.font_size > FontSize::default());
    assert!(resolved.font_family.is_some());
}

/// Raised beats lowered by a priority fixed in the reader, whichever order
/// the two marks are held in (`PROSE-FEAT-174`).
#[test]
fn raised_beats_lowered_by_a_fixed_priority() {
    let defaults = DocDefaults::default();
    let both = resolve(&marks(&[("sup", ""), ("sub", "")]), body(), &defaults);
    assert_eq!(both.script, Script::Raised);
    // Lowered alone still resolves as lowered.
    let lowered = resolve(&marks(&[("sub", "")]), body(), &defaults);
    assert_eq!(lowered.script, Script::Lowered);
}

/// Two spellings of one opaque colour resolve to one value
/// (`PROSE-FEAT-175`).
#[test]
fn two_spellings_of_one_colour_resolve_to_one_value() {
    let defaults = DocDefaults::default();
    let short = resolve(&marks(&[("fg", "#3366cc")]), body(), &defaults);
    let long = resolve(&marks(&[("fg", "#3366ccff")]), body(), &defaults);
    assert_eq!(short.color, long.color);
    assert_eq!(short.color, Some(Rgba::from_bits(0x3366_ccff)));
}
