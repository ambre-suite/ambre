//! One step of the history: the commits of one command, oldest first, and
//! their replay.

use super::*;

/// One step of the history: the commits of one command, oldest first.
#[derive(Debug, Default)]
pub(super) struct Step {
    pub(super) chunks: Vec<Chunk>,
    pub(super) touched: HashSet<ContainerID>,
}

/// Whether the commits that come take part in the step of the command under
/// way.
#[derive(Debug, Default)]
pub(super) enum Group {
    /// Each commit is a step of its own: no command runs, or a peer's change
    /// met what the command wrote.
    #[default]
    Closed,
    /// The commits of the command under way join one step.
    Open { started: Started },
}

impl Step {
    /// Read every cursor of the step's text edits, before anything is written.
    pub(super) fn read(&mut self, doc: &LoroDoc, renames: &Renames) {
        for chunk in &mut self.chunks {
            for text in &mut chunk.texts {
                text.read(doc, renames);
            }
        }
    }

    /// Write the step into `doc`: `Undo` takes each commit back, the last
    /// first, and `Redo` makes each again, the first first. `mirror` holds
    /// the lists as they stand before the replay.
    pub(super) fn write(
        &mut self,
        doc: &LoroDoc,
        step: HistoryStep,
        mirror: &Mirror,
        renames: &mut Renames,
        hide: Option<&Hide>,
    ) {
        let undo = match step {
            HistoryStep::Undo => Direction::Back,
            HistoryStep::Redo => Direction::Forward,
        };
        let chunks: Vec<&mut Chunk> = match undo {
            Direction::Back => self.chunks.iter_mut().rev().collect(),
            Direction::Forward => self.chunks.iter_mut().collect(),
        };
        // Each list is read once for the whole step, then followed as the
        // step writes it. Each text follows the places the step moved.
        let mut read: HashMap<ContainerID, Vec<LoroValue>> = HashMap::default();
        let mut shifts: HashMap<ContainerID, Shifts> = HashMap::default();
        let mut roots: HashMap<ContainerID, Option<LoroMap>> = HashMap::default();
        for chunk in chunks {
            let Chunk {
                maps,
                lists,
                texts,
                trees,
                born: _,
            } = chunk;
            let write_lists = |read: &mut HashMap<ContainerID, Vec<LoroValue>>,
                               renames: &Renames| {
                let writes: Vec<&ListWrite> = match undo {
                    Direction::Back => lists.iter().rev().collect(),
                    Direction::Forward => lists.iter().collect(),
                };
                for write in writes {
                    let id = renames.resolve(&write.list);
                    let Some(list) = seq_list(doc, &id) else {
                        continue;
                    };
                    let cur = read.entry(id.clone()).or_insert_with(|| {
                        match mirror.containers.get(&id) {
                            Some(Mirrored::List(items)) => items.clone(),
                            _ => list.values(),
                        }
                    });
                    write.write(&list, cur, step);
                }
            };
            let texts = texts.iter_mut();
            match undo {
                Direction::Back => {
                    for text in texts.rev() {
                        text.write(doc, undo, renames, &mut shifts);
                    }
                    write_lists(&mut read, renames);
                    for write in maps.iter_mut() {
                        write.write(doc, undo, renames, &mut roots);
                    }
                    for tree in trees.iter_mut().rev() {
                        tree.write(doc, undo, hide);
                    }
                }
                Direction::Forward => {
                    for tree in trees.iter_mut() {
                        tree.write(doc, undo, hide);
                    }
                    for write in maps.iter_mut() {
                        write.write(doc, undo, renames, &mut roots);
                    }
                    write_lists(&mut read, renames);
                    for text in texts {
                        text.write(doc, undo, renames, &mut shifts);
                    }
                }
            }
        }
    }
}
