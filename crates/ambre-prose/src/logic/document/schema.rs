//! Prose's persisted schema version: the number, the register, and the
//! migration registry (`ambre-spec-schema-version.md`,
//! `ambre-spec-prose-schema.md section 7`).
//!
//! `ambre_core::schema` holds the protocol, and every application shares it. The
//! protocol says where the register lives, what an absent one means, what each
//! comparison implies, and how a reader walks a registry.
//!
//! What lives here is what only Prose can know: which version its containers
//! are at today, and what each past layout has to become.
//!
//! **Cost.** [`gate`] imports the payload into a scratch document before it
//! touches the live state, so a full-state read decodes the snapshot twice.
//! That is the price of `SCHEMA-012`: reading the version off the live document
//! would merge a refused document into the one the user has open.

use ambre_core::Version;
use std::borrow::Cow;

use loro::{ExportMode, LoroDoc, LoroValue};

use ambre_core::crdt::CrdtName as _;
use ambre_core::schema::{
    SCHEMA_VERSION_ABSENT, Schema, SchemaError, SchemaMigration, SchemaVerdict, migrate_schema,
    migration_peer, verdict,
};
use ambre_core::{Payload, SnapshotBytes};

/// The schema version this build writes into every document it creates
/// (`SCHEMA-004`, `PROSE-028`).
///
/// Raising it is not a decision about this constant. It is a layout change to a
/// persisted record, and that obliges a `MIGRATIONS` row which carries an
/// existing document across it (`SCHEMA-018`, `SCHEMA-009`).
pub const SCHEMA_VERSION: Version<Schema> = Version::new(10);

/// Write the current version into a document's `meta` register.
///
/// Called from document construction, inside the scaffolding commit, so the
/// number reaches the document before any user edit. It then travels through
/// every persistence path rather than the one that happens to check it.
pub(crate) fn stamp(doc: &LoroDoc) {
    let _ = doc
        .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(
            ambre_core::schema::MetaKey::SchemaVersion.as_str(),
            i64::from(SCHEMA_VERSION.get()),
        );
}

/// The schema version a document carries, or the refusal when the register is
/// present and unreadable.
///
/// An **absent** register is [`SCHEMA_VERSION_ABSENT`] (`SCHEMA-005`). A present
/// register holding something other than a `u32` earns a refusal instead.
/// Reading it as 0 would send a document this build cannot understand down the
/// migration path, and open it.
///
/// # Errors
/// [`SchemaError::VersionUnreadable`] for a register holding a non-integer, a
/// container, or an integer outside `u32`.
pub fn read_version(doc: &LoroDoc) -> Result<Version<Schema>, SchemaError> {
    let Some(value) = doc
        .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .get(ambre_core::schema::MetaKey::SchemaVersion.as_str())
    else {
        return Ok(SCHEMA_VERSION_ABSENT);
    };
    match value.into_value() {
        Ok(LoroValue::I64(n)) => u32::try_from(n).map(Version::<Schema>::new).map_err(|_| {
            SchemaError::VersionUnreadable {
                found: format!("the integer {n}"),
            }
        }),
        Ok(other) => Err(SchemaError::VersionUnreadable {
            found: format!("{other:?}"),
        }),
        Err(_) => Err(SchemaError::VersionUnreadable {
            found: "a container".to_owned(),
        }),
    }
}

/// Prose's registry: one row per version bump, appended never rewritten.
///
/// Version 1 is the first layout. A document with no version reads as 0
/// (`SCHEMA-005`), and the walk finds no step from 0 and refuses it.
pub(crate) const MIGRATIONS: &[SchemaMigration<LoroDoc>] = &[
    SchemaMigration {
        from: Version::new(1),
        to: Version::new(2),
        apply: heading_font_v2,
    },
    SchemaMigration {
        from: Version::new(2),
        to: Version::new(3),
        apply: tab_stops_v3,
    },
    SchemaMigration {
        from: Version::new(3),
        to: Version::new(4),
        apply: char_style_v4,
    },
    SchemaMigration {
        from: Version::new(4),
        to: Version::new(5),
        apply: list_marker_v5,
    },
    SchemaMigration {
        from: Version::new(5),
        to: Version::new(6),
        apply: drop_cap_v6,
    },
    SchemaMigration {
        from: Version::new(6),
        to: Version::new(7),
        apply: table_look_v7,
    },
    SchemaMigration {
        from: Version::new(7),
        to: Version::new(8),
        apply: style_life_v8,
    },
    SchemaMigration {
        from: Version::new(8),
        to: Version::new(9),
        apply: no_title_v9,
    },
    SchemaMigration {
        from: Version::new(9),
        to: Version::new(10),
        apply: references_v10,
    },
];

/// Version 1 to 2: `meta/defaults` may carry the heading font
/// (`PROSE-UI-266`).
///
/// The step rewrites nothing but the register. A version 1 document names no
/// heading font, and an absent key sets each heading in the body font, the
/// version 1 rule. So no block moves (`PROSE-146`).
fn heading_font_v2(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 2 to 3: a block may carry its tab stops (`PROSE-150`).
///
/// The step rewrites nothing but the register. A version 2 document holds
/// no stop, and an absent map lays each tab out at the default stops, which
/// is the version 2 rule. So no block moves (`PROSE-153`).
fn tab_stops_v3(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 3 to 4: a run may carry the `cs` mark, the character style it
/// takes its marks from (`PROSE-FEAT-362`).
///
/// The step rewrites nothing but the register. A version 3 document holds no
/// `cs` mark. A run with none takes the marks of its paragraph style alone,
/// which is the version 3 rule. So no run changes (`PROSE-161`).
fn char_style_v4(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 4 to 5: a paragraph may carry its list marker and the look of
/// its paragraph mark. A new document seeds single line spacing.
///
/// The step rewrites nothing but the register. A version 4 document holds
/// no marker, and an absent one draws the list's default, the version 4
/// rule. It holds no mark look, and an empty line with none takes the look
/// of its paragraph, as it did. Its seeded spacing is stored in
/// `meta/defaults`, so it reads as written. So no block moves.
fn list_marker_v5(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 5 to 6: a paragraph may carry a drop cap, four keys of its node
/// (`PROSE-172`).
///
/// The step rewrites nothing but the register. A version 5 document holds
/// no `dc` key, and a block with none draws no drop cap, the version 5
/// rule. So no block moves (`PROSE-173`).
fn drop_cap_v6(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 6 to 7: a cell may carry a whole pen per edge, and a table its
/// place and its count of header rows (`PROSE-FEAT-435`).
///
/// The step rewrites nothing but the register. A version 6 cell holds no
/// pen, and an absent one reads the width and the colour as a solid line,
/// the version 6 rule. A version 6 table holds no place and no header
/// count, and each absent one reads left and none. So no block moves.
fn table_look_v7(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 7 to 8: a style may be marked deleted, and may name its next
/// style and its numbering (`PROSE-STYLE-080`).
///
/// The step rewrites nothing but the register. A version 7 style holds no
/// `gn`, so it reads live. It holds no `nx`, `ls` or `lo`, so a split keeps
/// the version 7 rule and its paragraphs take no list. So no block moves.
fn style_life_v8(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 8 to 9: the document holds no title. The title is the name of the
/// document, which the relay stores sealed and the page tells the engine
/// (`PROSE-FEAT-487`).
///
/// The step deletes the key. No command ever set it, so each version 8
/// document stores the empty text there, and no field changes.
fn no_title_v9(doc: &LoroDoc) -> Result<(), String> {
    let meta = doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str());
    if meta.get("title").is_some() {
        meta.delete("title").map_err(|e| e.to_string())?;
    }
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 9 to 10: a reference may show the words of its target
/// (`PROSE-FEAT-512`) or name a note (`PROSE-FEAT-513`). A corrected reply
/// says when (`PROSE-FEAT-514`). A picture may have text beside it
/// (`PROSE-186`), and a section break opens a part (`PROSE-180`).
///
/// The step rewrites nothing but the register. A version 9 document holds one
/// part, and a picture with no `wr` stands alone, the version 9 rule. A version 9 reference names a
/// block, by a value this version reads alike. A version 9 reply holds no
/// time of a correction, and an absent one reads as never corrected.
fn references_v10(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// The full-state read rule, applied before the caller touches a single
/// container (`SCHEMA-006`, `PROSE-097`).
///
/// Returns the bytes the caller should actually import.
///
/// * The payload untouched, when the versions match.
/// * A migrated snapshot, when the document is older (`SCHEMA-007`).
/// * An error, when the document is newer (`SCHEMA-008`) or the engine refuses
///   the bytes.
///
/// Nothing here writes to the live document, so a refused read leaves it
/// exactly as it was (`SCHEMA-012`).
///
/// # Errors
/// * [`SchemaError::PayloadRejected`] when the CRDT engine will not read the
///   bytes.
/// * [`SchemaError::DocumentTooNew`] when a newer client wrote the document.
/// * A migration variant when the chain cannot carry an older document.
pub fn gate(
    payload: &Payload<SnapshotBytes>,
) -> Result<Cow<'_, Payload<SnapshotBytes>>, SchemaError> {
    gate_through(MIGRATIONS, payload)
}

/// [`gate`] over the registry `steps`. A test hands it a step of its own, so
/// the walk stays proved while [`MIGRATIONS`] holds none.
fn gate_through<'a>(
    steps: &[SchemaMigration<LoroDoc>],
    payload: &'a Payload<SnapshotBytes>,
) -> Result<Cow<'a, Payload<SnapshotBytes>>, SchemaError> {
    let scratch = LoroDoc::new();
    scratch.import(payload.as_bytes()).map_err(|e| {
        tracing::warn!("Prose: the snapshot was rejected by the CRDT engine: {e:?}");
        SchemaError::PayloadRejected
    })?;
    let found = read_version(&scratch)?;
    match verdict(found, SCHEMA_VERSION) {
        SchemaVerdict::Current => Ok(Cow::Borrowed(payload)),
        SchemaVerdict::Newer => Err(SchemaError::DocumentTooNew {
            document: found,
            binary: SCHEMA_VERSION,
        }),
        SchemaVerdict::Older => {
            // Every peer migrating this history writes as one peer, so their
            // steps write the same operations, not rivals (`SCHEMA-020`). The
            // live document keeps its own identity: only the scratch takes it.
            let heads = scratch.oplog_frontiers();
            let peer = migration_peer(heads.iter().map(|id| {
                (
                    ambre_core::PeerId::new(id.peer),
                    ambre_core::OpCounter::new(id.counter),
                )
            }));
            scratch
                .set_peer_id(peer.get())
                .map_err(|e| SchemaError::MigrationFailed {
                    from: found,
                    to: SCHEMA_VERSION,
                    reason: format!("taking the migration identity failed: {e:?}"),
                })?;
            migrate_schema(steps, found, SCHEMA_VERSION, &scratch)?;
            let bytes =
                scratch
                    .export(ExportMode::Snapshot)
                    .map_err(|e| SchemaError::MigrationFailed {
                        from: found,
                        to: SCHEMA_VERSION,
                        reason: format!("re-exporting the migrated document failed: {e:?}"),
                    })?;
            Ok(Cow::Owned(Payload::new(bytes)))
        }
    }
}

/// The unit tests of the `schema` module.
#[cfg(test)]
#[path = "schema_tests.rs"]
mod tests;
