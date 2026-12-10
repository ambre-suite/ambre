//! The small owned tree of a styles or settings part, built under a depth and
//! a node bound.

use ambre_opc::TreeBudget;
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use crate::xml::{self, XmlError};

/// The deepest nesting a tree may hold. A style or a settings part nests
/// below ten levels; a deeper one is hostile.
const MAX_DEPTH: usize = 64;

/// One element of a part read whole: its local name, its attributes by local
/// name, its children and the text directly inside it. A number style keeps a
/// literal in its text, so the tree keeps it too.
#[derive(Debug, Clone, Default)]
pub(crate) struct Node {
    name: String,
    attrs: Vec<(String, String)>,
    children: Vec<Node>,
    text: String,
}

impl Node {
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn attr(&self, local: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == local)
            .map(|(_, v)| v.as_str())
    }

    pub(crate) fn child(&self, local: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == local)
    }

    pub(crate) fn children(&self) -> &[Node] {
        &self.children
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    /// Every element of the tree, this one first, depth first.
    pub(crate) fn walk(&self) -> Vec<&Node> {
        let mut out = vec![self];
        let mut at = 0;
        while let Some(node) = out.get(at) {
            let children: Vec<&Node> = node.children.iter().collect();
            out.extend(children);
            at += 1;
        }
        out
    }
}

/// The root element of the part `bytes`.
///
/// # Errors
///
/// A malformed part, one that declares a document type, and one whose tree
/// passes the bound of a [`TreeBudget`].
pub(crate) fn tree(bytes: &[u8]) -> Result<Node, XmlError> {
    let mut reader = Reader::from_str(xml::utf8(bytes)?);
    let mut budget = TreeBudget::default();
    loop {
        match reader.read_event()? {
            Event::Start(e) => return subtree(&mut reader, &e, &mut budget),
            Event::Empty(e) => return node_of(&e, &mut budget),
            Event::DocType(_) => return Err(xml::document_type()),
            Event::Eof => return Err(XmlError::new("the part holds no root element")),
            _ => {}
        }
    }
}

/// The element `start` opens, read up to its end from `reader`. Every node
/// is charged to `budget`, which the caller keeps for the whole part, so
/// many subtrees of one part meet one bound.
pub(crate) fn subtree(
    reader: &mut Reader<&[u8]>,
    start: &BytesStart<'_>,
    budget: &mut TreeBudget,
) -> Result<Node, XmlError> {
    let mut stack = vec![node_of(start, budget)?];
    loop {
        match reader.read_event()? {
            Event::Start(e) => {
                if stack.len() >= MAX_DEPTH {
                    return Err(XmlError::new("the part nests too deep"));
                }
                stack.push(node_of(&e, budget)?);
            }
            Event::Empty(e) => {
                let node = node_of(&e, budget)?;
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(node);
                }
            }
            Event::End(_) => {
                let Some(done) = stack.pop() else {
                    return Err(XmlError::new("an end tag closes nothing"));
                };
                match stack.last_mut() {
                    Some(parent) => parent.children.push(done),
                    None => return Ok(done),
                }
            }
            Event::Text(t) => {
                if let Some(node) = stack.last_mut() {
                    node.text.push_str(&t.xml10_content());
                }
            }
            Event::CData(t) => {
                if let Some(node) = stack.last_mut() {
                    node.text.push_str(&t.xml10_content());
                }
            }
            Event::GeneralRef(r) => {
                if let Some(node) = stack.last_mut() {
                    xml::push_reference(&mut node.text, &r)?;
                }
            }
            Event::Eof => return Err(XmlError::new("the part ends inside an element")),
            Event::DocType(_) => return Err(xml::document_type()),
            Event::Comment(_) | Event::Decl(_) | Event::PI(_) => {}
        }
    }
}

/// The node `e` opens, charged to `budget` with its attributes. Its text
/// joins one string per node, which the part bound caps.
fn node_of(e: &BytesStart<'_>, budget: &mut TreeBudget) -> Result<Node, XmlError> {
    budget.node()?;
    let attrs = xml::attributes(e)?;
    for (_, value) in &attrs {
        budget.attr(ambre_core::Count::of(value.len()))?;
    }
    Ok(Node {
        name: xml::local_name(e),
        attrs,
        children: Vec::new(),
        text: String::new(),
    })
}
