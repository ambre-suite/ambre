//! The generation of a derived line: the key it is stored under, and the uid
//! a derivation mints from it (`TRAME-270`).

use crate::logic::document::sheet_index::Uid;
use crate::logic::document::{AxisOrder, Element};
use ambre_core::id::{Id, Sheet};
use ambre_core::{OpenRange, Version, VersionKind};
use blake2::{Blake2b512, Digest};

/// The space of the generation a line carries (`TRAME-271`): how many lines
/// were derived after it, less one, in the history a peer holds.
pub enum LineGeneration {}

impl VersionKind for LineGeneration {
    type Repr = u32;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("LineGeneration");
}

impl OpenRange for LineGeneration {}

/// The domain string the derivation hashes first, so no other BLAKE2b input of
/// the workspace can produce a line uid.
const DERIVATION_DOMAIN: &[u8] = b"ambre-trame-line-v1";

/// What a derived line follows: the line before it, or the axis root when the
/// axis is empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Before {
    Root,
    Line(Uid),
}

impl Before {
    /// The half of a generation key that names what the line follows.
    fn key<L: AxisOrder>(self) -> String {
        match self {
            Before::Root => L::ROOT_KEY.to_owned(),
            Before::Line(uid) => uid.to_key_part(),
        }
    }
}

/// The generation key `"{before}:{generation:08x}"` of `line_gen_{sheet}`.
pub(super) fn generation_key<L: AxisOrder>(
    before: Before,
    generation: Version<LineGeneration>,
) -> String {
    format!("{}:{generation:08x}", before.key::<L>())
}

/// The half of a generation key that names what the line follows. It is cut
/// at the fixed width of the generation [`generation_key`] writes, with no
/// scan of the key. `None` for a key of any other shape.
pub(super) fn line_of_generation_key(key: &str) -> Option<&str> {
    let cut = key.len().checked_sub(GENERATION_DIGITS + 1)?;
    let (before, rest) = key.split_at_checked(cut)?;
    rest.starts_with(':').then_some(before)
}

/// The hex digits of the generation half of a generation key.
const GENERATION_DIGITS: usize = 8;

/// Read a generation key of axis `L` back into its two halves. `None` for a
/// key of the other axis root, and for any other spelling than the one
/// [`generation_key`] writes. A uid half names a line of either axis: the
/// derivation reads it under the line it hangs after alone.
pub(super) fn parse_generation_key<L: AxisOrder>(
    key: &str,
) -> Option<(Before, Version<LineGeneration>)> {
    let (before, generation) = key.rsplit_once(':')?;
    let value = u32::from_str_radix(generation, 16).ok()?;
    let parsed = Version::<LineGeneration>::new(value);
    let before = if before == L::ROOT_KEY {
        Before::Root
    } else {
        Before::Line(Uid::parse(before)?)
    };
    (generation_key::<L>(before, parsed) == key).then_some((before, parsed))
}

/// The uid of the line derived after `before` at generation `generation`, on
/// axis `L` of `sheet`. It is BLAKE2b over the domain and the four inputs, cut
/// to 96 bits. 64 bits fill the `peer` half and 32 bits the `counter` half, so a
/// reader parses it as any uid (`TRAME-248`). The inputs are sealed document
/// content, and the uid never leaves the sealed document (`ZK-001`).
pub(super) fn derive_uid<L: AxisOrder>(
    sheet: &Id<Sheet>,
    before: Before,
    generation: Version<LineGeneration>,
) -> Option<Uid> {
    let mut hasher = Blake2b512::new();
    hasher.update(DERIVATION_DOMAIN);
    let sheet = sheet.as_str().as_bytes();
    hasher.update(u64::try_from(sheet.len()).ok()?.to_le_bytes());
    hasher.update(sheet);
    hasher.update([L::TAG]);
    match before {
        Before::Root => hasher.update([0]),
        Before::Line(uid) => {
            hasher.update([1]);
            hasher.update(uid.peer.get().to_le_bytes());
            hasher.update(uid.counter.get().to_le_bytes());
        }
    }
    hasher.update(generation.get().to_le_bytes());
    let digest = hasher.finalize();
    let (peer, rest) = digest.as_slice().split_first_chunk::<8>()?;
    let counter = rest.first_chunk::<4>()?;
    Some(Uid {
        peer: ambre_core::PeerId::new(u64::from_le_bytes(*peer)),
        counter: ambre_core::IdCounter::new(u32::from_le_bytes(*counter)),
    })
}

/// The lines a write past the used range adds on one axis, planned before
/// anything is written so a refusal writes nothing.
pub(crate) struct Growth<L: AxisOrder> {
    pub(super) steps: Vec<GrowthStep>,
    pub(super) axis: std::marker::PhantomData<fn() -> L>,
}

/// A line past the used range, as the next write would add it.
pub(crate) struct ComingLine {
    /// The line it hangs after.
    pub(super) before: Before,
    pub(super) generation: Version<LineGeneration>,
    pub(crate) uid: Uid,
}

/// One derived line of a [`Growth`]: the record it writes and the element it
/// pushes.
pub(super) struct GrowthStep {
    pub(super) before: Before,
    pub(super) generation: Version<LineGeneration>,
    pub(super) element: Element,
}
