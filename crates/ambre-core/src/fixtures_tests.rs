use super::*;
use crate::Version;

fn sample() -> FixtureManifest {
    FixtureManifest {
        generator: crate::Validated::parse("trame/formula_dag_deep").unwrap(),
        generator_version: Version::<Generator>::new(3),
        seed: FixtureSeed::new(0x0123_4567_89AB_CDEF),
        doc_type: DocType::Trame,
        ambre_version: <crate::Container as crate::version::Current>::CURRENT,
        schema_version: crate::SCHEMA_VERSION_ABSENT,
        digest: crate::FixedBytes::from_array([0xAB; 32]),
        shape: FixtureShape {
            peers: Count::<Peers>::new(2),
            body: ShapeBody::Trame {
                cells: Count::<Cells>::new(12),
                sheets: Count::<Sheets>::new(2),
                formulas: Count::<Formulas>::new(4),
            },
        },
    }
}

#[test]
fn the_manifest_round_trips_through_json() {
    let json = serde_json::to_string_pretty(&sample()).expect("serializes");
    let back: FixtureManifest = serde_json::from_str(&json).expect("deserializes");
    assert_eq!(back, sample());
}

#[test]
fn the_typed_fields_keep_the_bare_json_of_the_manifest() {
    // The names, seeds, versions and counts are newtypes. A committed
    // manifest is a frozen artifact, so the sidecar must read as it did
    // when they were bare.
    let json = serde_json::to_string(&sample()).expect("serializes");
    assert!(json.starts_with(concat!(
        "{\"generator\":\"trame/formula_dag_deep\",",
        "\"generator_version\":3,",
        "\"seed\":81985529216486895,"
    )));
    assert!(json.ends_with(concat!(
        "\"shape\":{\"peers\":2,",
        "\"body\":{\"Trame\":{\"cells\":12,\"sheets\":2,\"formulas\":4}}}}"
    )));
}

#[test]
fn the_digest_is_hex_not_thirty_two_integers() {
    // E1: the sidecar is JSON *for the diff*. A raw byte array would encode
    // as `[171, 171, ...]` and defeat the only reason it is not binary.
    let json = serde_json::to_string(&sample()).expect("serializes");
    assert!(
        json.contains(&format!("\"digest\":\"{}\"", "ab".repeat(32))),
        "digest must be a hex string, got: {json}"
    );
}

#[test]
fn a_bad_digest_length_is_a_deserialization_error_not_a_truncation() {
    let mut value: serde_json::Value =
        serde_json::from_str(&serde_json::to_string(&sample()).unwrap()).unwrap();
    value["digest"] = serde_json::Value::String("abcd".to_owned());
    assert!(serde_json::from_value::<FixtureManifest>(value).is_err());
}

#[test]
fn the_fixture_name_rule_admits_the_app_and_a_snake_case_stem() {
    for name in [
        "trame/formula_dag_deep",
        "toile/bench_board_50k",
        "prose/styled_document",
        "trame/gate_alpha",
    ] {
        assert!(
            crate::Validated::<FixtureName>::parse(name).is_ok(),
            "{name} is a fixture name"
        );
    }
}

#[test]
fn the_fixture_name_rule_refuses_every_path_that_escapes_or_breaks_the_grammar() {
    for name in [
        "",
        "trame",
        "../trame/grid",
        "trame/../grid",
        "trame/..",
        "/trame/grid",
        "trame/grid/",
        "/etc/passwd",
        "trame//grid",
        "trame/",
        "/grid",
        "trame/a/b",
        "Trame/grid",
        "trame/Grid",
        "trame\\grid",
        "trame/grid-literals",
        "trame/grid.literals",
        "trame/grid literals",
        "trame/_grid",
        "trame/1grid",
    ] {
        let refused = crate::Validated::<FixtureName>::parse(name);
        assert!(refused.is_err(), "{name:?} is no fixture name");
        if let Err(error) = refused {
            assert_eq!(error.as_str(), name, "the error echoes the refused text");
        }
    }
}

#[test]
fn a_manifest_that_names_a_bad_generator_is_refused_on_read() {
    let mut value: serde_json::Value =
        serde_json::from_str(&serde_json::to_string(&sample()).unwrap()).unwrap();
    value["generator"] = serde_json::Value::String("../../etc/passwd".to_owned());
    assert!(serde_json::from_value::<FixtureManifest>(value).is_err());
}

#[test]
fn a_seeded_document_id_is_stable_distinct_and_well_formed() {
    // I1's third entropy source: same seed, same id -- or the drift gate
    // fires on the header alone, whatever the payload does.
    let id = |seed| seeded_document_id(FixtureSeed::new(seed));
    assert_eq!(id(7), id(7));
    assert_ne!(id(7), id(8));
    // Two neighbouring seeds must not collide in the version/variant stamp
    // either: the nibbles are fixed, the other 122 bits are not.
    for seed in 0..64u64 {
        let bytes = *id(seed).as_bytes();
        assert_eq!(bytes[6] >> 4, 7, "version nibble for seed {seed}");
        assert_eq!(bytes[8] >> 6, 0b10, "variant bits for seed {seed}");
    }
    let all: std::collections::HashSet<[u8; 16]> = (0..256u64).map(|s| *id(s).as_bytes()).collect();
    assert_eq!(all.len(), 256, "seeds must not collide");
}

#[test]
fn a_seeded_id_of_another_kind_holds_the_bytes_of_the_document_id() {
    let seed = FixtureSeed::new(0x5EED);
    let user: Id<crate::id::User> = seeded_id(seed);
    assert_eq!(user.as_bytes(), seeded_document_id(seed).as_bytes());
}

#[test]
fn the_shape_body_is_tagged_by_app() {
    // The Toile variant carries no Trame field and vice versa: a later app
    // adds a variant rather than widening every row.
    let toile = ShapeBody::Toile {
        elements: Count::<Elements>::new(5),
        frames: Count::<BoardFrames>::new(1),
        connectors: Count::<Connectors>::new(2),
    };
    let json = serde_json::to_string(&toile).expect("serializes");
    assert!(json.contains("Toile"), "{json}");
    assert!(!json.contains("cells"), "{json}");
}
