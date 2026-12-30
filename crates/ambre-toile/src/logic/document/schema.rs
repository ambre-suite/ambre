//! Toile's persisted schema version: the number, the register, and the
//! migration registry (`ambre-spec-schema-version.md`, `ambre-spec-toile-schema.md`).
//!
//! `ambre_core::schema` holds the protocol, and every other application shares
//! it. The protocol says where the register lives, what an absent one means,
//! what each comparison implies, and how a reader walks a registry.
//!
//! What lives here is what only Toile can know: which version its containers are
//! at today, and what each past layout has to become.
//!
//! **Cost.** [`gate`] imports the payload into a scratch document before it
//! touches the live state, so a full-state read decodes the snapshot twice.
//! That is deliberate, and it is the price of `SCHEMA-012`. Reading the version
//! off the live document would merge the refused document into the board the
//! user has open. The only way back out would be to throw their session away,
//! and a scratch document costs nothing to drop.

use ambre_core::Version;
use std::borrow::Cow;

use loro::{ExportMode, LoroDoc};

use ambre_core::crdt::CrdtName as _;
use ambre_core::schema::{
    Schema, SchemaError, SchemaMigration, SchemaVerdict, migrate_schema, verdict,
};

/// The schema version this build writes into every board it creates
/// (`SCHEMA-004`).
///
/// Raising it is not a decision about this constant. It is a layout change to a
/// persisted record, and that obliges a `MIGRATIONS` row which carries an
/// existing document across it (`SCHEMA-009`).
pub const SCHEMA_VERSION: Version<Schema> = Version::new(6);

/// Write the current version into a board's `meta` register.
///
/// Called from board construction, inside the scaffolding commit. The number
/// therefore reaches the document before any user edit. It then travels through
/// every persistence path, not through the one that happens to check it.
pub(crate) fn stamp(doc: &LoroDoc) {
    let _ = doc
        .get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
        .insert(
            ambre_core::schema::MetaKey::SchemaVersion.as_str(),
            i64::from(SCHEMA_VERSION.get()),
        );
}

pub use ambre_crdt::version::read as read_version;

/// Toile's registry: one row per version bump, appended never rewritten.
///
/// Version 1 is the first layout. A board with no version reads as 0
/// (`SCHEMA-005`), and the walk finds no step from 0 and refuses it.
pub(crate) const MIGRATIONS: &[SchemaMigration<LoroDoc>] = &[
    SchemaMigration {
        from: Version::new(1),
        to: Version::new(2),
        apply: document_locale_v2,
    },
    SchemaMigration {
        from: Version::new(2),
        to: Version::new(3),
        apply: shape_labels_v3,
    },
    SchemaMigration {
        from: Version::new(3),
        to: Version::new(4),
        apply: body_looks_v4,
    },
    SchemaMigration {
        from: Version::new(4),
        to: Version::new(5),
        apply: flow_shapes_v5,
    },
    SchemaMigration {
        from: Version::new(5),
        to: Version::new(6),
        apply: charts_v6,
    },
];

/// Version 1 to 2: `meta` carries the board's locale (`ambre-spec-locale.md`).
///
/// The step rewrites nothing but the register. A version-1 board names no
/// locale, and an absent key reads as none (`LOCALE-013`), so no element moves
/// (`LOCALE-009`).
fn document_locale_v2(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 2 to 3: a rectangle, an ellipse and a triangle carry a label
/// (`TOILE-309`).
///
/// A version-2 shape holds no text, so the step seeds an empty one on each.
/// Seeded here and not on the first edit, so two peers typing a first label
/// type into one text (`TOILE-029`). The walk runs under the migration
/// identity, so two peers migrating one board seed the same text
/// (`SCHEMA-020`). No label is written: every shape opens as it was drawn.
fn shape_labels_v3(doc: &LoroDoc) -> Result<(), String> {
    crate::logic::state::seed_missing_bodies(doc);
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 3 to 4: the letters of a body carry marks (`TOILE-327`). The style
/// register states the alignment and the place of the text (`TOILE-329`).
///
/// The step rewrites nothing but the register. A version-3 body holds no
/// mark, so it reads as one run in the style of its element. A version-3
/// style reads with neither field. A client at version 3 refuses the board
/// whole: it would write a style that drops the two fields (`SCHEMA-008`).
fn body_looks_v4(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 4 to 5: a shape may be a diamond, a parallelogram, a cylinder or a
/// hexagon (`TOILE-309`). A corrected comment carries the time of its
/// correction (`TOILE-FEAT-126`). Each field of a style has a key of its own
/// (`TOILE-018`).
///
/// The step rewrites nothing but the register (`TOILE-369`). The style
/// register of an older board stays, as the base of its fields
/// (`TOILE-UI-071`). A version-4
/// board holds none of the four tags, and no message of it states a time of
/// correction, so each reads as never corrected.
fn flow_shapes_v5(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// Version 5 to 6: an element may be a chart, with a table of its own values
/// (`TOILE-386`).
///
/// The step rewrites nothing but the register: a version-5 board holds no
/// chart. A client at version 5 refuses the board whole. It would draw a
/// chart as a rectangle, and a copy of one would lose its values
/// (`SCHEMA-008`).
fn charts_v6(doc: &LoroDoc) -> Result<(), String> {
    stamp(doc);
    doc.commit();
    Ok(())
}

/// The full-state read rule, applied before the caller touches a single
/// container (`SCHEMA-006`).
///
/// Returns the bytes the caller should actually import.
///
/// * The payload untouched, when the versions match.
/// * A migrated snapshot, when the document is older (`SCHEMA-007`).
/// * An error, when the document is newer (`SCHEMA-008`) or the engine refuses
///   the bytes.
///
/// Nothing here writes to the live document, so a refused read leaves the board
/// exactly as it was (`SCHEMA-012`).
///
/// # Errors
/// * [`SchemaError::PayloadRejected`] when the CRDT engine will not read the
///   bytes, or when they lost the start of the history (`VERSION-002`).
/// * [`SchemaError::DocumentTooNew`] when a newer client wrote the board.
/// * A migration variant when the chain cannot carry an older board.
pub fn gate(
    payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
) -> Result<Cow<'_, ambre_core::Payload<ambre_core::SnapshotBytes>>, SchemaError> {
    if !ambre_crdt::versions::is_whole(payload) {
        tracing::warn!("[Toile] a snapshot with a cut history is refused");
        return Err(SchemaError::PayloadRejected);
    }
    gate_version(payload)
}

/// [`gate`] for the state of an earlier version, which carries no history and
/// lands in a document of its own (`VERSION-007`).
///
/// # Errors
/// Those of [`gate`].
pub fn gate_version(
    payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
) -> Result<Cow<'_, ambre_core::Payload<ambre_core::SnapshotBytes>>, SchemaError> {
    gate_through(MIGRATIONS, payload)
}

/// [`gate`] over the registry `steps`. A test hands it a step of its own, so
/// the walk stays proved while [`MIGRATIONS`] holds none.
fn gate_through<'a>(
    steps: &[SchemaMigration<LoroDoc>],
    payload: &'a ambre_core::Payload<ambre_core::SnapshotBytes>,
) -> Result<Cow<'a, ambre_core::Payload<ambre_core::SnapshotBytes>>, SchemaError> {
    let scratch = LoroDoc::new();
    scratch.import(payload.as_bytes()).map_err(|e| {
        tracing::warn!("[Toile] snapshot rejected by the CRDT engine: {e:?}");
        SchemaError::PayloadRejected
    })?;
    let found = ambre_crdt::version::written(&scratch)?;
    match verdict(found, SCHEMA_VERSION) {
        SchemaVerdict::Current => Ok(Cow::Borrowed(payload)),
        SchemaVerdict::Newer => Err(SchemaError::DocumentTooNew {
            document: found,
            binary: SCHEMA_VERSION,
        }),
        SchemaVerdict::Older => {
            // Every peer migrating this history writes as one peer, so their
            // steps mint one container, not rivals (`SCHEMA-020`). The live
            // board keeps its own identity: only the scratch takes this one.
            let peer = ambre_crdt::version::migration_identity(&scratch);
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
                        reason: format!("re-exporting the migrated board failed: {e:?}"),
                    })?;
            Ok(Cow::Owned(
                ambre_core::Payload::<ambre_core::SnapshotBytes>::new(bytes),
            ))
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "schema_tests.rs"]
mod tests;
