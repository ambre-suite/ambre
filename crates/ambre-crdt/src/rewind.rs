//! A document written back to what it showed at an earlier version, as one
//! session writes it (`ambre-spec-versions.md section 3`, `VERSION-008`).
//!
//! The CRDT engine has no way back: an operation that ran stays. So the walk
//! compares what the document shows now with what the version showed, and
//! writes the difference as ordinary operations. A colleague who edits
//! meanwhile merges with them as with any other edit.
//!
//! What did not change takes no operation, and a container both hold is
//! filled in place. A paragraph the user moved since keeps its identity, and
//! with it the comments that stand on it.

use ambre_core::crdt::CommitOrigin;
use ambre_core::hash::{HashMap, HashSet};
use loro::{
    Container, ContainerID, ContainerTrait as _, ContainerType, InternalString, LoroDoc, LoroError,
    LoroList, LoroMap, LoroMovableList, LoroText, LoroTree, LoroValue, TextDelta, TreeID,
    TreeParentId, UpdateOptions, ValueOrContainer,
};

use crate::history::{Hide, UndoHistory};
use crate::replant::{Moved, Rules, Slot, Travels, blank, deep, items, roots_of, sorted};

/// How an application marks the nodes of its tree.
#[derive(Debug)]
pub struct Nodes {
    /// The marker that hides a node in place of deleting it.
    pub hide: Hide,
    /// The key of a node written for one that is gone. It holds the identity
    /// of the first node of that line, so two members who bring one node back
    /// write the same identity (`VERSION-017`).
    pub replaces: InternalString,
}

/// One walk from a version to the document. The rules are behind a pointer,
/// so the Main module holds one walk and not one for each application.
struct Walk<'a> {
    rules: &'a dyn Rules,
    /// How the application marks its nodes, `None` when it deletes one.
    marks: Option<&'a Nodes>,
    moved: Moved,
    /// The nodes of the document that stand for a node of the version.
    kept: HashSet<TreeID>,
}

/// Write into `now` what `then` shows, a state of the same document at an
/// earlier version.
///
/// A register, a mark or a container `rules` leaves behind stays as `now`
/// holds it. The comments of today are no part of the text of yesterday. A
/// node made since hides under the marker of `marks`, or goes when the application
/// names none. The caller commits.
///
/// # Errors
/// Loro's refusal of a write. The caller takes back what the walk wrote.
pub fn rewind(
    now: &LoroDoc,
    then: &LoroDoc,
    rules: &dyn Rules,
    marks: Option<&Nodes>,
) -> Result<(), LoroError> {
    let mut walk = Walk {
        rules,
        marks,
        moved: Moved::default(),
        kept: HashSet::default(),
    };
    let past = roots_of(then);
    // The trees go first: every other place may name one of their nodes.
    let mut trees = Vec::new();
    for (name, root) in &past {
        if let Container::Tree(from) = root
            && walk.goes(name, "", root)
        {
            let into = now.get_tree(name.as_str());
            walk.tree(now, from, &into)?;
            trees.push((name, from, into));
        }
    }
    for (name, from, into) in trees {
        for node in from.nodes() {
            if let Some(here) = walk.moved.get(&node) {
                walk.meta(now, name, &from.get_meta(node)?, &into.get_meta(here)?)?;
            }
        }
    }
    for (name, root) in &past {
        let Some(into) = walk.moved.name(name).filter(|_| walk.goes(name, "", root)) else {
            continue;
        };
        if !matches!(root, Container::Tree(_))
            && let Some(into) = now.get_container(ContainerID::new_root(&into, root.get_type()))
        {
            walk.fill(name, root, &into)?;
        }
    }
    // What the document took since, such as the cells of a new sheet. The
    // text of a node made since hides with its node.
    let written: HashSet<String> = past
        .iter()
        .filter_map(|(name, _)| walk.moved.name(name))
        .collect();
    for (name, root) in roots_of(now) {
        let stays = matches!(root, Container::Tree(_))
            || written.contains(&name)
            || node_of(&name).is_some_and(|node| !walk.kept.contains(&node));
        if !stays && walk.goes(&name, "", &root) {
            walk.fill(&name, &blank(&root)?, &root)?;
        }
    }
    Ok(())
}

/// [`rewind`] as one step of `history`, committed: one undo takes it back
/// (`VERSION-011`). A walk the CRDT engine refuses leaves the document and the
/// steps before it as they were.
///
/// # Errors
/// Loro's refusal of a write.
pub fn rewind_as_a_step(
    now: &LoroDoc,
    then: &LoroDoc,
    history: &UndoHistory,
    rules: &dyn Rules,
    marks: Option<&Nodes>,
) -> Result<(), LoroError> {
    now.commit();
    history.hold();
    let walked = rewind(now, then, rules, marks);
    now.commit();
    if walked.is_err() {
        let _ = history.withdraw(now);
        now.set_next_commit_origin(CommitOrigin::Recorded.as_str());
        now.commit();
        history.restore();
    } else {
        history.release();
    }
    walked
}

/// The node of a tree whose content the root `name` holds, if it holds one.
fn node_of(name: &str) -> Option<TreeID> {
    let (_, id) = name.rsplit_once(':')?;
    TreeID::try_from(id).ok()
}

/// The identity `node` was written in the place of, read under `key`.
#[must_use]
pub fn replaced(tree: &LoroTree, node: TreeID, key: &str) -> Option<TreeID> {
    match tree.get_meta(node).ok()?.get(key)? {
        ValueOrContainer::Value(LoroValue::String(identity)) => {
            TreeID::try_from(identity.as_str()).ok()
        }
        _ => None,
    }
}

/// Whether `node` stands in `tree`.
fn stands(tree: &LoroTree, node: &TreeID) -> bool {
    matches!(tree.is_node_deleted(node), Ok(false))
}

/// The marks of one run of characters.
type Marks = Vec<(String, LoroValue)>;

/// The marks of each character of a text, one entry per run: where the run
/// ends, and its marks sorted by name.
fn runs(text: &LoroText) -> Vec<(usize, Marks)> {
    let mut end = 0;
    text.to_delta()
        .into_iter()
        .filter_map(|run| {
            let TextDelta::Insert { insert, attributes } = run else {
                return None;
            };
            end += insert.chars().count();
            let mut marks: Marks = attributes
                .into_iter()
                .flatten()
                .map(|(key, value)| (key.to_string(), value))
                .collect();
            marks.sort_unstable_by(|a, b| a.0.cmp(&b.0));
            Some((end, marks))
        })
        .collect()
}

/// The value of the mark `key`, among `marks`.
fn mark_of<'m>(marks: &'m Marks, key: &str) -> Option<&'m LoroValue> {
    marks
        .binary_search_by(|(held, _)| held.as_str().cmp(key))
        .ok()
        .and_then(|at| marks.get(at))
        .map(|(_, value)| value)
}

/// Which of `spots` keep their place: the longest run of them that grows. An
/// absent spot keeps none. Every other item moves, so the fewest do.
fn longest_growing(spots: &[Option<usize>]) -> Vec<bool> {
    // The last spot of the best run of each length, with its position.
    let mut tails: Vec<(usize, usize)> = Vec::new();
    let mut before: Vec<Option<usize>> = vec![None; spots.len()];
    for (at, spot) in spots.iter().enumerate() {
        let Some(spot) = *spot else { continue };
        let length = tails.partition_point(|(tail, _)| *tail < spot);
        if let Some(slot) = before.get_mut(at) {
            *slot = length
                .checked_sub(1)
                .and_then(|n| tails.get(n))
                .map(|(_, at)| *at);
        }
        match tails.get_mut(length) {
            Some(tail) => *tail = (spot, at),
            None => tails.push((spot, at)),
        }
    }
    let mut stays = vec![false; spots.len()];
    let mut next = tails.last().map(|(_, at)| *at);
    while let Some(at) = next {
        if let Some(slot) = stays.get_mut(at) {
            *slot = true;
        }
        next = before.get(at).copied().flatten();
    }
    stays
}

impl Walk<'_> {
    fn goes(&self, root: &str, key: &str, child: &Container) -> bool {
        self.rules.container(Slot { root, key }, child) == Travels::Goes
    }

    /// `value` of the version as the document takes it, `None` for one the
    /// rules leave as it is.
    fn value(&self, at: Slot<'_>, value: &LoroValue) -> Option<LoroValue> {
        self.rules.value(at, self.renamed(value), &self.moved)
    }

    /// `value`, with the name of a node that is gone moved to its stand-in.
    fn renamed(&self, value: &LoroValue) -> LoroValue {
        match value {
            LoroValue::String(text) => match self.moved.name(text) {
                Some(moved) => LoroValue::from(moved),
                None => value.clone(),
            },
            value => value.clone(),
        }
    }

    /// Whether `node` hides under the marker of its application.
    fn is_hidden(&self, tree: &LoroTree, node: TreeID) -> bool {
        self.marks.is_some_and(|marks| {
            tree.get_meta(node)
                .is_ok_and(|meta| meta.get(marks.hide.key.as_str()).is_some())
        })
    }

    /// The identity `node` stands for: the one it was written in the place
    /// of, or its own.
    fn identity(&self, tree: &LoroTree, node: TreeID) -> TreeID {
        self.marks
            .and_then(|marks| replaced(tree, node, marks.replaces.as_str()))
            .unwrap_or(node)
    }

    /// The nodes of `tree` written in the place of a gone one, under the
    /// identity each stands for. One the reader sees goes before a hidden one.
    fn stand_ins(&self, tree: &LoroTree) -> HashMap<TreeID, TreeID> {
        let mut found: Vec<(bool, TreeID, TreeID)> = tree
            .nodes()
            .into_iter()
            .filter(|node| stands(tree, node))
            .map(|node| (self.is_hidden(tree, node), node, self.identity(tree, node)))
            .filter(|(_, node, identity)| node != identity)
            .collect();
        found.sort_unstable();
        let mut held = HashMap::default();
        for (_, node, identity) in found {
            held.entry(identity).or_insert(node);
        }
        held
    }

    /// Give `into` the nodes of `from`, each under its parent and in its
    /// order, then hide what was made since.
    ///
    /// The walk goes down from the roots. So the parent of a node stands in
    /// its last place before the node moves, and no move makes a cycle.
    fn tree(&mut self, now: &LoroDoc, from: &LoroTree, into: &LoroTree) -> Result<(), LoroError> {
        // Read once a node is gone: most versions name none.
        let mut stand_ins: Option<HashMap<TreeID, TreeID>> = None;
        let mut left = vec![(TreeParentId::Root, TreeParentId::Root)];
        while let Some((parent, there)) = left.pop() {
            let nodes = from.children(parent).unwrap_or_default();
            let places: HashMap<TreeID, usize> = into
                .children(there)
                .unwrap_or_default()
                .into_iter()
                .enumerate()
                .map(|(at, node)| (node, at))
                .collect();
            let spots: Vec<Option<usize>> =
                nodes.iter().map(|node| places.get(node).copied()).collect();
            let mut before = None;
            for (node, stays) in nodes.into_iter().zip(longest_growing(&spots)) {
                let here = if stays || stands(into, &node) {
                    node
                } else if self.is_hidden(from, node) {
                    // Nobody saw it then, and it left for good since.
                    continue;
                } else {
                    let identity = self.identity(from, node);
                    let held = stand_ins.get_or_insert_with(|| self.stand_ins(into));
                    match held.remove(&identity) {
                        Some(held) => held,
                        None => {
                            let new = into.create(there)?;
                            if let Some(marks) = self.marks {
                                let named = identity.to_string();
                                into.get_meta(new)?.insert(marks.replaces.as_str(), named)?;
                            }
                            new
                        }
                    }
                };
                match before {
                    _ if stays => {}
                    None => into.mov_to(here, there, 0)?,
                    Some(before) => into.mov_after(here, before)?,
                }
                self.moved.note(node, here);
                self.kept.insert(here);
                before = Some(here);
                left.push((TreeParentId::Node(node), TreeParentId::Node(here)));
            }
        }
        // What the version has no trace of. A node under one that hides hides
        // with it.
        let mut left = into.roots();
        while let Some(node) = left.pop() {
            if self.kept.contains(&node) {
                left.extend(into.children(node).unwrap_or_default());
            } else if let Some(Nodes { hide, .. }) = self.marks {
                if !self.is_hidden(into, node) {
                    let marker = (hide.value)(now);
                    into.get_meta(node)?.insert(hide.key.as_str(), marker)?;
                }
            } else {
                into.delete(node)?;
            }
        }
        Ok(())
    }

    /// Write the map of one node. The marker that hides it names the session
    /// that hid it, so one the walk writes names this session.
    fn meta(
        &self,
        now: &LoroDoc,
        root: &str,
        from: &LoroMap,
        into: &LoroMap,
    ) -> Result<(), LoroError> {
        let Some(Nodes { hide, replaces }) = self.marks else {
            return self.map(root, from, into, &[]);
        };
        let key = hide.key.as_str();
        match (from.get(key), into.get(key)) {
            (Some(_), None) => {
                into.insert(key, (hide.value)(now))?;
            }
            (None, Some(_)) => into.delete(key)?,
            _ => {}
        }
        self.map(root, from, into, &[key, replaces.as_str()])
    }

    /// Write the keys of `from` into `into`, all but `apart`.
    fn map(
        &self,
        root: &str,
        from: &LoroMap,
        into: &LoroMap,
        apart: &[&str],
    ) -> Result<(), LoroError> {
        let mut held = Vec::new();
        for key in sorted(from.keys()) {
            let (Some(value), Some(name)) = (from.get(&key), self.moved.name(&key)) else {
                continue;
            };
            if apart.contains(&key.as_str()) {
                continue;
            }
            match value {
                ValueOrContainer::Value(value) => {
                    let same = matches!(
                        into.get(&name),
                        Some(ValueOrContainer::Value(here)) if here == self.renamed(&value)
                    );
                    if !same && let Some(value) = self.value(Slot { root, key: &key }, &value) {
                        into.insert(&name, value)?;
                    }
                }
                ValueOrContainer::Container(child) => {
                    if self.goes(root, &key, &child) {
                        self.child(root, &child, into, &name)?;
                    }
                }
            }
            held.push(name);
        }
        held.sort_unstable();
        for key in sorted(into.keys()) {
            if apart.contains(&key.as_str()) || held.binary_search(&key).is_ok() {
                continue;
            }
            let at = Slot { root, key: &key };
            let goes = match into.get(&key) {
                Some(ValueOrContainer::Value(value)) => self.value(at, &value).is_some(),
                Some(ValueOrContainer::Container(child)) => self.goes(root, &key, &child),
                None => false,
            };
            if goes {
                into.delete(&key)?;
            }
        }
        Ok(())
    }

    /// Write the container `child` under `key` of `into`, in place when the
    /// document holds one of its kind there.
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
            (Container::Map(from), Container::Map(into)) => self.map(root, from, into, &[]),
            (Container::Text(from), Container::Text(into)) => self.text(root, from, into),
            (Container::List(_), Container::List(into)) => self.list(root, &items(from), into),
            (Container::MovableList(_), Container::MovableList(to)) => {
                let (from, held) = (items(from), items(into));
                match (plain(&from), plain(&held)) {
                    (Some(from), Some(held)) => self.order(root, &from, held, to),
                    _ => Err(LoroError::NotImplemented("a container in a movable list")),
                }
            }
            _ => Err(LoroError::NotImplemented(
                "a container of this kind in a version",
            )),
        }
    }

    /// Write the items `from` into `into`. The items both lists start with
    /// and end with stay.
    fn list(
        &self,
        root: &str,
        from: &[ValueOrContainer],
        into: &LoroList,
    ) -> Result<(), LoroError> {
        let held = items(&Container::List(into.clone()));
        let (past, here) = (deep(from), deep(&held));
        let start = past.iter().zip(&here).take_while(|(a, b)| a == b).count();
        let end = past
            .iter()
            .rev()
            .zip(here.iter().rev())
            .take_while(|(a, b)| a == b)
            .count()
            .min(past.len().min(here.len()) - start);
        into.delete(start, here.len() - start - end)?;
        let middle = from.iter().skip(start).take(past.len() - start - end);
        for (at, item) in (start..).zip(middle) {
            match item {
                ValueOrContainer::Value(value) => {
                    let at_root = Slot { root, key: "" };
                    let written = self.value(at_root, value).unwrap_or_else(|| value.clone());
                    into.insert(at, written)?;
                }
                ValueOrContainer::Container(child) => {
                    let new = into.insert_container(at, blank(child)?)?;
                    self.fill(root, child, &new)?;
                }
            }
        }
        Ok(())
    }

    /// Give the movable list `into`, which holds `held`, the values and the
    /// order of `from`. A value both hold moves, and keeps its identity.
    fn order(
        &self,
        root: &str,
        from: &[LoroValue],
        mut held: Vec<LoroValue>,
        into: &LoroMovableList,
    ) -> Result<(), LoroError> {
        if from == held.as_slice() {
            return Ok(());
        }
        // Each value of the version takes one item that holds it.
        let mut free: HashMap<LoroValue, Vec<usize>> = HashMap::default();
        for (at, value) in held.iter().enumerate().rev() {
            free.entry(value.clone()).or_default().push(at);
        }
        let taken: Vec<Option<usize>> = from
            .iter()
            .map(|value| free.get_mut(value).and_then(Vec::pop))
            .collect();
        // What the version does not hold goes, the last one first.
        let mut spare: Vec<usize> = free.into_values().flatten().collect();
        spare.sort_unstable();
        for at in spare.iter().rev() {
            into.delete(*at, 1)?;
            held.remove(*at);
        }
        let spots: Vec<Option<usize>> = taken
            .into_iter()
            .map(|at| at.map(|at| at - spare.partition_point(|gone| *gone < at)))
            .collect();
        // The items as they stand: the place each one had before the moves.
        let mut order: Vec<Option<usize>> = (0..held.len()).map(Some).collect();
        let mut next = 0;
        for ((value, spot), stays) in from.iter().zip(&spots).zip(longest_growing(&spots)) {
            // An item that stays is found further on, past those still to move.
            let at = |order: &[Option<usize>]| {
                let from_here = order.get(next..).unwrap_or_default();
                let near = from_here.iter().position(|held| held == spot);
                near.map(|n| n + next)
                    .or_else(|| order.iter().position(|held| held == spot))
            };
            match spot.and_then(|_| at(&order)) {
                Some(at) if stays => next = at + 1,
                Some(at) => {
                    let item = order.remove(at);
                    let to = if at < next { next - 1 } else { next };
                    into.mov(at, to)?;
                    order.insert(to, item);
                    next = to + 1;
                }
                None => {
                    let at_root = Slot { root, key: "" };
                    let written = self.value(at_root, value).unwrap_or_else(|| value.clone());
                    into.insert(next, written)?;
                    order.insert(next, None);
                    next += 1;
                }
            }
        }
        Ok(())
    }

    /// Write the characters of `from`, then the marks that differ. A mark the
    /// rules leave as it is stays on the characters that stay.
    fn text(&self, root: &str, from: &LoroText, into: &LoroText) -> Result<(), LoroError> {
        let text = from.to_string();
        if text != into.to_string() {
            // A long rewrite ends in a coarser difference, never in a wait.
            let within = UpdateOptions {
                timeout_ms: Some(DIFF_LIMIT_MS),
                ..UpdateOptions::default()
            };
            if into.update(&text, within).is_err() {
                into.delete(0, into.len_unicode())?;
                into.insert(0, &text)?;
            }
        }
        let (past, here) = (runs(from), runs(into));
        let mut ends: Vec<usize> = past.iter().chain(&here).map(|(end, _)| *end).collect();
        ends.sort_unstable();
        ends.dedup();
        let (nothing, mut start) = (Marks::new(), 0);
        let at =
            |runs: &[(usize, Marks)], start: usize| runs.partition_point(|(end, _)| *end <= start);
        for end in ends {
            let marks_of = |of: &'_ [(usize, Marks)]| of.get(at(of, start)).map(|(_, m)| m.clone());
            let then = marks_of(&past).unwrap_or_else(|| nothing.clone());
            let held = marks_of(&here).unwrap_or_else(|| nothing.clone());
            for (key, value) in &then {
                let slot = Slot { root, key };
                let held = mark_of(&held, key);
                let written = match self.value(slot, value) {
                    None if held.is_none()
                        && self.rules.comes_back(Slot { root, key }) == Travels::Goes =>
                    {
                        Some(value.clone())
                    }
                    written => written,
                };
                // Both sides may name a node that is gone, so the value
                // compared is the one the walk writes.
                if let Some(value) = written
                    && held != Some(&value)
                {
                    into.mark(start..end, key, value)?;
                }
            }
            for (key, value) in &held {
                let slot = Slot { root, key };
                if mark_of(&then, key).is_none() && self.value(slot, value).is_some() {
                    into.unmark(start..end, key)?;
                }
            }
            start = end;
        }
        Ok(())
    }
}

/// How long the difference of two texts may take, in milliseconds.
const DIFF_LIMIT_MS: f64 = 50.0;

/// The values of `items`, or `None` when one of them is a container.
fn plain(items: &[ValueOrContainer]) -> Option<Vec<LoroValue>> {
    items
        .iter()
        .map(|item| match item {
            ValueOrContainer::Value(value) => Some(value.clone()),
            ValueOrContainer::Container(_) => None,
        })
        .collect()
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "rewind_tests.rs"]
mod tests;
