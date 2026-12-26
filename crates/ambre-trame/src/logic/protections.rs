//! The protections of a sheet (`trame-cell-editing`, section 3): the store,
//! who may write, and the range that follows its lines.
//!
//! A protection guards against a mistake and is no access right. The relay
//! reads no cell, so a modified client writes all the same, and
//! [`TrameState::remote_protection_warning`] tells the others.

use super::cells::ids_exhausted;
use super::*;
use crate::logic::document::CellKey;
use crate::logic::formula::identity::{self, AxisEdit, LineEdit, Placement};
use crate::logic::formula::types::{Anchor, AxisSpan, RangeDep, SpanLines};
use crate::message::{
    DocumentMember, ProtectionEntry, ProtectionHold, ProtectionTerms, ProtectionWrite, TrameRefusal,
};
use ambre_core::Role;
use ambre_core::id::{Protection, User};
use ambre_core::index::{Len, Pos};
use serde::{Deserialize, Serialize};

/// The most entries a sheet's protection map is read for. A peer writes them,
/// so the walk is bounded the same way on every peer.
const PROTECTION_MAX_ENTRIES: usize = 4_096;

/// What the register of one protection holds, postcard-encoded whole. The map
/// key is its minted id, so two peers who protect one range at once keep both.
/// The range is a reference in the stored form of a formula, each corner named
/// by its lines, so it follows its cells (`TRAME-FEAT-103`).
#[derive(Serialize, Deserialize)]
pub(in crate::logic) struct ProtectionRecord {
    pub(in crate::logic) range: String,
    pub(in crate::logic) author: Id<User>,
    pub(in crate::logic) allowed: Vec<Id<User>>,
    pub(in crate::logic) description: String,
}

/// One protection of a sheet, placed at its grid rectangle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Protected {
    pub(super) id: Id<Protection>,
    pub(super) rect: CellRect,
    pub(super) author: Id<User>,
    pub(super) terms: ProtectionTerms,
}

impl TrameState {
    /// Take the role of this user on the document: an owner writes in every
    /// protected range (`TRAME-FEAT-104`). Returns what the panel lists again.
    pub fn set_own_role(&mut self, role: Role) -> Vec<TrameEvent> {
        let same = (self.own_role == Role::Owner) == (role == Role::Owner);
        self.own_role = role;
        if same {
            return Vec::new();
        }
        vec![self.data_rules_event()]
    }

    /// Take the members of the document, as the relay lists them. Returns
    /// what the panel lists again.
    pub fn set_members(&mut self, members: Vec<DocumentMember>) -> Vec<TrameEvent> {
        if *self.members == members[..] {
            return Vec::new();
        }
        self.members = members.into();
        vec![self.data_rules_event()]
    }

    /// What `protection` lets `user` do, who holds `role` on the document.
    fn hold_of(protection: &Protected, user: &Id<User>, role: Role) -> ProtectionHold {
        if role == Role::Owner || protection.author == *user {
            ProtectionHold::Edits
        } else if protection.terms.allowed.contains(user) {
            ProtectionHold::Writes
        } else {
            ProtectionHold::Reads
        }
    }

    /// What `protection` lets the user the session carries do
    /// (`TRAME-FEAT-023`). A session with no user reads.
    fn own_hold(&self, protection: &Protected) -> ProtectionHold {
        self.my_user_id.map_or(ProtectionHold::Reads, |me| {
            Self::hold_of(protection, &me, self.own_role)
        })
    }

    /// The protections of `sheet` this user may not write under.
    pub(super) fn closed_to_me(&self, sheet: &Id<Sheet>, index: &SheetIndex) -> Vec<Protected> {
        self.protections_of(sheet, index)
            .into_iter()
            .filter(|p| self.own_hold(p) == ProtectionHold::Reads)
            .collect()
    }

    /// The protections of the active sheet, in the order of their ids.
    pub(super) fn protections(&self) -> Vec<Protected> {
        self.protections_of(&self.active_sheet, &self.index)
    }

    /// The protections of `sheet`, placed through `index`, in the order of
    /// their ids. One whose lines are all gone protects nothing. An entry no
    /// build writes is said and skipped (`TRAME-248`).
    pub(super) fn protections_of(&self, sheet: &Id<Sheet>, index: &SheetIndex) -> Vec<Protected> {
        let mut read: Vec<Protected> = self
            .protection_records(sheet)
            .into_iter()
            .filter_map(|(id, record)| {
                Some(Protected {
                    id,
                    rect: placed(&record.range, index)?,
                    author: record.author,
                    terms: ProtectionTerms {
                        allowed: record.allowed,
                        description: record.description,
                    },
                })
            })
            .collect();
        read.sort_unstable_by(|a, b| a.id.as_str().cmp(b.id.as_str()));
        read
    }

    /// Every register of the protection map of `sheet`, in the order of its
    /// key.
    fn protection_records(&self, sheet: &Id<Sheet>) -> Vec<(Id<Protection>, ProtectionRecord)> {
        let map = self.sheet_map(SheetRoot::Protections, sheet);
        if map.is_empty() {
            return Vec::new();
        }
        let LoroValue::Map(entries) = map.get_value() else {
            return Vec::new();
        };
        let mut keyed: Vec<(&String, &LoroValue)> = entries.iter().collect();
        keyed.sort_unstable_by(|a, b| a.0.cmp(b.0));
        keyed
            .into_iter()
            .take(PROTECTION_MAX_ENTRIES)
            .filter_map(|(key, value)| {
                let record = match value {
                    LoroValue::Binary(bytes) => {
                        postcard::from_bytes::<ProtectionRecord>(bytes).ok()
                    }
                    _ => None,
                };
                if record.is_none() {
                    self.note_unreadable_key();
                }
                Some((Id::<Protection>::from_text(key.clone()), record?))
            })
            .collect()
    }

    /// Answer a write to the protections of the active sheet. No undo takes
    /// one back: a rule over the cells is a decision, not data.
    pub(super) fn write_protection(&mut self, write: ProtectionWrite) -> TrameOutcome {
        let Some(me) = self.my_user_id else {
            return TrameOutcome::display_only(Vec::new());
        };
        let sheet = match &write {
            ProtectionWrite::Add { sheet_id, .. }
            | ProtectionWrite::Update { sheet_id, .. }
            | ProtectionWrite::Remove { sheet_id, .. } => sheet_id,
        };
        if *sheet != self.active_sheet {
            return TrameOutcome::display_only(vec![TrameEvent::Error {
                refusal: TrameRefusal::RuleOffScreen,
            }]);
        }
        match write {
            ProtectionWrite::Add { range, terms, .. } => {
                let Some(uid) = self.mint_uid() else {
                    return TrameOutcome::display_only(vec![ids_exhausted()]);
                };
                let id = Id::<Protection>::mint_from(uid.peer, uid.counter);
                self.put_protection(&id, &self.record(range, me, terms));
            }
            ProtectionWrite::Update {
                id, range, terms, ..
            } => match self.editable(&id) {
                Ok(held) => self.put_protection(&id, &self.record(range, held.author, terms)),
                Err(refused) => return refused,
            },
            ProtectionWrite::Remove { id, .. } => match self.editable(&id) {
                Ok(_) => {
                    let map = self.sheet_map(SheetRoot::Protections, &self.active_sheet);
                    let _ = map.delete(id.as_str());
                }
                Err(refused) => return refused,
            },
        }
        self.doc
            .set_next_commit_origin(ambre_core::crdt::CommitOrigin::Comment.as_str());
        self.doc.commit();
        TrameOutcome {
            display: vec![self.data_rules_event()],
            update: self.flush_delta(),
            ephemeral: None,
        }
    }

    /// The protection `id` of the active sheet, or the answer when it is gone
    /// or this user may not change it (`TRAME-FEAT-105`).
    fn editable(&self, id: &Id<Protection>) -> Result<Protected, TrameOutcome> {
        let Some(held) = self.protections().into_iter().find(|p| p.id == *id) else {
            return Err(TrameOutcome::display_only(vec![self.data_rules_event()]));
        };
        if self.own_hold(&held) == ProtectionHold::Edits {
            return Ok(held);
        }
        Err(TrameOutcome::display_only(vec![self.denied(
            held.rect.top_left,
            &held,
            ambre_core::Count::ZERO,
        )]))
    }

    /// The register of a protection over `range` of the active sheet.
    fn record(
        &self,
        range: CellRect,
        author: Id<User>,
        terms: ProtectionTerms,
    ) -> ProtectionRecord {
        ProtectionRecord {
            range: stored(range, &self.index),
            author,
            allowed: terms.allowed,
            description: terms.description,
        }
    }

    /// Write `record` under `id` in the active sheet's map, uncommitted.
    fn put_protection(&self, id: &Id<Protection>, record: &ProtectionRecord) {
        if let Ok(bytes) = postcard::to_allocvec(record) {
            let _ = self
                .sheet_map(SheetRoot::Protections, &self.active_sheet)
                .insert(id.as_str(), LoroValue::Binary(bytes.into()));
        }
    }

    /// The protections of the active sheet, as the panel lists them.
    pub(super) fn protection_entries(&self) -> Vec<ProtectionEntry> {
        self.protections()
            .into_iter()
            .map(|p| ProtectionEntry {
                hold: self.own_hold(&p),
                id: p.id,
                range: p.rect,
                author: p.author,
                terms: p.terms,
            })
            .collect()
    }

    /// Carry the range of each protection of the active sheet across `edit`,
    /// uncommitted: it joins the step of the edit (`TRAME-FEAT-103`).
    pub(super) fn reanchor_protections(&self, edit: AxisEdit, new: &SheetIndex) {
        for (id, mut record) in self.protection_records(&self.active_sheet) {
            let after = match edit {
                AxisEdit::Rows(LineEdit::Move) => {
                    line_moved::<Row>(&record.range, &self.index, new)
                }
                AxisEdit::Cols(LineEdit::Move) => {
                    line_moved::<Col>(&record.range, &self.index, new)
                }
                AxisEdit::Rows(LineEdit::Sort) | AxisEdit::Cols(LineEdit::Sort) => {
                    sorted(&record.range, &self.index, new)
                }
                _ => carried(&record.range, &self.index, new, edit),
            };
            match after {
                Carried::Same => {}
                Carried::To(range) => {
                    record.range = range;
                    self.put_protection(&id, &record);
                }
                Carried::Gone => {
                    let map = self.sheet_map(SheetRoot::Protections, &self.active_sheet);
                    let _ = map.delete(id.as_str());
                }
            }
        }
    }

    /// The warning for the first cell of `keys` a peer wrote under a
    /// protection that does not allow them (`TRAME-FEAT-050`). The write
    /// stays applied. A writer no signature names is not judged.
    pub(super) fn remote_protection_warning<'a>(
        &self,
        keys: impl IntoIterator<Item = &'a CellKey>,
    ) -> Option<TrameEvent> {
        let protections = self.protections();
        // With no member known, a write of an owner would read as a breach.
        if protections.is_empty() || self.members.is_empty() {
            return None;
        }
        let cells = self.sheet_map(SheetRoot::Cells, &self.active_sheet);
        let binder = self.binder();
        keys.into_iter().find_map(|key| {
            let (at, _) = self.index.place(key.as_str())?;
            let mut over = protections
                .iter()
                .filter(|p| p.rect.contains(at))
                .peekable();
            over.peek()?;
            let writer = binder.writer(&cells, key.as_str())?;
            let role = self
                .members
                .iter()
                .find(|m| m.user_id == writer)
                .map_or(Role::Viewer, |m| m.role);
            let broken = over.find(|p| Self::hold_of(p, &writer, role) == ProtectionHold::Reads)?;
            Some(TrameEvent::ProtectionViolationWarning {
                row: at.row,
                col: at.col,
                range: broken.rect,
                from_user_id: writer,
                description: broken.terms.description.clone(),
            })
        })
    }
}

/// What an edit makes of a stored range.
enum Carried {
    Same,
    To(String),
    /// Every line of the range went.
    Gone,
}

/// The stored reference to `rect`, each corner named by the line now at it. A
/// rectangle over whole lines names them whole, so no edit cuts its far end.
pub(in crate::logic) fn stored(rect: CellRect, index: &SheetIndex) -> String {
    let (a, b) = (rect.top_left, rect.bottom_right);
    let node = if a.row == Pos::ZERO && b.row >= crate::LAST_ROW {
        Expr::AxisSpan(AxisSpan::cols(
            (a.col, Anchor::Relative),
            (b.col, Anchor::Relative),
        ))
    } else if a.col == Pos::ZERO && b.col >= crate::LAST_COL {
        Expr::AxisSpan(AxisSpan::rows(
            (a.row, Anchor::Relative),
            (b.row, Anchor::Relative),
        ))
    } else {
        Expr::Range(RangeDep::new(a.row, b.row, a.col, b.col))
    };
    render::render(&identity::bind(node, &|_| Some(index)))
}

/// Where the stored `range` stands in `index`. `None` for a text no build
/// writes, and for a corner whose line is gone.
fn placed(range: &str, index: &SheetIndex) -> Option<CellRect> {
    match identity::unbind(parse_formula(range).ok()?, &|_| Some(index)) {
        Expr::Range(dep) => Some(CellRect::spanning(
            CellPos::new(dep.row_start, dep.col_start),
            CellPos::new(
                dep.row_end.min(crate::LAST_ROW),
                dep.col_end.min(crate::LAST_COL),
            ),
        )),
        Expr::AxisSpan(span) => Some(match span.lines {
            SpanLines::Cols { first, last } => CellRect::spanning(
                CellPos::new(Pos::ZERO, first),
                CellPos::new(crate::LAST_ROW, last),
            ),
            SpanLines::Rows { first, last } => CellRect::spanning(
                CellPos::new(first, Pos::ZERO),
                CellPos::new(last, crate::LAST_COL),
            ),
        }),
        _ => None,
    }
}

/// `range` after an insert or a delete, as a formula that reads it follows it.
fn carried(range: &str, old: &SheetIndex, new: &SheetIndex, edit: AxisEdit) -> Carried {
    let Ok(ast) = parse_formula(range) else {
        return Carried::Same;
    };
    match identity::reanchor(ast, &|_| true, old, new, edit, Placement::Placed) {
        None => Carried::Same,
        Some(Expr::Literal(_)) => Carried::Gone,
        Some(after) => Carried::To(render::render(&after)),
    }
}

/// `range` after a sort: it keeps its rectangle, as a range of a formula does
/// (`TRAME-227`), and names the lines that now stand there.
fn sorted(range: &str, old: &SheetIndex, new: &SheetIndex) -> Carried {
    placed(range, old).map_or(Carried::Same, |rect| written(range, rect, new))
}

/// `range` after the move of one line of the axis `L`.
///
/// It keeps its lines when they still stand together, so a line moved past
/// them shifts it. One line moved between them joins it. A line moved out of
/// it scatters its lines, and the range keeps its rectangle.
fn line_moved<L: SheetLine>(range: &str, old: &SheetIndex, new: &SheetIndex) -> Carried {
    let Some(rect) = placed(range, old) else {
        return Carried::Same;
    };
    let (first, last) = L::bounds(rect);
    // The lines past the used range stay blank and in place.
    let Some(used) = L::len(old).last().filter(|used| *used >= first) else {
        return Carried::Same;
    };
    let lines = first.through(last.min(used));
    let stands = lines
        .into_iter()
        .filter_map(|at| L::pos_of_element(new, &L::element(old, at)?))
        .fold(None, |held: Option<(Pos<L>, Pos<L>)>, at| {
            Some(held.map_or((at, at), |(lo, hi)| (lo.min(at), hi.max(at))))
        });
    let kept = match stands {
        Some((lo, hi)) if lo.through(hi).len() <= lines.len() + Len::ONE => {
            (lo, if last > used { last } else { hi })
        }
        _ => (first, last),
    };
    written(range, L::over(rect, kept.0, kept.1), new)
}

/// `rect` as the text to store in place of `range`.
fn written(range: &str, rect: CellRect, index: &SheetIndex) -> Carried {
    let after = stored(rect, index);
    if after == range {
        Carried::Same
    } else {
        Carried::To(after)
    }
}

/// The unit tests of the protections.
#[cfg(test)]
#[path = "protections_tests.rs"]
mod tests;
