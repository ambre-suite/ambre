//! The element of an axis list, the register that hides an element, and the
//! slot a line holds.

use crate::logic::document::sheet_index::{KEY_PART_LEN, Uid};
use crate::logic::document::{AxisOrder, ListAxis};
use ambre_bus::{Col, Row};
use ambre_core::index::Axis;

/// The identity of one element of an axis list (`TRAME-270`).
///
/// A minted line's element is its uid. A derived line's element is a uid
/// minted from the session counter, so no two pushes share one. The order of
/// two element ids picks the visible element of a repeated uid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ElementId(Uid);

impl ElementId {
    /// The element id a minted line carries: its uid.
    #[must_use]
    pub fn of_minted(uid: Uid) -> Self {
        Self(uid)
    }

    /// The element id `id`, minted from the session counter for a derived
    /// line.
    #[must_use]
    pub fn minted(id: Uid) -> Self {
        Self(id)
    }

    /// The uid form the element id is spelled in.
    #[must_use]
    pub fn spelled(self) -> Uid {
        self.0
    }
}

/// One element of an axis list: the line it names and its own identity.
///
/// A formula reference to a line stores the same pair, so it reads `#REF!`
/// once its element is gone, whatever uid comes back (`TRAME-278`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Element {
    /// The line.
    pub uid: Uid,
    /// The element that carries it.
    pub id: ElementId,
}

impl Element {
    /// The element of a minted line, whose id is its uid.
    #[must_use]
    pub fn minted(uid: Uid) -> Self {
        Self {
            uid,
            id: ElementId::of_minted(uid),
        }
    }

    /// The element `id` of the derived line `uid`.
    #[must_use]
    pub fn derived(uid: Uid, id: ElementId) -> Self {
        Self { uid, id }
    }

    /// Whether the element names its line by its uid alone, as a minted line
    /// does.
    #[must_use]
    pub fn is_minted(&self) -> bool {
        self.id.0 == self.uid
    }

    /// The list value: the bare uid of a minted line, `"{uid}#{element}"` for a
    /// derived one, each half in the canonical spelling (`TRAME-248`).
    pub(crate) fn spell(&self) -> String {
        let mut out = String::with_capacity(51);
        self.push_spelling(&mut out);
        out
    }

    /// Append the list value to `out`, as [`spell`](Self::spell) writes it.
    pub(crate) fn push_spelling(&self, out: &mut String) {
        self.uid.push_key_part(out);
        if !self.is_minted() {
            out.push('#');
            self.id.0.push_key_part(out);
        }
    }

    /// Read a list value back. `None` for any other spelling, a bare uid or a
    /// derived pair each read from its canonical halves alone (`TRAME-248`).
    pub(crate) fn parse(value: &str) -> Option<Self> {
        // A spelling is one half or two halves around `#`, each of a fixed
        // length: the length picks the shape, with no search for `#`.
        if value.len() == KEY_PART_LEN {
            return Uid::parse(value).map(Self::minted);
        }
        if value.as_bytes().get(KEY_PART_LEN) != Some(&b'#') {
            return None;
        }
        match value.split_at_checked(KEY_PART_LEN) {
            None => None,
            Some((uid, id)) => {
                let id = id.get(1..)?;
                let element = Self::derived(Uid::parse(uid)?, ElementId(Uid::parse(id)?));
                // A pair spelling a minted element has one spelling: the bare uid.
                (!element.is_minted()).then_some(element)
            }
        }
    }
}

/// The unit of a count of hiding registers that name one element.
#[derive(Debug, PartialEq, Eq)]
pub enum Register {}

impl Axis for Register {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("Register");
}

/// The key of one hiding register of `line_hidden_{sheet}`
/// (`ambre-spec-trame-schema.md section 3`): the axis, the session that hid
/// the lines, and the first element it hides. No two live registers of one
/// session hide one element, so no two writers spell one key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HidingKey {
    pub(super) axis: ListAxis,
    pub(super) peer: ambre_core::PeerId,
    first: Element,
}

impl HidingKey {
    /// The key a delete of axis `L` by the session `peer` writes, whose
    /// first hidden element is `first`.
    pub(super) fn of<L: AxisOrder>(peer: ambre_core::PeerId, first: Element) -> Self {
        Self {
            axis: L::LIST,
            peer,
            first,
        }
    }

    /// The session that wrote the register (`TRAME-302`).
    #[must_use]
    pub fn peer(&self) -> ambre_core::PeerId {
        self.peer
    }

    /// The map key: `"{axis}:{peer:016x}:{first element}"`.
    pub(crate) fn spell(&self) -> String {
        let root = match self.axis {
            ListAxis::Cols => <Col as AxisOrder>::ROOT_KEY,
            ListAxis::Rows | ListAxis::Generations | ListAxis::Hidden => {
                <Row as AxisOrder>::ROOT_KEY
            }
        };
        let mut out = format!("{root}:{:016x}:", self.peer.get());
        self.first.push_spelling(&mut out);
        out
    }

    /// Read a map key back. `None` for any other spelling than the one
    /// [`spell`](Self::spell) writes.
    pub(crate) fn parse(key: &str) -> Option<Self> {
        let (root, rest) = key.split_once(':')?;
        let axis = if root == <Row as AxisOrder>::ROOT_KEY {
            ListAxis::Rows
        } else if root == <Col as AxisOrder>::ROOT_KEY {
            ListAxis::Cols
        } else {
            return None;
        };
        let (peer, first) = rest.split_once(':')?;
        if peer.len() != 16 {
            return None;
        }
        let parsed = Self {
            axis,
            peer: ambre_core::PeerId::new(u64::from_str_radix(peer, 16).ok()?),
            first: Element::parse(first)?,
        };
        (parsed.spell() == key).then_some(parsed)
    }
}

/// The value of a hiding register: the spelling of each element it hides,
/// one per line, in list order.
pub(crate) fn spell_register(elements: &[Element]) -> Vec<u8> {
    let mut out = String::with_capacity(elements.len() * 52);
    for (n, element) in elements.iter().enumerate() {
        if n > 0 {
            out.push('\n');
        }
        element.push_spelling(&mut out);
    }
    out.into_bytes()
}

/// The elements a register value names. `None` for a value no build writes.
pub(crate) fn parse_register(value: &[u8]) -> Option<Vec<Element>> {
    std::str::from_utf8(value)
        .ok()?
        .split('\n')
        .map(Element::parse)
        .collect()
}

/// One hiding register a change wrote (`Some`) or deleted (`None`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HiddenEdit {
    pub(crate) key: HidingKey,
    pub(crate) elements: Option<Vec<Element>>,
}

/// The index space of the raw list: one slot per element, hidden ones too.
#[derive(Debug, PartialEq, Eq)]
pub enum Slot {}

impl Axis for Slot {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Slot");
}
