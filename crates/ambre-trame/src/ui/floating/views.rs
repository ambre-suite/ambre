//! The objects the view holds, and the one the user selected.

use ambre_canvas::TextCache;
use ambre_chart::{Laid, Shaper};
use ambre_core::id::{Floating, Id};
use ambre_core::{ContentHash, Doc, Flag as _, Px, Size, Surface, Validated};
use ambre_draw::{FontContext, LayoutContext, ParleyBrush};

use super::{FloatingDrag, Pointed, PointedNews};
use crate::logic::hash::HashMap;
#[cfg(any(target_arch = "wasm32", test))]
use crate::message::FloatingBody;
use crate::message::{FloatingPlace, FloatingSheet, FloatingView, PictureShown};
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
    /// The samples of each picture the Logic thread answered for.
    media: HashMap<Validated<ContentHash>, PictureShown>,
    /// The pictures in view at the last ask.
    asked: Vec<Validated<ContentHash>>,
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

    /// What the view shows for the picture at `address`.
    #[must_use]
    pub fn media(&self, address: Option<&Validated<ContentHash>>) -> &PictureShown {
        let shown = address.and_then(|address| self.media.get(address));
        shown.unwrap_or(&PictureShown::Waiting)
    }

    /// Take what the Logic thread holds for `address`.
    pub fn take_media(&mut self, address: Validated<ContentHash>, shown: PictureShown) {
        match shown {
            // The cache let go of it. The next change of the pictures in view
            // asks again.
            PictureShown::Waiting => self.media.remove(&address),
            shown => self.media.insert(address, shown),
        };
    }

    /// The pictures to ask for when those in view are `seen`: every one of
    /// them, once they changed. The ask also says which ones are painted, so
    /// the cache keeps them.
    pub(crate) fn asks_for(
        &self,
        seen: &[Validated<ContentHash>],
    ) -> Option<Vec<Validated<ContentHash>>> {
        (!seen.is_empty() && self.asked != seen).then(|| seen.to_vec())
    }

    /// The pictures `seen` were asked for.
    pub(crate) fn asked_for(&mut self, seen: Vec<Validated<ContentHash>>) {
        self.asked = seen;
    }

    /// The view left the sheet.
    pub fn clear(&mut self) {
        self.asked.clear();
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
    pub fn charts(&self) -> crate::ui::why_off::Standing {
        self.standing(|body| !matches!(body, FloatingBody::Picture(_)))
    }

    /// What the pictures allow the commands that act on them.
    #[cfg(any(target_arch = "wasm32", test))]
    #[must_use]
    pub fn pictures(&self) -> crate::ui::why_off::Standing {
        self.standing(|body| matches!(body, FloatingBody::Picture(_)))
    }

    /// How the objects whose body `is` of a kind stand among all of them.
    #[cfg(any(target_arch = "wasm32", test))]
    fn standing(&self, is: impl Fn(&FloatingBody) -> bool) -> crate::ui::why_off::Standing {
        use crate::ui::why_off::Standing;
        let selected = self.selected().is_some_and(|view| is(&view.body));
        if selected && self.held.len() == 1 {
            Standing::Lone
        } else if selected {
            Standing::Selected
        } else if self.all().any(|view| is(&view.body)) {
            Standing::Loose
        } else {
            Standing::None
        }
    }

    /// Whether the cells of the selected chart still stand.
    #[cfg(any(target_arch = "wasm32", test))]
    #[must_use]
    pub fn chart_cells(&self) -> crate::ui::why_off::ChartCells {
        use crate::ui::why_off::ChartCells;
        match self.selected().map(|view| &view.body) {
            Some(FloatingBody::Chart(chart)) if chart.source.is_none() => ChartCells::Gone,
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
