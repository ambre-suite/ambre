//! The new identity of each container a replay created again by value.

use super::*;

/// The new identity of each container a replay created again by value, and
/// of each character a replay put back (`UNDO-024`).
#[derive(Debug, Default, Clone)]
pub(super) struct Renames {
    to: HashMap<ContainerID, ContainerID>,
    pub(super) chars: Idents,
}

impl Renames {
    /// The identity `id` stands under now. A container created again twice
    /// follows the chain to its last identity.
    pub(super) fn resolve(&self, id: &ContainerID) -> ContainerID {
        let mut now = id;
        // Each replay adds one link, so the chain is as long as the
        // history and holds no loop. The bound guards the walk all the same.
        for _ in 0..=self.to.len() {
            match self.to.get(now) {
                Some(next) => now = next,
                None => break,
            }
        }
        now.clone()
    }

    /// Note that the container `old` stands under `new` from now on. The link
    /// starts where the chain of `old` ends, so a step that names any
    /// identity the container ever had still reaches `new`.
    pub(super) fn note(&mut self, old: &ContainerID, new: ContainerID) {
        let now = self.resolve(old);
        if now != new {
            self.to.insert(now, new);
        }
    }
}
