//! The state of one document written anew into another, as one session writes
//! it (`ambre-spec-duplicate.md section 3`, `DUP-002`).
//!
//! A snapshot carries every operation of its document: what was deleted, and
//! who typed each letter. A copy must carry neither. So nothing is imported
//! here. The walk reads what the source shows now, and writes it into the
//! target as ordinary operations of the target's own session.
//!
//! A node of a tree takes a new identifier on the way. The text of an old one
//! may stand in a register, as a key or in the name of a root container. The
//! walk rewrites it in each of these places. A value that packs an identifier
//! some other way is the application's to rewrite, through [`Rules`].

use ambre_core::hash::HashMap;
use ambre_core::{ContentHash, Validated};
use loro::{
    Container, ContainerID, ContainerTrait as _, ContainerType, LoroDoc, LoroError, LoroMap,
    LoroText, LoroTree, LoroValue, TextDelta, TreeID, TreeParentId, ValueOrContainer,
};

/// The identifier each node of the source took in the target.
#[derive(Debug, Default)]
pub struct Moved(HashMap<TreeID, TreeID>);

impl Moved {
    /// The node of the target that stands for `node`, or `None` for a node
    /// that did not travel.
    #[must_use]
    pub fn get(&self, node: &TreeID) -> Option<TreeID> {
        self.0.get(node).copied()
    }

    /// Note that `node` of the source stands as `there` in the target.
    pub(crate) fn note(&mut self, node: TreeID, there: TreeID) {
        self.0.insert(node, there);
    }

    /// The key or the root name `text`, with the identifier it spells moved.
    /// One that spells no identifier stays as it is. One that names a node
    /// left behind has no target, and answers `None`.
    pub(crate) fn name(&self, text: &str) -> Option<String> {
        if self.0.is_empty() {
            return Some(text.to_owned());
        }
        // The name of a root joins a tag and an identifier with a colon.
        let (tag, id) = match text.rsplit_once(':') {
            Some((tag, id)) => (Some(tag), id),
            None => (None, text),
        };
        let Ok(node) = TreeID::try_from(id) else {
            return Some(text.to_owned());
        };
        let moved = self.get(&node)?;
        Some(match tag {
            Some(tag) => format!("{tag}:{moved}"),
            None => moved.to_string(),
        })
    }
}

/// The address each picture of the source took in the target, by its address
/// in the source.
#[derive(Debug, Default)]
pub struct Pictures(Vec<(Validated<ContentHash>, Validated<ContentHash>)>);

impl Pictures {
    /// Note that the picture at `from` stands at `to` in the target.
    pub fn moved(&mut self, from: Validated<ContentHash>, to: Validated<ContentHash>) {
        let at = self
            .0
            .partition_point(|(held, _)| held.as_str() < from.as_str());
        self.0.insert(at, (from, to));
    }

    /// The address in the target of the picture at `address`, or `None` for
    /// one that did not travel.
    #[must_use]
    pub fn get(&self, address: &str) -> Option<&Validated<ContentHash>> {
        let at = self
            .0
            .binary_search_by(|(held, _)| held.as_str().cmp(address))
            .ok()?;
        self.0.get(at).map(|(_, to)| to)
    }
}

/// Where a value of the source stands: the root container it is under, and
/// the key or the mark that holds it.
#[derive(Debug, Clone, Copy)]
pub struct Slot<'a> {
    /// The name of the root container.
    pub root: &'a str,
    /// The key of the map, or the name of the text mark.
    pub key: &'a str,
}

/// What one application changes of its own document on the way.
pub trait Rules {
    /// The key written for `key`, or `None` to write it as it is.
    fn key(&self, _at: Slot<'_>) -> Option<String> {
        None
    }

    /// The value written for `value`, or `None` to leave it out. It answers
    /// for each register of a map and each mark of a text.
    fn value(&self, at: Slot<'_>, value: LoroValue, moved: &Moved) -> Option<LoroValue>;

    /// Whether the container under `at` travels.
    fn container(&self, at: Slot<'_>, child: &Container) -> Travels;

    /// Whether a mark that [`value`](Self::value) leaves out is still written
    /// on characters a walk back to an earlier version writes anew.
    fn comes_back(&self, _at: Slot<'_>) -> Travels {
        Travels::Stays
    }
}

ambre_core::define_flag! {
    /// Whether a container of the source is written into the target.
    pub enum Travels {
        /// It is left behind, with everything under it.
        Stays,
        /// It is written anew.
        Goes,
    }
}

/// One walk from a source to a target. The rules are behind a pointer, so the
/// Main module holds one walk and not one for each application.
struct Walk<'a> {
    rules: &'a dyn Rules,
    moved: Moved,
}

/// Write what `source` shows into `target`, under the session of `target`.
///
/// The target keeps the containers it already has under a key both hold, so
/// the scaffolding every peer shares stays shared. It loses the keys, the
/// items and the nodes the source does not have. The caller commits.
///
/// # Errors
/// Loro's refusal of a write. The target then holds a part of the document,
/// and the caller drops it.
pub fn replant(source: &LoroDoc, target: &LoroDoc, rules: &dyn Rules) -> Result<(), LoroError> {
    let mut walk = Walk {
        rules,
        moved: Moved::default(),
    };
    let roots = roots_of(source);
    // What a new document holds from its creation and the source lost since,
    // such as its first sheet.
    for (name, root) in roots_of(target) {
        if !roots.iter().any(|(held, _)| *held == name) && walk.goes(&name, "", &root) {
            match &root {
                Container::Tree(tree) => fell(tree)?,
                root => walk.fill(&name, &blank(root)?, root)?,
            }
        }
    }
    // The trees go first: every other place may name one of their nodes.
    let mut nodes = Vec::new();
    for (name, root) in &roots {
        if let Container::Tree(tree) = root
            && walk.goes(name, "", root)
        {
            let into = target.get_tree(name.as_str());
            fell(&into)?;
            walk.grow(tree, TreeParentId::Root, &into, TreeParentId::Root)?;
            nodes.push((name, tree, into));
        }
    }
    for (name, tree, into) in nodes {
        for node in tree.nodes() {
            if let Some(moved) = walk.moved.get(&node) {
                walk.map(name, &tree.get_meta(node)?, &into.get_meta(moved)?)?;
            }
        }
    }
    for (name, root) in &roots {
        let Some(into) = walk.moved.name(name).filter(|_| walk.goes(name, "", root)) else {
            continue;
        };
        // A tree grew above.
        if !matches!(root, Container::Tree(_))
            && let Some(into) = target.get_container(ContainerID::new_root(&into, root.get_type()))
        {
            walk.fill(name, root, &into)?;
        }
    }
    Ok(())
}

/// Delete every node of `tree`.
fn fell(tree: &LoroTree) -> Result<(), LoroError> {
    tree.roots()
        .into_iter()
        .try_for_each(|old| tree.delete(old))
}

/// The address of each picture `doc` shows under a key named `key`, at any
/// depth, in one order.
#[must_use]
pub fn pictures_under(doc: &LoroDoc, key: &str) -> Vec<Validated<ContentHash>> {
    texts_under(doc, key)
        .iter()
        .filter_map(|text| Validated::<ContentHash>::parse(text.as_str()).ok())
        .collect()
}

/// Every text `doc` shows under a key named `key`, at any depth, in one
/// order.
fn texts_under(doc: &LoroDoc, key: &str) -> Vec<String> {
    let mut found = Vec::new();
    // A stack and not a recursion: a peer sets the depth.
    let mut left = vec![doc.get_deep_value()];
    while let Some(value) = left.pop() {
        match value {
            LoroValue::Map(map) => {
                for (held, value) in map.iter() {
                    match value {
                        LoroValue::String(text) if held == key => {
                            found.push(text.to_string());
                        }
                        LoroValue::Map(_) | LoroValue::List(_) => left.push(value.clone()),
                        _ => {}
                    }
                }
            }
            LoroValue::List(list) => left.extend(list.iter().cloned()),
            _ => {}
        }
    }
    found.sort_unstable();
    found.dedup();
    found
}

/// The root containers of `doc`, by name. A mergeable child counts as a root
/// for Loro, and its parent writes it.
pub(crate) fn roots_of(doc: &LoroDoc) -> Vec<(String, Container)> {
    let LoroValue::Map(roots) = doc.get_value() else {
        return Vec::new();
    };
    sorted(roots.keys())
        .into_iter()
        .filter_map(|name| {
            let LoroValue::Container(id) = roots.get(&name)? else {
                return None;
            };
            Some((name, doc.get_container(id.clone())?))
        })
        .collect()
}

/// `names` in one order, so one source writes one run of operations.
pub(crate) fn sorted(names: impl Iterator<Item = impl ToString>) -> Vec<String> {
    let mut names: Vec<String> = names.map(|name| name.to_string()).collect();
    names.sort_unstable();
    names
}

impl Walk<'_> {
    fn goes(&self, root: &str, key: &str, child: &Container) -> bool {
        self.rules.container(Slot { root, key }, child) == Travels::Goes
    }

    /// Write `value`, read under `at`, as the target holds it.
    fn value(&self, at: Slot<'_>, value: LoroValue) -> Option<LoroValue> {
        // A register that names a dead node keeps what it holds. A user may
        // have typed the same letters, and a reader finds no node there.
        let value = match value {
            LoroValue::String(text) => match self.moved.name(&text) {
                Some(moved) => LoroValue::from(moved),
                None => LoroValue::String(text),
            },
            value => value,
        };
        self.rules.value(at, value, &self.moved)
    }

    /// Mint in `into`, under `there`, a node for each node under `parent`.
    fn grow(
        &mut self,
        tree: &LoroTree,
        parent: TreeParentId,
        into: &LoroTree,
        there: TreeParentId,
    ) -> Result<(), LoroError> {
        // A stack and not a recursion: a peer sets the depth of the tree.
        let mut left = vec![(parent, there)];
        while let Some((parent, there)) = left.pop() {
            for node in tree.children(parent).unwrap_or_default() {
                let moved = into.create(there)?;
                self.moved.0.insert(node, moved);
                left.push((TreeParentId::Node(node), TreeParentId::Node(moved)));
            }
        }
        Ok(())
    }

    fn map(&self, root: &str, from: &LoroMap, into: &LoroMap) -> Result<(), LoroError> {
        let mut kept = Vec::new();
        for key in sorted(from.keys()) {
            let Some(value) = from.get(&key) else {
                continue;
            };
            let renamed = self.rules.key(Slot { root, key: &key });
            let Some(name) = renamed.or_else(|| self.moved.name(&key)) else {
                continue;
            };
            match value {
                ValueOrContainer::Value(value) => {
                    if let Some(value) = self.value(Slot { root, key: &key }, value) {
                        // The write of an equal value is no operation.
                        into.insert(&name, value)?;
                        kept.push(name);
                    }
                }
                ValueOrContainer::Container(child) => {
                    if self.goes(root, &key, &child) {
                        self.child(root, &child, into, &name)?;
                        kept.push(name);
                    }
                }
            }
        }
        kept.sort_unstable();
        for key in sorted(into.keys()) {
            // A key a rule left out of the copy is the target's own.
            if kept.binary_search(&key).is_err() && from.get(&key).is_none() {
                into.delete(&key)?;
            }
        }
        Ok(())
    }

    /// Write the container `child` under `key` of `into`. A mergeable map
    /// stays mergeable, and a child the target holds is filled in place.
    fn child(
        &self,
        root: &str,
        child: &Container,
        into: &LoroMap,
        key: &str,
    ) -> Result<(), LoroError> {
        let kind = child.get_type();
        let held = into
            .get(key)
            .and_then(|held| held.into_container().ok())
            .filter(|held| held.get_type() == kind);
        let to = match held {
            Some(held) => held,
            // The schemas make no other mergeable child. One of a peer's own
            // reads the same as an ordinary child.
            None if kind == ContainerType::Map && child.id().is_root() => {
                Container::Map(into.ensure_mergeable_map(key)?)
            }
            None => into.insert_container(key, blank(child)?)?,
        };
        self.fill(root, child, &to)
    }

    /// Write what `from` holds into `into`, a container of the same kind.
    fn fill(&self, root: &str, from: &Container, into: &Container) -> Result<(), LoroError> {
        match (from, into) {
            (Container::Map(from), Container::Map(into)) => self.map(root, from, into),
            (Container::Text(from), Container::Text(into)) => self.text(root, from, into),
            (Container::List(_), Container::List(_))
            | (Container::MovableList(_), Container::MovableList(_)) => self.list(root, from, into),
            _ => Err(unwritable()),
        }
    }

    /// Write the items of `from` into `into`, two lists of one kind.
    fn list(&self, root: &str, from: &Container, into: &Container) -> Result<(), LoroError> {
        let (from, held) = (items(from), items(into));
        // What a new document holds already needs no operation.
        if !from.is_empty() && deep(&from) == deep(&held) {
            return Ok(());
        }
        match into {
            Container::List(into) => into.delete(0, held.len())?,
            Container::MovableList(into) => into.delete(0, held.len())?,
            _ => {}
        }
        for item in from {
            match item {
                ValueOrContainer::Value(value) => {
                    let value = self.value(Slot { root, key: "" }, value);
                    match (value, into) {
                        (Some(value), Container::List(into)) => into.push(value)?,
                        (Some(value), Container::MovableList(into)) => into.push(value)?,
                        _ => {}
                    }
                }
                ValueOrContainer::Container(child) => {
                    let new = blank(&child)?;
                    let new = match into {
                        Container::List(into) => into.push_container(new)?,
                        Container::MovableList(into) => into.push_container(new)?,
                        _ => return Err(unwritable()),
                    };
                    self.fill(root, &child, &new)?;
                }
            }
        }
        Ok(())
    }

    fn text(&self, root: &str, from: &LoroText, into: &LoroText) -> Result<(), LoroError> {
        into.delete(0, into.len_unicode())?;
        let runs: Vec<TextDelta> = from
            .to_delta()
            .into_iter()
            .map(|run| match run {
                TextDelta::Insert { insert, attributes } => TextDelta::Insert {
                    insert,
                    attributes: attributes.map(|marks| {
                        marks
                            .into_iter()
                            .filter_map(|(key, value)| {
                                let value = self.value(Slot { root, key: &key }, value)?;
                                Some((key, value))
                            })
                            .collect()
                    }),
                },
                run => run,
            })
            .collect();
        if runs.is_empty() {
            return Ok(());
        }
        into.apply_delta(&runs)
    }
}

/// The items of a list, movable or not.
pub(crate) fn items(list: &Container) -> Vec<ValueOrContainer> {
    let mut items = Vec::new();
    let mut note = |item| items.push(item);
    match list {
        Container::List(list) => list.for_each(&mut note),
        Container::MovableList(list) => list.for_each(&mut note),
        _ => {}
    }
    items
}

/// What `items` show, at any depth.
pub(crate) fn deep(items: &[ValueOrContainer]) -> Vec<LoroValue> {
    items.iter().map(ValueOrContainer::get_deep_value).collect()
}

/// An empty container of the kind of `child`, which joins the target. A kind
/// Loro does not know has none.
pub(crate) fn blank(child: &Container) -> Result<Container, LoroError> {
    match child.get_type() {
        ContainerType::Unknown(_) => Err(unwritable()),
        kind => Ok(Container::new(kind)),
    }
}

/// A container of a kind no schema of the suite stores in that place. Dropping
/// it in silence would lose content, so the copy fails.
fn unwritable() -> LoroError {
    LoroError::NotImplemented("a container of this kind in a copy")
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "replant_tests.rs"]
mod tests;
