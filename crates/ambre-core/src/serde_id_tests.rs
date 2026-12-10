use serde::{Deserialize, Serialize};

use crate::FixedBytes;
use crate::id::{Document, Id, Org, User};
use crate::key_id::KeyId;

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Body {
    #[serde(with = "super::text")]
    document_id: Id<Document>,
    #[serde(with = "super::text::option")]
    org_id: Option<Id<Org>>,
    #[serde(with = "super::text::vec")]
    members: Vec<Id<User>>,
    #[serde(with = "super::text")]
    key_id: FixedBytes<KeyId>,
    #[serde(default, with = "super::text::option_vec")]
    wanted: Option<Vec<Id<Document>>>,
}

fn body() -> Body {
    Body {
        document_id: Id::from_bytes([0x11; 16]),
        org_id: Some(Id::from_bytes([0x22; 16])),
        members: vec![Id::from_bytes([0x33; 16])],
        key_id: FixedBytes::from_array([0xab; 16]),
        wanted: Some(vec![Id::from_bytes([0x44; 16])]),
    }
}

/// Holds `SRV-179`: each identifier reaches the JSON wire as its text,
/// the hyphenated string of a UUID and the hex of a key identifier.
#[test]
fn an_identifier_reaches_json_as_its_text() {
    let json = serde_json::to_value(body()).unwrap();
    assert_eq!(
        json,
        serde_json::json!({
            "document_id": "11111111-1111-1111-1111-111111111111",
            "org_id": "22222222-2222-2222-2222-222222222222",
            "members": ["33333333-3333-3333-3333-333333333333"],
            "key_id": "abababababababababababababababab",
            "wanted": ["44444444-4444-4444-4444-444444444444"],
        })
    );
    let back: Body = serde_json::from_value(json).unwrap();
    assert_eq!(back, body());
}

/// Holds `SRV-179`: an absent optional identifier reads `null` both ways.
#[test]
fn an_absent_identifier_reads_null() {
    let mut absent = body();
    absent.org_id = None;
    absent.wanted = None;
    let mut json = serde_json::to_value(&absent).unwrap();
    assert_eq!(json["org_id"], serde_json::Value::Null);
    assert_eq!(json["wanted"], serde_json::Value::Null);
    assert_eq!(
        serde_json::from_value::<Body>(json.clone()).unwrap(),
        absent
    );
    // A list left out of the body reads as absent too.
    json.as_object_mut().unwrap().remove("wanted");
    assert_eq!(serde_json::from_value::<Body>(json).unwrap(), absent);
}

/// Holds `SRV-179`: a text that is not the identifier is refused at decode.
/// So is it in a bare field, an optional one and the two kinds of list.
#[test]
fn a_malformed_identifier_is_refused() {
    let good = serde_json::to_value(body()).unwrap();
    for (field, bad) in [
        ("document_id", serde_json::json!("not-a-uuid")),
        ("document_id", serde_json::json!(vec![0x11; 16])),
        ("org_id", serde_json::json!("22")),
        ("members", serde_json::json!(["33333333", "x"])),
        ("key_id", serde_json::json!("abab")),
        ("key_id", serde_json::json!("zz".repeat(16))),
        ("wanted", serde_json::json!(["not-a-uuid"])),
    ] {
        let mut json = good.clone();
        json[field] = bad;
        assert!(
            serde_json::from_value::<Body>(json).is_err(),
            "{field} decoded a malformed identifier"
        );
    }
}
