//! The recording half of the history: the mirror of every container, and the
//! recorder that reads each local commit against it.

use super::*;

/// The plain content of one container, as the last event left it.
#[derive(Debug)]
pub(super) enum Mirrored {
    Map(HashMap<InternalString, LoroValue>),
    List(Vec<LoroValue>),
    Text(Rich),
    Tree(Forest),
}

/// The plain content of every container of the document. A nested container
/// stands in its parent as its id.
#[derive(Debug, Default)]
pub(super) struct Mirror {
    pub(super) containers: HashMap<ContainerID, Mirrored>,
}

/// What the subscription holds: the mirror and the history it records into.
#[derive(Debug, Default)]
pub(super) struct Recorder {
    pub(super) mirror: Mirror,
    pub(super) history: History,
    pub(super) renames: Renames,
    pub(super) reach: Reach,
    /// A handle on the document, to read the cursors of a text edit. The
    /// history lets go of it before it unsubscribes (`Drop for UndoHistory`).
    pub(super) reader: Option<LoroDoc>,
    /// The span of operations of the last local commit, which the hook
    /// before each commit writes. A deletion reads in it the identities of
    /// the characters it took out (`UNDO-024`).
    pub(super) commit: Arc<Mutex<Option<IdSpan>>>,
}

impl Recorder {
    /// Take one event: the mirror follows it, and a local commit of the user
    /// becomes a step. A peer's change ends the open step where it meets it.
    pub(super) fn take(&mut self, event: &DiffEvent<'_>, skipped: &[CommitOrigin]) {
        // A history that is dropping has no handle left, and records nothing.
        let Some(doc) = self.reader.take() else {
            return;
        };
        self.take_with(event, skipped, &doc);
        self.reader = Some(doc);
    }

    /// [`take`](Self::take), with the handle on the document.
    fn take_with(&mut self, event: &DiffEvent<'_>, skipped: &[CommitOrigin], doc: &LoroDoc) {
        let record = event.triggered_by == EventTriggerKind::Local
            && !skipped
                .iter()
                .any(|origin| event.origin.starts_with(origin.as_str()));
        // A span outlives no commit: an event that finds none reads no
        // identity, rather than the identities of an earlier commit.
        let span = self
            .commit
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .filter(|_| record);
        let commit = Commit::new(doc, span);
        let mut chunk = Chunk::default();
        let mut replayable = Replayable::Whole;
        let mut touched = HashSet::default();
        for change in &event.events {
            let root = match change.target {
                ContainerID::Root { .. } => Some(change.target),
                ContainerID::Normal { .. } => change.path.first().map(|(id, _)| id),
            };
            touched.extend(root.cloned());
            if matches!(self.reach, Reach::Roots) && self.mirror.nests(change) {
                replayable = Replayable::Lost;
            }
            let journal = if record { Some(&mut chunk) } else { None };
            if self
                .mirror
                .take(change, journal, &commit, self.reach.hide())
                == Replayable::Lost
            {
                replayable = Replayable::Lost;
            }
        }
        match event.triggered_by {
            EventTriggerKind::Local if record => match replayable {
                Replayable::Whole => {
                    chunk.settle();
                    self.history.record(chunk, touched);
                }
                Replayable::Lost => self.history.lose(),
            },
            EventTriggerKind::Import => self.history.meet_import(&touched),
            _ => {}
        }
    }
}

impl Mirror {
    /// The mirror of what `doc` holds now: every container, nested ones
    /// included.
    pub(super) fn read(doc: &LoroDoc) -> Self {
        let mut mirror = Self::default();
        let LoroValue::Map(roots) = doc.get_value() else {
            return mirror;
        };
        let mut queue: Vec<ContainerID> = roots
            .values()
            .filter_map(|value| match value {
                LoroValue::Container(id) => Some(id.clone()),
                _ => None,
            })
            .collect();
        while let Some(id) = queue.pop() {
            let Some(container) = doc.get_container(id.clone()) else {
                continue;
            };
            let children = |value: &LoroValue| match value {
                LoroValue::Container(child) => Some(child.clone()),
                _ => None,
            };
            let mirrored = match container {
                Container::Map(map) => match map.get_value() {
                    LoroValue::Map(entries) => {
                        queue.extend(entries.values().filter_map(children));
                        Mirrored::Map(
                            entries
                                .iter()
                                .map(|(k, v)| (InternalString::from(k.as_str()), v.clone()))
                                .collect(),
                        )
                    }
                    _ => continue,
                },
                Container::List(list) => {
                    let items = seq_values(list.get_value());
                    queue.extend(items.iter().filter_map(children));
                    Mirrored::List(items)
                }
                Container::MovableList(list) => {
                    let items = seq_values(list.get_value());
                    queue.extend(items.iter().filter_map(children));
                    Mirrored::List(items)
                }
                Container::Text(text) => Mirrored::Text(Rich::from_delta(&text.to_delta())),
                Container::Tree(tree) => {
                    let forest = Forest::read(&tree);
                    queue.extend(forest.nodes().map(|node| node.associated_meta_container()));
                    Mirrored::Tree(forest)
                }
                _ => continue,
            };
            mirror.containers.insert(id, mirrored);
        }
        mirror
    }

    /// Whether `change` reaches past the root maps and lists, and the plain
    /// keys of a nested map. Such a change lands in a nested list or a text,
    /// puts a container in, or writes over one. Read before the mirror takes
    /// the change.
    fn nests(&self, change: &ContainerDiff<'_>) -> bool {
        let is_container = |value: &Option<loro::ValueOrContainer>| {
            matches!(value, Some(loro::ValueOrContainer::Container(_)))
        };
        if !matches!(change.target, ContainerID::Root { .. })
            && !matches!(change.diff, Diff::Map(_))
        {
            return true;
        }
        match &change.diff {
            Diff::Map(delta) => {
                let held = match self.containers.get(change.target) {
                    Some(Mirrored::Map(entries)) => Some(entries),
                    _ => None,
                };
                delta.updated.iter().any(|(key, value)| {
                    is_container(value)
                        || held.is_some_and(|entries| {
                            matches!(
                                entries.get(&InternalString::from(key.as_ref())),
                                Some(LoroValue::Container(_))
                            )
                        })
                })
            }
            Diff::List(items) => items.iter().any(|item| match item {
                loro::event::ListDiffItem::Insert { insert, .. } => insert
                    .iter()
                    .any(|v| matches!(v, loro::ValueOrContainer::Container(_))),
                _ => false,
            }),
            _ => true,
        }
    }

    /// Forget the container `id` and every container nested in it: its parent
    /// deleted it.
    fn forget(&mut self, id: &ContainerID) {
        let mut stack = vec![id.clone()];
        while let Some(id) = stack.pop() {
            let nested = |value: &LoroValue| match value {
                LoroValue::Container(child) => Some(child.clone()),
                _ => None,
            };
            match self.containers.remove(&id) {
                Some(Mirrored::Map(entries)) => stack.extend(entries.values().filter_map(nested)),
                Some(Mirrored::List(items)) => stack.extend(items.iter().filter_map(nested)),
                Some(Mirrored::Tree(forest)) => {
                    stack.extend(forest.nodes().map(|node| node.associated_meta_container()));
                }
                Some(Mirrored::Text(_)) | None => {}
            }
        }
    }

    /// Take one container change, and note it in `journal` when the commit is
    /// recorded. Returns whether the change is one a step replays.
    fn take(
        &mut self,
        change: &ContainerDiff<'_>,
        journal: Option<&mut Chunk>,
        commit: &Commit<'_>,
        hide: Option<&Hide>,
    ) -> Replayable {
        let target = change.target;
        // The registry entry is bookkeeping: no undo retracts it (`AUTHOR-009`).
        let registry = matches!(
            target,
            ContainerID::Root { name, .. } if name.as_str() == FoundationRoot::Peers.as_str()
        );
        let journal = journal.filter(|_| !registry);
        match (&change.diff, target.container_type()) {
            (Diff::Map(delta), ContainerType::Map) => {
                let Mirrored::Map(entries) = self
                    .containers
                    .entry(target.clone())
                    .or_insert_with(|| Mirrored::Map(HashMap::default()))
                else {
                    return Replayable::Lost;
                };
                let mut written = Vec::new();
                for (key, value) in &delta.updated {
                    let key = InternalString::from(key.as_ref());
                    // A container stands in the mirror as its id, so a later
                    // write over it is known for one.
                    let after = value.as_ref().map(plain);
                    let before = match &after {
                        Some(value) => entries.insert(key.clone(), value.clone()),
                        None => entries.remove(&key),
                    };
                    written.push((key, before, after));
                }
                if journal.is_some() {
                    // Key order, so a replay writes the same operations on
                    // every run whatever order the delta hands the keys out
                    // in. The tuples sort, smaller than the writes built
                    // from them.
                    written.sort_unstable_by(|a, b| a.0.cmp(&b.0));
                }
                let mut writes = Vec::new();
                let mut gone = Vec::new();
                // A step no journal records needs no copy. An import a peer
                // wrote removes a container of any size, and each receiver
                // copied it whole only to drop the copy (`UNDO-029`, audit
                // `W409`).
                let keep = journal.is_some();
                for (key, before, after) in written {
                    // A container that leaves is kept by value, read from the
                    // mirror before the mirror forgets it.
                    let before = before.map(|value| match value {
                        LoroValue::Container(id) => {
                            let shot = if keep {
                                Shot::from_mirror(self, &id)
                            } else {
                                Shot::uncaptured(&id)
                            };
                            gone.push(id);
                            Held::Container(shot)
                        }
                        value => Held::Value(value),
                    });
                    writes.push(MapWrite {
                        map: target.clone(),
                        key,
                        before,
                        after: after.as_ref().map(Held::of),
                    });
                }
                for id in &gone {
                    self.forget(id);
                }
                if let Some(chunk) = journal {
                    chunk
                        .born
                        .extend(writes.iter().filter_map(|w| match &w.after {
                            Some(Held::Container(shot)) => Some(shot.id.clone()),
                            _ => None,
                        }));
                    chunk.maps.extend(writes);
                }
                Replayable::Whole
            }
            (Diff::List(items), ContainerType::List | ContainerType::MovableList) => {
                let Mirrored::List(list) = self
                    .containers
                    .entry(target.clone())
                    .or_insert_with(|| Mirrored::List(Vec::new()))
                else {
                    return Replayable::Lost;
                };
                let write = take_list(list, items, target.clone());
                let gone: Vec<ContainerID> = write
                    .removed
                    .iter()
                    .filter_map(|p| match &p.value {
                        LoroValue::Container(id) => Some(id.clone()),
                        _ => None,
                    })
                    .collect();
                for id in &gone {
                    self.forget(id);
                }
                let nested = write
                    .added
                    .iter()
                    .any(|p| matches!(p.value, LoroValue::Container(_)));
                match journal {
                    // A list the same commit created leaves and comes back
                    // whole, by value, with its parent (`UNDO-017`). Each
                    // container it takes is born with it.
                    Some(chunk) if chunk.born.contains(target) => {
                        chunk
                            .born
                            .extend(write.added.iter().filter_map(|p| match &p.value {
                                LoroValue::Container(id) => Some(id.clone()),
                                _ => None,
                            }));
                        chunk.lists.push(write);
                        Replayable::Whole
                    }
                    Some(_) if nested || !gone.is_empty() => Replayable::Lost,
                    Some(chunk) => {
                        chunk.lists.push(write);
                        Replayable::Whole
                    }
                    None => Replayable::Whole,
                }
            }
            (Diff::Text(delta), ContainerType::Text) => {
                let Mirrored::Text(rich) = self
                    .containers
                    .entry(target.clone())
                    .or_insert_with(|| Mirrored::Text(Rich::default()))
                else {
                    return Replayable::Lost;
                };
                let edits = rich.take(delta);
                // A text the commit created rides its creation: its cursors
                // are not worth reading.
                if let Some(chunk) = journal.filter(|chunk| !chunk.born.contains(target)) {
                    let took = edits
                        .iter()
                        .any(|edit| matches!(edit, rich::Edit::Took { .. }));
                    let deleted = if took { commit.deleted(target) } else { None };
                    chunk
                        .texts
                        .push(TextWrite::record(commit.doc(), target, edits, deleted));
                }
                Replayable::Whole
            }
            (Diff::Tree(diff), ContainerType::Tree) => {
                let Mirrored::Tree(forest) = self
                    .containers
                    .entry(target.clone())
                    .or_insert_with(|| Mirrored::Tree(Forest::default()))
                else {
                    return Replayable::Lost;
                };
                let mut gone = Vec::new();
                let (mut write, kept) = forest.take(diff, &mut gone);
                for node in gone {
                    self.forget(&node.associated_meta_container());
                }
                let Some(chunk) = journal else {
                    return Replayable::Whole;
                };
                if kept == Kept::Lost || (!write.born.is_empty() && hide.is_none()) {
                    return Replayable::Lost;
                }
                write.tree = Some(target.clone());
                chunk.born.extend(write.born_metas());
                if let Some(hide) = hide {
                    chunk
                        .born
                        .extend(write.born.iter().filter_map(|(node, _)| (hide.body)(*node)));
                }
                chunk.trees.push(write);
                Replayable::Whole
            }
            _ => Replayable::Lost,
        }
    }
}

/// The values of a list read whole.
fn seq_values(value: LoroValue) -> Vec<LoroValue> {
    match value {
        LoroValue::List(items) => items.to_vec(),
        _ => Vec::new(),
    }
}
