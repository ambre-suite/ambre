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

use std::collections::BTreeSet;

use ambre_core::hash::HashMap;
use loro::{
    Container, ContainerTrait as _, LoroDoc, LoroError, LoroList, LoroMap, LoroMovableList,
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

    /// The key or the root name `text`, with the identifier it spells moved.
    /// One that spells no identifier stays as it is. One that names a node
    /// left behind has no target, and answers `None`.
    fn name(&self, text: &str) -> Option<String> {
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
            clear(&root)?;
        }
    }
    // The trees go first: every other place may name one of their nodes.
    let mut nodes = Vec::new();
    for (name, root) in &roots {
        if let Container::Tree(tree) = root
            && walk.goes(name, "", root)
        {
            let into = target.get_tree(name.as_str());
            for old in into.roots() {
                into.delete(old)?;
            }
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
        match root {
            Container::Map(map) => walk.map(name, map, &target.get_map(into))?,
            Container::List(list) => walk.list(name, list, &target.get_list(into))?,
            Container::MovableList(list) => {
                walk.movable(name, list, &target.get_movable_list(into))?;
            }
            Container::Text(text) => walk.text(name, text, &target.get_text(into))?,
            _ => {}
        }
    }
    Ok(())
}

/// Empty the root container `root`.
fn clear(root: &Container) -> Result<(), LoroError> {
    match root {
        Container::Map(map) => map.clear(),
        Container::List(list) => list.clear(),
        Container::MovableList(list) => list.clear(),
        Container::Text(text) => text.delete(0, text.len_unicode()),
        Container::Tree(tree) => tree
            .roots()
            .into_iter()
            .try_for_each(|old| tree.delete(old)),
        _ => Ok(()),
    }
}

/// Every text `doc` shows under a key named `key`, at any depth, in one
/// order. An application reads the addresses of its pictures with it.
#[must_use]
pub fn texts_under(doc: &LoroDoc, key: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    // A stack and not a recursion: a peer sets the depth.
    let mut left = vec![doc.get_deep_value()];
    while let Some(value) = left.pop() {
        match value {
            LoroValue::Map(map) => {
                for (held, value) in map.iter() {
                    match value {
                        LoroValue::String(text) if held == key => {
                            found.insert(text.to_string());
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
    found
}

/// The root containers of `doc`, by name. A mergeable child counts as a root
/// for Loro, and its parent writes it.
fn roots_of(doc: &LoroDoc) -> Vec<(String, Container)> {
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
fn sorted(names: impl Iterator<Item = impl ToString>) -> Vec<String> {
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
        let mut kept = BTreeSet::new();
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
                        kept.insert(name);
                    }
                }
                ValueOrContainer::Container(child) => {
                    if self.goes(root, &key, &child) {
                        self.child(root, &child, into, &name)?;
                        kept.insert(name);
                    }
                }
            }
        }
        let extra: Vec<String> = into
            .keys()
            .map(|key| key.to_string())
            .filter(|key| !kept.contains(key))
            .filter(|key| {
                // A key a rule left out of the copy is the target's own.
                from.get(key).is_none()
            })
            .collect();
        for key in extra {
            into.delete(&key)?;
        }
        Ok(())
    }

    /// Write the container `child` under `key` of `into`. A mergeable child
    /// stays mergeable, and a child the target holds is filled in place.
    fn child(
        &self,
        root: &str,
        child: &Container,
        into: &LoroMap,
        key: &str,
    ) -> Result<(), LoroError> {
        let merges = child.id().is_root();
        let held = into.get(key).and_then(|held| held.into_container().ok());
        match child {
            Container::Map(from) => {
                let to = match held {
                    Some(Container::Map(held)) => held,
                    _ if merges => into.ensure_mergeable_map(key)?,
                    _ => into.insert_container(key, LoroMap::new())?,
                };
                self.map(root, from, &to)
            }
            Container::List(from) => {
                let to = match held {
                    Some(Container::List(held)) => held,
                    _ if merges => into.ensure_mergeable_list(key)?,
                    _ => into.insert_container(key, LoroList::new())?,
                };
                self.list(root, from, &to)
            }
            Container::MovableList(from) => {
                let to = match held {
                    Some(Container::MovableList(held)) => held,
                    _ if merges => into.ensure_mergeable_movable_list(key)?,
                    _ => into.insert_container(key, LoroMovableList::new())?,
                };
                self.movable(root, from, &to)
            }
            Container::Text(from) => {
                let to = match held {
                    Some(Container::Text(held)) => held,
                    _ if merges => into.ensure_mergeable_text(key)?,
                    _ => into.insert_container(key, LoroText::new())?,
                };
                self.text(root, from, &to)
            }
            _ => Ok(()),
        }
    }

    fn list(&self, root: &str, from: &LoroList, into: &LoroList) -> Result<(), LoroError> {
        // What a new document holds already needs no operation.
        if !from.is_empty() && from.get_deep_value() == into.get_deep_value() {
            return Ok(());
        }
        into.delete(0, into.len())?;
        for item in (0..from.len()).filter_map(|at| from.get(at)) {
            match item {
                ValueOrContainer::Value(value) => {
                    if let Some(value) = self.value(Slot { root, key: "" }, value) {
                        into.push(value)?;
                    }
                }
                ValueOrContainer::Container(Container::Map(child)) => {
                    self.map(root, &child, &into.push_container(LoroMap::new())?)?;
                }
                ValueOrContainer::Container(Container::Text(child)) => {
                    self.text(root, &child, &into.push_container(LoroText::new())?)?;
                }
                ValueOrContainer::Container(_) => return Err(unknown_item()),
            }
        }
        Ok(())
    }

    fn movable(
        &self,
        root: &str,
        from: &LoroMovableList,
        into: &LoroMovableList,
    ) -> Result<(), LoroError> {
        if !from.is_empty() && from.get_deep_value() == into.get_deep_value() {
            return Ok(());
        }
        into.delete(0, into.len())?;
        for at in 0..from.len() {
            match from.get(at) {
                Some(ValueOrContainer::Value(value)) => {
                    if let Some(value) = self.value(Slot { root, key: "" }, value) {
                        into.push(value)?;
                    }
                }
                Some(ValueOrContainer::Container(Container::Map(child))) => {
                    self.map(root, &child, &into.push_container(LoroMap::new())?)?;
                }
                Some(ValueOrContainer::Container(_)) => return Err(unknown_item()),
                None => {}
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

/// A list item of a kind no schema of the suite stores in a list. Dropping it
/// in silence would lose content, so the copy fails.
fn unknown_item() -> LoroError {
    LoroError::NotImplemented("a container of this kind in a list")
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "replant_tests.rs"]
mod tests;
