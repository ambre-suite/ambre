use super::*;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Words {
    #[serde(with = "doc_type")]
    _doc_type: DocType,
    #[serde(with = "role")]
    _role: Role,
    #[serde(with = "channel_document_kind")]
    _kind: ChannelDocumentKind,
}

#[derive(Debug, serde::Serialize, Deserialize, PartialEq)]
struct Listed {
    #[serde(with = "visibility_flag")]
    public: Visibility,
}

/// The visibility travels as the JSON flag of a public channel, both ways.
#[test]
fn a_visibility_reads_and_writes_as_the_public_flag() {
    for (visibility, flag) in [(Visibility::Public, true), (Visibility::Private, false)] {
        let listed = Listed { public: visibility };
        let json = serde_json::to_value(&listed).unwrap();
        assert_eq!(json, serde_json::json!({ "public": flag }));
        assert_eq!(serde_json::from_value::<Listed>(json).unwrap(), listed);
    }
}

/// Holds `SYNC-152`: a word no member of its set carries is refused as
/// serde's unknown variant, in each adapter, and the error names it.
#[test]
fn an_unknown_word_reads_as_an_unknown_variant_in_every_set() {
    let body = |doc_type: &str, role: &str, kind: &str| serde_json::json!({ "_doc_type": doc_type, "_role": role, "_kind": kind });
    assert!(serde_json::from_value::<Words>(body("toile", "editor", "thread")).is_ok());
    for (bad, word) in [
        (body("sheet", "editor", "thread"), "sheet"),
        (body("toile", "auditor", "thread"), "auditor"),
        (body("toile", "editor", "poll"), "poll"),
    ] {
        let error = serde_json::from_value::<Words>(bad)
            .unwrap_err()
            .to_string();
        assert!(
            error.starts_with(&format!("unknown variant `{word}`")),
            "{error}"
        );
    }
}
