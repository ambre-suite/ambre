//! What the view hears of the objects of the active sheet.
//!
//! A chart is read again when a cell of its range changes, when its settings
//! do, and when the whole sheet repaints. The others keep their drawing, and
//! the answer names them alone.

use ambre_core::id::{Floating, Id, Sheet};

use super::clip::HeldChart;
use super::record::{Body, FloatingRecord};
use crate::TrameEvent;
use crate::logic::hash::HashMap;
use crate::logic::{SheetRoot, TrameState};
use crate::message::{CellRect, FloatingBody, FloatingSheet, FloatingView};

/// The objects the view holds.
#[derive(Default)]
pub(in crate::logic) struct ToldFloating {
    /// The workbook and the sheet the last answer described.
    at: Option<(loro::Frontiers, Id<Sheet>)>,
    order: Vec<Id<Floating>>,
    held: HashMap<Id<Floating>, Told>,
    /// The object the running command made.
    pub(super) made: Option<Id<Floating>>,
    /// The last chart cut or copied here.
    pub(super) clip: Option<HeldChart>,
}

/// One object as the view last heard of it.
struct Told {
    record: FloatingRecord,
    view: FloatingView,
}

/// The cells a change reached.
#[derive(Clone, Copy)]
enum Reached {
    Every,
    Cells(CellRect),
    None,
}

impl Reached {
    /// What the events of an answer say of the cells.
    fn of(display: &[TrameEvent]) -> Self {
        display
            .iter()
            .fold(Self::None, |reached, event| match (reached, event) {
                (_, TrameEvent::DataReset | TrameEvent::LocaleState { .. }) => Self::Every,
                (Self::None, TrameEvent::CellsChanged { range, .. }) => Self::Cells(*range),
                (Self::Cells(held), TrameEvent::CellsChanged { range, .. }) => {
                    Self::Cells(held.union(*range))
                }
                (reached, _) => reached,
            })
    }
}

impl TrameState {
    /// Add to `display` what changed among the objects of the active sheet.
    pub(in crate::logic) fn tell_floating(&mut self, display: &mut Vec<TrameEvent>) {
        let reached = Reached::of(display);
        let same = self.floating.at.as_ref().is_some_and(|(at, sheet)| {
            *sheet == self.active_sheet && *at == self.doc.state_frontiers()
        });
        if same && matches!(reached, Reached::None) {
            return;
        }
        let empty = self
            .sheet_map(SheetRoot::Floating, &self.active_sheet)
            .is_empty();
        if empty && self.floating.order.is_empty() {
            return;
        }
        if let Some(sheet) = self.floating_sheet(reached) {
            display.push(TrameEvent::Floating(Box::new(sheet)));
        }
    }

    /// Every object the view holds, for one that lost an answer.
    pub(in crate::logic) fn told_floating(&self) -> Option<TrameEvent> {
        let told = &self.floating;
        let views = told.order.iter().filter_map(|id| told.held.get(id));
        (!told.order.is_empty()).then(|| {
            TrameEvent::Floating(Box::new(FloatingSheet {
                order: told.order.clone(),
                changed: views.map(|told| told.view.clone()).collect(),
                made: None,
            }))
        })
    }

    /// The objects as they stand, `None` when the view holds them already.
    fn floating_sheet(&mut self, reached: Reached) -> Option<FloatingSheet> {
        let another = self
            .floating
            .at
            .as_ref()
            .is_none_or(|(_, sheet)| *sheet != self.active_sheet);
        let indices = self.engine_indices();
        self.engine.compute_all_dirty(&indices);
        let mut held = std::mem::take(&mut self.floating.held);
        if another {
            held.clear();
        }
        let mut told = HashMap::default();
        let mut order = Vec::new();
        let mut changed = Vec::new();
        for (id, record) in self.floating_records(&self.active_sheet) {
            order.push(id.clone());
            let before = held.remove(&id);
            let stands = before
                .filter(|before| before.record == record && !self.reaches(reached, &before.view));
            let place = self.floating_place(&record);
            let now = match stands {
                Some(mut before) => {
                    if before.view.place != place {
                        before.view.place = place;
                        changed.push(before.view.clone());
                    }
                    before
                }
                None => {
                    let view = self.floating_view(id.clone(), &record);
                    changed.push(view.clone());
                    Told { record, view }
                }
            };
            told.insert(id, now);
        }
        let made = self.floating.made.take();
        let news = another || made.is_some() || !changed.is_empty() || order != self.floating.order;
        self.floating.held = told;
        self.floating.order.clone_from(&order);
        self.floating.at = Some((self.doc.state_frontiers(), self.active_sheet.clone()));
        news.then_some(FloatingSheet {
            order,
            changed,
            made,
        })
    }

    /// The object `record` of the active sheet as a surface draws it.
    fn floating_view(&self, id: Id<Floating>, record: &FloatingRecord) -> FloatingView {
        let place = self.floating_place(record);
        FloatingView {
            id,
            place,
            description: record.description.clone(),
            body: match &record.body {
                Body::Chart(chart) => {
                    FloatingBody::Chart(Box::new(self.chart_view(chart, place.size)))
                }
                Body::Picture(picture) => FloatingBody::Picture(picture.address.clone()),
                Body::Later => FloatingBody::Later,
            },
        }
    }

    /// Every object of the active sheet, read from the document as it stands.
    pub(in crate::logic) fn floating_views(&self) -> Vec<FloatingView> {
        let records = self.floating_records(&self.active_sheet);
        let views = records.into_iter();
        views
            .map(|(id, record)| self.floating_view(id, &record))
            .collect()
    }

    /// Whether a change of the cells `reached` may change the drawing of
    /// `view`. A chart of another sheet is read again at each change: an event
    /// names the cells of the active sheet alone.
    fn reaches(&self, reached: Reached, view: &FloatingView) -> bool {
        let FloatingBody::Chart(chart) = &view.body else {
            return false;
        };
        let Some(source) = &chart.source else {
            return matches!(reached, Reached::Every);
        };
        match reached {
            Reached::Every => true,
            _ if source.sheet != self.active_sheet => true,
            Reached::Cells(rect) => rect.overlaps(source.source.range),
            Reached::None => false,
        }
    }
}
