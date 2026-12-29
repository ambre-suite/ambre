//! The objects the view holds, and the one the user selected.

use ambre_canvas::TextCache;
use ambre_chart::{Laid, Shaper};
use ambre_core::id::{Floating, Id};
use ambre_core::{Doc, Flag as _, Px, Size, Surface};
use ambre_draw::{FontContext, LayoutContext, ParleyBrush};

use super::{FloatingDrag, Pointed, PointedNews};
use crate::message::{FloatingPlace, FloatingSheet, FloatingView};
use crate::render::lay_object;

/// One object, and its drawing once a paint needed it.
struct Held {
    view: FloatingView,
    laid: Option<Laid>,
}

ambre_core::define_flag! {
    /// Whether the panel shows an older state of the selected object.
    pub enum PanelNews {
        None,
        Waiting,
    }
}

/// The objects of the active sheet, from the back to the front.
#[derive(Default)]
pub struct FloatingViews {
    held: Vec<Held>,
    selected: Option<Id<Floating>>,
    pub(super) drag: Option<FloatingDrag>,
    /// Where a gesture left an object, until the Logic thread answers.
    dropped: Option<(Id<Floating>, FloatingPlace)>,
    layout_cx: LayoutContext<ParleyBrush>,
    /// Whether the selected object changed since the panel last read it.
    news: PanelNews,
    /// The mark the pointer rests on.
    pointed: Option<Pointed>,
}

impl FloatingViews {
    /// Take an answer of the Logic thread. It names every object, and carries
    /// the ones that changed. A new one of this user is selected.
    pub fn take(&mut self, sheet: FloatingSheet) {
        let mut known = std::mem::take(&mut self.held);
        let mut changed = sheet.changed;
        let mut held = |id: &Id<Floating>| {
            if let Some(at) = changed.iter().position(|view| view.id == *id) {
                let view = changed.swap_remove(at);
                return Some(Held { view, laid: None });
            }
            let at = known.iter().position(|held| held.view.id == *id)?;
            Some(known.swap_remove(at))
        };
        self.news = PanelNews::Waiting;
        // The value the bubble says may be an old one.
        self.pointed = None;
        self.held = sheet.order.iter().filter_map(&mut held).collect();
        self.dropped = None;
        if sheet.made.is_some() {
            self.selected = sheet.made;
        }
        let stands = |id: &Id<Floating>| self.held.iter().any(|held| held.view.id == *id);
        if self.selected.as_ref().is_some_and(|id| !stands(id)) {
            self.selected = None;
        }
        if self.drag.as_ref().is_some_and(|drag| !stands(drag.id())) {
            self.drag = None;
        }
    }

    /// The view left the sheet.
    pub fn clear(&mut self) {
        self.held.clear();
        self.pointed = None;
        self.selected = None;
        self.drag = None;
        self.dropped = None;
        self.news = PanelNews::Waiting;
    }

    /// The mark the pointer rests on.
    pub(crate) const fn pointed(&self) -> Option<&Pointed> {
        self.pointed.as_ref()
    }

    /// The pointer rests on `mark`, or on none.
    pub(crate) fn point(&mut self, mark: Option<Pointed>) -> PointedNews {
        let news = PointedNews::from_bool(self.pointed != mark);
        self.pointed = mark;
        news
    }

    /// What a text over the charts is shaped with.
    pub(super) const fn layout_cx(&mut self) -> &mut LayoutContext<ParleyBrush> {
        &mut self.layout_cx
    }

    /// Whether the panel must read the selected object again, once per change.
    pub const fn take_news(&mut self) -> PanelNews {
        std::mem::replace(&mut self.news, PanelNews::None)
    }

    /// The objects, from the back to the front.
    pub fn all(&self) -> impl DoubleEndedIterator<Item = &FloatingView> {
        self.held.iter().map(|held| &held.view)
    }

    /// The object the user selected.
    #[must_use]
    pub fn selected(&self) -> Option<&FloatingView> {
        let id = self.selected.as_ref()?;
        self.all().find(|view| view.id == *id)
    }

    /// What the charts allow the commands that act on them.
    #[cfg(any(target_arch = "wasm32", test))]
    #[must_use]
    pub fn charts(&self) -> crate::ui::why_off::Charts {
        use crate::ui::why_off::Charts;
        match (self.all().count(), self.selected()) {
            (0, _) => Charts::None,
            (_, None) => Charts::Loose,
            (1, Some(_)) => Charts::Lone,
            _ => Charts::Selected,
        }
    }

    /// Whether the cells of the selected chart still stand.
    #[cfg(any(target_arch = "wasm32", test))]
    #[must_use]
    pub fn chart_cells(&self) -> crate::ui::why_off::ChartCells {
        use crate::ui::why_off::ChartCells;
        match self.selected().map(|view| &view.body) {
            Some(crate::message::FloatingBody::Chart(chart)) if chart.source.is_none() => {
                ChartCells::Gone
            }
            _ => ChartCells::Standing,
        }
    }

    pub fn select(&mut self, id: Option<Id<Floating>>) {
        self.selected = id;
        self.news = PanelNews::Waiting;
    }

    /// The object past the selected one, back to the first after the last.
    /// The first one when none is selected.
    #[must_use]
    pub fn beside(&self, step: ambre_core::StepDirection) -> Option<Id<Floating>> {
        let mut before = None;
        let mut ids = self.held.iter().map(|held| &held.view.id);
        let Some(selected) = &self.selected else {
            return ids.next().cloned();
        };
        for id in ids.by_ref() {
            if id == selected {
                break;
            }
            before = Some(id);
        }
        let end = match step {
            ambre_core::StepDirection::Forward => ids
                .next()
                .or_else(|| self.held.first().map(|held| &held.view.id)),
            ambre_core::StepDirection::Backward => {
                before.or_else(|| self.held.last().map(|held| &held.view.id))
            }
        };
        end.cloned()
    }

    /// The gesture under way.
    #[must_use]
    pub const fn drag(&self) -> Option<&FloatingDrag> {
        self.drag.as_ref()
    }

    pub fn hold(&mut self, drag: Option<FloatingDrag>) {
        self.drag = drag;
    }

    /// Stand the object `id` at `place` until the Logic thread answers.
    pub fn drop_at(&mut self, id: Id<Floating>, place: FloatingPlace) {
        self.dropped = Some((id, place));
    }

    /// A write was refused: the object goes back where it stood.
    pub fn recall(&mut self) {
        self.dropped = None;
    }

    /// Where `view` stands: where a gesture left it, or where the document
    /// says.
    #[must_use]
    pub fn place<'a>(&'a self, view: &'a FloatingView) -> &'a FloatingPlace {
        match &self.dropped {
            Some((id, place)) if *id == view.id => place,
            _ => &view.place,
        }
    }

    /// The drawing of the object `id`, once [`Self::lay`] made it.
    #[must_use]
    pub fn laid(&self, id: &Id<Floating>) -> Option<&Laid> {
        let held = self.held.iter().find(|held| held.view.id == *id)?;
        held.laid.as_ref()
    }

    /// Draw the object `id` for a box of `size`, unless it is drawn so. The
    /// faces its letters lack are asked for (`CHART-061`).
    pub fn lay(
        &mut self,
        id: &Id<Floating>,
        size: Size<Px<Doc>>,
        font_cx: &mut FontContext,
        text_cache: &mut TextCache,
    ) {
        let Some(held) = self.held.iter_mut().find(|held| held.view.id == *id) else {
            return;
        };
        let side = |side: Px<Doc>| Px::<Surface>::new(f64::from(side.get()));
        let size = Size::new(side(size.width), side(size.height));
        if held.laid.as_ref().is_some_and(|laid| laid.size() == size) {
            return;
        }
        let mut shaper = Shaper {
            font_cx,
            layout_cx: &mut self.layout_cx,
        };
        let laid = lay_object(&held.view.body, size, &mut shaper);
        text_cache.require_missing(laid.scripts());
        held.laid = Some(laid);
    }

    /// Forget every drawing: a new face draws other letters (`CHART-061`).
    pub fn forget_drawings(&mut self) {
        for held in &mut self.held {
            held.laid = None;
        }
    }
}
