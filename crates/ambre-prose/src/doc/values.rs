//! The typed reads of one field, and the reads of the document register:
//! the title, the locale and the last update.

use super::Fields;
use super::containers::meta_read;
use super::keys::MetaKey;
use crate::logic::Roots;
use ambre_core::crdt::FieldKey;
use ambre_core::{Authored, Instant, LangTag, PrintLength, Pt, StoredAsI64, Validated};
use loro::{LoroDoc, LoroValue};

/// The last-modified stamp, or `None` before any peer wrote one.
#[must_use]
pub fn read_updated_at(doc: &LoroDoc, roots: &Roots) -> Option<Instant<Authored>> {
    meta_read(doc, roots)
        .and_then(|meta| read_i64(&meta, MetaKey::UpdatedAt))
        .map(Instant::<Authored>::from_i64)
}

/// The document title, empty when none was set.
#[must_use]
pub fn read_title(doc: &LoroDoc, roots: &Roots) -> String {
    meta_read(doc, roots)
        .and_then(|meta| read_string(&meta, MetaKey::Title))
        .unwrap_or_default()
}

/// The document locale, or `None` when the register is absent or holds no
/// well-formed tag. A peer may have written any string there; a malformed one
/// reads as no language rather than as a fixed one.
#[must_use]
pub fn read_locale(doc: &LoroDoc, roots: &Roots) -> Option<Validated<LangTag>> {
    meta_read(doc, roots)
        .and_then(|meta| read_string(&meta, MetaKey::Locale))
        .and_then(|text| Validated::parse(text).ok())
}

// -----------------------------------------------------------------------------
// Value readers
// -----------------------------------------------------------------------------

pub(crate) fn read_i64<K: FieldKey>(map: &Fields<K>, key: K) -> Option<i64> {
    match map.get(key)?.into_value() {
        Ok(LoroValue::I64(n)) => Some(n),
        _ => None,
    }
}

pub(super) fn read_f64<K: FieldKey>(map: &Fields<K>, key: K) -> Option<f64> {
    match map.get(key)?.into_value() {
        Ok(LoroValue::Double(n)) => Some(n),
        Ok(LoroValue::I64(n)) => Some(n as f64),
        _ => None,
    }
}

pub(super) fn read_f32<K: FieldKey>(map: &Fields<K>, key: K) -> Option<f32> {
    read_f64(map, key).map(|n| n as f32)
}

/// A length in points stored under `key`. A value that is not a finite number
/// reads as absent, so the default style applies and the document still opens.
pub(super) fn read_pt<K: FieldKey>(map: &Fields<K>, key: K) -> Option<PrintLength<Pt>> {
    read_f32(map, key)
        .map(PrintLength::<Pt>::new)
        .filter(|points| points.is_finite())
}

pub(crate) fn read_bool<K: FieldKey>(map: &Fields<K>, key: K) -> Option<bool> {
    match map.get(key)?.into_value() {
        Ok(LoroValue::Bool(b)) => Some(b),
        _ => None,
    }
}

pub(crate) fn read_string<K: FieldKey>(map: &Fields<K>, key: K) -> Option<String> {
    match map.get(key)?.into_value() {
        Ok(LoroValue::String(s)) => Some(s.to_string()),
        _ => None,
    }
}
