//! What a user does to an object. Each command is one step of the history.

use ambre_chart::ChartSetting;
use ambre_core::id::{ChartLine, Floating, Id, Sheet};
use loro::{Container, LoroMap, LoroResult, ValueOrContainer};

use super::place::sound_size;
use super::record::{Body, ChartRecord, FLOATING_MAX, FloatingRecord, LineRecord};
use super::write::{
    put_description, put_order, put_register, put_series, put_setting, put_shown, put_source,
};
use crate::TrameEvent;
use crate::logic::document::Uid;
use crate::logic::document::schema::{Fields, FloatingKey, SheetRoot};
use crate::logic::following::FollowingRange;
use crate::logic::hash::HashMap;
use crate::logic::{TrameOutcome, TrameState};
use crate::message::{
    CellRect, ChartSource, CornerTie, FloatingPlace, FloatingWrite, SeriesChange, StackEnd,
    TrameRefusal,
};

impl TrameState {
    /// Answer a write to the objects of the active sheet. An object a peer
    /// deleted takes no write: the view then hears that it is gone.
    pub(in crate::logic) fn write_floating(&mut self, write: FloatingWrite) -> TrameOutcome {
        let written = match write {
            FloatingWrite::AddChart { range, place } => {
                let Some(record) = self.new_chart(range, &place) else {
                    return TrameOutcome::display_only(Vec::new());
                };
                return self.add_floating(&record);
            }
            FloatingWrite::AddPictures { at, files } => {
                let place = self.new_place(at);
                return self.store_pictures(&place, files);
            }
            FloatingWrite::PastePicture { at, html } => {
                let place = self.new_place(at);
                return self.ask_pasted_picture(place, html);
            }
            FloatingWrite::Duplicate { id } => {
                let Some(record) = self.copied(&id) else {
                    return TrameOutcome::display_only(Vec::new());
                };
                return self.add_floating(&record);
            }
            FloatingWrite::Cut { ticket, id } => {
                let mut answer = self.copy_chart(ticket, &id);
                if !self.holds_chart(ticket) {
                    return answer;
                }
                let mut gone = self.write_floating(FloatingWrite::Remove { id });
                gone.display.append(&mut answer.display);
                return gone;
            }
            FloatingWrite::Paste { ticket, near, at } => {
                let Some(record) = self.pasted(ticket, near.as_ref(), at) else {
                    return TrameOutcome::display_only(Vec::new());
                };
                return self.add_floating(&record);
            }
            FloatingWrite::Remove { id } => {
                let map = self.sheet_map(SheetRoot::Floating, &self.active_sheet);
                match map.get(id.as_str()) {
                    Some(_) => map.delete(id.as_str()),
                    None => Ok(()),
                }
            }
            FloatingWrite::Place { id, place } => self.put_place(&id, &place),
            FloatingWrite::Stack { id, to } => self.put_stack(&id, to),
            FloatingWrite::Describe { id, text } => {
                self.edit_floating(&id, |entry| put_description(&Fields::new(entry), &text))
            }
            FloatingWrite::Set { id, settings } => self.edit_floating(&id, |entry| {
                settings.iter().try_for_each(|one| put_setting(&entry, one))
            }),
            FloatingWrite::Series { id, series, change } => self.edit_floating(&id, |entry| {
                let Some((map, line)) = series_of(&entry).zip(line_of(&series)) else {
                    return Ok(());
                };
                match change {
                    SeriesChange::Look(setting) => put_series(&map, line, setting),
                    SeriesChange::Shown(shown) => put_shown(&map, line, shown),
                }
            }),
            FloatingWrite::EverySeries {
                id,
                series,
                setting,
            } => self.edit_floating(&id, |entry| {
                let Some(map) = series_of(&entry) else {
                    return Ok(());
                };
                let mut lines = series.iter().filter_map(line_of);
                lines.try_for_each(|line| put_series(&map, line, setting))
            }),
            FloatingWrite::Order { id, order } => self.edit_floating(&id, |entry| {
                let order: Vec<Uid> = order.iter().filter_map(line_of).collect();
                put_order(&Fields::new(entry), &order)
            }),
            FloatingWrite::Source { id, source } => self.put_chart_source(&id, &source),
        };
        if let Err(e) = written {
            tracing::warn!("Trame: a write to an object of the sheet was refused: {e}");
        }
        self.commit_floating()
    }

    /// Run `edit` on the map of the object `id`, when it still stands.
    fn edit_floating(
        &self,
        id: &Id<Floating>,
        edit: impl FnOnce(LoroMap) -> LoroResult<()>,
    ) -> LoroResult<()> {
        self.floating_entry(&self.active_sheet, id)
            .map_or(Ok(()), edit)
    }

    /// Commit what a command wrote. The tail of the command tells the view
    /// what changed.
    fn commit_floating(&mut self) -> TrameOutcome {
        self.doc.commit();
        TrameOutcome {
            display: Vec::new(),
            update: self.flush_delta(),
            ephemeral: None,
        }
    }

    /// Add `record` in front of every other object, under a fresh id.
    fn add_floating(&mut self, record: &FloatingRecord) -> TrameOutcome {
        match self.put_new_floating(&self.active_sheet.clone(), record) {
            Ok(()) => self.commit_floating(),
            Err(refusal) => TrameOutcome::display_only(vec![TrameEvent::Error { refusal }]),
        }
    }

    /// Write `record` under a fresh id on `sheet`, uncommitted. The view
    /// selects the last one written on the sheet it shows.
    pub(super) fn put_new_floating(
        &mut self,
        sheet: &Id<Sheet>,
        record: &FloatingRecord,
    ) -> Result<(), TrameRefusal> {
        let held = self.sheet_map(SheetRoot::Floating, sheet);
        if held.len() >= FLOATING_MAX {
            return Err(TrameRefusal::TooManyFloating);
        }
        let uid = self.mint_uid().ok_or(TrameRefusal::LineIdsExhausted)?;
        let id = Id::<Floating>::mint_from(uid.peer, uid.counter);
        if let Err(e) = self.create_floating(sheet, &id, record) {
            tracing::warn!("Trame: a new object of the sheet was refused: {e}");
        }
        if *sheet == self.active_sheet {
            self.floating.made = Some(id);
        }
        Ok(())
    }

    /// The place past every other object of the active sheet, at `end`.
    pub(super) fn stack_end(&self, end: StackEnd) -> f64 {
        self.stack_end_of(&self.active_sheet, end)
    }

    /// The place past every other object of `sheet`, at `end`.
    pub(super) fn stack_end_of(&self, sheet: &Id<Sheet>, end: StackEnd) -> f64 {
        let held = self.floating_records(sheet);
        match end {
            StackEnd::Front => held.last().map_or(0.0, |(_, top)| top.stack + 1.0),
            StackEnd::Back => held.first().map_or(0.0, |(_, foot)| foot.stack - 1.0),
        }
    }

    /// A chart of `range` at `place`, of the kind its cells propose.
    fn new_chart(&self, range: CellRect, place: &FloatingPlace) -> Option<FloatingRecord> {
        let (source, proposal, uids) = self.proposed(range)?;
        let mut choices = ambre_chart::ChartChoices::default();
        ChartSetting::Kind(proposal.kind).apply(&mut choices);
        let mut lines: HashMap<Uid, LineRecord> = HashMap::default();
        if let Some((at, look)) = proposal.series
            && let Some(uid) = uids.get(at.to_usize())
        {
            lines.entry(*uid).or_default().look = look;
        }
        Some(FloatingRecord {
            corner: Some(self.corner_of(place)),
            size: Some(sound_size(Some(place.size))),
            tie: CornerTie::Moves,
            stack: self.stack_end(StackEnd::Front),
            description: String::new(),
            body: Body::Chart(Box::new(ChartRecord {
                range: Some(FollowingRange::on(
                    &self.active_sheet,
                    source.range,
                    &self.index,
                )),
                series_in: source.series_in,
                heads: source.heads,
                order: Vec::new(),
                lines,
                choices,
                solid: None,
            })),
        })
    }

    /// The object `id` once more, one cell lower and to the right. `None` for
    /// a kind this build does not know, which it cannot copy whole.
    fn copied(&self, id: &Id<Floating>) -> Option<FloatingRecord> {
        let held = self.floating_records(&self.active_sheet);
        let (_, mut record) = held.into_iter().find(|(held, _)| held == id)?;
        if matches!(record.body, Body::Later) {
            return None;
        }
        let place = self.beside(&self.floating_place(&record));
        record.corner = Some(self.corner_of(&place));
        record.stack = self.stack_end(StackEnd::Front);
        Some(record)
    }

    fn put_place(&self, id: &Id<Floating>, place: &FloatingPlace) -> LoroResult<()> {
        self.edit_floating(id, |entry| {
            let held = Fields::<FloatingKey>::new(entry);
            // A move writes the corner alone, and a peer who resizes at once
            // keeps the size.
            let size = sound_size(Some(place.size));
            let before = self
                .record_of(id)
                .map(|record| self.floating_place(&record));
            if before.is_none_or(|before| (before.cell, before.inset) != (place.cell, place.inset))
            {
                put_register(&held, FloatingKey::Anchor, Some(&self.corner_of(place)))?;
            }
            if before.is_none_or(|before| before.size != size) {
                put_register(&held, FloatingKey::Size, Some(&size))?;
            }
            Ok(())
        })
    }

    fn put_stack(&self, id: &Id<Floating>, to: StackEnd) -> LoroResult<()> {
        let held = self.floating_records(&self.active_sheet);
        let end = match to {
            StackEnd::Front => held.last(),
            StackEnd::Back => held.first(),
        };
        if end.is_none_or(|(end, _)| end == id) {
            return Ok(());
        }
        let stack = self.stack_end(to);
        self.edit_floating(id, |entry| {
            Fields::new(entry).insert(FloatingKey::Stack, stack)
        })
    }

    /// Point the chart `id` at `source`, on the sheet it reads today. The
    /// settings of a series stay with its line, so a line both ranges hold
    /// keeps its colour.
    fn put_chart_source(&self, id: &Id<Floating>, source: &ChartSource) -> LoroResult<()> {
        let Some(mut chart) = self
            .record_of(id)
            .and_then(|record| record.body.into_chart())
        else {
            return Ok(());
        };
        let read = chart.range.as_ref().and_then(FollowingRange::sheet);
        let sheet = read.unwrap_or_else(|| self.active_sheet.clone());
        let lines = self.sheet_lines();
        let Some(index) = lines.of(&sheet, None) else {
            return Ok(());
        };
        chart.range = Some(FollowingRange::on(&sheet, source.range, index));
        chart.series_in = source.series_in;
        chart.heads = source.heads;
        self.edit_floating(id, |entry| put_source(&Fields::new(entry), &chart))
    }

    pub(super) fn record_of(&self, id: &Id<Floating>) -> Option<FloatingRecord> {
        let held = self.floating_records(&self.active_sheet);
        held.into_iter()
            .find(|(held, _)| held == id)
            .map(|(_, record)| record)
    }
}

/// The map of the series of a chart, made with the chart.
fn series_of(entry: &LoroMap) -> Option<LoroMap> {
    match Fields::new(entry.clone()).get(FloatingKey::Series)? {
        ValueOrContainer::Container(Container::Map(map)) => Some(map),
        _ => None,
    }
}

/// The line a message names.
fn line_of(series: &Id<ChartLine>) -> Option<Uid> {
    Uid::parse(series.as_str())
}
