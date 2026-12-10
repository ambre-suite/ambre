//! The rekey of the three allowlists after a move (`ARCH-134`).
//!
//! A key names the file and the module of its site. Move an item to another
//! file, and nothing else: one line now names no site, and one site has no
//! line, for the same item. The rekey pairs the two
//! on the part of the key a move keeps, and writes the new key in place of the
//! old one. The category, the count and the note stay as a reviewer read them.
//!
//! A pair is written only when one stale line and one unlisted site share that
//! part. Any other case is reported, and a hand edit settles it. The rekey
//! adds no line and removes none: a prune removes, and a person adds.

use std::collections::{BTreeMap, BTreeSet};

use crate::allowlist::LineCount;
use crate::records::SiteKey;

/// The part of a key a move keeps, for one of the three allowlists.
#[derive(Clone, Copy)]
pub enum Shape {
    /// The primitive allowlist: crate, item path, kind and type.
    Site,
    /// The newtype census: crate, type name and representation.
    Newtype,
    /// The unwrap allowlist: crate, the function path past its modules, and
    /// the unwrap.
    Unwrap,
}

impl Shape {
    /// The identity of `key` that a move keeps, or `None` for a text that is
    /// no key of this shape.
    fn identity(self, key: &str) -> Option<String> {
        let fields: Vec<&str> = key.split(SiteKey::SEPARATOR).collect();
        let kept: Vec<String> = match (self, fields.as_slice()) {
            (Self::Site, [krate, _, _, item, kind, ty]) => {
                vec![
                    (*krate).into(),
                    (*item).into(),
                    (*kind).into(),
                    (*ty).into(),
                ]
            }
            (Self::Newtype, [krate, _, _, name, ty]) => {
                vec![(*krate).into(), (*name).into(), (*ty).into()]
            }
            (Self::Unwrap, [krate, _, path, unwrap]) => {
                vec![(*krate).into(), past_modules(path), (*unwrap).into()]
            }
            _ => return None,
        };
        Some(kept.join(SiteKey::SEPARATOR))
    }
}

/// The function path without its leading modules: the segments before the
/// first that names a type, and before the last one. A segment splits at a
/// `::` outside angle brackets.
fn past_modules(path: &str) -> String {
    let mut segments = Vec::new();
    let mut depth = 0_i32;
    let mut start = 0;
    let bytes = path.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        match bytes.get(at) {
            Some(b'<') => depth += 1,
            Some(b'>') => depth -= 1,
            Some(b':') if depth == 0 && bytes.get(at + 1) == Some(&b':') => {
                segments.push(path.get(start..at).unwrap_or_default());
                at += 2;
                start = at;
                continue;
            }
            _ => {}
        }
        at += 1;
    }
    segments.push(path.get(start..).unwrap_or_default());
    let module = |s: &&str| {
        s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    };
    let first_kept = segments
        .iter()
        .position(|s| !module(s))
        .unwrap_or(segments.len().saturating_sub(1))
        .min(segments.len().saturating_sub(1));
    segments.get(first_kept..).unwrap_or_default().join("::")
}

/// What one rekey did to one file.
pub struct Rekeyed {
    /// The file, every paired line under its new key.
    pub text: String,
    /// The lines rekeyed.
    pub moved: LineCount,
    /// The identities a hand edit settles: several stale lines or several
    /// unlisted sites share each one.
    pub ambiguous: Vec<String>,
}

/// The allowlist `text` with each stale line that pairs with one unlisted key
/// of `found` rekeyed to it. A line's key is its first tab-separated field.
pub fn rekeyed(text: &str, found: &BTreeSet<String>, shape: Shape) -> Rekeyed {
    let listed: BTreeSet<&str> = text
        .lines()
        .filter_map(|line| line.split_once('\t').map(|(key, _)| key))
        .collect();
    let mut stale: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for key in &listed {
        if !found.contains(*key)
            && let Some(id) = shape.identity(key)
        {
            stale.entry(id).or_default().push(key);
        }
    }
    let mut missing: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for key in found {
        if !listed.contains(key.as_str())
            && let Some(id) = shape.identity(key)
        {
            missing.entry(id).or_default().push(key);
        }
    }
    let mut renamed: BTreeMap<&str, &str> = BTreeMap::new();
    let mut ambiguous = Vec::new();
    for (id, olds) in &stale {
        match (olds.as_slice(), missing.get(id).map(Vec::as_slice)) {
            ([old], Some([new])) => {
                renamed.insert(old, new);
            }
            (_, Some(_)) => ambiguous.push(id.clone()),
            (_, None) => {}
        }
    }
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        match line.split_once('\t') {
            Some((key, rest)) if renamed.contains_key(key) => {
                out.push_str(renamed.get(key).copied().unwrap_or(key));
                out.push('\t');
                out.push_str(rest);
            }
            _ => out.push_str(line),
        }
        out.push('\n');
    }
    Rekeyed {
        text: out,
        moved: LineCount::new(renamed.len()),
        ambiguous,
    }
}

#[cfg(test)]
#[path = "rekey_tests.rs"]
mod tests;
