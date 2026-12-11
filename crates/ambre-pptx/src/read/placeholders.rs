//! The placeholders of a layout and a master, and the one a slide shape
//! inherits from.

use std::collections::BTreeMap;

use ambre_core::index::Pos;

use super::package::Part;
use super::state::master_type;
use super::xml::{self, Element, Ns};

/// The placeholders of the shape tree of one part, by the keys a slide
/// matches them by. Each value is the place of the shape among the children
/// of `p:spTree`, the first of a key kept, as a scan finds it. A slide of
/// many placeholders thus reads its layout and its master by lookups, never
/// by a scan per placeholder (`W305`).
#[derive(Default)]
pub(super) struct Placeholders {
    pub(super) by_index: BTreeMap<String, Pos<TreeChildren>>,
    pub(super) by_type: BTreeMap<String, Pos<TreeChildren>>,
    pub(super) by_master_type: BTreeMap<String, Pos<TreeChildren>>,
}

/// The children of a shape tree, `p:spTree`, as a part holds them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum TreeChildren {}

impl ambre_core::index::Axis for TreeChildren {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("TreeChild");
}

impl Placeholders {
    pub(super) fn of(root: &Element) -> Self {
        let mut out = Self::default();
        let Some(tree) = root
            .child(Ns::P, "cSld")
            .and_then(|c| c.child(Ns::P, "spTree"))
        else {
            return out;
        };
        for (at, node) in tree.children.iter().enumerate() {
            let at = Pos::<TreeChildren>::from_usize(at);
            let xml::Node::Element(sp) = node else {
                continue;
            };
            if !sp.is(Ns::P, "sp") {
                continue;
            }
            let Some(ph) = placeholder(sp) else {
                continue;
            };
            if let Some(index) = ph.index {
                out.by_index.entry(index).or_insert(at);
            }
            out.by_master_type
                .entry(master_type(&ph.spelled).to_owned())
                .or_insert(at);
            out.by_type.entry(ph.spelled).or_insert(at);
        }
        out
    }
}

/// The shape at `at` among the children of the shape tree of `part`, with
/// the placeholder it is.
pub(super) fn placeholder_at<'p>(
    part: &'p Part,
    at: Option<&Pos<TreeChildren>>,
) -> Option<(Placeholder, &'p Element)> {
    let sp = match part
        .root
        .child(Ns::P, "cSld")?
        .child(Ns::P, "spTree")?
        .children
        .get(at?.to_usize())?
    {
        xml::Node::Element(sp) => sp,
        xml::Node::Text(_) => return None,
    };
    Some((placeholder(sp)?, sp))
}

/// The kind of a placeholder, as its master and its text style group it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlaceholderKind {
    Title,
    CentredTitle,
    Body,
    /// A date, a footer, a slide number, a picture or an object
    /// placeholder.
    Other,
}

/// A placeholder of a slide, a layout or a master: its kind and its
/// index, which the layout matches it by.
#[derive(Clone, Debug)]
pub(super) struct Placeholder {
    pub(super) kind: PlaceholderKind,
    /// The type as the file spells it, which a master matches.
    pub(super) spelled: String,
    pub(super) index: Option<String>,
}

/// The placeholder `sp` is, if it is one.
pub(super) fn placeholder(sp: &Element) -> Option<Placeholder> {
    let ph = sp
        .elements()
        .find(|e| e.name().starts_with("nv"))?
        .child(Ns::P, "nvPr")?
        .child(Ns::P, "ph")?;
    let spelled = ph.attr("type").unwrap_or("body").to_owned();
    let kind = match spelled.as_str() {
        "title" => PlaceholderKind::Title,
        "ctrTitle" => PlaceholderKind::CentredTitle,
        "body" | "subTitle" | "obj" => PlaceholderKind::Body,
        _ => PlaceholderKind::Other,
    };
    Some(Placeholder {
        kind,
        spelled,
        index: ph.attr("idx").map(str::to_owned),
    })
}
