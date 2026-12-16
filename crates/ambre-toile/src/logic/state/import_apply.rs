//! The apply pass of an import job: one unit at a time, in the order that
//! resolves every slot and group reference before its use.

use ambre_bus::interop::Outcome;
use ambre_core::id::{Element, Id};
use ambre_core::index::Pos;

use super::ToileState;
use super::import::{ImportJob, ImportStep};
use crate::logic::command::ToileCommand;
use crate::logic::interop::{
    ImportConnector, ImportElement, ImportFrameRank, ImportGroupRank, ImportRef,
};
use crate::message::ToileConstruct;

impl ToileState {
    /// Apply one unit of the running import. The units run in a strict order,
    /// so every slot or group reference resolves before it is used:
    ///
    /// 1. **creates** -> `create_element_inner`, minting an [`Id<Element>`] per slot;
    /// 2. **styles** -> `restyle_inner` on the slot's fresh element (style is an
    ///    independent LWW register, so it cannot ride the create);
    /// 3. **groups** -> `group_inner`, innermost-first, so a `Group(i)` member
    ///    always resolves to an already-built group;
    /// 4. **connectors** -> `create_connector_inner`, endpoints resolved by ref.
    ///
    /// The media map and the cache rebuild follow in
    /// [`close_import`](Self::close_import). A create that unexpectedly fails is
    /// recorded in the report and its slot left unresolved, so any group or
    /// connector referencing it is skipped. A trusted converter should never
    /// emit one.
    pub(super) fn apply_unit(&mut self, job: &mut ImportJob) {
        match job.step() {
            ImportStep::Create(slot) => self.apply_import_create(job, slot),
            ImportStep::Style(slot) => {
                let unit = slot.to_usize();
                if let (Some(Some(id)), Some(Some(style))) =
                    (job.slot_ids.get(unit), job.styles.get(unit))
                {
                    self.restyle_inner(std::slice::from_ref(id), style);
                }
            }
            ImportStep::Group(rank) => self.apply_import_group(job, rank),
            ImportStep::Frame(rank) => self.apply_import_frame(job, rank),
            ImportStep::Connector(conn) => self.apply_import_connector(job, &conn),
            // `done` stops at the last frame, so a unit past them is no unit.
            ImportStep::Past => {}
        }
    }

    /// Apply the create at `slot`, the next one the job's iterator holds.
    fn apply_import_create(&mut self, job: &mut ImportJob, slot: Pos<ImportElement>) {
        let unit = slot.to_usize();
        let created = match job.commands.next() {
            Some(ToileCommand::CreateElement {
                kind,
                at,
                size,
                content,
                fill,
                ..
            }) => self
                .create_element_inner(kind, at, size, content, fill)
                .ok(),
            // The batch contract is creates-only; anything else is a
            // converter bug. Drop it rather than corrupt slot indices.
            _ => None,
        };
        // A rotation cannot ride the create, as a style cannot. It joins the
        // same unit, so the box the next group reads is already turned.
        if let (Some(id), Some(radians)) = (&created, job.rotations.get(unit))
            && *radians != ambre_core::Radians::ZERO
            && let Some(em) = self.element_map(id)
        {
            let _ = em.insert(super::names::ElementKey::Rot, radians.get());
            self.update_bounds(id, &em);
        }
        if created.is_none() {
            tracing::warn!("[Toile] the import could not create its element at slot {unit}");
            job.report.record(ToileConstruct::Element, Outcome::Dropped);
        }
        if let (Some(id), Some(turn)) = (&created, job.turns.get(unit))
            && *turn != ambre_core::Radians::ZERO
        {
            self.turn_inner(id, *turn);
        }
        job.slot_ids.push(created);
    }

    /// Build the group at `rank`, innermost first, so a `Group(i)` member
    /// always resolves to a group already built.
    fn apply_import_group(&mut self, job: &mut ImportJob, rank: Pos<ImportGroupRank>) {
        let unit = rank.to_usize();
        if let Some(group) = job.groups.get(unit) {
            let members: Vec<Id<Element>> = group
                .members
                .iter()
                .filter_map(|r| self.resolve_ref(*r, &job.slot_ids, &job.group_ids))
                .collect();
            // Fewer than two resolved members: the element skips already
            // say why, so the group drops without a second line.
            let built = if members.len() < 2 {
                None
            } else {
                match self.group_inner(&members) {
                    Ok(id) => Some(id),
                    Err(e) => {
                        tracing::warn!("[Toile] the import could not build group {unit}: {e:?}");
                        job.report.record(ToileConstruct::Group, Outcome::Dropped);
                        None
                    }
                }
            };
            if let Some(id) = &built {
                // Seed the fresh group's derived bounds now, so a later
                // `Group(i)` member passes `group_inner`'s existence check
                // (bounds-keyed) before the final `rebuild_caches`. The one
                // new group alone: a recompute of every group per group cost
                // an import the groups times the elements (`TOILE-323`, audit
                // `W467`).
                self.seed_group_bounds(id);
            }
            job.group_ids.push(built);
        }
    }

    /// Title the frame at `rank` and fill it with its members, resolved
    /// through the slots and groups built (`TOILE-IO-140`). A frame whose
    /// create was refused has no members to take, and the create's own skip
    /// already says why. A frame of a deck joins the end of the deck with its
    /// notes (`toile-pptx-import`).
    fn apply_import_frame(&mut self, job: &mut ImportJob, rank: Pos<ImportFrameRank>) {
        let Some(entry) = job.frames.get(rank.to_usize()) else {
            return;
        };
        let Some(frame) =
            self.resolve_ref(ImportRef::Slot(entry.frame), &job.slot_ids, &job.group_ids)
        else {
            return;
        };
        let members: Vec<Id<Element>> = entry
            .members
            .iter()
            .filter_map(|r| self.resolve_ref(*r, &job.slot_ids, &job.group_ids))
            .collect();
        if let Some(notes) = &entry.notes {
            self.fill_frame_inner(&frame, &members, &entry.name);
            if let Some(slide) = self.frame(&frame) {
                self.append_slides_inner(&[(slide, notes.as_str())]);
            }
            return;
        }
        if let Some(fm) = self.element_map(&frame) {
            let name: String = entry
                .name
                .trim()
                .chars()
                .take(crate::message::FRAME_NAME_MAX.to_usize())
                .collect();
            if !name.is_empty() {
                let _ = fm.insert(super::names::ElementKey::Name, name.as_str());
            }
        }
        if !members.is_empty() {
            // A member taken into the frame leaves no box behind in a group.
            // The final `rebuild_caches` recomputes every group once, rather
            // than once per frame (`TOILE-323`, audit `W467`).
            self.frame_children_inner(&frame, &members, &[]);
        }
    }

    /// Draw `conn`, its two ends resolved through the slots and groups built.
    fn apply_import_connector(&mut self, job: &mut ImportJob, conn: &ImportConnector) {
        let (Some(from), Some(to)) = (
            self.resolve_ref(conn.from, &job.slot_ids, &job.group_ids),
            self.resolve_ref(conn.to, &job.slot_ids, &job.group_ids),
        ) else {
            job.report
                .record(ToileConstruct::Connector, Outcome::Dropped);
            return;
        };
        // A refused connector is left out and reported, as a refused create.
        if let Err(e) = self.create_connector_inner(
            from,
            conn.from_anch,
            to,
            conn.to_anch,
            conn.path_type,
            conn.arrows,
        ) {
            tracing::warn!("[Toile] the import could not draw a connector: {e:?}");
            job.report
                .record(ToileConstruct::Connector, Outcome::Dropped);
        }
    }

    /// Resolve an [`ImportRef`] to a live [`Id<Element>`], or `None` if its slot or
    /// group was not created, or a peer deleted it between two slices.
    fn resolve_ref(
        &self,
        r: ImportRef,
        slot_ids: &[Option<Id<Element>>],
        group_ids: &[Option<Id<Element>>],
    ) -> Option<Id<Element>> {
        let id = match r {
            ImportRef::Slot(i) => slot_ids.get(i.to_usize()).cloned().flatten(),
            ImportRef::Group(i) => group_ids.get(i.to_usize()).cloned().flatten(),
        }?;
        self.bounds.contains_key(&id).then_some(id)
    }
}
