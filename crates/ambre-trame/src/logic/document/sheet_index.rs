// ambre-trame/src/logic/document/sheet_index.rs
// ============================================================================
// The identity of a line, and the key of a cell.
//
// Rows and columns of a sheet live in two `LoroMovableList`s. Each element
// carries a move-invariant `Uid` as its *value* (a string), never a Loro cursor
// id. Cells are keyed in `cells_{sheet}` by the *pair* of uids
// `"{row_uid}:{col_uid}"`. A row insert is then one Loro op and never rewrites
// a cell key. A reorder (`mov`) leaves every key intact, because the uid
// travels with the value (`trame-rows-and-columns`).
//
// The lists are dense over the used range: one line per row or column up to
// the high-water mark, and virtual lines past it. The axis module reads them
// into a `SheetIndex`, the one translation layer between grid positions and
// uids (`TRAME-275`).
// ============================================================================

use super::Element;

/// Our own, move-invariant row/column identity (`trame-rows-and-columns`).
/// Minted as
/// `{peer = document PeerID, counter = per-session monotonic}` and stored as the
/// value of an element in a `rows_/cols_` `LoroMovableList`. `Copy + Eq + Hash`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Uid {
    pub peer: ambre_core::PeerId,
    pub counter: ambre_core::IdCounter,
}

impl Uid {
    /// Render the 25-char half used in cell keys and as the list element value:
    /// `"{peer:016x}_{counter:08x}"`.
    pub fn to_key_part(&self) -> String {
        let mut out = String::with_capacity(KEY_PART_LEN);
        self.push_key_part(&mut out);
        out
    }

    /// Append the key part to `out`, with no format machinery: every cell key
    /// a purge or a replay writes spells two or four of them.
    pub(crate) fn push_key_part(&self, out: &mut String) {
        // Each half zero padded and lower case, as `{:016x}` and `{:08x}`
        // write them. The digits fill a buffer of bytes and land in one
        // push: a push per digit costs a check of its encoding each.
        let digit = |value: u64, shift: u32| {
            let nibble = u8::try_from((value >> (shift * 4)) & 0xf).unwrap_or(0);
            if nibble < 10 {
                b'0' + nibble
            } else {
                b'a' + nibble - 10
            }
        };
        let peer = self.peer.get();
        let counter = u64::from(self.counter.get());
        let mut part = [b'_'; KEY_PART_LEN];
        for (slot, shift) in part.iter_mut().zip((0..16).rev()) {
            *slot = digit(peer, shift);
        }
        for (slot, shift) in part.iter_mut().skip(17).zip((0..8).rev()) {
            *slot = digit(counter, shift);
        }
        if let Ok(part) = std::str::from_utf8(&part) {
            out.push_str(part);
        }
    }

    /// Parse one `"{peer:016x}_{counter:08x}"` half. `None` on any malformed
    /// input (defensive against a corrupt or foreign entry).
    ///
    /// Only the canonical spelling [`to_key_part`](Self::to_key_part) writes
    /// reads back. A short, signed or upper-case spelling would name the same
    /// uid under a second key. A crafted peer could shadow a cell with it, so
    /// it is refused.
    pub fn parse(s: &str) -> Option<Self> {
        // The canonical spelling is 16 lowercase hex digits, `_`, then 8. One
        // walk of the bytes at their fixed places checks and reads them. It
        // allocates nothing: an index build and every replayed cell key read
        // each line element through it.
        let bytes = s.as_bytes();
        if bytes.len() != KEY_PART_LEN || bytes.get(16) != Some(&b'_') {
            return None;
        }
        let value = |digits: &[u8]| {
            digits.iter().try_fold(0u64, |value, digit| {
                let nibble = match digit {
                    b'0'..=b'9' => digit - b'0',
                    b'a'..=b'f' => digit - b'a' + 10,
                    _ => return None,
                };
                Some((value << 4) | u64::from(nibble))
            })
        };
        let peer = value(bytes.get(..16)?)?;
        let counter = u32::try_from(value(bytes.get(17..)?)?).ok()?;
        Some(Uid {
            peer: ambre_core::PeerId::new(peer),
            counter: ambre_core::IdCounter::new(counter),
        })
    }

    /// Parse the compact `"{peer:x}_{counter:x}"` a stored formula writes,
    /// with no padding. The formula parser recognises the token first, and a
    /// stored formula keeps the bytes it was written with.
    pub fn parse_hex(s: &str) -> Option<Self> {
        let (peer, ctr) = s.split_once('_')?;
        Some(Uid {
            peer: ambre_core::PeerId::new(u64::from_str_radix(peer, 16).ok()?),
            counter: ambre_core::IdCounter::new(u32::from_str_radix(ctr, 16).ok()?),
        })
    }
}

/// The length of a key part: 16 hex digits, `_`, then 8.
pub(crate) const KEY_PART_LEN: usize = 25;

/// A uid serialises as its key part, the string the document stores. A record
/// that carries one thus keeps the bytes of the string it held before.
/// The read goes through [`Uid::parse`], and a malformed key part refuses the
/// whole record.
impl serde::Serialize for Uid {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_key_part())
    }
}

impl<'de> serde::Deserialize<'de> for Uid {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let part = <std::borrow::Cow<'de, str>>::deserialize(deserializer)?;
        Uid::parse(&part).ok_or_else(|| serde::de::Error::custom("not a uid key part"))
    }
}

/// The key a cell is stored under in the per-sheet cell, style and merge
/// maps: `"{row_element}:{col_element}"`, per `trame-schema`. Each half is the
/// spelling of the element that carries its line: the bare uid of a minted
/// line, `"{uid}#{element}"` of a derived one. Two minted lines make the
/// 51-char key of version 1. The one place the pair is joined.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CellKey(String);

impl CellKey {
    /// The key of the cell at the `(row, col)` element pair.
    #[must_use]
    pub fn of(row: Element, col: Element) -> Self {
        let mut key = String::with_capacity(4 * KEY_PART_LEN + 3);
        row.push_spelling(&mut key);
        key.push(':');
        col.push_spelling(&mut key);
        Self(key)
    }

    /// The key `key` spells, when it reads as a pair of elements. A key reads
    /// back only from its canonical spelling, so the text is kept as it came
    /// and never spelled again from the parsed pair.
    #[must_use]
    pub fn read(key: &str) -> Option<Self> {
        Some(Self::of_read(key, parse_cell_key(key)?))
    }

    /// The key `key` spells, which [`parse_cell_key`] read as `pair`. A key
    /// reads only from its canonical spelling, so the text is kept as it came.
    #[must_use]
    pub fn of_read(key: &str, pair: (Element, Element)) -> Self {
        let read = Self(key.to_owned());
        debug_assert_eq!(
            read,
            Self::of(pair.0, pair.1),
            "a key reads from one spelling"
        );
        read
    }

    /// The key, for the Loro call into the map.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Where the key reads in `index`, and its rank against another key at
    /// the same place. `None` for a key whose element is gone.
    #[must_use]
    pub fn place_in(
        &self,
        index: &super::SheetIndex,
    ) -> Option<(ambre_bus::CellPos, super::CellRank)> {
        index.place(&self.0)
    }

    /// Whether a hiding register of `index` holds the cell this key names
    /// ([`SheetIndex::conceals`](super::SheetIndex::conceals)).
    #[must_use]
    pub fn is_concealed_in(&self, index: &super::SheetIndex) -> bool {
        index.conceals(&self.0)
    }
}

/// Inverse of [`CellKey::of`]: parse a stored key back into its `(row, col)`
/// element pair. Returns `None` on any malformed key.
pub fn parse_cell_key(key: &str) -> Option<(Element, Element)> {
    // A row half is one key part, or two around `#`. So `:` stands right
    // after one of those two lengths, and no search finds it.
    let split = [KEY_PART_LEN, 2 * KEY_PART_LEN + 1]
        .into_iter()
        .find(|at| key.as_bytes().get(*at) == Some(&b':'))?;
    let (row, col) = key.split_at_checked(split)?;
    Some((Element::parse(row)?, Element::parse(col.get(1..)?)?))
}

ambre_core::define_flag! {
    /// Whether building an index skipped a line element it could not read.
    pub enum LineRead {
        /// Every element held a uid this build reads.
        Clean,
        /// At least one element held no readable uid, and was skipped.
        Skipped,
    }
}

/// The unit tests of the sheet index module.
#[cfg(test)]
#[path = "sheet_index_tests.rs"]
mod tests;
