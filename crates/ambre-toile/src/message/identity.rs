//! Identity: the minted ids of a node, which a move never changes
//! (`ambre-spec-toile-schema.md`).

use ambre_core::id::{Connector, Element, Id};
use serde::{Deserialize, Serialize};

// A node, a connector, a frame and a comment thread each carry an `Id` of
// `ambre_core::id`, minted once as `"{peer:016x}_{counter:08x}"` and never
// reused. The id is a value, never a Loro op id, so a `LoroMovableList::mov`
// reorder leaves every reference valid. Two peers that create a node at the
// same time mint distinct ids (distinct `PeerID`), and both nodes survive
// (`ambre-spec-toile-schema.md`).

/// Z-order node identity (`toile-z-order`): `layers` interleaves
/// elements and connectors in a single back-to-front paint order, so a connector
/// can sit behind an element.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum NodeId {
    Element(Id<Element>),
    Connector(Id<Connector>),
}

impl NodeId {
    /// Encode for storage in the `layers` `LoroMovableList` as a plain string:
    /// `"E:{id}"` for an element, `"C:{id}"` for a connector. Chosen over a Loro
    /// sub-map so the list stays a flat, order-preserving sequence.
    pub fn encode(&self) -> String {
        match self {
            NodeId::Element(id) => format!("E:{id}"),
            NodeId::Connector(id) => format!("C:{id}"),
        }
    }

    /// Inverse of [`encode`](Self::encode). Returns `None` on a malformed tag
    /// (a defensive guard, never expected on a well-formed document).
    pub fn decode(s: &str) -> Option<Self> {
        let (tag, rest) = s.split_once(':')?;
        match tag {
            "E" => Some(NodeId::Element(Id::from_text(rest.to_owned()))),
            "C" => Some(NodeId::Connector(Id::from_text(rest.to_owned()))),
            _ => None,
        }
    }
}
